use core::net::Ipv4Addr;

use embassy_executor::Spawner;
use embassy_futures::yield_now;
use embassy_net::{Ipv4Address, Ipv4Cidr, Stack, StackResources, StaticConfigV4};
use embassy_net_wiznet::chip::W5500;
use embassy_net_wiznet::*;
use embassy_rp::dma::AnyChannel;
use embassy_rp::gpio::{Input, Level, Output, Pull};
use embassy_rp::peripherals::PIN_16;
use embassy_rp::peripherals::PIN_17;
use embassy_rp::peripherals::PIN_18;
use embassy_rp::peripherals::PIN_19;
use embassy_rp::peripherals::PIN_20;
use embassy_rp::peripherals::PIN_21;
use embassy_rp::peripherals::SPI0;
use embassy_rp::spi::{Async, Config as SpiConfig, Spi};
use embassy_time::Delay;
use embedded_hal_bus::spi::ExclusiveDevice;
use static_cell::StaticCell;

#[embassy_executor::task]
async fn ethernet_task(
    runner: Runner<
        'static,
        W5500,
        ExclusiveDevice<Spi<'static, SPI0, Async>, Output<'static>, Delay>,
        Input<'static>,
        Output<'static>,
    >,
) -> ! {
    runner.run().await
}

#[embassy_executor::task]
async fn net_task(mut runner: embassy_net::Runner<'static, Device<'static>>) -> ! {
    runner.run().await
}

pub async fn init<'a>(
    miso: PIN_16,
    cs: PIN_17,
    clk: PIN_18,
    mosi: PIN_19,
    rst: PIN_20,
    int: PIN_21,
    spi: SPI0,
    tx_dma: AnyChannel,
    rx_dma: AnyChannel,
    spawner: Spawner,
    seed: u64,
) -> Stack<'a> {
    let mut spi_cfg = SpiConfig::default();
    spi_cfg.frequency = 50_000_000;
    let spi = Spi::new(spi, clk, mosi, miso, tx_dma, rx_dma, spi_cfg);
    let cs = Output::new(cs, Level::High);
    let w5500_int = Input::new(int, Pull::Up);
    let w5500_reset = Output::new(rst, Level::High);

    let mac_addr: [u8; 6] = [0x02, 0x00, 0x00, 0x00, 0x00, 0x00];

    static STATE: StaticCell<State<8, 8>> = StaticCell::new();
    let state = STATE.init(State::<8, 8>::new());
    let (device, runner) = embassy_net_wiznet::new(
        mac_addr,
        state,
        ExclusiveDevice::new(spi, cs, Delay).unwrap(),
        w5500_int,
        w5500_reset,
    )
    .await
    .unwrap();
    spawner.spawn(ethernet_task(runner)).unwrap();

    let ip_config: StaticConfigV4 = StaticConfigV4 {
        address: Ipv4Cidr::new(Ipv4Addr::new(192, 168, 1, 1), 24),
        dns_servers: heapless::Vec::from_slice(&[
            Ipv4Address::new(0, 0, 0, 0),
            Ipv4Address::new(0, 0, 0, 0),
            Ipv4Address::new(0, 0, 0, 0),
        ])
        .unwrap(),
        gateway: None,
    };

    // Init network stack
    static RESOURCES: StaticCell<StackResources<10>> = StaticCell::new();
    let (stack, runner) = embassy_net::new(
        device,
        //embassy_net::Config::dhcpv4(Default::default()),
        embassy_net::Config::ipv4_static(ip_config),
        RESOURCES.init(StackResources::new()),
        seed,
    );

    spawner.spawn(net_task(runner)).unwrap();

    // Wait for IP
    loop {
        if let Some(_) = stack.config_v4() {
            break;
        }
        yield_now().await;
    }

    stack
}
