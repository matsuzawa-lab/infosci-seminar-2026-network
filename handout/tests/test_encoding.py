"""Pythonの解答のエンコード関数を境界値で検証する。"""

from __future__ import annotations

import importlib.util
from typing import TYPE_CHECKING

import pytest

from conftest import HANDOUT

if TYPE_CHECKING:
    from types import ModuleType


@pytest.fixture(scope="module")
def solution() -> ModuleType:
    """handout/python/solution.pyをモジュールとして読み込む。"""
    spec = importlib.util.spec_from_file_location("solution", HANDOUT / "python" / "solution.py")
    assert spec is not None
    assert spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


@pytest.mark.parametrize(
    ("length", "expected"),
    [
        (0, "00"),
        (127, "7f"),
        (128, "8001"),
        (321, "c102"),
        (16_383, "ff7f"),
        (16_384, "808001"),
        (2_097_151, "ffff7f"),
        (2_097_152, "80808001"),
        (268_435_455, "ffffff7f"),
    ],
)
def test_encode_remaining_length(solution: ModuleType, length: int, expected: str) -> None:
    """MQTT 3.1.1仕様書の表2.4の境界値どおりにエンコードする。"""
    assert solution.encode_remaining_length(length) == bytes.fromhex(expected)


@pytest.mark.parametrize("length", [-1, 268_435_456])
def test_encode_remaining_length_out_of_range(solution: ModuleType, length: int) -> None:
    """範囲外の長さはValueErrorになる。"""
    with pytest.raises(ValueError, match="out of range"):
        solution.encode_remaining_length(length)


def test_encode_string(solution: ModuleType) -> None:
    """長さはUTF-8のバイト数で数える。"""
    assert solution.encode_string("MQTT") == bytes.fromhex("0004 4d515454")
    assert solution.encode_string("あ") == bytes.fromhex("0003 e38182")
