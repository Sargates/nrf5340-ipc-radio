#![cfg(feature = "_app")]


//* SPU and App core configuration ripped from https://github.com/0e4ef622/icmsg-rs/blob/master/examples/trouble-sdc-nrf5340/app-core/src/init.rs
use embassy_nrf::{
    Peripherals,
    config::{Config, HfclkSource, LfclkSource, LfxoCapacitance},
    pac,
};

use fmt::*;

/// src: https://github.com/0e4ef622/icmsg-rs/blob/05ace2732af1993c00f1e3e5fd9765979b7823eb/examples/trouble-sdc-nrf5340/app-core/src/init.rs
fn start_network_core(delay: &mut cortex_m::delay::Delay) {
    use embassy_nrf::pac::{self, reset::vals::Forceoff};
    // Erratum 161
    unsafe {
        (0x50005618 as *mut u32).write_volatile(1);
    }
    pac::RESET
        .network()
        .forceoff()
        .write(|w| w.set_forceoff(Forceoff::Release));
    delay.delay_us(5);
    pac::RESET
        .network()
        .forceoff()
        .write(|w| w.set_forceoff(Forceoff::Hold));
    delay.delay_us(1);
    pac::RESET
        .network()
        .forceoff()
        .write(|w| w.set_forceoff(Forceoff::Release));
    unsafe {
        (0x50005618 as *mut u32).write_volatile(0);
    }
}

// TODO: look into all of these settings thoroughly
/// src: https://github.com/0e4ef622/icmsg-rs/blob/05ace2732af1993c00f1e3e5fd9765979b7823eb/examples/trouble-sdc-nrf5340/app-core/src/init.rs
pub fn init() -> (cortex_m::Peripherals, Peripherals) {
    let mut config = Config::default();

    config.dcdc.regh = true;
    // Erratum 160 workaround is not implemented
    #[cfg(feature = "app-s")]
    {
        config.dcdc.regh_voltage = None;
    }
    config.dcdc.regmain = false;
    config.dcdc.regradio = false;
    config.hfclk_source = HfclkSource::ExternalXtal; // HFXO is required for radio
    config.lfclk_source = LfclkSource::ExternalXtal;

    // Adjust as needed
    config.internal_capacitors.hfxo = None;
    config.internal_capacitors.lfxo = Some(LfxoCapacitance::_7pF);

    // Enable instruction cache
    pac::CACHE.enable().write(|w| w.set_enable(true));
    // Set clock to 128 MHz (avoid erratum 166)
    pac::CLOCK
        .hfclkctrl()
        .write(|w| w.set_hclk(pac::clock::vals::Hclk::Div1));

    let peripherals = embassy_nrf::init(config);

    // probe-rs complains if network core is locked or off
    // https://github.com/probe-rs/probe-rs/issues/3053
    let mut core_peripherals = cortex_m::Peripherals::take().unwrap();
    let mut systick_delay = cortex_m::delay::Delay::new(core_peripherals.SYST, 128_000_000);
    start_network_core(&mut systick_delay);
    core_peripherals.SYST = systick_delay.free();
    (core_peripherals, peripherals)
}


//* Adapted from:
//* https://github.com/0e4ef622/icmsg-rs/blob/05ace2732af1993c00f1e3e5fd9765979b7823eb/examples/trouble-sdc-nrf5340/app-core/src/main.rs
/// Configure SPU so the network core can access the ICMSG {RX,TX} regions.
/// - `extdomain_idx`: which EXTDOMAIN slot to configure (often 0 for the net core).
///
/// Safety: touches SPU_S registers and trusts linker-provided symbol layout.
pub unsafe fn grant_spu(nonsecure_extdomain: bool) {
    use embassy_nrf::pac::spu::vals;

    unsafe extern "C" {
        static __ipc_app_write_start: u8;
        static __ipc_app_write_end:   u8;
        static __ipc_net_write_start: u8;
        static __ipc_net_write_end:   u8;
    }

    const RAM_BASE: u32 = 0x2000_0000;
    const REGION_SIZE: u32 = 8 * 1024; // 8 KiB per SPU RAM region (nRF53)
    #[inline]
    fn to_region_index(addr: u32) -> u32 {
        (addr.saturating_sub(RAM_BASE)) / REGION_SIZE
    }

    // SPU is only available on the app core, so we know `tx` refers to `__ipc_app_write*`
    let tx_start = (&raw const __ipc_app_write_start) as u32;
    let tx_end   = (&raw const __ipc_app_write_end) as u32;
    let rx_start = (&raw const __ipc_net_write_start) as u32;
    let rx_end   = (&raw const __ipc_net_write_end) as u32;

    let tx_first = to_region_index(tx_start);
    let tx_last = to_region_index(tx_end.saturating_sub(1));
    let rx_first = to_region_index(rx_start);
    let rx_last = to_region_index(rx_end.saturating_sub(1));

    let spu = embassy_nrf::pac::SPU_S;
    let configure_range = |first: u32, last: u32| {
        for i in first..last + 1 {
            spu.ramregion(i as usize).perm().write(|w| {
                w.set_read(true);
                w.set_write(true);
                w.set_execute(true);
                w.set_secattr(false);
            });
        }
    };

    configure_range(tx_first, tx_last);
    configure_range(rx_first, rx_last);

    // The datasheet only specifies index 0 as valid, so making extdomain_idx a `usize` is overkill,
    // so for my implementation I removed it.
    if nonsecure_extdomain {
        spu.extdomain(0).perm().write(|w| {
            w.set_securemapping(vals::ExtdomainPermSecuremapping::NonSecure);
        });
    }
}
