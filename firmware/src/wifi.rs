//! Wi-Fiへの接続とネットワークスタックの駆動。

use alloc::format;

use embassy_net::{Runner, Stack};
use embassy_time::Timer;
use esp_radio::wifi::{Interface, WifiController};
use log::{info, warn};

use crate::ui::{self, Event, Link};

const RETRY_DELAY_SECS: u64 = 5;

/// 切断されたら再接続し続ける。
#[embassy_executor::task]
pub async fn connection_task(mut controller: WifiController<'static>) {
    loop {
        ui::notify(Event::Wifi(Link::Connecting));
        match controller.connect_async().await {
            Ok(connected) => {
                info!("Wi-Fi connected: {connected:?}");
                ui::notify(Event::Wifi(Link::Up));
                let disconnected = controller.wait_for_disconnect_async().await;
                warn!("Wi-Fi disconnected: {disconnected:?}");
                ui::notify(Event::Wifi(Link::Down));
            }
            Err(e) => {
                warn!("Wi-Fi connection failed: {e:?}");
                ui::notify(Event::Wifi(Link::Down));
            }
        }
        Timer::after_secs(RETRY_DELAY_SECS).await;
    }
}

/// ネットワークスタックを動かす。
#[embassy_executor::task]
pub async fn net_task(mut runner: Runner<'static, Interface>) {
    runner.run().await;
}

/// DHCPでアドレスが割り当てられるたびに画面に伝える。
#[embassy_executor::task]
pub async fn address_task(stack: Stack<'static>) {
    loop {
        stack.wait_config_up().await;
        if let Some(config) = stack.config_v4() {
            info!("got address {}", config.address);
            ui::notify(Event::Ip(format!("{}", config.address.address())));
        }
        stack.wait_config_down().await;
    }
}
