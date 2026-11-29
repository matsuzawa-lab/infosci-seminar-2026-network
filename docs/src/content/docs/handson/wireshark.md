---
title: Wiresharkで観察する
description: QoSごとのハンドシェイクと、Willメッセージが届くまでを観察する
sidebar:
  order: 5
---

このページでは、Wi-Fiのキャプチャで、自分のPCと[ブローカー](glossary:ブローカー)の間のMQTTの通信を観察します。
CoreS3とブローカーの間の通信は、講師のMacのWiresharkをプロジェクタに映して見せます。

## キャプチャの準備

1. WiresharkでWi-Fiのインターフェースを選びます。Macでは`Wi-Fi: en0`、Windowsでは`Wi-Fi`という名前です
2. [キャプチャフィルタ](glossary:キャプチャフィルタ)に`tcp port 1883`を指定して開始します
3. [表示フィルタ](glossary:表示フィルタ)に`mqtt`を指定します

![Wiresharkの起動画面。上にキャプチャフィルタの入力欄、下にインターフェースの一覧がある](../../../assets/wireshark/start.png)

起動画面の上の入力欄がキャプチャフィルタ、下がインターフェースの一覧です。
インターフェース名の右にある波形は、そのインターフェースの通信量を表しています。
この画面では講師のMacの有線（`en5`）を選んでいますが、受講者は`Wi-Fi: en0`を選んでください。

## Wiresharkの画面の読み方

Wiresharkの画面は、3つの部分に分かれています。

| 部分 | 内容 |
| --- | --- |
| パケット一覧 | キャプチャしたパケットが1行ずつ並ぶ |
| パケット詳細 | 選んだパケットを、層ごとに折りたたんで表示する |
| バイト列 | 選んだパケットの生のバイト列を[16進数](glossary:16進数)で表示する |

パケット詳細では、下の層から順に次のように並びます。

```text
Frame
Ethernet II
Internet Protocol Version 4
Transmission Control Protocol
MQ Telemetry Transport Protocol
```

![Wiresharkでキャプチャしている画面。上にパケット一覧、左下にパケット詳細、右下にバイト列がある](../../../assets/wireshark/main.png)

この画面では、上がパケット一覧、左下がパケット詳細、右下がバイト列です。配置は設定によって変わります。
講師のMacでCoreS3の通信をキャプチャしたもので、表示フィルタに`mqtt`を指定しているので、MQTTのパケットだけが並んでいます。
パケット詳細ではMQTTの行を開いていて、Ping Requestの種類（Message Type）と長さ（Msg Len）が見えます。
キャプチャを始める前に接続していたため、WiresharkはCONNECTが見つからないという注意を出していますが、問題ありません。
パケット一覧の行をダブルクリックすると、そのパケットを別のウィンドウで開けます。

MQTTの行を開くと、[制御パケット](glossary:制御パケット)の種類や[トピック](glossary:トピック)、メッセージが表示されます。
パケット詳細で項目を選ぶと、バイト列の対応する部分が強調されます。
課題で組み立てたバイト列と見比べてみてください。

## 接続から切断まで

表示フィルタを`tcp.port == 1883`に変えて、`mosquitto_pub`を1回実行したときの流れを見てみましょう。

```mermaid
sequenceDiagram
  participant pc as 受講者のPC
  participant broker as ブローカー
  pc->>broker: SYN
  broker->>pc: SYN, ACK
  pc->>broker: ACK
  pc->>broker: CONNECT
  broker->>pc: CONNACK
  pc->>broker: PUBLISH
  pc->>broker: DISCONNECT
  pc->>broker: FIN
  broker->>pc: FIN, ACK
  pc->>broker: ACK
```

MQTTの制御パケットは、TCPの[3ウェイハンドシェイク](glossary:3ウェイハンドシェイク)が終わってから流れ始めます。
MQTTのやりとりの間にも、TCPのACKだけのセグメントが混ざります。
1つのTCPセグメントに、複数の制御パケットがまとめて入ることもあります。

## QoSによる違い

[QoS](glossary:QoS)を変えて同じメッセージを送り、やりとりされる制御パケットを比べます。

```sh
mosquitto_pub -h 192.168.50.2 -t ws/03/hello -m qos0 -q 0
mosquitto_pub -h 192.168.50.2 -t ws/03/hello -m qos1 -q 1
```

![QoS 0とQoS 1で送ったときのパケット一覧。QoS 1ではPublish Ackの行が増えている](../../../assets/wireshark/qos-list.png)

この画面では、No.5〜11がQoS 0、No.19〜25がQoS 1で送ったときのやりとりです。
QoS 1では、`Publish Message (id=1)`のあとに`Publish Ack (id=1)`が返っています。
どちらも、`mosquitto_pub`は1回ごとに接続し、送り終わると切断しています。
講師のMacから自分自身に送ったため、送信元と宛先がどちらも`192.168.50.2`になっています。

```mermaid
sequenceDiagram
  participant pc as 受講者のPC
  participant broker as ブローカー
  Note over pc,broker: QoS 0
  pc->>broker: PUBLISH
  Note over pc,broker: QoS 1
  pc->>broker: PUBLISH（パケットID）
  broker->>pc: PUBACK（パケットID）
  Note over pc,broker: QoS 2
  pc->>broker: PUBLISH（パケットID）
  broker->>pc: PUBREC
  pc->>broker: PUBREL
  broker->>pc: PUBCOMP
```

PUBLISHの固定ヘッダの1バイト目を見てください。
QoS 0では`30`、QoS 1では`32`になっています。

![QoS 0のPUBLISHを開いた画面。Header Flagsが0x30で、バイト列の30 11 00 0bから始まる部分が強調されている](../../../assets/wireshark/publish-qos0.png)

QoS 0のPUBLISHを開くと、Header Flagsの`0x30`から、制御パケットの種類（Publish Message）とQoS Level（0）が読み取れます。
`Msg Len: 17`がRemaining Lengthで、トピックの長さ欄2バイト、トピック名11バイト、メッセージ`qos0`の4バイトを足した値です。
右のバイト列では、MQTTの部分`30 11 00 0b 77 73 ...`が強調されています。
QoS 1以上では、可変ヘッダに[パケットID](glossary:パケットID)が加わります。

### QoSごとの保証

| QoS | 保証 | 仕組み |
| --- | --- | --- |
| 0 | 高々1回。届かないことがある | 送りっぱなし |
| 1 | 少なくとも1回。重複して届くことがある | 受け取った側がPUBACKを返す。確認が取れないまま接続が切れたら、つなぎ直したあとにDUPフラグを立てて送り直す |
| 2 | ちょうど1回 | 4回のやりとりで、重複なく1回だけ受け渡したことを確認する |

MQTT 3.1.1で送り直しが必須になるのは、[Clean Session](glossary:Clean%20Session)を0にして接続し、前の接続の状態を引き継いでつなぎ直したときです。
QoS 1で重複が起きるのは、PUBACKだけが失われた場合です。
受け取った側はメッセージを受け取っていても、送った側はPUBACKを受け取っていないので送り直します。
QoS 2はこの重複を防げますが、やりとりが増えるぶん遅くなります。
どのQoSでも、保証するのは相手に受け渡したことまでです。受け取ったアプリケーションが処理を終えたことまでは保証しません。

QoSは、送る側とブローカーの間、ブローカーと受け取る側の間で別々に決まります。
PCが受け取るPUBACKは、ブローカーがメッセージを引き受けたことを示すだけです。CoreS3に届いたことまでは示しません。
受け取る側に届くときのQoSは、publishしたときのQoSとsubscribeしたときのQoSの低いほうです。
CoreS3は`ws/<id>/#`をQoS 0でsubscribeしているので、QoS 1で送ってもCoreS3にはQoS 0で届きます。

### 考えてみよう

TCPは、届かなかったセグメントを再送して、順序どおりに届けてくれます。
それでもMQTTにQoS 1が用意されているのはなぜでしょうか。
ヒントは、TCPの接続そのものが切れてしまった場合です。

## Willメッセージ（LWT）

CoreS3は接続するときに、CONNECTの中で[Will](glossary:Will)メッセージを登録しています。
CoreS3が切断の通知（DISCONNECT）を送らずに接続が途絶えると、ブローカーが代わりに`ws/<id>/status`へ`offline`を送ります。

```mermaid
sequenceDiagram
  participant cores3 as CoreS3
  participant broker as ブローカー
  participant sub as 受講者のPC
  sub->>broker: SUBSCRIBE ws/+/status
  cores3->>broker: CONNECT（Will: ws/03/status offline）
  cores3->>broker: PUBLISH ws/03/status online（retain）
  broker->>sub: PUBLISH ws/03/status online
  loop 15秒ごと
    cores3->>broker: PINGREQ
    broker->>cores3: PINGRESP
  end
  Note over cores3: 電源を切る
  Note over broker: 最後のPINGREQから45秒間何も届かない
  broker->>sub: PUBLISH ws/03/status offline
```

1. 全員の状態をsubscribeします

   ```sh
   mosquitto_sub -h 192.168.50.2 -t 'ws/+/status' -v
   ```

2. 自分のCoreS3の電源を切り、時刻を控えます
3. `offline`が届くまでの時間を測ります
4. 電源を入れ直し、`online`に戻ることを確認します

### Keep Aliveの仕組み

CoreS3の[Keep Alive](glossary:Keep%20Alive)は30秒です。
クライアントは、Keep Aliveの時間内に何かしらの制御パケットを送る約束をしています。
送るものがないときは、PINGREQを送ってブローカーからPINGRESPを受け取ります。
ブローカーはKeep Aliveの1.5倍の時間、何も届かないと、クライアントとの接続が切れたと判断します。

講師のMacでキャプチャすると、各CoreS3からPINGREQが約15秒ごとに届いていることが分かります。
上のパケット一覧でも、`192.168.50.124`からのPing Requestが355.0秒と370.0秒に届いています。
それぞれのPing Requestのすぐ後に、ブローカーからPing Responseが返っています。

![PINGREQを別のウィンドウで開いた画面。60バイトのフレームのうち、MQTTの部分は c0 00 の2バイトだけ](../../../assets/wireshark/pingreq.png)

このフレームは60バイトありますが、MQTTのPINGREQは`0030`の行にある`c0 00`の2バイトだけです。
`c0`が制御パケットの種類、`00`がRemaining Lengthです。可変ヘッダとペイロードはありません。
その前の54バイトは、Ethernet、IP、TCPのヘッダです。
後ろに続く4バイトの`00`は、Ethernetのフレームを最小の60バイトにそろえるための詰め物（パディング）です。
TCPの行に`Len: 2`とあるのも、TCPが運んでいるデータが2バイトだからです。

45秒を数え始めるのは、電源を切った時刻ではありません。ブローカーがCoreS3から最後に制御パケットを受け取った時刻です。
CoreS3は15秒間何も送らないとPINGREQを送るので、電源を切ってから`offline`が届くまでは30〜45秒ほどになります。
一方、DISCONNECTを送らずにTCPの接続だけが閉じられた場合は、ブローカーがすぐに切断に気付くので、Willもすぐに届きます。

講師のMacのWiresharkで、CoreS3から最後に届いたPINGREQの時刻と、`offline`を送った時刻を比べてみます。

### 考えてみよう

- `offline`が届くまでの時間が、人によって30〜45秒の間でばらついたのはなぜでしょうか
- TCPだけでは、相手の電源が切れたことにすぐ気付けません。それはなぜでしょうか
- CoreS3が15秒ごとにPINGREQを送っているのは何のためでしょうか

## 発展課題

- QoS 2で送り、4つの制御パケットのやりとりを確認する
- `mosquitto_sub`に`--will-topic`と`--will-payload`を付けて自分でWillを登録し、ターミナルを強制終了したときに届くか確かめる
