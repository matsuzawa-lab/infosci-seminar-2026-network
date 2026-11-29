//! ブローカーとのMQTTセッション。
//!
//! 接続するとWillメッセージ付きのCONNECTを送り、`ws/<id>/status`にretainで`online`を送り、
//! `ws/<id>/#`をsubscribeする。そのあとは受信と送信を別々のループで回す。
//! - 受信: PUBLISHを画面に表示し、PUBACKを数える
//! - 送信: タッチをQoS 1でpublishし、Keep Aliveの半分の間隔でPINGREQを送る

use alloc::format;
use alloc::string::String;
use core::net::Ipv4Addr;

use embassy_futures::select::{Either, select};
use embassy_net::Stack;
use embassy_net::tcp::{ConnectError, TcpSocket};
use embassy_time::{Duration, Timer};
use embedded_io_async::{Read, ReadExactError, Write};
use log::{info, warn};
use mqtt_codec::{Connect, Packet, Publish, QoS, Will};

use crate::config::{
    BROKER_IP, BROKER_PORT, CLIENT_ID, KEEP_ALIVE_SECS, STATUS_TOPIC, SUBSCRIBE_FILTER, TOUCH_TOPIC,
};
use crate::touch::TOUCHES;
use crate::ui::{self, Event, Link};

const SOCKET_BUFFER_SIZE: usize = 1536;
const PACKET_BUFFER_SIZE: usize = 512;
const RETRY_DELAY_SECS: u64 = 3;
const SUBSCRIBE_PACKET_ID: u16 = 1;
const SUBACK_FAILURE: u8 = 0x80;

#[derive(Debug)]
#[expect(dead_code, reason = "fields are read through Debug when logging")]
enum SessionError {
    Connect(ConnectError),
    Tcp(embassy_net::tcp::Error),
    Codec(mqtt_codec::Error),
    Closed,
    Refused(u8),
    UnexpectedPacket,
    InvalidBrokerAddress,
}

impl From<ConnectError> for SessionError {
    fn from(e: ConnectError) -> Self {
        Self::Connect(e)
    }
}

impl From<embassy_net::tcp::Error> for SessionError {
    fn from(e: embassy_net::tcp::Error) -> Self {
        Self::Tcp(e)
    }
}

impl From<mqtt_codec::Error> for SessionError {
    fn from(e: mqtt_codec::Error) -> Self {
        Self::Codec(e)
    }
}

impl From<ReadExactError<embassy_net::tcp::Error>> for SessionError {
    fn from(e: ReadExactError<embassy_net::tcp::Error>) -> Self {
        match e {
            ReadExactError::UnexpectedEof => Self::Closed,
            ReadExactError::Other(e) => Self::Tcp(e),
        }
    }
}

async fn read_byte<R>(reader: &mut R) -> Result<u8, SessionError>
where
    R: Read<Error = embassy_net::tcp::Error>,
{
    let mut byte = [0];
    reader.read_exact(&mut byte).await?;
    Ok(byte[0])
}

/// 制御パケットを1つ読む。`frame`に入りきらない制御パケットは読み捨てて`Packet::Other`を返す。
async fn read_packet<'f, R>(reader: &mut R, frame: &'f mut [u8]) -> Result<Packet<'f>, SessionError>
where
    R: Read<Error = embassy_net::tcp::Error>,
{
    let header = read_byte(reader).await?;
    let mut encoded = [0; 4];
    let mut len = 0;
    let remaining_length = loop {
        let byte = read_byte(reader).await?;
        *encoded
            .get_mut(len)
            .ok_or(mqtt_codec::Error::MalformedRemainingLength)? = byte;
        len += 1;
        if let Some((value, _)) = mqtt_codec::decode_remaining_length(&encoded[..len])? {
            break value;
        }
    };

    if remaining_length > frame.len() {
        let mut left = remaining_length;
        while left > 0 {
            let chunk = left.min(frame.len());
            reader.read_exact(&mut frame[..chunk]).await?;
            left -= chunk;
        }
        warn!("dropped a {remaining_length}-byte packet");
        return Ok(Packet::Other { header });
    }

    let body = &mut frame[..remaining_length];
    reader.read_exact(body).await?;
    Ok(mqtt_codec::decode_packet(header, body)?)
}

async fn send<W>(
    writer: &mut W,
    buf: &mut [u8],
    encode: impl FnOnce(&mut [u8]) -> Result<usize, mqtt_codec::Error>,
) -> Result<(), SessionError>
where
    W: Write<Error = embassy_net::tcp::Error>,
{
    let n = encode(buf)?;
    writer.write_all(&buf[..n]).await?;
    Ok(())
}

async fn handshake(socket: &mut TcpSocket<'_>, buf: &mut [u8]) -> Result<(), SessionError> {
    let connect = Connect {
        client_id: CLIENT_ID,
        keep_alive: KEEP_ALIVE_SECS,
        clean_session: true,
        will: Some(Will {
            topic: STATUS_TOPIC,
            message: b"offline",
            qos: QoS::AtMostOnce,
            retain: true,
        }),
    };
    send(socket, buf, |b| mqtt_codec::encode_connect(b, &connect)).await?;

    match read_packet(socket, buf).await? {
        Packet::ConnAck { return_code: 0, .. } => {}
        Packet::ConnAck { return_code, .. } => return Err(SessionError::Refused(return_code)),
        _ => return Err(SessionError::UnexpectedPacket),
    }

    let online = Publish {
        topic: STATUS_TOPIC,
        payload: b"online",
        qos: QoS::AtMostOnce,
        retain: true,
        packet_id: 0,
    };
    send(socket, buf, |b| mqtt_codec::encode_publish(b, &online)).await?;
    send(socket, buf, |b| {
        mqtt_codec::encode_subscribe(b, SUBSCRIBE_PACKET_ID, SUBSCRIBE_FILTER, QoS::AtMostOnce)
    })
    .await
}

async fn receive_loop<R>(reader: &mut R) -> Result<(), SessionError>
where
    R: Read<Error = embassy_net::tcp::Error>,
{
    let mut frame = [0; PACKET_BUFFER_SIZE];
    let mut acked: u32 = 0;
    loop {
        match read_packet(reader, &mut frame).await? {
            Packet::Publish { topic, payload, .. } => {
                let payload = String::from_utf8_lossy(payload).into_owned();
                info!("received {topic}: {payload}");
                ui::notify(Event::Message {
                    topic: String::from(topic),
                    payload,
                });
            }
            Packet::PubAck { packet_id } => {
                acked = acked.wrapping_add(1);
                info!("PUBACK {packet_id}");
                ui::notify(Event::Acked(acked));
            }
            Packet::SubAck { return_code, .. } if return_code == SUBACK_FAILURE => {
                warn!("SUBSCRIBE {SUBSCRIBE_FILTER} was rejected");
            }
            Packet::ConnAck { .. } => return Err(SessionError::UnexpectedPacket),
            Packet::SubAck { .. } | Packet::PingResp | Packet::Other { .. } => {}
        }
    }
}

async fn send_loop<W>(writer: &mut W) -> Result<(), SessionError>
where
    W: Write<Error = embassy_net::tcp::Error>,
{
    let mut buf = [0; PACKET_BUFFER_SIZE];
    let mut packet_id: u16 = 1;
    let mut sent: u32 = 0;
    let ping_interval = Duration::from_secs(u64::from(KEEP_ALIVE_SECS / 2));
    loop {
        match select(TOUCHES.receive(), Timer::after(ping_interval)).await {
            Either::First((x, y)) => {
                let payload = format!("{x},{y}");
                let publish = Publish {
                    topic: TOUCH_TOPIC,
                    payload: payload.as_bytes(),
                    qos: QoS::AtLeastOnce,
                    retain: false,
                    packet_id,
                };
                send(writer, &mut buf, |b| {
                    mqtt_codec::encode_publish(b, &publish)
                })
                .await?;
                packet_id = packet_id.checked_add(1).unwrap_or(1);
                sent = sent.wrapping_add(1);
                ui::notify(Event::Sent(sent));
            }
            Either::Second(()) => send(writer, &mut buf, mqtt_codec::encode_pingreq).await?,
        }
    }
}

async fn session(stack: Stack<'static>, rx: &mut [u8], tx: &mut [u8]) -> Result<(), SessionError> {
    let broker: Ipv4Addr = BROKER_IP
        .parse()
        .map_err(|_| SessionError::InvalidBrokerAddress)?;
    let mut socket = TcpSocket::new(stack, rx, tx);
    socket.set_timeout(Some(Duration::from_secs(u64::from(KEEP_ALIVE_SECS) * 2)));
    socket.connect((broker, BROKER_PORT)).await?;

    let mut buf = [0; PACKET_BUFFER_SIZE];
    handshake(&mut socket, &mut buf).await?;
    info!("MQTT connected as {CLIENT_ID}");
    ui::notify(Event::Broker(Link::Up));

    let (mut reader, mut writer) = socket.split();
    match select(receive_loop(&mut reader), send_loop(&mut writer)).await {
        Either::First(result) | Either::Second(result) => result,
    }
}

/// ブローカーとの接続が切れたら再接続し続ける。
#[embassy_executor::task]
pub async fn mqtt_task(stack: Stack<'static>) {
    let mut rx = [0; SOCKET_BUFFER_SIZE];
    let mut tx = [0; SOCKET_BUFFER_SIZE];
    loop {
        stack.wait_config_up().await;
        ui::notify(Event::Broker(Link::Connecting));
        if let Err(e) = session(stack, &mut rx, &mut tx).await {
            warn!("MQTT session ended: {e:?}");
        }
        ui::notify(Event::Broker(Link::Down));
        Timer::after_secs(RETRY_DELAY_SECS).await;
    }
}
