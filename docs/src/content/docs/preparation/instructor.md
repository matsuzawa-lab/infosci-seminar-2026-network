---
title: 事前準備（講師）
description: 機材、Wi-Fiルーター、ブローカー、CoreS3の書き込みの準備
sidebar:
  order: 2
---

講師が前日までに済ませておく準備をまとめます。

## 機材

| 機材 | 数 | 用途 |
| --- | --- | --- |
| Wi-Fiルーター（TP-Link） | 1 | 教室のネットワーク |
| Mac | 1 | [ブローカー](glossary:ブローカー)、CoreS3への書き込み、プロジェクタ |
| M5Stack CoreS3 | 9 | ID 01〜06、08〜10 |
| USBハブとUSB-Cケーブル | 1式 | CoreS3への書き込みと給電 |
| LANケーブル | 1 | ルーターとMacの有線接続 |

ID 07の個体は、ハードウェアの不良でWi-Fiの認証が通らないため使いません。

## Wi-Fiルーターの設定

1. 2.4GHzの[SSID](glossary:SSID)を有効にします。CoreS3は5GHzに対応していません
2. 認証方式はWPA2-PSK（AES）にします
3. 端末どうしの通信を禁止する設定（[APアイソレーション](glossary:APアイソレーション)）は無効にします
4. [DHCP](glossary:DHCP)で、MacのMACアドレスに`192.168.50.2`を予約します

ブローカーのアドレスは[ファームウェア](glossary:ファームウェア)に埋め込むので、Macのアドレスが変わるとCoreS3がつながらなくなります。

## Macの準備

### ツールチェーン

リポジトリのルートで次のコマンドを実行します。
`bin/mise`がmise本体をダウンロードして、必要なツールを入れます。

```sh
./bin/mise install
./bin/mise run setup
```

ファームウェアのビルドにはespのツールチェーンが必要です。

```sh
cd firmware
mise run firmware:toolchain
```

### ブローカー

mosquittoはHomebrewで入れます。

```sh
brew install mosquitto
```

起動は次のコマンドで行います。
初回はmacOSのファイアウォールの許可を求められるので、許可してください。

```sh
mise run broker
```

設定は`infra/rpi/workshop.conf`を使います。
すべてのインターフェースの1883番ポートで待ち受け、匿名の接続を受け付けます。

## CoreS3への書き込み

### 設定ファイル

ルートの`.env.example`を`.env`にコピーし、値を書き換えます。
`.env`はGitの管理外です。

```sh
WIFI_SSID=当日のSSID
WIFI_PASSWORD=当日のパスワード
BROKER_IP=192.168.50.2
```

### 書き込み

CoreS3をUSBでつなぎ、IDとポートを指定して書き込みます。

```sh
cd firmware
mise run firmware:flash 03 --port /dev/cu.usbmodem111301
```

ポートは`ls /dev/cu.usbmodem*`で確認します。
書き込んだら、本体にIDのシールを貼っておきます。

## 前日の動作確認

1. ブローカーを起動します
2. 全台の電源を入れ、画面のWi-FiとMQTTの行が緑になることを確認します
3. 全台の状態が[retain](glossary:retain)で保持されていることを確認します

   ```sh
   mosquitto_sub -h 127.0.0.1 -t 'ws/+/status' -v -W 3
   ```

4. 各IDにメッセージを送り、画面に表示されることを確認します

   ```sh
   mosquitto_pub -h 127.0.0.1 -t ws/03/hello -m hello
   ```

5. 画面をタッチし、`touch sent`と`acked`が増えることを確認します
6. 1台の電源を切り、30〜45秒ほどで`ws/<id>/status`が`offline`になることを確認します

## プロジェクタに映す画面

全員の通信をまとめて見せたいときは、MacのWiresharkで有線のインターフェースをキャプチャします。
[表示フィルタ](glossary:表示フィルタ)は`mqtt`です。
