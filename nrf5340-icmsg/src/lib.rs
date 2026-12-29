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

pub mod icmsg;

pub mod prelude {
    pub use crate::icmsg::{ICMsgTransport, ICMsgBuffer, Writer, Reader, Write, Read};
    pub use crate::errors::*;
}

mod errors;

mod features;
#[allow(unused)]
pub use features::*;

