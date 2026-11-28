//! エンコードとデコードを既知のバイト列で検証する。

use mqtt_codec::{
    Connect, Error, Packet, Publish, QoS, Will, decode_packet, decode_remaining_length,
    encode_connect, encode_disconnect, encode_pingreq, encode_puback, encode_publish,
    encode_remaining_length, encode_subscribe,
};

fn hex(s: &str) -> Vec<u8> {
    let digits: Vec<u8> = s.bytes().filter(u8::is_ascii_hexdigit).collect();
    digits
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn encode(f: impl FnOnce(&mut [u8]) -> Result<usize, Error>) -> Vec<u8> {
    let mut buf = [0; 256];
    let n = f(&mut buf).unwrap();
    buf[..n].to_vec()
}

#[test]
fn remaining_length_round_trip() {
    let cases: [(usize, &str); 9] = [
        (0, "00"),
        (127, "7f"),
        (128, "8001"),
        (321, "c102"),
        (16_383, "ff7f"),
        (16_384, "808001"),
        (2_097_151, "ffff7f"),
        (2_097_152, "80808001"),
        (268_435_455, "ffffff7f"),
    ];
    for (length, expected) in cases {
        let mut out = [0; 4];
        let n = encode_remaining_length(length, &mut out).unwrap();
        assert_eq!(out[..n], hex(expected), "{length}");
        assert_eq!(decode_remaining_length(&out[..n]), Ok(Some((length, n))));
    }
}

#[test]
fn remaining_length_errors() {
    let mut out = [0; 4];
    assert_eq!(
        encode_remaining_length(268_435_456, &mut out),
        Err(Error::RemainingLengthTooLarge)
    );
    assert_eq!(decode_remaining_length(&hex("80")), Ok(None));
    assert_eq!(
        decode_remaining_length(&hex("ffffffff")),
        Err(Error::MalformedRemainingLength)
    );
    assert_eq!(
        decode_remaining_length(&hex("ffffffff01")),
        Err(Error::MalformedRemainingLength)
    );
}

#[test]
fn connect_matches_handout() {
    let connect = Connect {
        client_id: "ws-03",
        keep_alive: 60,
        clean_session: true,
        will: None,
    };
    assert_eq!(
        encode(|buf| encode_connect(buf, &connect)),
        hex("10 11 0004 4d515454 04 02 003c 0005 77732d3033")
    );
}

#[test]
fn connect_with_will() {
    let connect = Connect {
        client_id: "ws-03",
        keep_alive: 60,
        clean_session: true,
        will: Some(Will {
            topic: "ws/03/status",
            message: b"offline",
            qos: QoS::AtMostOnce,
            retain: true,
        }),
    };
    assert_eq!(
        encode(|buf| encode_connect(buf, &connect)),
        hex("10 28 0004 4d515454 04 26 003c 0005 77732d3033
             000c 77732f30332f737461747573 0007 6f66666c696e65")
    );
}

#[test]
fn publish_qos0_matches_handout() {
    let publish = Publish {
        topic: "ws/03/hello",
        payload: b"hi",
        qos: QoS::AtMostOnce,
        retain: false,
        packet_id: 0,
    };
    assert_eq!(
        encode(|buf| encode_publish(buf, &publish)),
        hex("30 0f 000b 77732f30332f68656c6c6f 6869")
    );
}

#[test]
fn publish_qos1_has_packet_id() {
    let publish = Publish {
        topic: "ws/03/touch",
        payload: b"10,20",
        qos: QoS::AtLeastOnce,
        retain: false,
        packet_id: 1,
    };
    assert_eq!(
        encode(|buf| encode_publish(buf, &publish)),
        hex("32 14 000b 77732f30332f746f756368 0001 31302c3230")
    );
}

#[test]
fn publish_retain_sets_flag() {
    let publish = Publish {
        topic: "ws/03/status",
        payload: b"online",
        qos: QoS::AtMostOnce,
        retain: true,
        packet_id: 0,
    };
    assert_eq!(
        encode(|buf| encode_publish(buf, &publish)),
        hex("31 14 000c 77732f30332f737461747573 6f6e6c696e65")
    );
}

#[test]
fn control_packets() {
    assert_eq!(
        encode(|buf| encode_subscribe(buf, 1, "ws/03/#", QoS::AtMostOnce)),
        hex("82 0c 0001 0007 77732f30332f23 00")
    );
    assert_eq!(encode(|buf| encode_puback(buf, 0x1234)), hex("40 02 1234"));
    assert_eq!(encode(encode_pingreq), hex("c0 00"));
    assert_eq!(encode(encode_disconnect), hex("e0 00"));
}

#[test]
fn buffer_too_small() {
    let mut buf = [0; 4];
    let publish = Publish {
        topic: "ws/03/hello",
        payload: b"hi",
        qos: QoS::AtMostOnce,
        retain: false,
        packet_id: 0,
    };
    assert_eq!(
        encode_publish(&mut buf, &publish),
        Err(Error::BufferTooSmall)
    );
}

#[test]
fn decode_control_packets() {
    assert_eq!(
        decode_packet(0x20, &hex("00 05")),
        Ok(Packet::ConnAck {
            session_present: false,
            return_code: 5
        })
    );
    assert_eq!(
        decode_packet(0x90, &hex("0001 00")),
        Ok(Packet::SubAck {
            packet_id: 1,
            return_code: 0
        })
    );
    assert_eq!(
        decode_packet(0x40, &hex("0007")),
        Ok(Packet::PubAck { packet_id: 7 })
    );
    assert_eq!(decode_packet(0xD0, &[]), Ok(Packet::PingResp));
    assert_eq!(
        decode_packet(0xB0, &hex("0001")),
        Ok(Packet::Other { header: 0xB0 })
    );
}

#[test]
fn decode_publish() {
    let body = hex("000b 77732f30332f68656c6c6f 6869");
    assert_eq!(
        decode_packet(0x31, &body),
        Ok(Packet::Publish {
            topic: "ws/03/hello",
            payload: b"hi",
            qos: 0,
            retain: true,
            packet_id: None,
        })
    );
    let body = hex("000b 77732f30332f746f756368 0001 31302c3230");
    assert_eq!(
        decode_packet(0x32, &body),
        Ok(Packet::Publish {
            topic: "ws/03/touch",
            payload: b"10,20",
            qos: 1,
            retain: false,
            packet_id: Some(1),
        })
    );
}

#[test]
fn decode_malformed() {
    assert_eq!(decode_packet(0x20, &hex("00")), Err(Error::MalformedPacket));
    assert_eq!(
        decode_packet(0x30, &hex("0005 6869")),
        Err(Error::MalformedPacket)
    );
    assert_eq!(
        decode_packet(0x30, &hex("0002 ff fe")),
        Err(Error::InvalidUtf8)
    );
    assert_eq!(decode_packet(0xD0, &hex("00")), Err(Error::MalformedPacket));
}
