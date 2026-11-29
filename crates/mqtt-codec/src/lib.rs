//! ファームウェアで使う最小限のMQTT 3.1.1のエンコーダとデコーダ。
//!
//! `no_std`で動き、呼び出し側が用意したバッファに制御パケットを書き込む。
//! ハンズオンで学生が書くクライアントと同じバイト列を組み立てている。

#![no_std]

/// Remaining Lengthで表せる最大値。
pub const MAX_REMAINING_LENGTH: usize = 268_435_455;

const PACKET_CONNECT: u8 = 0x10;
const PACKET_CONNACK: u8 = 0x20;
const PACKET_PUBLISH: u8 = 0x30;
const PACKET_PUBACK: u8 = 0x40;
const PACKET_SUBSCRIBE: u8 = 0x82;
const PACKET_SUBACK: u8 = 0x90;
const PACKET_PINGREQ: u8 = 0xC0;
const PACKET_PINGRESP: u8 = 0xD0;
const PACKET_DISCONNECT: u8 = 0xE0;

const PROTOCOL_LEVEL: u8 = 0x04;
const CONNECT_FLAG_CLEAN_SESSION: u8 = 0x02;
const CONNECT_FLAG_WILL: u8 = 0x04;
const CONNECT_FLAG_WILL_RETAIN: u8 = 0x20;
const PUBLISH_FLAG_RETAIN: u8 = 0x01;
const CONTINUATION_BIT: u8 = 0x80;
const REMAINING_LENGTH_BASE: usize = 128;

/// エンコードとデコードのエラー。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// 出力バッファが足りない。
    BufferTooSmall,
    /// 文字列が65535バイトを超えている。
    StringTooLong,
    /// Remaining Lengthが上限を超えている。
    RemainingLengthTooLarge,
    /// Remaining Lengthが5バイト以上続いている。
    MalformedRemainingLength,
    /// 制御パケットの中身が仕様と合わない。
    MalformedPacket,
    /// トピック名がUTF-8ではない。
    InvalidUtf8,
}

/// サービス品質。ファームウェアではQoS 0と1だけを使う。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QoS {
    /// 高々1回（確認応答なし）。
    AtMostOnce = 0,
    /// 少なくとも1回（PUBACKで確認）。
    AtLeastOnce = 1,
}

/// 切断時にブローカーが代わりに送るWillメッセージ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Will<'a> {
    /// 送り先のトピック。
    pub topic: &'a str,
    /// 送るメッセージ。
    pub message: &'a [u8],
    /// QoS。
    pub qos: QoS,
    /// retainするかどうか。
    pub retain: bool,
}

/// CONNECTの制御パケットの内容。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Connect<'a> {
    /// クライアントID。
    pub client_id: &'a str,
    /// Keep Alive（秒）。
    pub keep_alive: u16,
    /// Clean Sessionフラグ。
    pub clean_session: bool,
    /// Willメッセージ。
    pub will: Option<Will<'a>>,
}

/// 送信するPUBLISHの制御パケットの内容。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Publish<'a> {
    /// トピック名。
    pub topic: &'a str,
    /// ペイロード。
    pub payload: &'a [u8],
    /// QoS。
    pub qos: QoS,
    /// retainするかどうか。
    pub retain: bool,
    /// パケットID。QoS 0のときは使わない。
    pub packet_id: u16,
}

/// 受信した制御パケット。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Packet<'a> {
    /// CONNACK。
    ConnAck {
        /// Session Presentフラグ。
        session_present: bool,
        /// リターンコード。0なら接続成功。
        return_code: u8,
    },
    /// PUBLISH。
    Publish {
        /// トピック名。
        topic: &'a str,
        /// ペイロード。
        payload: &'a [u8],
        /// QoS（0〜2）。
        qos: u8,
        /// retainフラグ。
        retain: bool,
        /// パケットID。QoS 0のときは`None`。
        packet_id: Option<u16>,
    },
    /// PUBACK。
    PubAck {
        /// 確認されたパケットID。
        packet_id: u16,
    },
    /// SUBACK。
    SubAck {
        /// 確認されたパケットID。
        packet_id: u16,
        /// 許可されたQoS。0x80なら失敗。
        return_code: u8,
    },
    /// PINGRESP。
    PingResp,
    /// ファームウェアでは扱わない種類の制御パケット。
    Other {
        /// 固定ヘッダの1バイト目。
        header: u8,
    },
}

struct Writer<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl<'a> Writer<'a> {
    const fn new(buf: &'a mut [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn bytes(&mut self, data: &[u8]) -> Result<(), Error> {
        let end = self
            .pos
            .checked_add(data.len())
            .ok_or(Error::BufferTooSmall)?;
        self.buf
            .get_mut(self.pos..end)
            .ok_or(Error::BufferTooSmall)?
            .copy_from_slice(data);
        self.pos = end;
        Ok(())
    }

    fn u8(&mut self, value: u8) -> Result<(), Error> {
        self.bytes(&[value])
    }

    fn u16(&mut self, value: u16) -> Result<(), Error> {
        self.bytes(&value.to_be_bytes())
    }

    fn string(&mut self, value: &str) -> Result<(), Error> {
        self.binary(value.as_bytes())
    }

    fn binary(&mut self, value: &[u8]) -> Result<(), Error> {
        let len = u16::try_from(value.len()).map_err(|_| Error::StringTooLong)?;
        self.u16(len)?;
        self.bytes(value)
    }

    fn header(&mut self, header: u8, remaining_length: usize) -> Result<(), Error> {
        let mut encoded = [0; 4];
        let n = encode_remaining_length(remaining_length, &mut encoded)?;
        self.u8(header)?;
        self.bytes(&encoded[..n])
    }
}

/// Remaining Lengthを可変長整数（1〜4バイト）にエンコードする。
///
/// # Errors
///
/// 上限を超えると[`Error::RemainingLengthTooLarge`]を返す。
pub fn encode_remaining_length(mut length: usize, out: &mut [u8; 4]) -> Result<usize, Error> {
    if length > MAX_REMAINING_LENGTH {
        return Err(Error::RemainingLengthTooLarge);
    }
    let mut n = 0;
    loop {
        let mut byte =
            u8::try_from(length % REMAINING_LENGTH_BASE).map_err(|_| Error::MalformedPacket)?;
        length /= REMAINING_LENGTH_BASE;
        if length > 0 {
            byte |= CONTINUATION_BIT;
        }
        out[n] = byte;
        n += 1;
        if length == 0 {
            return Ok(n);
        }
    }
}

/// 先頭からRemaining Lengthをデコードし、値と使ったバイト数を返す。
///
/// バイト列が途中で終わっているときは`Ok(None)`を返す。
///
/// # Errors
///
/// 5バイト以上続いていると[`Error::MalformedRemainingLength`]を返す。
pub fn decode_remaining_length(bytes: &[u8]) -> Result<Option<(usize, usize)>, Error> {
    let mut value = 0;
    let mut multiplier = 1;
    for (i, &byte) in bytes.iter().enumerate() {
        if i == 4 {
            return Err(Error::MalformedRemainingLength);
        }
        value += usize::from(byte & !CONTINUATION_BIT) * multiplier;
        if byte & CONTINUATION_BIT == 0 {
            return Ok(Some((value, i + 1)));
        }
        multiplier *= REMAINING_LENGTH_BASE;
    }
    if bytes.len() >= 4 {
        return Err(Error::MalformedRemainingLength);
    }
    Ok(None)
}

const fn string_len(value: &[u8]) -> usize {
    2 + value.len()
}

/// CONNECTの制御パケットを書き込み、バイト数を返す。
///
/// # Errors
///
/// バッファが足りないときや文字列が長すぎるときにエラーを返す。
pub fn encode_connect(buf: &mut [u8], connect: &Connect<'_>) -> Result<usize, Error> {
    let mut flags = 0;
    if connect.clean_session {
        flags |= CONNECT_FLAG_CLEAN_SESSION;
    }
    let mut remaining_length = string_len(b"MQTT") + 4 + string_len(connect.client_id.as_bytes());
    if let Some(will) = connect.will {
        flags |= CONNECT_FLAG_WILL | ((will.qos as u8) << 3);
        if will.retain {
            flags |= CONNECT_FLAG_WILL_RETAIN;
        }
        remaining_length += string_len(will.topic.as_bytes()) + string_len(will.message);
    }

    let mut w = Writer::new(buf);
    w.header(PACKET_CONNECT, remaining_length)?;
    w.string("MQTT")?;
    w.u8(PROTOCOL_LEVEL)?;
    w.u8(flags)?;
    w.u16(connect.keep_alive)?;
    w.string(connect.client_id)?;
    if let Some(will) = connect.will {
        w.string(will.topic)?;
        w.binary(will.message)?;
    }
    Ok(w.pos)
}

/// PUBLISHの制御パケットを書き込み、バイト数を返す。
///
/// # Errors
///
/// バッファが足りないときや文字列が長すぎるときにエラーを返す。
pub fn encode_publish(buf: &mut [u8], publish: &Publish<'_>) -> Result<usize, Error> {
    let mut header = PACKET_PUBLISH | ((publish.qos as u8) << 1);
    if publish.retain {
        header |= PUBLISH_FLAG_RETAIN;
    }
    let packet_id_len = if publish.qos == QoS::AtMostOnce { 0 } else { 2 };
    let remaining_length =
        string_len(publish.topic.as_bytes()) + packet_id_len + publish.payload.len();

    let mut w = Writer::new(buf);
    w.header(header, remaining_length)?;
    w.string(publish.topic)?;
    if publish.qos != QoS::AtMostOnce {
        w.u16(publish.packet_id)?;
    }
    w.bytes(publish.payload)?;
    Ok(w.pos)
}

/// トピックフィルタを1つだけ含むSUBSCRIBEの制御パケットを書き込み、バイト数を返す。
///
/// # Errors
///
/// バッファが足りないときや文字列が長すぎるときにエラーを返す。
pub fn encode_subscribe(
    buf: &mut [u8],
    packet_id: u16,
    topic_filter: &str,
    qos: QoS,
) -> Result<usize, Error> {
    let remaining_length = 2 + string_len(topic_filter.as_bytes()) + 1;
    let mut w = Writer::new(buf);
    w.header(PACKET_SUBSCRIBE, remaining_length)?;
    w.u16(packet_id)?;
    w.string(topic_filter)?;
    w.u8(qos as u8)?;
    Ok(w.pos)
}

/// PUBACKの制御パケットを書き込み、バイト数を返す。
///
/// # Errors
///
/// バッファが足りないときにエラーを返す。
pub fn encode_puback(buf: &mut [u8], packet_id: u16) -> Result<usize, Error> {
    let mut w = Writer::new(buf);
    w.header(PACKET_PUBACK, 2)?;
    w.u16(packet_id)?;
    Ok(w.pos)
}

/// PINGREQの制御パケットを書き込み、バイト数を返す。
///
/// # Errors
///
/// バッファが足りないときにエラーを返す。
pub fn encode_pingreq(buf: &mut [u8]) -> Result<usize, Error> {
    let mut w = Writer::new(buf);
    w.header(PACKET_PINGREQ, 0)?;
    Ok(w.pos)
}

/// DISCONNECTの制御パケットを書き込み、バイト数を返す。
///
/// # Errors
///
/// バッファが足りないときにエラーを返す。
pub fn encode_disconnect(buf: &mut [u8]) -> Result<usize, Error> {
    let mut w = Writer::new(buf);
    w.header(PACKET_DISCONNECT, 0)?;
    Ok(w.pos)
}

fn read_u16(bytes: &[u8], at: usize) -> Result<u16, Error> {
    let hi = *bytes.get(at).ok_or(Error::MalformedPacket)?;
    let lo = *bytes.get(at + 1).ok_or(Error::MalformedPacket)?;
    Ok(u16::from_be_bytes([hi, lo]))
}

/// 固定ヘッダの1バイト目と、Remaining Length分の本体から制御パケットをデコードする。
///
/// # Errors
///
/// 本体の長さや中身が仕様と合わないときにエラーを返す。
pub fn decode_packet(header: u8, body: &[u8]) -> Result<Packet<'_>, Error> {
    match header & 0xF0 {
        PACKET_CONNACK => match body {
            [flags, return_code] => Ok(Packet::ConnAck {
                session_present: flags & 0x01 != 0,
                return_code: *return_code,
            }),
            _ => Err(Error::MalformedPacket),
        },
        PACKET_PUBLISH => {
            let qos = (header >> 1) & 0x03;
            let topic_len = usize::from(read_u16(body, 0)?);
            let topic_end = 2 + topic_len;
            let topic = body.get(2..topic_end).ok_or(Error::MalformedPacket)?;
            let topic = core::str::from_utf8(topic).map_err(|_| Error::InvalidUtf8)?;
            let (packet_id, payload_start) = if qos == 0 {
                (None, topic_end)
            } else {
                (Some(read_u16(body, topic_end)?), topic_end + 2)
            };
            let payload = body.get(payload_start..).ok_or(Error::MalformedPacket)?;
            Ok(Packet::Publish {
                topic,
                payload,
                qos,
                retain: header & PUBLISH_FLAG_RETAIN != 0,
                packet_id,
            })
        }
        PACKET_PUBACK if body.len() == 2 => Ok(Packet::PubAck {
            packet_id: read_u16(body, 0)?,
        }),
        PACKET_SUBACK => match body {
            [_, _, return_code] => Ok(Packet::SubAck {
                packet_id: read_u16(body, 0)?,
                return_code: *return_code,
            }),
            _ => Err(Error::MalformedPacket),
        },
        PACKET_PINGRESP if body.is_empty() => Ok(Packet::PingResp),
        PACKET_PUBACK | PACKET_PINGRESP => Err(Error::MalformedPacket),
        _ => Ok(Packet::Other { header }),
    }
}
