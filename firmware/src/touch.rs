//! タッチコントローラ（FT6336U）のポーリング。

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_time::Timer;
use embedded_hal_async::i2c::I2c;
use esp_hal::Async;
use log::warn;

const FT6336_ADDR: u8 = 0x38;
const REG_TD_STATUS: u8 = 0x02;
const MAX_TOUCHES: u8 = 2;
const POLL_INTERVAL_MS: u64 = 30;

/// タッチした瞬間の座標を送るチャネル。
pub static TOUCHES: Channel<CriticalSectionRawMutex, (u16, u16), 4> = Channel::new();

fn coordinate(high: u8, low: u8) -> u16 {
    (u16::from(high & 0x0F) << 8) | u16::from(low)
}

/// 指が触れた瞬間だけ座標を[`TOUCHES`]に送る。
#[embassy_executor::task]
pub async fn touch_task(mut bus: esp_hal::i2c::master::I2c<'static, Async>) {
    let mut pressed = false;
    loop {
        let mut regs = [0; 5];
        match I2c::write_read(&mut bus, FT6336_ADDR, &[REG_TD_STATUS], &mut regs).await {
            Ok(()) => {
                let touches = regs[0] & 0x0F;
                if (1..=MAX_TOUCHES).contains(&touches) {
                    if !pressed {
                        let point = (coordinate(regs[1], regs[2]), coordinate(regs[3], regs[4]));
                        if TOUCHES.try_send(point).is_err() {
                            warn!("touch queue is full");
                        }
                    }
                    pressed = true;
                } else {
                    pressed = false;
                }
            }
            Err(e) => warn!("touch read failed: {e:?}"),
        }
        Timer::after_millis(POLL_INTERVAL_MS).await;
    }
}
