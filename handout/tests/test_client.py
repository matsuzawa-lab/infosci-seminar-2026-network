"""解答のクライアントが送るバイト列を偽ブローカーで検証する。"""

from __future__ import annotations

import subprocess
from typing import TYPE_CHECKING

import pytest

from conftest import HANDOUT, build_c
from fake_broker import FakeBroker

if TYPE_CHECKING:
    from pathlib import Path

CLIENT_ID = "pc-03"
TOPIC = "ws/03/hello"
EXPECTED_CONNECT = bytes.fromhex("10 11 0004 4d515454 04 02 003c 0005 70632d3033")
EXPECTED_PUBLISH = bytes.fromhex("30 0f 000b 77732f30332f68656c6c6f 6869")
EXPECTED_DISCONNECT = bytes.fromhex("e0 00")
CONNACK_NOT_AUTHORIZED = 5
EXIT_USAGE = 2


def run_client(command: list[str], *args: str) -> subprocess.CompletedProcess[str]:
    """クライアントを実行して終了を待つ。"""
    return subprocess.run(
        [*command, *args],
        capture_output=True,
        text=True,
        timeout=30,
        check=False,
    )


def test_publish(client_command: list[str]) -> None:
    """CONNECT、PUBLISH、DISCONNECTの順に正しいバイト列を送る。"""
    with FakeBroker() as broker:
        result = run_client(client_command, "127.0.0.1", str(broker.port), CLIENT_ID, TOPIC, "hi")
    assert result.returncode == 0, result.stderr
    assert broker.packets == [EXPECTED_CONNECT, EXPECTED_PUBLISH, EXPECTED_DISCONNECT]


def test_publish_long_message(client_command: list[str]) -> None:
    """128バイト以上の制御パケットではRemaining Lengthが2バイトになる。"""
    message = "x" * 200
    with FakeBroker() as broker:
        result = run_client(
            client_command, "127.0.0.1", str(broker.port), CLIENT_ID, TOPIC, message
        )
    assert result.returncode == 0, result.stderr
    publish = broker.packets[1]
    assert publish[:3] == bytes([0x30, 0xD5, 0x01])
    assert publish[3:] == b"\x00\x0b" + TOPIC.encode() + message.encode()


def test_connection_refused(client_command: list[str]) -> None:
    """CONNACKで拒否されたらPUBLISHせずにエラー終了する。"""
    with FakeBroker(return_code=CONNACK_NOT_AUTHORIZED) as broker:
        result = run_client(client_command, "127.0.0.1", str(broker.port), CLIENT_ID, TOPIC, "hi")
    assert result.returncode != 0
    assert broker.packets == [EXPECTED_CONNECT]


def test_usage(client_command: list[str]) -> None:
    """引数が足りないときは使い方を表示して終了コード2で終わる。"""
    result = run_client(client_command)
    assert result.returncode == EXIT_USAGE
    assert "usage" in result.stderr


def test_c_template_compiles(lang: str, tmp_path: Path) -> None:
    """Cの穴埋め課題が警告なしでコンパイルできる。"""
    if lang != "c":
        pytest.skip("C only")
    build_c(HANDOUT / "c" / "template.c", tmp_path)
