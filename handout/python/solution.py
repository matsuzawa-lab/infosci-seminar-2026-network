"""MQTT 3.1.1のCONNECTとPUBLISHをRawなTCPソケットで送るクライアント（解答例）。

使い方: python solution.py <host> <port> <client-id> <topic> <message>
"""

from __future__ import annotations

import socket
import sys

PACKET_CONNECT = 0x10
PACKET_CONNACK = 0x20
PACKET_PUBLISH = 0x30
PACKET_DISCONNECT = 0xE0

PROTOCOL_LEVEL = 0x04
CONNECT_FLAG_CLEAN_SESSION = 0x02
KEEP_ALIVE_SECONDS = 60
CONNACK_LENGTH = 4
CONNACK_REMAINING_LENGTH = 0x02

MAX_REMAINING_LENGTH = 268_435_455
MAX_STRING_LENGTH = 0xFFFF
TIMEOUT_SECONDS = 10

EXIT_USAGE = 2
ARGC = 6


def encode_remaining_length(length: int) -> bytes:
    """Remaining Lengthを可変長整数（1〜4バイト）にエンコードする。

    下位7ビットずつ取り出し、続きがあるときは最上位ビットを1にする。
    例: 0 -> 00, 127 -> 7f, 128 -> 80 01, 321 -> c1 02
    """
    if not 0 <= length <= MAX_REMAINING_LENGTH:
        msg = f"remaining length out of range: {length}"
        raise ValueError(msg)
    out = bytearray()
    while True:
        byte = length % 128
        length //= 128
        if length > 0:
            byte |= 0x80
        out.append(byte)
        if length == 0:
            return bytes(out)


def encode_string(value: str) -> bytes:
    """文字列をUTF-8にし、先頭に2バイト（ビッグエンディアン）の長さを付ける。

    例: "MQTT" -> 00 04 4d 51 54 54
    """
    data = value.encode()
    if len(data) > MAX_STRING_LENGTH:
        msg = f"string too long: {len(data)} bytes"
        raise ValueError(msg)
    return len(data).to_bytes(2, "big") + data


def build_packet(packet_type: int, body: bytes) -> bytes:
    """固定ヘッダ（制御パケットの種類とRemaining Length）を付けて制御パケットにする。"""
    return bytes([packet_type]) + encode_remaining_length(len(body)) + body


def build_connect(client_id: str) -> bytes:
    """CONNECTの制御パケットを組み立てる。"""
    variable_header = (
        encode_string("MQTT")
        + bytes([PROTOCOL_LEVEL, CONNECT_FLAG_CLEAN_SESSION])
        + KEEP_ALIVE_SECONDS.to_bytes(2, "big")
    )
    payload = encode_string(client_id)
    return build_packet(PACKET_CONNECT, variable_header + payload)


def build_publish(topic: str, message: str) -> bytes:
    """QoS 0のPUBLISHの制御パケットを組み立てる。

    可変ヘッダはトピック名（長さ付き文字列）だけで、ペイロードはメッセージのバイト列そのもの。
    """
    return build_packet(PACKET_PUBLISH, encode_string(topic) + message.encode())


def build_disconnect() -> bytes:
    """DISCONNECTの制御パケットを組み立てる。"""
    return build_packet(PACKET_DISCONNECT, b"")


def recv_exact(sock: socket.socket, size: int) -> bytes:
    """指定したバイト数がそろうまで受信を繰り返す。"""
    buf = bytearray()
    while len(buf) < size:
        chunk = sock.recv(size - len(buf))
        if not chunk:
            msg = "connection closed by broker"
            raise ConnectionError(msg)
        buf += chunk
    return bytes(buf)


def publish(host: str, port: int, client_id: str, topic: str, message: str) -> None:
    """ブローカーに接続し、メッセージを1件publishして切断する。"""
    with socket.create_connection((host, port), timeout=TIMEOUT_SECONDS) as sock:
        sock.sendall(build_connect(client_id))

        connack = recv_exact(sock, CONNACK_LENGTH)
        if connack[0] != PACKET_CONNACK or connack[1] != CONNACK_REMAINING_LENGTH:
            msg = f"unexpected response: {connack.hex(' ')}"
            raise ConnectionError(msg)
        if connack[3] != 0:
            msg = f"connection refused by broker: return code {connack[3]}"
            raise ConnectionError(msg)

        sock.sendall(build_publish(topic, message))
        sock.sendall(build_disconnect())


def main(argv: list[str]) -> int:
    """エントリーポイント。"""
    if len(argv) != ARGC:
        print(f"usage: {argv[0]} <host> <port> <client-id> <topic> <message>", file=sys.stderr)
        return EXIT_USAGE
    _, host, port, client_id, topic, message = argv
    try:
        publish(host, int(port), client_id, topic, message)
    except (OSError, ValueError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    print(f"published to {topic}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
