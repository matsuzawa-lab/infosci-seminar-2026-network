//! MQTT 3.1.1のCONNECTとPUBLISHをRawなTCPソケットで送るクライアント（解答例）。
//!
//! 使い方: `cargo run -- <host> <port> <client-id> <topic> <message>`

use std::env;
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::process::ExitCode;
use std::time::Duration;

const PACKET_CONNECT: u8 = 0x10;
const PACKET_CONNACK: u8 = 0x20;
const PACKET_PUBLISH: u8 = 0x30;
const PACKET_DISCONNECT: u8 = 0xE0;

const PROTOCOL_LEVEL: u8 = 0x04;
const CONNECT_FLAG_CLEAN_SESSION: u8 = 0x02;
const KEEP_ALIVE_SECONDS: u16 = 60;
const CONNACK_REMAINING_LENGTH: u8 = 0x02;

const REMAINING_LENGTH_BASE: usize = 128;
const CONTINUATION_BIT: u8 = 0x80;
const MAX_REMAINING_LENGTH: usize = 268_435_455;
const TIMEOUT: Duration = Duration::from_secs(10);

const EXIT_USAGE: u8 = 2;

fn invalid_input(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

/// Remaining Lengthを可変長整数（1〜4バイト）にエンコードする。
///
/// 下位7ビットずつ取り出し、続きがあるときは最上位ビットを1にする。
/// 例: 0 -> 00, 127 -> 7f, 128 -> 80 01, 321 -> c1 02
fn encode_remaining_length(mut length: usize) -> io::Result<Vec<u8>> {
    if length > MAX_REMAINING_LENGTH {
        return Err(invalid_input(format!(
            "remaining length out of range: {length}"
        )));
    }
    let mut out = Vec::with_capacity(4);
    loop {
        let mut byte = u8::try_from(length % REMAINING_LENGTH_BASE)
            .map_err(|e| invalid_input(e.to_string()))?;
        length /= REMAINING_LENGTH_BASE;
        if length > 0 {
            byte |= CONTINUATION_BIT;
        }
        out.push(byte);
        if length == 0 {
            return Ok(out);
        }
    }
}

/// 文字列の前に2バイト（ビッグエンディアン）の長さを付ける。
///
/// 例: "MQTT" -> 00 04 4d 51 54 54
fn encode_string(value: &str) -> io::Result<Vec<u8>> {
    let length = u16::try_from(value.len())
        .map_err(|_| invalid_input(format!("string too long: {} bytes", value.len())))?;
    let mut out = length.to_be_bytes().to_vec();
    out.extend_from_slice(value.as_bytes());
    Ok(out)
}

/// 固定ヘッダ（制御パケットの種類とRemaining Length）を付けて制御パケットにする。
fn build_packet(packet_type: u8, body: &[u8]) -> io::Result<Vec<u8>> {
    let mut packet = vec![packet_type];
    packet.extend(encode_remaining_length(body.len())?);
    packet.extend_from_slice(body);
    Ok(packet)
}

/// CONNECTの制御パケットを組み立てる。
fn build_connect(client_id: &str) -> io::Result<Vec<u8>> {
    let mut body = encode_string("MQTT")?;
    body.extend([PROTOCOL_LEVEL, CONNECT_FLAG_CLEAN_SESSION]);
    body.extend(KEEP_ALIVE_SECONDS.to_be_bytes());
    body.extend(encode_string(client_id)?);
    build_packet(PACKET_CONNECT, &body)
}

/// QoS 0のPUBLISHの制御パケットを組み立てる。
///
/// 可変ヘッダはトピック名（長さ付き文字列）だけで、ペイロードはメッセージのバイト列そのもの。
fn build_publish(topic: &str, message: &str) -> io::Result<Vec<u8>> {
    let mut body = encode_string(topic)?;
    body.extend_from_slice(message.as_bytes());
    build_packet(PACKET_PUBLISH, &body)
}

fn connect(host: &str, port: u16) -> io::Result<TcpStream> {
    let mut last_error = io::Error::new(io::ErrorKind::NotFound, "no address found");
    for addr in (host, port).to_socket_addrs()? {
        match TcpStream::connect_timeout(&addr, TIMEOUT) {
            Ok(stream) => return Ok(stream),
            Err(e) => last_error = e,
        }
    }
    Err(last_error)
}

fn publish(host: &str, port: u16, client_id: &str, topic: &str, message: &str) -> io::Result<()> {
    let mut stream = connect(host, port)?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;

    stream.write_all(&build_connect(client_id)?)?;

    let mut connack = [0_u8; 4];
    stream.read_exact(&mut connack)?;
    if connack[0] != PACKET_CONNACK || connack[1] != CONNACK_REMAINING_LENGTH {
        return Err(io::Error::other(format!(
            "unexpected response: {connack:02x?}"
        )));
    }
    if connack[3] != 0 {
        return Err(io::Error::new(
            io::ErrorKind::ConnectionRefused,
            format!("connection refused by broker: return code {}", connack[3]),
        ));
    }

    stream.write_all(&build_publish(topic, message)?)?;
    stream.write_all(&[PACKET_DISCONNECT, 0x00])?;
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let [_, host, port, client_id, topic, message] = args.as_slice() else {
        let program = args.first().map_or("mqtt-client", String::as_str);
        eprintln!("usage: {program} <host> <port> <client-id> <topic> <message>");
        return ExitCode::from(EXIT_USAGE);
    };

    let result = port
        .parse::<u16>()
        .map_err(|e| invalid_input(format!("invalid port: {e}")))
        .and_then(|port| publish(host, port, client_id, topic, message));
    match result {
        Ok(()) => {
            println!("published to {topic}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remaining_length_boundaries() {
        let cases: [(usize, &[u8]); 9] = [
            (0, &[0x00]),
            (127, &[0x7F]),
            (128, &[0x80, 0x01]),
            (321, &[0xC1, 0x02]),
            (16_383, &[0xFF, 0x7F]),
            (16_384, &[0x80, 0x80, 0x01]),
            (2_097_151, &[0xFF, 0xFF, 0x7F]),
            (2_097_152, &[0x80, 0x80, 0x80, 0x01]),
            (268_435_455, &[0xFF, 0xFF, 0xFF, 0x7F]),
        ];
        for (length, expected) in cases {
            assert_eq!(
                encode_remaining_length(length).unwrap(),
                expected,
                "{length}"
            );
        }
    }

    #[test]
    fn remaining_length_out_of_range() {
        assert!(encode_remaining_length(268_435_456).is_err());
    }

    #[test]
    fn string_length_is_utf8_bytes() {
        assert_eq!(encode_string("あ").unwrap(), [0x00, 0x03, 0xE3, 0x81, 0x82]);
    }
}
