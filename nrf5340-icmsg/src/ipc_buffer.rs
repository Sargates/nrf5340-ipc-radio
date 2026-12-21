use core::marker::PhantomData;
use core::cmp;
use core::mem::MaybeUninit;
use core::slice;
use core::sync::atomic::{self, AtomicU32};
use wrapping_buffer::*;

use crate::fmt::*;

#[cfg(feature = "defmt")]
const CORE_NAME: &'static str = {
    #[cfg(any(feature = "app-ns", feature = "app-s"))]
    { "[app]  " }
    #[cfg(feature = "net")]
    { "[net]  " }
};

#[cfg(not(feature = "defmt"))]
const CORE_NAME: &'static str = "";



// value doesn't matter, but src:
// https://github.com/0e4ef622/icmsg-rs/blob/05ace2732af1993c00f1e3e5fd9765979b7823eb/src/lib.rs#L21-L23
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

/// Represents the first 8 bytes of the TX and RX buffers as atomic `u32`s.
pub(crate) struct ICMsgHeader<'a> {
    rd_idx: &'a AtomicU32, // TODO: is usize 32bit on this arch?
    wr_idx: &'a AtomicU32,
}

impl<'a> ICMsgHeader<'a> {
    /// Zeros the atomic values and constructs a header struct
    pub(crate) fn init(rd_idx: &'a AtomicU32, wr_idx: &'a AtomicU32) -> Self {
        rd_idx.store(0, atomic::Ordering::Release);
        wr_idx.store(0, atomic::Ordering::Release);
        Self { rd_idx, wr_idx }
    }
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
    tx: (ICMsgHeader<'a>, &'a mut [u8]),
    rx: (ICMsgHeader<'a>, &'a     [u8]),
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
        // from: https://github.com/embassy-rs/embassy/blob/251511c33157cb886e1f4941aa7d9cde4a0951d3/examples/nrf9160/src/bin/modem_tcp_client.rs#L112-L117
        info!("{} __write_start: {:x}  __write_end: {:x}", CORE_NAME, core::ptr::addr_of!(*__write_start), core::ptr::addr_of!(*__write_end));
        info!("{} __read_start:  {:x}  __read_end:  {:x}", CORE_NAME, core::ptr::addr_of!(*__read_start), core::ptr::addr_of!(*__read_end));

        let (tx_mem, rx_mem) = unsafe {
            let tx_start = __write_start as *mut MaybeUninit<u8>;
            let tx_end = __write_end as *mut MaybeUninit<u8>;
            let tx_len = tx_end.offset_from(tx_start) as usize;

            let rx_start = __write_start as *mut MaybeUninit<u8>;
            let rx_end = __write_end as *mut MaybeUninit<u8>;
            let rx_len = rx_end.offset_from(rx_start) as usize;

            (slice::from_raw_parts_mut(tx_start, tx_len), slice::from_raw_parts_mut(rx_start, rx_len))
        };
        info!("{} successfully created volatile memory slices", CORE_NAME);

        tx_mem.fill(MaybeUninit::new(0));
        rx_mem.fill(MaybeUninit::new(0));

        info!("{} zeroed TX and RX buffers", CORE_NAME);

        // safe to cast these now
        let raw_tx: &mut [u8] = unsafe {
            &mut *(tx_mem as *mut [MaybeUninit<u8>] as *mut [u8])
        };
        let raw_rx: &mut [u8] = unsafe {
            &mut *(rx_mem as *mut [MaybeUninit<u8>] as *mut [u8])
        };

        // split the raw shared-memory buffer and divy up the header fields and in-use memory
        unsafe fn split<'a>(raw: &'a mut [u8]) -> (ICMsgHeader<'a>, &'a mut [u8]) { 
            if raw.len() < 8 {
                panic!("{} during icmsg init, tried to split too small of a buffer", CORE_NAME);
            }
            // split the region into header fields and buffer
            let (header, raw) = raw.split_at_mut(8);
            let (rd_idx, wr_idx) = header.split_at_mut(4);
            info!("{} successfully split raw buffer", CORE_NAME);

            unsafe fn to_atomic(idx: &mut [u8]) -> &AtomicU32 {
                if idx.len() != 4 {
                    panic!("{} during creation of the AtomicU32, supplied non 4-byte slice", CORE_NAME);
                }
                let ptr = &mut idx[0] as *mut u8 as *mut u32;
                info!("{} successfully reinterpretted 4-byte header as *const u32", CORE_NAME);
                // compiler throws a fucking fit about this line not being in
                // an unsafe block, even though it's in a triple-nested unsafe
                // function!
                unsafe { AtomicU32::from_ptr(&mut *ptr) }
            }

            // this shit too!!! 
            let header = unsafe {
                ICMsgHeader::init(to_atomic(rd_idx), to_atomic(wr_idx))
            };
            info!("{} successfully mapped AtomicU32s to ICMsgHeader", CORE_NAME);

            // Zephyr's ICMsg spec drops the last byte from the active memory region
            let raw_len = raw.len();
            (header, raw.split_at_mut(raw_len-1).0)
        }

        info!("{} converted RX and TX slices to raw &[u8]", CORE_NAME);

        // added work for `rx` buffer
        let tx = split(raw_tx);
        info!("{} split TX buffer into header", CORE_NAME);
        let (rx_header, rx_raw) = split(raw_rx);
        info!("{} split RX buffer into header", CORE_NAME);
        let rx = (rx_header, &*rx_raw);

        info!("{} created uninitialized ICMsgBuffer", CORE_NAME);
        Self { rx, tx, inner: Uninitialized }
    }

    /// Initiate the bonding handshake between cores.
    /// See: https://docs.zephyrproject.org/latest/services/ipc/ipc_service/backends/ipc_service_icmsg.html#bonding
    // TODO: can we get away with moving the events into this call and passing them into? probably
    pub(crate) async fn bond<'b>(
        self,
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
        info!("{} begining bonding process for ICMsg", CORE_NAME);
        
        /// requires `buf.len()==MAGIC.len()`
        fn validate_magic(buf: &[u8]) -> Result<(), ICMsgBondError> {
            if !core::matches!(buf.cmp(&MAGIC), cmp::Ordering::Equal) {
                let mut out = [0;13];
                out.copy_from_slice(&buf);
                error!("{} invalid magic bytes detected: {:?}", CORE_NAME, &out);
                return Err(ICMsgBondError::IncorrectMagic(out))
            }
            Ok(())
        }

        #[cfg(any(feature = "app-ns", feature = "app-s"))]
        {
            info!("{} (1/6) writing magic bytes to ICMSG_TX_APP region", CORE_NAME);
            self.tx.1[0..13].copy_from_slice(&MAGIC); // write MAGIC to tx buffer
            info!("{} (2/6) triggering IPC interrupt for net core", CORE_NAME);
            write_complete.trigger();                 // tell network that `MAGIC` is ready
            info!("{} (3/6) waiting for net core to finish writing", CORE_NAME);
            wait_to_read.wait().await;                // wait for network core to tell us that its write is complete
            info!("{} (4/6) validating MAGIC bytes in ICMSG_TX_NET", CORE_NAME);
            validate_magic(&self.rx.1[0..13])?;       // while we're at it, bond on this side
            info!("{} (5/6) sending final interrupt to network core", CORE_NAME);
            write_complete.trigger();                 // tell network core that we are not bonded
        }
        #[cfg(feature = "net")]
        {
            info!("{} (1/6) waiting for initial trigger from app core", CORE_NAME);
            wait_to_read.wait().await;                // wait for application core to tell us that its write is complete (and SPU is configured)
            info!("{} (2/6) writing MAGIC bytes to ICMSG_TX_NET region", CORE_NAME);
            self.tx.1[0..13].copy_from_slice(&MAGIC); // write MAGIC to tx buffer
            info!("{} (3/6) triggering IPC interrupt for app core", CORE_NAME);
            write_complete.trigger();                 // tell application core that write is complete
            info!("{} (4/6) validating MAGIC bytes in ICMSG_TX_APP region", CORE_NAME);
            validate_magic(&self.rx.1[0..13])?;       // while we're at it, bond on this side
            info!("{} (5/6) waiting for final interrupt from app core", CORE_NAME);
            wait_to_read.wait().await;                // wait for app to give us one last message
        }

        info!("{} (6/6) successfully bonded ICMsg driver", CORE_NAME);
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
        //* This is usual FIFO with a circular buffer:
        //*     The Indexes (rd_idx and wr_idx) are wrapped around when they reach the end of the data buffer.
        //*     The FIFO is empty if rd_idx == wr_idx.
        //*     The FIFO has one byte less capacity than the data buffer length.
        //* src: https://docs.zephyrproject.org/latest/services/ipc/ipc_service/backends/ipc_service_icmsg.html#bonding
        
        let wr_idx = self.tx.0.wr_idx.load(atomic::Ordering::Acquire);
        
        let new_head = write_with_wrap(
            &mut self.tx.1,
            wr_idx as usize, // TODO: (again) is usize u32? can we get away with only using usize?
            src
        );

        self.tx.0.rd_idx.store(wr_idx, atomic::Ordering::Release);
        self.tx.0.wr_idx.store(new_head as u32, atomic::Ordering::Release);

        // after writing, trigger the interrupt to tell the other core data is available
        self.inner.write_complete.trigger();

        Ok(())
    }

    pub(crate) async fn read(&mut self, dst: &mut [u8]) -> Result<&'a [u8], ICMsgReadError> {
        //* This is usual FIFO with a circular buffer:
        //*     The Indexes (rd_idx and wr_idx) are wrapped around when they reach the end of the data buffer.
        //*     The FIFO is empty if rd_idx == wr_idx.
        //*     The FIFO has one byte less capacity than the data buffer length.
        //* src: https://docs.zephyrproject.org/latest/services/ipc/ipc_service/backends/ipc_service_icmsg.html#bonding

        self.inner.wait_to_read.wait().await;

        // `write_with_wrap` and `read_with_wrap` need to be adjusted to
        // support a "maximum read index". it should still account for
        // wrapping, but should "cut off" the range
        let rd_idx = self.rx.0.rd_idx.load(atomic::Ordering::Acquire);
        let wr_idx = self.rx.0.wr_idx.load(atomic::Ordering::Acquire);
        
        let new_head = read_with_wrap(
            self.rx.1,
            rd_idx as usize,
            dst
        );

        // self.rx.0.rd_idx.store(rd_idx, atomic::Ordering::Release);
        // self.rx.0.wr_idx.store(new_head as u32, atomic::Ordering::Release);

        todo!()
    }
}
