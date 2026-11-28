//! LCD（ILI9342C、320x240）への描画。

use alloc::format;
use alloc::string::String;

use embedded_graphics::mono_font::MonoTextStyle;
use embedded_graphics::mono_font::ascii::{FONT_9X18, FONT_9X18_BOLD};
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyle, Rectangle};
use embedded_graphics::text::{Baseline, Text};
use embedded_hal_bus::spi::{ExclusiveDevice, NoDelay};
use esp_hal::Blocking;
use esp_hal::gpio::Output;
use esp_hal::spi::master::Spi;
use log::warn;
use mipidsi::interface::SpiInterface;
use mipidsi::models::ILI9342CRgb565;
use mipidsi::{Display, NoResetPin};

use crate::config::{BROKER_IP, DEVICE_ID, WIFI_SSID};
use crate::ui::{EVENTS, Link, State};

/// CoreS3のLCD。
pub type Lcd = Display<
    SpiInterface<
        'static,
        ExclusiveDevice<Spi<'static, Blocking>, Output<'static>, NoDelay>,
        Output<'static>,
    >,
    ILI9342CRgb565,
    NoResetPin,
>;

const WIDTH: u32 = 320;
const LINE_HEIGHT: u32 = 20;
const COLUMNS: usize = 35;
const BACKGROUND: Rgb565 = Rgb565::BLACK;

const fn link_label(link: Link) -> &'static str {
    match link {
        Link::Down => "down",
        Link::Connecting => "connecting",
        Link::Up => "connected",
    }
}

const fn link_color(link: Link) -> Rgb565 {
    match link {
        Link::Down => Rgb565::RED,
        Link::Connecting => Rgb565::YELLOW,
        Link::Up => Rgb565::GREEN,
    }
}

fn printable(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_ascii_graphic() || c == ' ' {
                c
            } else {
                '?'
            }
        })
        .take(COLUMNS)
        .collect()
}

fn draw_line(lcd: &mut Lcd, row: u32, text: &str, style: MonoTextStyle<'_, Rgb565>) {
    let top = i32::try_from(row * LINE_HEIGHT).unwrap_or(i32::MAX);
    let cleared = Rectangle::new(Point::new(0, top), Size::new(WIDTH, LINE_HEIGHT))
        .into_styled(PrimitiveStyle::with_fill(BACKGROUND))
        .draw(lcd);
    let drawn = Text::with_baseline(
        &printable(text),
        Point::new(4, top + 1),
        style,
        Baseline::Top,
    )
    .draw(lcd);
    if cleared.is_err() || drawn.is_err() {
        warn!("failed to draw line {row}");
    }
}

fn render(lcd: &mut Lcd, state: &State) {
    let title = MonoTextStyle::new(&FONT_9X18_BOLD, Rgb565::CYAN);
    let normal = MonoTextStyle::new(&FONT_9X18, Rgb565::WHITE);
    let dim = MonoTextStyle::new(&FONT_9X18, Rgb565::CSS_GRAY);

    draw_line(lcd, 0, &format!("CoreS3 #{DEVICE_ID}"), title);
    draw_line(
        lcd,
        1,
        &format!("WiFi {WIFI_SSID}: {}", link_label(state.wifi)),
        MonoTextStyle::new(&FONT_9X18, link_color(state.wifi)),
    );
    draw_line(
        lcd,
        2,
        &format!("IP   {}", state.ip.as_deref().unwrap_or("-")),
        normal,
    );
    draw_line(
        lcd,
        3,
        &format!("MQTT {BROKER_IP}: {}", link_label(state.broker)),
        MonoTextStyle::new(&FONT_9X18, link_color(state.broker)),
    );
    draw_line(
        lcd,
        4,
        &format!("touch sent {} / acked {}", state.sent, state.acked),
        normal,
    );
    draw_line(lcd, 5, "-- messages --", dim);
    for (i, row) in (6..12).enumerate() {
        let text = state.messages.get(i).map_or("", String::as_str);
        draw_line(lcd, row, text, normal);
    }
}

/// [`EVENTS`]を受け取って画面を描き直す。
#[embassy_executor::task]
pub async fn display_task(mut lcd: Lcd) {
    let mut state = State::default();
    if lcd.clear(BACKGROUND).is_err() {
        warn!("failed to clear display");
    }
    render(&mut lcd, &state);
    loop {
        state.apply(EVENTS.receive().await);
        while let Ok(event) = EVENTS.try_receive() {
            state.apply(event);
        }
        render(&mut lcd, &state);
    }
}
