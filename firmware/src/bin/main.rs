//! 周辺機器を初期化し、各タスクを起動する。

#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

use embassy_executor::Spawner;
use embassy_net::{DhcpConfig, StackResources};
use embassy_time::Timer;
use embedded_hal_bus::spi::ExclusiveDevice;
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::delay::Delay;
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::i2c::master::I2c;
use esp_hal::rng::Rng;
use esp_hal::spi::Mode;
use esp_hal::spi::master::Spi;
use esp_hal::time::Rate;
use esp_hal::timer::timg::TimerGroup;
use esp_radio::wifi::sta::StationConfig;
use esp_radio::wifi::{
    AuthenticationMethodConfig, Config, ControllerConfig, Interface, WifiController,
};
use firmware::config::{WIFI_PASSWORD, WIFI_SSID};
use firmware::{board, display, mqtt, touch, wifi};
use log::info;
use mipidsi::Builder;
use mipidsi::interface::SpiInterface;
use mipidsi::models::ILI9342CRgb565;
use mipidsi::options::{ColorInversion, ColorOrder};
use static_cell::StaticCell;

extern crate alloc;

esp_bootloader_esp_idf::esp_app_desc!();

const I2C_FREQUENCY_KHZ: u32 = 400;
const SPI_FREQUENCY_MHZ: u32 = 40;
const LCD_WIDTH: u16 = 320;
const LCD_HEIGHT: u16 = 240;

static LCD_BUFFER: StaticCell<[u8; 512]> = StaticCell::new();
static NET_RESOURCES: StaticCell<StackResources<4>> = StaticCell::new();

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    esp_println::logger::init_logger_from_env();

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 73744);
    esp_alloc::heap_allocator!(size: 32 * 1024);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0, peripherals.FROM_CPU_INTR0);

    let mut i2c = I2c::new(
        peripherals.I2C0,
        esp_hal::i2c::master::Config::default().with_frequency(Rate::from_khz(I2C_FREQUENCY_KHZ)),
    )
    .expect("invalid I2C config")
    .with_sda(peripherals.GPIO12)
    .with_scl(peripherals.GPIO11)
    .into_async();
    board::init(&mut i2c)
        .await
        .expect("failed to initialize board");

    let spi = Spi::new(
        peripherals.SPI2,
        esp_hal::spi::master::Config::default()
            .with_frequency(Rate::from_mhz(SPI_FREQUENCY_MHZ))
            .with_mode(Mode::_0),
    )
    .expect("invalid SPI config")
    .with_sck(peripherals.GPIO36)
    .with_mosi(peripherals.GPIO37);
    let cs = Output::new(peripherals.GPIO3, Level::High, OutputConfig::default());
    let dc = Output::new(peripherals.GPIO35, Level::Low, OutputConfig::default());
    let spi = ExclusiveDevice::new_no_delay(spi, cs).expect("failed to set up LCD chip select");
    let interface = SpiInterface::new(spi, dc, LCD_BUFFER.init([0; 512]));
    let lcd = Builder::new(ILI9342CRgb565, interface)
        .display_size(LCD_WIDTH, LCD_HEIGHT)
        .invert_colors(ColorInversion::Inverted)
        .color_order(ColorOrder::Bgr)
        .init(&mut Delay::new())
        .expect("failed to initialize LCD");
    spawner.spawn(display::display_task(lcd).expect("display task"));
    spawner.spawn(touch::touch_task(i2c).expect("touch task"));

    let station = Config::Station(
        StationConfig::default()
            .with_ssid(WIFI_SSID.try_into().expect("SSID is too long"))
            .with_authentication(AuthenticationMethodConfig::Wpa2Personal(
                WIFI_PASSWORD.try_into().expect("password is too long"),
            )),
    );
    let interface = Interface::station();
    let controller = WifiController::new(
        peripherals.WIFI,
        ControllerConfig::default().with_initial_config(station),
    )
    .expect("failed to initialize Wi-Fi");

    let rng = Rng::new();
    let seed = (u64::from(rng.random()) << 32) | u64::from(rng.random());
    let (stack, runner) = embassy_net::new(
        interface,
        embassy_net::Config::dhcpv4(DhcpConfig::default()),
        NET_RESOURCES.init(StackResources::new()),
        seed,
    );

    spawner.spawn(wifi::connection_task(controller).expect("Wi-Fi task"));
    spawner.spawn(wifi::net_task(runner).expect("net task"));
    spawner.spawn(wifi::address_task(stack).expect("address task"));
    spawner.spawn(mqtt::mqtt_task(stack).expect("MQTT task"));
    info!("all tasks started");

    loop {
        Timer::after_secs(3600).await;
    }
}
