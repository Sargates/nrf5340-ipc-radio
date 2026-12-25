use embassy_nrf::*;

use scb::{CircularBuffer, CircularBufferMode, ReadOnly, WriteOnly};

use crate::codes::*;
use crate::icmsg_buffer::*;

use fmt::*;

use crate::r#unsafe::*;

/// An ICMsg interface between cores over IPC.
/// Initializes the shared-memory memory buffer according to your linker
/// configuration (through labels), configures IPC channels through Embassy,
/// and handles configuring the SPU.
pub struct ICMsg<'d> {
    tx: ICMsgBuffer<'d, Writer>,
    rx: ICMsgBuffer<'d, Reader>
}

impl<'d> ICMsg<'d> {
    /// Create a new instance of an ICMsg driver
    ///
    /// Requires aysnc because it waits for an interrupt from the other core
    pub async fn new(
        trigger: embassy_nrf::ipc::EventTrigger<'d>,
        waiter:  embassy_nrf::ipc::Event<'d>,
    ) -> Result<Self, ICMsgCreateError> {
        // configure SPU immediately on app core
        #[cfg(feature = "_app")]
        unsafe {
            debug!("configuring SPU");
            crate::nrf5340_app_init::grant_spu(true) 
        }

        // the configuring of Embassy interrupts is proven by existance of
        // `ipc::Event` handles and required restriction on `Irqs`

        // set up buffers
        let (tx, rx) = Self::init(trigger, waiter)
            .await?;

        Ok(Self { tx, rx })
    }

    /// Initialize the buffers
    async fn init(
        mut trigger: embassy_nrf::ipc::EventTrigger<'d>,
        mut waiter:  embassy_nrf::ipc::Event<'d>
    ) -> Result<(ICMsgBuffer<'d, Writer>, ICMsgBuffer<'d, Reader>), ICMsgCreateError> {


        // "Compilation error: `cfg` attributes on expressions are experimental"
        // so we define a garbage handle to make LSP work correctly (mostly),
        // then overshadow it with a definition gated by features flags
        #[allow(unused)]
        // let buffer: ICMsgBuffer<Unbonded<Read>>;

        // a bug that took me longer to solve than I care to admit was the
        // network core's IPC peripheral not being configured by the time
        // the first IPC event was triggered from the app core, causing the
        // the event to be lost and the cores to enter a deadlock.
        //
        // the counterpart to that problem is the net core "beating" the app
        // core to this point and trying to allocate the buffers before
        // `grant_spu` is called on the application core, which results in
        // an access violation on the chip. Not necessarily a problem and
        // significantly less likely than the first bug, but I'd like to
        // avoid it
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

    fn make_buffers() -> (ICMsgBuffer<'d, Unbonded<Write>>, ICMsgBuffer<'d, Unbonded<Read>>) {
        unsafe {
            #[cfg(not(any(feature = "_app", feature = "net")))]
            // this is fine, caught at compile time
            unreachable!();

            #[cfg(feature = "_app")]
            {
                (
                    ICMsgBuffer::<Unbonded<Write>>::init(&__ipc_app_write_start as *const u8, &__ipc_app_write_end as *const u8),
                    ICMsgBuffer::<Unbonded<Read>>::init (&__ipc_net_write_start as *const u8, &__ipc_net_write_end as *const u8)
                )
            }
            #[cfg(feature = "net")]
            {
                (
                    ICMsgBuffer::<Unbonded<Write>>::init(&__ipc_net_write_start as *const u8, &__ipc_net_write_end as *const u8),
                    ICMsgBuffer::<Unbonded<Read>>::init (&__ipc_app_write_start as *const u8, &__ipc_app_write_end as *const u8)
                )
            }
        }

    }

}
