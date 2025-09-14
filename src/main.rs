#![no_std]
#![no_main]

extern crate panic_halt;

use embassy_executor::Spawner;
use embassy_rp::bind_interrupts;
use embassy_rp::peripherals::TRNG;
use embassy_rp::{gpio, trng::Trng};
use embassy_time::Duration;
use gpio::{Level, Output};

mod net;

bind_interrupts!(struct Irqs {
    TRNG_IRQ => embassy_rp::trng::InterruptHandler<TRNG>;
});
// Program metadata for `picotool info`.
#[unsafe(link_section = ".bi_entries")]
#[used]
pub static PICOTOOL_ENTRIES: [embassy_rp::binary_info::EntryAddr; 4] = [
    embassy_rp::binary_info::rp_cargo_bin_name!(),
    embassy_rp::binary_info::rp_cargo_homepage_url!(),
    embassy_rp::binary_info::rp_cargo_version!(),
    embassy_rp::binary_info::rp_pico_board!(c"W5500-EVB-Pico2"),
];

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let p = embassy_rp::init(Default::default());
    let mut led = Output::new(p.PIN_25, Level::Low);

    let mut trng = Trng::new(p.TRNG, Irqs, embassy_rp::trng::Config::default());

    let stack = net::init(
        p.PIN_16,
        p.PIN_17,
        p.PIN_18,
        p.PIN_19,
        p.PIN_20,
        p.PIN_21,
        p.SPI0,
        p.DMA_CH0.into(),
        p.DMA_CH1.into(),
        spawner,
        trng.blocking_next_u64(),
    )
    .await;

    let mut rx_buffer = [0; 4096];
    let mut tx_buffer = [0; 4096];
    let mut buf = [0; 4096];
    led.set_high();
    loop {
        let mut socket = embassy_net::tcp::TcpSocket::new(stack, &mut rx_buffer, &mut tx_buffer);
        socket.set_timeout(Some(Duration::from_secs(10)));

        if let Err(_) = socket.accept(1234).await {
            continue;
        }
        led.set_high();

        loop {
            let n = match socket.read(&mut buf).await {
                Ok(0) => {
                    break;
                }
                Ok(n) => n,
                Err(_) => {
                    break;
                }
            };

            if let Err(_) = socket.write(&buf[..n]).await {
                break;
            }
        }
    }
}
