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

mod transport;
pub use transport::*;

mod return_codes;
pub mod codes {
    pub use crate::return_codes::*;
}

#[cfg(feature = "unsafe")]
pub mod r#unsafe;
#[cfg(not(feature = "unsafe"))]
mod r#unsafe;

