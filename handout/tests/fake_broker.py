"""テスト用の最小限のMQTTブローカー。1接続だけ受け付け、届いた制御パケットを記録する。"""

from __future__ import annotations

import socket
import threading
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from types import TracebackType

PACKET_CONNECT = 0x10
PACKET_DISCONNECT = 0xE0
CONNACK_HEADER = bytes([0x20, 0x02, 0x00])
MAX_REMAINING_LENGTH_BYTES = 4
TIMEOUT_SECONDS = 10


class FakeBroker:
    """CONNECTにCONNACKを返し、DISCONNECTか切断まで受信した制御パケットを記録する。"""

    def __init__(self, return_code: int = 0) -> None:
        """127.0.0.1の空いているポートで待ち受ける。"""
        self._server = socket.create_server(("127.0.0.1", 0))
        self._server.settimeout(TIMEOUT_SECONDS)
        self.port: int = self._server.getsockname()[1]
        self.packets: list[bytes] = []
        self._return_code = return_code
        self._error: BaseException | None = None
        self._thread = threading.Thread(target=self._serve, daemon=True)

    def __enter__(self) -> FakeBroker:
        """受信スレッドを開始する。"""
        self._thread.start()
        return self

    def __exit__(
        self,
        exc_type: type[BaseException] | None,
        exc: BaseException | None,
        tb: TracebackType | None,
    ) -> None:
        """受信スレッドの終了を待ち、スレッド内の例外を再送出する。"""
        self.wait()
        self._server.close()

    def wait(self) -> None:
        """クライアントとのやりとりが終わるまで待つ。"""
        self._thread.join(timeout=TIMEOUT_SECONDS)
        if self._thread.is_alive():
            msg = "fake broker did not finish in time"
            raise TimeoutError(msg)
        if self._error is not None:
            raise self._error

    def _serve(self) -> None:
        try:
            conn, _ = self._server.accept()
            with conn:
                conn.settimeout(TIMEOUT_SECONDS)
                while (packet := _read_packet(conn)) is not None:
                    self.packets.append(packet)
                    if packet[0] == PACKET_CONNECT:
                        conn.sendall(CONNACK_HEADER + bytes([self._return_code]))
                    elif packet[0] == PACKET_DISCONNECT:
                        break
        except BaseException as e:  # noqa: BLE001
            self._error = e


def _recv_exact(conn: socket.socket, size: int) -> bytes | None:
    buf = bytearray()
    while len(buf) < size:
        try:
            chunk = conn.recv(size - len(buf))
        except ConnectionResetError:
            return None
        if not chunk:
            return None
        buf += chunk
    return bytes(buf)


def _read_packet(conn: socket.socket) -> bytes | None:
    header = _recv_exact(conn, 1)
    if header is None:
        return None
    length_bytes = bytearray()
    length = 0
    multiplier = 1
    while True:
        byte = _recv_exact(conn, 1)
        if byte is None:
            msg = "connection closed in the middle of remaining length"
            raise ConnectionError(msg)
        length_bytes += byte
        length += (byte[0] & 0x7F) * multiplier
        if byte[0] & 0x80 == 0:
            break
        if len(length_bytes) == MAX_REMAINING_LENGTH_BYTES:
            msg = "malformed remaining length"
            raise ValueError(msg)
        multiplier *= 128
    body = _recv_exact(conn, length) if length > 0 else b""
    if body is None:
        msg = "connection closed in the middle of a packet"
        raise ConnectionError(msg)
    return header + bytes(length_bytes) + body
