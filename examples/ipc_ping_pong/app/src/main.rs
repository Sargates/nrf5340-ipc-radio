#![no_std]
#![no_main]

use defmt_rtt as _;
use panic_probe as _;
use fmt::*;

use nrf5340_app_pac as pac;

use embassy_nrf::{self, *};
use embassy_time::Timer;

use nrf5340_icmsg::{prelude::*, nrf5340_app_init};

embassy_nrf::bind_interrupts!(struct Irqs {
    // RNG => rng::InterruptHandler<RNG>;
    IPC => ipc::InterruptHandler<peripherals::IPC>;
});

mod combinators {
    pub use embassy_futures::join::*;
    pub use embassy_futures::select::*;
}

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
    info!("Hello from app!");

    unsafe { nrf5340_app_init::grant_spu(true) }

    // embassy_nrf::init() handles setting APPROTECT so that
    // the board can be interfaced with for debugging
    let (_cortex_p, p) = nrf5340_app_init::init();
    let pac_p = pac::Peripherals::take().unwrap();
    let mut green_led = gpio::Output::new(p.P1_00, gpio::Level::Low, gpio::OutputDrive::Standard);
    let mut red_led   = gpio::Output::new(p.P0_07, gpio::Level::Low, gpio::OutputDrive::Standard);

    // Move `P0_31` to network core's control; drop it from this context
    pac_p.P0_S.pin_cnf[31].write(|w| w.mcusel().network_mcu());
    drop(p.P0_31);

    // Move `P0_28` to network core's control; drop it from this context
    pac_p.P0_S.pin_cnf[28].write(|w| w.mcusel().network_mcu());
    drop(p.P0_28);

    // Handled by `init_helpers` now
    // // Boot network core (required)
    // // pac_p.RESET_S.network.forceoff.write(|w| w.forceoff().release());

    let mut ipc = embassy_nrf::ipc::Ipc::new(p.IPC, Irqs);

    ipc.event0.configure_trigger([ipc::IpcChannel::Channel10]);
    ipc.event0.configure_wait   ([ipc::IpcChannel::Channel7]);

    info!("Creating ICMsg buffer");
    let Some(interface) = ICMsgTransport::new(ipc.event0.trigger_handle(), ipc.event0).await.ok()
    else { fail(red_led).await; };

    let (mut rx, mut tx) = interface.split();
    let (mut rx, mut tx) = (rx.lock().await, tx.lock().await);

    let blink = async move {
        loop {
            green_led.set_high();
            Timer::after_millis(500).await;
            green_led.set_low();
            Timer::after_millis(500).await;
        }
    };

    let message = "Do you like to play ping pong?".as_bytes();
    let mut receiver = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

    info!("Sending Message: {:?}, len: {}", message, message.len());

    let ping_pong = async {
        info!("Ping!");
        let bytes_written = tx.write_async_complete(message).await;
        info!("Pong!");
        let bytes_read = rx.read_async_complete(&mut receiver).await;
        info!("Played ping pong. Bytes sent: {}  Bytes read:{}", bytes_written, bytes_read);
        fmt::assert_eq!(bytes_read, bytes_written);
        fmt::assert_eq!(receiver[..bytes_read], *message);
        info!("Message verified");
    };

    ping_pong.await;
    info!("Played ping pong");

    blink.await
}
