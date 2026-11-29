---
title: 事前準備（受講者）
description: ハンズオンの前に受講者のPCへ入れておくもの
sidebar:
  order: 1
---

当日は時間が限られているので、次の準備を事前に済ませてください。
所要時間は30分ほどです。

## 必須のもの

### Python 3.10以上

課題のクライアントはPythonの標準ライブラリだけで動きます。
次のコマンドでバージョンを確認してください。

```sh
python3 --version
```

Windowsでは`python --version`で確認します。

### Wireshark

TCPの上を流れるMQTTの[制御パケット](glossary:制御パケット)を観察するために使います。
[公式サイト](https://www.wireshark.org/download.html)から入手してください。

- macOSでは、インストーラに含まれる「ChmodBPF」も入れてください。管理者権限なしでキャプチャできるようになります
- Windowsでは、インストールの途中で表示される「Npcap」も入れてください

インストールしたら、Wi-Fiのインターフェースでキャプチャを開始できることを確認します。

### mosquittoのクライアント

`mosquitto_pub`と`mosquitto_sub`を使って、[QoS](glossary:QoS)や[Will](glossary:Will)の動きを確かめます。

| OS | インストール方法 |
| --- | --- |
| macOS | `brew install mosquitto` |
| Ubuntu、Debian | `sudo apt install mosquitto-clients` |
| Windows | [公式サイト](https://mosquitto.org/download/)のインストーラ |

次のコマンドでヘルプが表示されればインストールできています。

```sh
mosquitto_pub --help
```

### 課題のファイル

リポジトリをクローンするか、ZIPでダウンロードしてください。

```sh
git clone https://github.com/matsuzawa-lab/infosci-seminar-2026-network.git
```

課題で使うのは`handout/`の中のファイルです。

## 任意のもの

課題はPythonとCで用意しています。
GoやRustで書きたい人は、それぞれのツールチェーンも入れておいてください。

| 言語 | 必要なもの |
| --- | --- |
| C | Cコンパイラ（macOSはXcode Command Line Tools、WindowsはWSLを推奨） |
| Go | Go 1.27以上 |
| Rust | Rustのstable版（rustupで入れる） |

## 当日にお知らせすること

Wi-Fiの[SSID](glossary:SSID)とパスワード、[ブローカー](glossary:ブローカー)のアドレスは当日に伝えます。
受け取ったCoreS3の画面に表示される番号（`#03`など）が、あなたのIDになります。
