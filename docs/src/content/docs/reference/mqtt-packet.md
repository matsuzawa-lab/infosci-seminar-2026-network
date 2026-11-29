---
title: MQTTの制御パケットの構造
description: ハンズオンで扱うMQTT 3.1.1の制御パケットの形
sidebar:
  order: 1
---

MQTT 3.1.1の[制御パケット](glossary:制御パケット)は、固定ヘッダ、可変ヘッダ、[ペイロード](glossary:ペイロード)の3つでできています。
可変ヘッダとペイロードは、制御パケットの種類によっては空です。

## 固定ヘッダ

1行が4バイト（32ビット）です。
Remaining Lengthは可変ヘッダとペイロードの合計バイト数で、1〜4バイトの可変長です。

```mermaid
packet
title 固定ヘッダ（Remaining Lengthが1バイトの場合）
0-3: "種類"
4-7: "フラグ"
8-15: "残りの長さ"
```

| 種類 | 1バイト目 | 向き |
| --- | --- | --- |
| CONNECT | `10` | クライアントから[ブローカー](glossary:ブローカー) |
| CONNACK | `20` | ブローカーからクライアント |
| PUBLISH | `30`〜`3d` | 双方向 |
| PUBACK | `40` | 双方向 |
| SUBSCRIBE | `82` | クライアントからブローカー |
| SUBACK | `90` | ブローカーからクライアント |
| PINGREQ | `c0` | クライアントからブローカー |
| PINGRESP | `d0` | ブローカーからクライアント |
| DISCONNECT | `e0` | クライアントからブローカー |

PUBLISHの下位4ビットは、DUPフラグ、[QoS](glossary:QoS)（2ビット）、[retain](glossary:retain)フラグの順に並んでいます。
QoSのビットが`11`になる値（`36`、`37`など）は不正です。

```mermaid
---
config:
  packet:
    bitsPerRow: 8
    bitWidth: 80
---
packet
title PUBLISHの1バイト目
0-3: "0011（PUBLISH）"
4: "DUP"
5-6: "QoS"
7: "retain"
```

## CONNECT

次の図は、CoreS3が送るCONNECTの可変ヘッダとペイロードです。固定ヘッダの`10 2c`は省いています。
[Will](glossary:Will)[トピック](glossary:トピック)とWillメッセージにも、それぞれ2バイトの長さが付きます。
文字列の長さによって、後ろのフィールドの位置は変わります。

```mermaid
packet
title CoreS3のCONNECT（Willあり）
0-15: "00 04（長さ4）"
16-47: "MQTT"
48-55: "04（3.1.1）"
56-63: "26（接続フラグ）"
64-79: "00 1e（Keep Alive 30秒）"
80-95: "00 09（長さ9）"
96-167: "cores3-03"
168-183: "00 0c（長さ12）"
184-279: "ws/03/status"
280-295: "00 07（長さ7）"
296-351: "offline"
```

接続フラグの`26`は、Will retain（`20`）、Will（`04`）、[Clean Session](glossary:Clean%20Session)（`02`）を足したものです。

接続フラグの各ビットは次のとおりです。

```mermaid
---
config:
  packet:
    bitsPerRow: 8
    bitWidth: 80
---
packet
title 接続フラグ
0: "User"
1: "Pass"
2: "Will retain"
3-4: "Will QoS"
5: "Will"
6: "Clean"
7: "予約"
```

| 部分 | 中身 | 例 |
| --- | --- | --- |
| プロトコル名 | 長さ付き文字列の`MQTT` | `00 04 4d 51 54 54` |
| プロトコルレベル | 3.1.1は4 | `04` |
| 接続フラグ | Clean Sessionは`02`、Willありは`04`、Willのretainは`20` | `02` |
| [Keep Alive](glossary:Keep%20Alive) | 秒数（2バイト） | `00 3c` |
| クライアントID | 長さ付き文字列 | `00 05 70 63 2d 30 33` |
| Willトピック | 長さ付き文字列。Willありのときだけ | `00 0c`と`ws/03/status` |
| Willメッセージ | 2バイトの長さとバイト列。Willありのときだけ | `00 07`と`offline` |

## CONNACK

リターンコードは、0なら成功、5なら認可されていないことを表します。

```mermaid
packet
title CONNACK
0-7: "20"
8-15: "02"
16-23: "Session Present"
24-31: "リターンコード"
```

## PUBLISH

[パケットID](glossary:パケットID)は、QoS 1以上のときだけ入ります。
ペイロードには長さを付けず、メッセージのバイト列をそのまま並べます。

次の図は、`ws/03/touch`に`120,80`をQoS 1で送るPUBLISHの例です。パケットIDは1としています。

```mermaid
packet
title PUBLISH（QoS 1）
0-7: "32（QoS 1）"
8-15: "15（残り21）"
16-31: "00 0b（長さ11）"
32-119: "ws/03/touch"
120-135: "00 01（パケットID）"
136-183: "120,80"
```

## SUBSCRIBE

次の図は、`ws/+/touch`をQoS 0でsubscribeする例です。パケットIDは1としています。

```mermaid
packet
title SUBSCRIBE
0-7: "82"
8-15: "0f（残り15）"
16-31: "00 01（パケットID）"
32-47: "00 0a（長さ10）"
48-127: "ws/+/touch"
128-135: "00（QoS 0）"
```

## 参考資料

- [MQTT Version 3.1.1（OASIS Standard）](https://docs.oasis-open.org/mqtt/mqtt/v3.1.1/mqtt-v3.1.1.html)
