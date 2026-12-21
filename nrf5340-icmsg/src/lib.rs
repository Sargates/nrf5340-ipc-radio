#![no_std]
#![no_main]

#[allow(unused)]
#[allow(unused)]
#[allow(dead_code)]

// This mod MUST go first, so that the others see its macros.
// src: nrf-sdc/lib.rs
pub(crate) mod fmt;

use embassy_nrf::{*};
// use defmt::{error, panic};

mod init_helpers;

#[cfg(any(feature = "app-ns", feature = "app-s"))]
pub mod nrf5340_app_init {
    pub use crate::init_helpers::*;
}

mod ipc_buffer;
use ipc_buffer::*;

pub enum ICMsgCreateError {
    IPCHandshakeFailed,
}

/// An ICMsg interface between cores over IPC.
/// Initializes the shared-memory memory buffer according to your linker
/// configuration (through labels), configures IPC channels through Embassy,
/// and handles configuring the SPU.
pub struct ICMsg<'a> {
    buffer: ICMsgBuffer<'a, Bonded<'a>>
}

impl<'a> ICMsg<'a> {
    /// Create a new instance of an ICMsg driver
    ///
    /// Requires aysnc because it waits for an interrupt from the other core
    pub async fn new(
        on_write_complete: embassy_nrf::ipc::Event<'a>,
        wait_before_read:  embassy_nrf::ipc::Event<'a>,
    ) -> Result<Self, ICMsgCreateError> {
        // configure SPU first on app core
        #[cfg(any(feature = "app-ns", feature = "app-s"))]
        unsafe { nrf5340_app_init::grant_spu(true) }


        // configure Embassy interrupts, proven by existance of `ipc::Event` handles and required restriction on `Irqs`

        // set up buffers
        let buffer = Self::initialize_buffers(on_write_complete, wait_before_read)
            .await?;

        Ok(Self { buffer })
    }

    /// Initialize the buffers
    async fn initialize_buffers(
        on_write_complete: embassy_nrf::ipc::Event<'a>,
        wait_before_read:  embassy_nrf::ipc::Event<'a>
    ) -> Result<ICMsgBuffer<'a, Bonded<'a>>, ICMsgCreateError> {


        // "`cfg` attributes on expressions are experimental"
        // so we define a garbage handle to make LSP work correctly (mostly),
        // then overshadow it with a definition gated by features flags
        #[allow(unused)]
        let buffer: ICMsgBuffer<Uninitialized>;

        #[cfg(any(feature = "app-ns", feature = "app-s"))]
        let buffer = ICMsgBuffer::new_app();
        #[cfg(feature = "net")]
        let buffer = ICMsgBuffer::new_net();

        let buffer = buffer
            .bond(on_write_complete, wait_before_read)
            .await
            .map_err(|_| ICMsgCreateError::IPCHandshakeFailed)?;

        Ok(buffer)
    }
}
