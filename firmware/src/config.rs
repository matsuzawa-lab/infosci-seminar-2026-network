//! ビルド時の環境変数から決まる設定。

/// 端末のID（`01`〜`10`）。
pub const DEVICE_ID: &str = env!("DEVICE_ID");

/// MQTTのクライアントID。
pub const CLIENT_ID: &str = concat!("cores3-", env!("DEVICE_ID"));

/// 接続状態をretainで載せるトピック。Willメッセージもここに送られる。
pub const STATUS_TOPIC: &str = concat!("ws/", env!("DEVICE_ID"), "/status");

/// タッチした座標を送るトピック。
pub const TOUCH_TOPIC: &str = concat!("ws/", env!("DEVICE_ID"), "/touch");

/// 受信して画面に表示するトピックフィルタ。
pub const SUBSCRIBE_FILTER: &str = concat!("ws/", env!("DEVICE_ID"), "/#");

/// 接続するWi-FiのSSID。
pub const WIFI_SSID: &str = env!("WIFI_SSID");

/// 接続するWi-Fiのパスワード。
pub const WIFI_PASSWORD: &str = env!("WIFI_PASSWORD");

/// ブローカーのIPv4アドレス。
pub const BROKER_IP: &str = match option_env!("BROKER_IP") {
    Some(ip) => ip,
    None => "10.42.0.1",
};

/// ブローカーのポート番号。
pub const BROKER_PORT: u16 = 1883;

/// Keep Alive（秒）。
pub const KEEP_ALIVE_SECS: u16 = 30;
