#![no_std]
#![no_main]

use defmt::*;
use defmt_rtt as _;
use panic_probe as _;

use nrf5340_net_pac as pac;

use embassy_nrf::{self, *};
use embassy_time::Timer;

use nrf5340_icmsg::*;

bind_interrupts!(struct Irqs {
    // RNG => rng::InterruptHandler<peripherals::RNG>;
    IPC => ipc::InterruptHandler<peripherals::IPC>;
});

#[embassy_executor::main]
async fn main(_spawner: embassy_executor::Spawner) -> ! {
    info!("Hello from net!");

    let p_cfg = embassy_nrf::config::Config::default();

    let p = embassy_nrf::init(p_cfg);
    let _pac_p = pac::Peripherals::take().unwrap();
    let green_led = gpio::Output::new(p.P0_25, gpio::Level::Low, gpio::OutputDrive::Standard);
    let red_led = gpio::Output::new(p.P0_28, gpio::Level::Low, gpio::OutputDrive::Standard);
    

    let mut ipc = embassy_nrf::ipc::Ipc::new(p.IPC, Irqs);

    ipc.event0.configure_trigger([ipc::IpcChannel::Channel7]);
    ipc.event1.configure_wait   ([ipc::IpcChannel::Channel10]);

    let interface = ICMsg::new(ipc.event0, ipc.event1).await;

    // green LED is successful, red is failure
    let mut status_led = match interface {
        Ok(_)=> green_led,
        Err(_) => red_led,
    };

    loop {
        // info!("Net Blink!");
        status_led.set_high();
        // rgb2_b_led.set_high();
        Timer::after_millis(500).await;
        status_led.set_low();
        // rgb2_b_led.set_low();
        Timer::after_millis(500).await;
    }

}
