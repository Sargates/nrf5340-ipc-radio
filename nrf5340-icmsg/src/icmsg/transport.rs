use embassy_nrf::*;
use embassy_sync::{mutex::Mutex, mutex::MutexGuard, blocking_mutex::raw::NoopRawMutex};

use embedded_io_async as eioa;

use scb::{CircularBuffer, packet as scb_packet, markers::CircularBufferMode, Read as ScbReader, Write as ScbWriter};
use scb_packet::{Packet, PacketRx, PacketTx};

use fmt::{unreachable, todo, panic, trace, info, debug, warn, error};

use crate::icmsg::*;
use crate::errors::*;

use crate::features::r#unsafe::*;

use core::sync::atomic;
static TAKEN: atomic::AtomicBool = atomic::AtomicBool::new(false);

/// An ICMsg interface between cores over IPC.
///
/// Splits into a dedicated Writer and Reader for sending and receiving message.
///
/// Initializes the shared-memory memory buffer according to your linker
/// configuration (through labels), configures IPC channels through Embassy,
/// and handles configuring the SPU.
pub struct ICMsgTransport<'d> {
    pub(crate) tx: Mutex<NoopRawMutex, ICMsgBuffer<'d, Writer>>,
    pub(crate) rx: Mutex<NoopRawMutex, ICMsgBuffer<'d, Reader>>,
    // 259 maximum BLE packet size
    pub(crate) packet_buffer: Mutex<NoopRawMutex, [u8; 259]>,
}

impl<'d> ICMsgTransport<'d> {
    /// Create a new instance of an ICMsg driver
    ///
    /// Requires aysnc because it waits for an interrupt from the other core
    pub async fn new(
        trigger: embassy_nrf::ipc::EventTrigger<'d>,
        waiter:  embassy_nrf::ipc::Event<'d>,
    ) -> Result<Self, ICMsgCreateError> {

        if TAKEN.load(atomic::Ordering::Acquire) {
            panic!("ICMsg can only be successfully created once.")
        }

        // configure SPU immediately on app core
        #[cfg(feature = "_app")]
        unsafe {
            debug!("configuring SPU");
            crate::nrf5340_app_init::grant_spu(true) 
        }

        // the configuring of Embassy interrupts is proven by existance of
        // `ipc::Event` handles and required restriction on `Irqs`

        // set up buffers
        let (rx, tx) = Self::init(trigger, waiter)
            .await?;

        TAKEN.swap(true, atomic::Ordering::AcqRel);

        let rx = Mutex::new(rx);
        let tx = Mutex::new(tx);

        Ok(Self { tx, rx, packet_buffer: Mutex::new([0; 259]) })
    }

    /// Create and bond the buffers
    async fn init(
        mut trigger: embassy_nrf::ipc::EventTrigger<'d>,
        mut waiter:  embassy_nrf::ipc::Event<'d>
    ) -> Result<(ICMsgBuffer<'d, Reader>, ICMsgBuffer<'d, Writer>), ICMsgCreateError> {
        // a bug that took me longer to solve than I care to admit was the
        // network core's IPC peripheral not being configured by the time
        // the first IPC event was triggered from the app core, causing the
        // the event to be lost and the cores to enter a deadlock. evidently,
        // another race condition was happening because constructing
        // `Unbonded<Read>`'s would effectively reset the buffer, which was
        // fixed by `scb`
        //
        // the counterpart to that problem is the net core "beating" the app
        // core to this point and trying to allocate the buffers before
        // `grant_spu` is called on the application core, which results in
        // an access violation on the chip and causes the write to fail.
        // Though significantly less likely than the first bug, I'd like
        // to avoid it.
        //
        // to fix both problems simultaneously, we just make both cores
        // synchronize at this method call.
        info!("synchronizing cores for ICMsg initialization");
        #[cfg(feature = "_app")]
        {
            waiter.wait().await; // ping
            trigger.trigger();   // pong
        }
        #[cfg(feature = "net")]
        {
            trigger.trigger();   // ping
            waiter.wait().await; // pong
        }
        info!("cores synchronized");

        let (mut tx, mut rx) = Self::make_buffers();
        info!("buffers created");

        tx.bond(rx, trigger, waiter).await
            .map_err(|e| ICMsgCreateError::IPCHandshakeFailed(e))
    }

    /// Allocate unbonded circular buffers from memory labels
    fn make_buffers() -> (ICMsgBuffer<'d, Unbonded<Write>>, ICMsgBuffer<'d, Unbonded<Read>>) {
        unsafe {
            if cfg!(feature = "_app") {
                (
                    ICMsgBuffer::<Unbonded<Write>>::init(&__ipc_app_write_start as *const u8, &__ipc_app_write_end as *const u8),
                    ICMsgBuffer::<Unbonded<Read>>::init (&__ipc_net_write_start as *const u8, &__ipc_net_write_end as *const u8)
                )
            } else if cfg!(feature = "net") {
                (
                    ICMsgBuffer::<Unbonded<Write>>::init(&__ipc_net_write_start as *const u8, &__ipc_net_write_end as *const u8),
                    ICMsgBuffer::<Unbonded<Read>>::init (&__ipc_app_write_start as *const u8, &__ipc_app_write_end as *const u8)
                )
            } else {
                // this is fine, caught at compile time
                unreachable!()
            }
        }

    }

    // this shouldn't be accessible with `bt-hci-transport`
    #[cfg(not(feature = "bt-hci-transport"))]
    pub fn split(self) -> (Mutex<NoopRawMutex, ICMsgBuffer<'d, Reader>>, Mutex<NoopRawMutex, ICMsgBuffer<'d, Writer>>) {
        (self.rx, self.tx)
    }
}
