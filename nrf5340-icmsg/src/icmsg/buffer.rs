use embassy_nrf::ipc;
use embassy_time::Timer;

use core::marker::PhantomData;
use core::{cmp, mem};
use core::mem::MaybeUninit;
use core::slice;
use core::sync::atomic::{self, AtomicU32};

use fmt::{unreachable, todo, panic, trace, info, debug, warn, error};
use crate::errors::*;

use scb::{CircularBuffer, markers::CircularBufferMode, Read as ScbReader, Write as ScbWriter, errors::*};
use scb::packet::{self as scb_packet, Packet, ReadResult, WriteResult};

use crate::features::r#unsafe::*;

// https://docs.zephyrproject.org/latest/services/ipc/ipc_service/backends/ipc_service_icmsg.html#initialization
pub const MAGIC: [u8; 13] = [
    0x45, 0x6d, 0x31, 0x6c, 0x31, 0x4b, 0x30, 0x72, 0x6e, 0x33, 0x6c, 0x69, 0x34,
];

// kind of messy, but nested generics is the easiest way to implement the architecture I want
trait Mode<'d> { type Inner: CircularBufferMode<'d>; type Event; }
pub struct Unbonded<O>(PhantomData<O>);
pub struct Bonded<O>(PhantomData<O>);

impl<'d, O> Mode<'d> for Unbonded<O> where O: Operation<'d> { type Inner = O::Inner; type Event = (); }
impl<'d, O> Mode<'d> for Bonded<O>   where O: Operation<'d> { type Inner = O::Inner; type Event = O::Event; }

trait Operation<'d> { type Inner: scb::markers::CircularBufferMode<'d>; type Event; const WIPE: bool; }
impl<'d> Operation<'d> for Read  { type Inner = ScbReader; type Event = ipc::Event<'d>;        const WIPE: bool = false; }
impl<'d> Operation<'d> for Write { type Inner = ScbWriter; type Event = ipc::EventTrigger<'d>; const WIPE: bool = true;  }

pub struct Read;
pub struct Write;

pub type Writer = Bonded<Write>;
pub type Reader = Bonded<Read>;

// Getting this to work by overlaying the struct with physical memory addresses
// is a pain in the ass I couldn't get it after 20 minutes. We treat this
// struct as an interface for writing/reading to shared memory instead of
// something to operate directly on the shared memory.
// 
/// The buffer used by ICMsg.
///
/// Handles the protocol-specific details of interfacing with the shared-memory
/// regions.
pub struct ICMsgBuffer<'d, M>
where
    M: Mode<'d>,
{
    pub(crate) inner: CircularBuffer<'d, M::Inner>,
    pub(crate) event: M::Event
}

// We're not using DeviceTree, so we use features to achieve
// compile-time configuration
// TODO: make `build.rs` require exactly one of "app" or "net" is active
impl<'d, T> ICMsgBuffer<'d, Unbonded<T>>
where
    T: Operation<'d>
{
    pub unsafe fn init(
        __start: *const u8, __end: *const u8,
    ) -> Self {
        debug!("creating a new ICMsgBuffer");

        let raw = make_buffer(__start, __end, T::WIPE);
        debug!("successfully allocated raw buffer");

        info!("constructing a `CircularBuffer`");
        let res = CircularBuffer::<T::Inner>::new(raw);

        // failing to create the circular buffers is unrecoverable, so we
        // atleast get some debug information out of it when it happens
        let inner = fmt::unwrap!(res);

        Self { inner, event: () }
    }
}
impl<'d, T> ICMsgBuffer<'d, T>
where
    T: Mode<'d>
{
    pub fn destroy(self) -> (CircularBuffer<'d, T::Inner>, T::Event) {
        (self.inner, self.event)
    }
}

impl<'d> ICMsgBuffer<'d, Unbonded<Write>> {
    pub async fn bond<'b>(
        mut self,
        mut rx: ICMsgBuffer<'d, Unbonded<Read>>,
            trigger: embassy_nrf::ipc::EventTrigger<'b>,
        mut waiter:  embassy_nrf::ipc::Event<'b>
    ) -> Result<(ICMsgBuffer<'d, Reader>, ICMsgBuffer<'d, Writer>), ICMsgBondError>
    where
        'b: 'd
    {
        let mut tx = self;
        // On the network core, we need to wait until the SPU is configured to
        // be able to access shared memory, otherwise there's a chance that our
        // write could fail and we'd deadlock.
        //
        // To combat this, the library uses logic to ensure that the network
        // core waits for the trigger first, then writes its magic number and
        // re-triggers, because the library ensures that the SPU is configured
        // on the applications core before ever sending the first trigger.
        info!("beginning bonding process for ICMsg");
        
        /// requires `buf.len()==MAGIC.len()`
        fn validate_magic(rx: &mut CircularBuffer<ScbReader>) -> Result<(), ICMsgBondError> {
            let mut out = [0;13];
            let (bytes_read, need_more_reads) = rx.read(&mut out).into_pair();
            if bytes_read == 0 {
                error!("performed magic validation before data was ready");
                return Err(ICMsgBondError::ReadTooEarly);
            };
            if bytes_read != MAGIC.len() {
                error!("read incorrect number of bytes during magic validation");
                return Err(ICMsgBondError::IncorrectSize(bytes_read, out));
            }
            if !core::matches!(out.cmp(&MAGIC), cmp::Ordering::Equal) {
                error!("invalid magic bytes detected: {:?}", &out);
                return Err(ICMsgBondError::IncorrectMagic(out));
            }
            Ok(())
        }

        #[cfg(feature = "_app")]
        {
            info!("(0/6) resetting tx buffer");
            tx.inner.reset();
            info!("(1/6) writing magic bytes to ICMSG_TX_APP region");
            tx.inner.write(&MAGIC);             // write MAGIC to tx buffer
            #[cfg(feature = "unsafe")]
            unsafe { dump_tx(); }
            info!("(2/6) triggering IPC interrupt for net core");
            trigger.trigger();                  // tell network that `MAGIC` is ready
            info!("(3/6) waiting for net core to finish writing");
            waiter.wait().await;                // wait for network core to tell us that its write is complete
            info!("(4/6) validating MAGIC bytes in ICMSG_TX_NET");
            #[cfg(feature = "unsafe")]
            unsafe { dump_rx(); }
            validate_magic(&mut rx.inner)?;     // while we're at it, bond on this side
            info!("(5/6) sending final interrupt to network core");
            trigger.trigger();                  // tell network core that we are now bonded
        }
        #[cfg(feature = "net")]
        {
            info!("(1/6) waiting for initial trigger from app core");
            waiter.wait().await;                // wait for application core to tell us that its write is complete (and SPU is configured)
            info!("(2/6) validating MAGIC bytes in ICMSG_TX_APP region");
            #[cfg(feature = "unsafe")]
            unsafe { dump_rx(); }
            validate_magic(&mut rx.inner)?;     // validate what was send by the app core
            info!("(3/6) writing MAGIC bytes to ICMSG_TX_NET region");
            tx.inner.write(&MAGIC);             // write MAGIC to tx buffer
            #[cfg(feature = "unsafe")]
            unsafe { dump_tx(); }
            info!("(4/6) triggering IPC interrupt for app core");
            trigger.trigger();                  // tell application core that write is complete
            info!("(5/6) waiting for final interrupt from app core");
            waiter.wait().await;                // wait for app to give us one last message
        }

        info!("(6/6) successfully bonded ICMsg driver");

        // both cores are fully bonded now, reconstruct
        let (tx, rx) = (
            CircularBuffer::<ScbWriter>::new(tx.destroy().0.destroy()).unwrap(),
            CircularBuffer::<ScbReader> ::new(rx.destroy().0.destroy()).unwrap()
        );

        let tx = ICMsgBuffer::<Writer> { inner: tx, event: trigger };
        let rx = ICMsgBuffer::<Reader> { inner: rx, event: waiter };

        Ok((rx, tx))
    }
}


// TODO: do protocol-specific things here:
// - packet length
// - flags? maybe?
// - padding
impl<'d> ICMsgBuffer<'d, Writer> {
    /// Non-blocking write
    ///
    /// Will write as much data as it can before either the TX buffer fills up
    /// or the provided slice has been completely copied.
    ///
    /// Returns the number of bytes that were written.
    pub fn write(&mut self, src: &[u8]) -> usize {
        let (bytes_written, _) = self.inner.write(src).into_pair();
        bytes_written
    }

    pub async fn write_async<'b, P, const HEADER_SIZE: usize>(&mut self, packet: &'b P)
    where
        P: scb_packet::Packet<'b, HEADER_SIZE> + scb_packet::PacketTx<'b, HEADER_SIZE>,
        'd: 'b
    {
        // TODO: once scb covers the case of the circular buffer being too
        //       small to hold a packet, handle this explcitly like `read_async`
        self.inner.write_packet_async(packet).await;
        self.event.trigger();
    }

    /// Async write
    /// 
    /// * Don't use this. It's really easy to deadlock
    ///
    /// When polled, will work on to write the entire provided slice.
    /// Only returns `Ready` when the provided slice is completely written.
    ///
    /// # Internal state
    ///
    /// Keeps an internal accumulator. Requires pinning, boilerplate, or
    /// macros/functions like `tokio::join!` or `embassy_futures::join::join`
    ///
    /// # High-Level Behavior
    ///
    /// When explicitly `await`'d, this future blocks until the provided buffer
    /// is completely written. This can lead to deadlocking if the receiver
    /// interface is never set to receive them.
    pub async fn write_async_complete(&mut self, src: &[u8]) -> usize {
        let mut accumulator = 0;
        core::future::poll_fn(move |cx| {
            // println!("[w] accumulator = {}", accumulator);
            let (n_bytes, _) = self.inner.write(&src[accumulator..]).into_pair();
            accumulator += n_bytes;

            if accumulator == src.len() {
                return core::task::Poll::Ready(accumulator);
            }
            cx.waker().wake_by_ref();
            core::task::Poll::Pending
        })
        .await
    }
}

// TODO: do protocol-specific things here:
// - packet length
// - flags? maybe?
// - padding
impl<'d> ICMsgBuffer<'d, Reader> {
    /// Non-blocking read
    ///
    /// Will read as many bytes as it can before either the RX buffer is empty
    /// or the provided slice has been filled
    ///
    /// Returns the number of bytes that were read from the buffer.
    pub fn read(&mut self, dst: &mut [u8]) -> usize {
        let (bytes_read, _) = self.inner.read(dst).into_pair();
        bytes_read
    }

    pub async fn read_async<'b, P, const HEADER_SIZE: usize>(&mut self, packet: &'b mut P) -> scb_packet::ReadResult<usize>
    where
        P: scb_packet::Packet<'b, HEADER_SIZE> + scb_packet::PacketRx<'b, HEADER_SIZE>,
        'd: 'b
    {
        self.event.wait().await;
        match self.inner.read_packet_async(packet).await {
            ReadResult::ProvidedDstTooSmall => {
                // can't really do anything since everything would be out of
                // sync by one packet since we'd need to wait for another IPC
                // interrupt
                error!("Provided dst was too small");
                panic!()
            },
            a => a,
        }
    }

    /// Blocking async read
    ///
    /// Wrapper for [scb::CircularBuffer::read_async_complete].
    pub async fn read_async_complete(&mut self, dst: &mut [u8]) -> usize {
        self.inner.read_async_complete(dst).await
    }
}
