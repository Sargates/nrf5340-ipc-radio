/// A collection of unsafe functions that make it easier to debug

use fmt::*;

use core::mem::MaybeUninit;
use core::slice;

// this is just duplicated from where it needs to be outside of this file
unsafe extern "C" {
    pub static __ipc_app_write_start: u8;
    pub static __ipc_app_write_end: u8;
    pub static __ipc_net_write_start: u8;
    pub static __ipc_net_write_end: u8;
}

// from: https://github.com/embassy-rs/embassy/blob/251511c33157cb886e1f4941aa7d9cde4a0951d3/examples/nrf9160/src/bin/modem_tcp_client.rs#L112-L117
pub fn make_buffer(__start: *const u8, __end: *const u8, zero: bool) -> &'static mut [u8] {
    info!("__start: {:x}  __end: {:x}", __start, __end);

    let mem = unsafe {
        let tx_start = __start as *mut MaybeUninit<u8>;
        let tx_end   = __end   as *mut MaybeUninit<u8>;
        let tx_len   = tx_end.offset_from(tx_start) as usize;
        slice::from_raw_parts_mut(tx_start, tx_len)
    };
    info!("successfully created volatile memory slice");

    if zero {
        mem.fill(MaybeUninit::new(0));
        info!("zeroed buffers");
    }

    // safe to cast these now
    let raw: &mut [u8] = unsafe {
        &mut *(mem as *mut [MaybeUninit<u8>] as *mut [u8])
    };

    raw
}

pub unsafe fn dump_rx() {
    let (rx_rd_idx, rx_wr_idx): (usize, usize) = {
        #[cfg(feature = "_app")]
        { let ptr = &__ipc_net_write_start as *const u8 as *const usize; (*ptr, *ptr.add(1)) }
        #[cfg(feature = "net")]
        { let ptr = &__ipc_app_write_start as *const u8 as *const usize; (*ptr, *ptr.add(1)) }
        #[cfg(not(any(feature = "_app", feature = "net")))]
        { (0, 0) }
    };

    debug!("[rx_buffer]  rd_idx={}, wr_idx={}", rx_rd_idx, rx_wr_idx);
}
pub unsafe fn dump_tx() {
    let (tx_rd_idx, tx_wr_idx): (usize, usize) = {
        #[cfg(feature = "_app")]
        { let ptr = &__ipc_app_write_start as *const u8 as *const usize; (*ptr, *ptr.add(1)) }
        #[cfg(feature = "net")]
        { let ptr = &__ipc_net_write_start as *const u8 as *const usize; (*ptr, *ptr.add(1)) }
        #[cfg(not(any(feature = "_app", feature = "net")))]
        { (usize::MAX, usize::MAX) }
    };
    debug!("[tx_buffer]  rd_idx={}, wr_idx={}", tx_rd_idx, tx_wr_idx);
}
