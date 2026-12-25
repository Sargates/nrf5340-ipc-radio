#![no_std]
#![no_main]

#[allow(unused)]
#[allow(unused)]
#[allow(dead_code)]

mod init_helpers;

#[cfg(feature = "_app")]
pub mod nrf5340_app_init {
    pub use crate::init_helpers::*;
}

mod icmsg_buffer;
pub use icmsg_buffer::*;

mod return_codes;
pub mod codes {
    pub use crate::return_codes::*;
}

mod transport;
pub use transport::*;

#[cfg(feature = "unsafe")]
pub mod r#unsafe;

