---
title: 当日の流れ
description: 90分のタイムテーブルとネットワークの構成
sidebar:
  order: 1
---

## タイムテーブル

| 時間 | 内容 | ページ |
| --- | --- | --- |
| 0〜10分 | 導入。MQTTの概要と今日の構成の説明 | [MQTTとは](../mqtt/)、このページ |
| 10〜15分 | 既製のクライアントで自分のCoreS3に`hi`を送る | [RawソケットでMQTTを送る](../raw-socket/) |
| 15〜30分 | 同じ送信を、自分で組み立てたCONNECTとPUBLISHで再現する | [RawソケットでMQTTを送る](../raw-socket/) |
| 30〜45分 | CoreS3と[Pub/Sub](glossary:Pub/Sub)を試す | [CoreS3とPub/Sub](../cores3/) |
| 45〜65分 | Wiresharkで[QoS](glossary:QoS)と[Will](glossary:Will)を観察する | [Wiresharkで観察する](../wireshark/) |
| 65〜75分 | 遅延とロスを入れたときの挙動（講師のデモ） | [遅延とロス](../demo/) |
| 75〜90分 | まとめと質疑 | このページ |

早く終わった人は、各ページの「発展課題」に進んでください。

## 構成

```mermaid
flowchart TB
  router["Wi-Fiルーター<br>192.168.50.1"]
  mac["講師のMac<br>192.168.50.2<br>mosquitto :1883"]
  cores3["CoreS3 ×9<br>ws/#lt;id#gt;/#をsubscribe"]
  pc["受講者のPC<br>mosquitto_pub/sub<br>Python、Wireshark"]
  router --- mac
  router --- cores3
  router --- pc
```

- [ブローカー](glossary:ブローカー)は講師のMac（`192.168.50.2:1883`）で動いています
- CoreS3は`ws/<id>/#`をsubscribeしていて、届いたメッセージを画面に表示します
- CoreS3の画面をタッチすると、座標が`ws/<id>/touch`にQoS 1で送られます
- CoreS3の接続状態は`ws/<id>/status`に[retain](glossary:retain)で保持されています

## トピックの決まり

`<id>`は、受け取ったCoreS3の画面に表示されている2桁の番号です。

| [トピック](glossary:トピック) | 送る人 | 中身 |
| --- | --- | --- |
| `ws/<id>/status` | CoreS3（切断時はブローカー） | `online`または`offline` |
| `ws/<id>/touch` | CoreS3 | タッチした座標（`x,y`） |
| `ws/<id>/hello`など | 受講者 | 自由なメッセージ（画面には英数字だけ表示されます） |

## 送信者は、なぜ受信者のIPアドレスを知らなくてよいのか

TCPの接続で見ると、MQTTもクライアント・サーバー型です。
受講者のPCとCoreS3はクライアントで、ブローカーがサーバーです。

授業で書いたソケット通信では、クライアントが相手のアドレスを指定して直接接続しました。
MQTTでは、送る側と受け取る側の両方がブローカーにつなぐだけなので、お互いのアドレスを知りません。
送る側はトピックを指定してpublishし、ブローカーがそのトピックをsubscribeしている全員に配ります。
宛先がIPアドレスではなくトピックになっている点が、Pub/Subの特徴です。

```mermaid
flowchart LR
  pc["受講者のPC"] -- "publish<br>ws/03/hello" --> broker[("ブローカー")]
  broker -- "ws/03/#にマッチ" --> c03["CoreS3 03"]
  c03 -- "publish<br>ws/03/touch" --> broker
  broker -- "ws/+/touchにマッチ" --> sub["subscribeしている人"]
```

## まとめで考えること

- MQTTの[制御パケット](glossary:制御パケット)は、固定ヘッダ、可変ヘッダ、[ペイロード](glossary:ペイロード)という単純な構造でした
- TCPが順序と再送を保証しているのに、なぜQoS 1が必要なのでしょうか
- 電源を切ったCoreS3が`offline`になるまで、30〜45秒ほどかかりました。TCPだけでは、相手がいなくなったことにすぐ気付けないのはなぜでしょうか
- CoreS3の[ファームウェア](glossary:ファームウェア)も、みなさんと同じ形式のCONNECTを送っています。プロジェクタに映した講師のWiresharkでCoreS3のCONNECTを開き、自分のCONNECTと比べて[Keep Alive](glossary:Keep%20Alive)とWillフラグの違いを探してみましょう
- `mosquitto_pub -q 1`で`hi`を送り、PCがPUBACKを受け取ったとき、CoreS3の画面に`hi`が出たと言えるでしょうか。構成図に矢印を描いて説明してください
