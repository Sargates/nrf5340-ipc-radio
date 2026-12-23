use core::marker::PhantomData;
use core::cmp;
use core::mem::MaybeUninit;
use core::slice;
use core::sync::atomic::{self, AtomicU32};

use fmt::*;

use scb::{CircularBuffer, ReadOnly, WriteOnly};


// https://docs.zephyrproject.org/latest/services/ipc/ipc_service/backends/ipc_service_icmsg.html#initialization
const MAGIC: [u8; 13] = [
    0x45, 0x6d, 0x31, 0x6c, 0x31, 0x4b, 0x30, 0x72, 0x6e, 0x33, 0x6c, 0x69, 0x34,
];

// where the respective cores write to. obviously the other core reads from
// where the other writes to.
unsafe extern "C" {
    // These should be all be defined in the linker script.
    // You *should* get a compilation error if they aren't
    // TODO: check that a compilation error occurs if these symbols are omitted
    //       from the linker script
    static __ipc_app_write_start: u8;
    static __ipc_app_write_end: u8;
    static __ipc_net_write_start: u8;
    static __ipc_net_write_end: u8;
}

pub(crate) struct Uninitialized;

pub(crate) struct Bonded<'d> {
    write_complete: embassy_nrf::ipc::Event<'d>,
    wait_to_read:   embassy_nrf::ipc::Event<'d>,
}


pub(crate) enum ICMsgBondError {
    IncorrectMagic([u8;13])
}

// Getting this to work by overlaying the struct with physical memory addresses
// is a pain in the ass I couldn't get it after 20 minutes. We treat this
// struct as an interface for writing/reading to shared memory instead of
// something to operate directly on the shared memory.
// 
/// The buffer used by ICMsg.
///
/// Handles the protocol-specific details of interfacing with the shared-memory
/// regions.
pub(crate) struct ICMsgBuffer<'a, State> {
    tx: CircularBuffer<'a, WriteOnly>,
    rx: CircularBuffer<'a, ReadOnly>,
    inner: State,
}

// We're not using DeviceTree, so we use features to achieve
// compile-time configuration
// TODO: make `build.rs` require exactly one of "app" or "net" is active
impl<'a> ICMsgBuffer<'a, Uninitialized> {

        #[cfg(any(feature = "app-ns", feature = "app-s"))]
    pub(crate) fn new_app() -> Self {
        unsafe {
            Self::init(
                &__ipc_app_write_start as *const u8, &__ipc_app_write_end as *const u8,
                &__ipc_net_write_start as *const u8, &__ipc_net_write_end as *const u8
            )
        }
    }
    #[cfg(feature = "net")]
    pub(crate) fn new_net() -> Self {
        unsafe {
            Self::init(
                &__ipc_net_write_start as *const u8, &__ipc_net_write_end as *const u8,
                &__ipc_app_write_start as *const u8, &__ipc_app_write_end as *const u8
            )
        }
    }

    unsafe fn init(
        __write_start: *const u8, __write_end: *const u8,
        __read_start:  *const u8, __read_end:  *const u8
    ) -> Self {
        debug!("Creating a new ICMsgBuffer");
        // from: https://github.com/embassy-rs/embassy/blob/251511c33157cb886e1f4941aa7d9cde4a0951d3/examples/nrf9160/src/bin/modem_tcp_client.rs#L112-L117
        info!("__write_start: {:x}  __write_end: {:x}", core::ptr::addr_of!(*__write_start), core::ptr::addr_of!(*__write_end));
        info!("__read_start:  {:x}  __read_end:  {:x}", core::ptr::addr_of!(*__read_start), core::ptr::addr_of!(*__read_end));

        let (tx_mem, rx_mem) = unsafe {
            let tx_start = __write_start as *mut MaybeUninit<u8>;
            let tx_end = __write_end as *mut MaybeUninit<u8>;
            let tx_len = tx_end.offset_from(tx_start) as usize;

            let rx_start = __write_start as *mut MaybeUninit<u8>;
            let rx_end = __write_end as *mut MaybeUninit<u8>;
            let rx_len = rx_end.offset_from(rx_start) as usize;

            (slice::from_raw_parts_mut(tx_start, tx_len), slice::from_raw_parts_mut(rx_start, rx_len))
        };
        info!("successfully created volatile memory slices");

        tx_mem.fill(MaybeUninit::new(0));
        rx_mem.fill(MaybeUninit::new(0));

        info!("zeroed TX and RX buffers");

        // safe to cast these now
        let raw_tx: &mut [u8] = unsafe {
            &mut *(tx_mem as *mut [MaybeUninit<u8>] as *mut [u8])
        };
        let raw_rx: &mut [u8] = unsafe {
            &mut *(rx_mem as *mut [MaybeUninit<u8>] as *mut [u8])
        };

        info!("Constructing rx and tx `CircularBuffer`s");

        let tx_res = CircularBuffer::<WriteOnly>::new(raw_tx);
        let rx_res = CircularBuffer::<ReadOnly>::new(raw_rx);

        // failing to create the circular buffers is unrecoverable, so we
        // atleast get some debug information out of it when it happens
        // TODO: incorporate this into the `fmt` library with the auto impls on `Result`
        fn map_and_unwrap<T, E: core::fmt::Debug>(r: Result<T, E>) -> T {
            r.as_ref()
                .map_err(|e| defmt::Debug2Format(e))
                .unwrap();
            match r {
                Ok(t) => t,
                Err(e) => fmt::unreachable!()
            }
        }


        let tx = map_and_unwrap(tx_res);
        let rx = map_and_unwrap(rx_res);

        Self { rx, tx, inner: Uninitialized }
    }

    /// Initiate the bonding handshake between cores.
    /// See: https://docs.zephyrproject.org/latest/services/ipc/ipc_service/backends/ipc_service_icmsg.html#bonding
    // TODO: can we get away with moving the events into this call and passing them into? probably
    pub(crate) async fn bond<'b>(
        mut self,
            write_complete: embassy_nrf::ipc::Event<'b>,
        mut wait_to_read:   embassy_nrf::ipc::Event<'b>
    ) -> Result<ICMsgBuffer<'a, Bonded<'a>>, ICMsgBondError> where 'b: 'a { 
        // On the network core, we need to wait until the SPU is configured to
        // be able to access shared memory, otherwise there's a chance that our
        // write could fail and we'd deadlock.
        //
        // To combat this, the library uses logic to ensure that the network
        // core waits for the trigger first, then writes its magic number and
        // re-triggers, because the library ensures that the SPU is configured
        // on the applications core before ever sending the first trigger.
        info!("begining bonding process for ICMsg");
        
        /// requires `buf.len()==MAGIC.len()`
        fn validate_magic(rx: &mut CircularBuffer<ReadOnly>) -> Result<(), ICMsgBondError> {
            let mut out = [0;13];
            rx.read(&mut out);
            if !core::matches!(out.cmp(&MAGIC), cmp::Ordering::Equal) {
                error!("invalid magic bytes detected: {:?}", &out);
                return Err(ICMsgBondError::IncorrectMagic(out))
            }
            Ok(())
        }

        #[cfg(any(feature = "app-ns", feature = "app-s"))]
        {
            info!("(0/6) resetting tx buffer");
            self.tx.reset();
            info!("(1/6) writing magic bytes to ICMSG_TX_APP region");
            self.tx.write(&MAGIC); // write MAGIC to tx buffer
            info!("(2/6) triggering IPC interrupt for net core");
            write_complete.trigger();                 // tell network that `MAGIC` is ready
            info!("(3/6) waiting for net core to finish writing");
            wait_to_read.wait().await;                // wait for network core to tell us that its write is complete
            info!("(4/6) validating MAGIC bytes in ICMSG_TX_NET");
            validate_magic(&mut self.rx)?;       // while we're at it, bond on this side
            info!("(5/6) sending final interrupt to network core");
            write_complete.trigger();                 // tell network core that we are not bonded
        }
        #[cfg(feature = "net")]
        {
            info!("(1/6) waiting for initial trigger from app core");
            wait_to_read.wait().await;                // wait for application core to tell us that its write is complete (and SPU is configured)
            info!("(2/6) writing MAGIC bytes to ICMSG_TX_NET region");
            self.tx.write(&MAGIC); // write MAGIC to tx buffer
            info!("(3/6) triggering IPC interrupt for app core");
            write_complete.trigger();                 // tell application core that write is complete
            info!("(4/6) validating MAGIC bytes in ICMSG_TX_APP region");
            validate_magic(&mut self.rx)?;       // while we're at it, bond on this side
            info!("(5/6) waiting for final interrupt from app core");
            wait_to_read.wait().await;                // wait for app to give us one last message
        }

        info!("(6/6) successfully bonded ICMsg driver");
        // both cores are fully bonded now
        Ok(ICMsgBuffer { tx: self.tx, rx: self.rx, inner: Bonded { write_complete, wait_to_read } })
    }
}

pub(crate) enum ICMsgWriteError {}
pub(crate) enum ICMsgReadError {
    Empty,
}

// TODO: what methods belong here
impl<'a> ICMsgBuffer<'a, Bonded<'a>> {
    pub(crate) fn write(&mut self, src: &[u8]) -> Result<(), ICMsgWriteError> {
        // TODO: do protocol-specific things here:
        // - packet length
        // - flags? maybe?
        // - padding

        // went off and wrote my own circular buffer implementation
        let (bytes_written, _) = self.tx.write(src).into();

        Ok(())
    }

    pub(crate) async fn read(&mut self, dst: &mut [u8]) -> Result<usize, ICMsgReadError> {
        // TODO: do protocol-specific things here:
        // - packet length
        // - flags? maybe?
        // - padding

        // went off and wrote my own circular buffer implementation
        let (bytes_read, _) = self.rx.read(dst).into();

        Ok(bytes_read)
    }
}
