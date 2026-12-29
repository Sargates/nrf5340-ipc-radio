#![no_std]
#![no_main]

use defmt_rtt as _;
use panic_probe as _;
use fmt::*;

use nrf5340_net_pac as pac;

use embassy_nrf::{self, *};
use embassy_time::Timer;

use nrf5340_icmsg::prelude::*;

mod combinators {
    pub use embassy_futures::join::*;
    pub use embassy_futures::select::*;
}

bind_interrupts!(struct Irqs {
    // RNG => rng::InterruptHandler<peripherals::RNG>;
    IPC => ipc::InterruptHandler<peripherals::IPC>;
});

async fn fail(mut error_led: embassy_nrf::gpio::Output<'_>) -> ! {
    loop {
        error_led.set_high();
        Timer::after_millis(500).await;
        error_led.set_low();
        Timer::after_millis(500).await;
    }
}

#[embassy_executor::main]
async fn main(_spawner: embassy_executor::Spawner) {
    info!("Hello from net!");

    let p_cfg = embassy_nrf::config::Config::default();

    let p = embassy_nrf::init(p_cfg);
    let _pac_p = pac::Peripherals::take().unwrap();
    let mut blue_led = gpio::Output::new(p.P0_31, gpio::Level::Low, gpio::OutputDrive::Standard);
    let mut red_led = gpio::Output::new(p.P0_28, gpio::Level::Low, gpio::OutputDrive::Standard);

    let mut ipc = embassy_nrf::ipc::Ipc::new(p.IPC, Irqs);

    ipc.event0.configure_trigger([ipc::IpcChannel::Channel7]);
    ipc.event0.configure_wait   ([ipc::IpcChannel::Channel10]);

    info!("Creating ICMsg buffer");
    let Some(interface) = ICMsgTransport::new(ipc.event0.trigger_handle(), ipc.event0).await.ok()
    else { fail(red_led).await; };

    let (mut rx, mut tx) = interface.split();
    let (mut rx, mut tx) = (rx.lock().await, tx.lock().await);

    let mut blink = async move || {
        blue_led.set_high();
        Timer::after_millis(500).await;
        blue_led.set_low();
        Timer::after_millis(500).await;
    };

    let mut dst: [u8; 30] = [0; 30];
    let mut ping_pong = async || {
        // ping pong
        let bytes_read = rx.read_async_complete(&mut dst).await;
        info!("Ping");
        info!("Received Message: {:?}, len: {}", dst, dst.len());
        let bytes_written = tx.write_async_complete(&dst[..bytes_read]).await;
        fmt::assert_eq!(bytes_read, bytes_written);
        info!("Pong!");
    };

    loop {
        combinators::select(blink(), ping_pong()).await;
    }
}
