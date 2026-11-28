//! CoreS3の電源IC（AXP2101）とI/Oエキスパンダ（AW9523B）の初期化。
//!
//! LCDのバックライトは AXP2101 の DLDO1、LCDのリセットは AW9523B の P1_1 につながっている。
//! 値は M5GFX の CoreS3 向け初期化処理に合わせている。

use embassy_time::Timer;
use embedded_hal_async::i2c::I2c;

const AXP2101_ADDR: u8 = 0x34;
const AW9523_ADDR: u8 = 0x58;

const AW9523_OUTPUT_P0: u8 = 0x02;
const AW9523_OUTPUT_P1: u8 = 0x03;
const AW9523_CONFIG_P0: u8 = 0x04;
const AW9523_CONFIG_P1: u8 = 0x05;
const AW9523_GCR: u8 = 0x11;
const AW9523_LEDMODE_P0: u8 = 0x12;
const AW9523_LEDMODE_P1: u8 = 0x13;
const AW9523_P1_LCD_RST: u8 = 0b0000_0010;

const AXP2101_LDO_ONOFF_0: u8 = 0x90;
const AXP2101_ALDO1_VOLTAGE: u8 = 0x92;
const AXP2101_ALDO2_VOLTAGE: u8 = 0x93;
const AXP2101_ALDO3_VOLTAGE: u8 = 0x94;
const AXP2101_ALDO4_VOLTAGE: u8 = 0x95;
const AXP2101_DLDO1_VOLTAGE: u8 = 0x99;

const fn ldo_voltage(decivolts: u8) -> u8 {
    decivolts - 5
}

async fn write<B: I2c>(bus: &mut B, addr: u8, reg: u8, value: u8) -> Result<(), B::Error> {
    bus.write(addr, &[reg, value]).await
}

/// 電源とI/Oエキスパンダを設定し、LCDをリセットする。
///
/// # Errors
///
/// I2Cの通信に失敗したときにエラーを返す。
pub async fn init<B: I2c>(bus: &mut B) -> Result<(), B::Error> {
    write(bus, AW9523_ADDR, AW9523_OUTPUT_P0, 0b0000_0101).await?;
    write(bus, AW9523_ADDR, AW9523_OUTPUT_P1, 0b0000_0011).await?;
    write(bus, AW9523_ADDR, AW9523_CONFIG_P0, 0b0001_1000).await?;
    write(bus, AW9523_ADDR, AW9523_CONFIG_P1, 0b0000_1100).await?;
    write(bus, AW9523_ADDR, AW9523_GCR, 0b0001_0000).await?;
    write(bus, AW9523_ADDR, AW9523_LEDMODE_P0, 0xFF).await?;
    write(bus, AW9523_ADDR, AW9523_LEDMODE_P1, 0xFF).await?;

    write(bus, AXP2101_ADDR, AXP2101_LDO_ONOFF_0, 0xBF).await?;
    write(bus, AXP2101_ADDR, AXP2101_ALDO1_VOLTAGE, ldo_voltage(18)).await?;
    write(bus, AXP2101_ADDR, AXP2101_ALDO2_VOLTAGE, ldo_voltage(33)).await?;
    write(bus, AXP2101_ADDR, AXP2101_ALDO3_VOLTAGE, ldo_voltage(33)).await?;
    write(bus, AXP2101_ADDR, AXP2101_ALDO4_VOLTAGE, ldo_voltage(33)).await?;
    write(bus, AXP2101_ADDR, AXP2101_DLDO1_VOLTAGE, ldo_voltage(33)).await?;

    write(
        bus,
        AW9523_ADDR,
        AW9523_OUTPUT_P1,
        0b0000_0011 & !AW9523_P1_LCD_RST,
    )
    .await?;
    Timer::after_millis(20).await;
    write(bus, AW9523_ADDR, AW9523_OUTPUT_P1, 0b0000_0011).await?;
    Timer::after_millis(120).await;
    Ok(())
}
