#![no_std]
#![no_main]

use defmt::*;
use defmt_rtt as _;
use panic_probe as _;

use nrf5340_app_pac as pac;

use embassy_nrf::{self, *};
use embassy_time::Timer;

use nrf5340_icmsg::{*, nrf5340_app_init};

embassy_nrf::bind_interrupts!(struct Irqs {
//    RNG => rng::InterruptHandler<RNG>;
    IPC => ipc::InterruptHandler<peripherals::IPC>;
});


#[embassy_executor::main]
async fn main(_spawner: embassy_executor::Spawner) -> ! {
    info!("Hello from app!");

    unsafe {
        nrf5340_app_init::grant_spu(true)
    }

    // embassy_nrf::init() handles setting APPROTECT so that the board can be
    // interfaced with for debugging
    // TODO: is there a way to change that for release builds? maybe manually
    //       re-setting the registers after calling `embassy_nrf::init`?
    let (_cortex_p, p) = nrf5340_app_init::init();

    let pac_p = pac::Peripherals::take().unwrap();

    // What these pins are wired to is specific to the nRF5340 Audio DK
    let green_led = gpio::Output::new(p.P1_00, gpio::Level::Low, gpio::OutputDrive::Standard);
    let red_led = gpio::Output::new(p.P0_07, gpio::Level::Low, gpio::OutputDrive::Standard);

    // Move `P0_25` to network core's control; drop it from this context
    pac_p.P0_S.pin_cnf[25].write(|w| w.mcusel().network_mcu());
    drop(p.P0_25);

    // Move `P0_28` to network core's control; drop it from this context
    pac_p.P0_S.pin_cnf[28].write(|w| w.mcusel().network_mcu());
    drop(p.P0_28);

    // Handled by `init_helpers` now
    // // Boot network core (required)
    // // pac_p.RESET_S.network.forceoff.write(|w| w.forceoff().release());

    let mut ipc = embassy_nrf::ipc::Ipc::new(p.IPC, Irqs);
    

    ipc.event0.configure_trigger([ipc::IpcChannel::Channel10]);
    ipc.event1.configure_wait   ([ipc::IpcChannel::Channel7]);

    let _interface = ICMsg::new(ipc.event0, ipc.event1).await;

    // green LED is successful, red is failure
    let mut status_led = match _interface {
        Ok(_)  => green_led,
        Err(_) => red_led,
    };

    loop {
        // info!("App Blink!");
        status_led.set_high();
        // rgb2_r_led.set_high();
        Timer::after_millis(250).await;
        status_led.set_low();
        // rgb2_r_led.set_low();
        Timer::after_millis(250).await;
    }
}
