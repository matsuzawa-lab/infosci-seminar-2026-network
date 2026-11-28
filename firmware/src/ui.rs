//! 画面に表示する状態と、各タスクから状態の変化を伝えるイベント。

use alloc::collections::VecDeque;
use alloc::string::String;

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;

const MAX_MESSAGES: usize = 6;

/// ブローカーとの接続状態。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    /// 接続していない。
    Down,
    /// 接続を試みている。
    Connecting,
    /// 接続している。
    Up,
}

/// 状態の変化。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// Wi-Fiの接続状態。
    Wifi(Link),
    /// DHCPで割り当てられたIPアドレス。
    Ip(String),
    /// ブローカーとの接続状態。
    Broker(Link),
    /// 受信したメッセージ。
    Message {
        /// トピック名。
        topic: String,
        /// ペイロード。
        payload: String,
    },
    /// タッチを送信した回数。
    Sent(u32),
    /// PUBACKを受け取った回数。
    Acked(u32),
}

/// 表示タスクに[`Event`]を送るチャネル。
pub static EVENTS: Channel<CriticalSectionRawMutex, Event, 16> = Channel::new();

/// イベントを送る。キューが一杯なら捨てる。
pub fn notify(event: Event) {
    let _ = EVENTS.try_send(event);
}

/// 画面に表示する状態。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    /// Wi-Fiの接続状態。
    pub wifi: Link,
    /// IPアドレス。
    pub ip: Option<String>,
    /// ブローカーとの接続状態。
    pub broker: Link,
    /// タッチを送信した回数。
    pub sent: u32,
    /// PUBACKを受け取った回数。
    pub acked: u32,
    /// 新しい順に並べた受信メッセージ。
    pub messages: VecDeque<String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            wifi: Link::Connecting,
            ip: None,
            broker: Link::Down,
            sent: 0,
            acked: 0,
            messages: VecDeque::with_capacity(MAX_MESSAGES),
        }
    }
}

impl State {
    /// イベントを反映する。
    pub fn apply(&mut self, event: Event) {
        match event {
            Event::Wifi(link) => {
                self.wifi = link;
                if link != Link::Up {
                    self.ip = None;
                }
            }
            Event::Ip(ip) => self.ip = Some(ip),
            Event::Broker(link) => self.broker = link,
            Event::Message { topic, payload } => {
                if self.messages.len() == MAX_MESSAGES {
                    self.messages.pop_back();
                }
                let mut line = topic;
                line.push(' ');
                line.push_str(&payload);
                self.messages.push_front(line);
            }
            Event::Sent(n) => self.sent = n,
            Event::Acked(n) => self.acked = n,
        }
    }
}
