"""各言語のクライアントをビルドし、実行コマンドを返すフィクスチャ。"""

from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

import pytest

HANDOUT = Path(__file__).resolve().parent
LANGS = ("python", "c", "go", "rust")
EXE_SUFFIX = ".exe" if sys.platform == "win32" else ""


def pytest_addoption(parser: pytest.Parser) -> None:
    """--langでテスト対象の言語を選ぶ。"""
    parser.addoption("--lang", choices=LANGS, default="python")


@pytest.fixture(scope="session")
def lang(request: pytest.FixtureRequest) -> str:
    """テスト対象の言語。"""
    return str(request.config.getoption("--lang"))


def build_c(source: Path, out_dir: Path) -> Path:
    """Cのソースを警告をエラー扱いにしてビルドする。"""
    default_cc = "clang" if sys.platform == "win32" else "cc"
    out = out_dir / f"{source.stem}{EXE_SUFFIX}"
    cmd = [
        os.environ.get("CC", default_cc),
        "-std=c11",
        "-Wall",
        "-Wextra",
        "-Wpedantic",
        "-Wconversion",
        "-Wshadow",
        "-Werror",
        "-o",
        str(out),
        str(source),
    ]
    if sys.platform == "win32":
        cmd.append("-lws2_32")
    subprocess.run(cmd, check=True)
    return out


def build_go(out_dir: Path) -> Path:
    """Goの解答をビルドする。"""
    out = out_dir / f"client{EXE_SUFFIX}"
    subprocess.run(["go", "build", "-o", str(out), "."], cwd=HANDOUT / "go", check=True)
    return out


def build_rust() -> Path:
    """Rustの解答をビルドする。"""
    manifest = HANDOUT / "rust" / "Cargo.toml"
    subprocess.run(
        ["cargo", "build", "--release", "--locked", "--manifest-path", str(manifest)],
        check=True,
    )
    return HANDOUT / "rust" / "target" / "release" / f"mqtt-client{EXE_SUFFIX}"


@pytest.fixture(scope="session")
def client_command(lang: str, tmp_path_factory: pytest.TempPathFactory) -> list[str]:
    """解答のクライアントを実行するコマンド。"""
    out_dir = tmp_path_factory.mktemp("build")
    if lang == "python":
        return [sys.executable, str(HANDOUT / "python" / "solution.py")]
    if lang == "c":
        return [str(build_c(HANDOUT / "c" / "solution.c", out_dir))]
    if lang == "go":
        return [str(build_go(out_dir))]
    return [str(build_rust())]
