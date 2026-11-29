---
title: 2026年度情報科学ゼミナール ネットワーク回
description: M5Stack CoreS3とMQTTで、TCP/IPの上に載るプロトコルを観察するハンズオン
---

2026年度情報科学ゼミナールのネットワーク回では、M5Stack CoreS3とMQTTを使ったハンズオンを行います。
TCPの上でプロトコルがどう動いているかを、実際に手を動かしながら観察します。

## このハンズオンで分かること

- MQTTの[制御パケット](glossary:制御パケット)は、TCPの上を流れるただのバイト列であること
- [Pub/Sub](glossary:Pub/Sub)では、なぜ送信者が受信者のIPアドレスを知らなくてよいのか
- [QoS](glossary:QoS)、[Will](glossary:Will)（LWT）、[Keep Alive](glossary:Keep%20Alive)が、TCPだけでは足りない部分をどう補っているのか

## 構成

教室には1台のWi-Fiルーターを置きます。
CoreS3と受講者のPCはこのルーターに無線でつながり、講師のMacで動く[ブローカー](glossary:ブローカー)を経由してメッセージをやりとりします。

```mermaid
flowchart TB
  router["Wi-Fiルーター"]
  mac["講師のMac<br>ブローカー（mosquitto）"]
  cores3["CoreS3 ×9台"]
  pc["受講者のPC<br>Python、Wireshark"]
  router --- mac
  router --- cores3
  router --- pc
```

## 進め方

1. 当日までに[事前準備（受講者）](./preparation/students/)を済ませてください
2. 当日は[当日の流れ](./handson/overview/)に沿って進めます
3. 制御パケットの形に迷ったら[MQTTの制御パケットの構造](./reference/mqtt-packet/)を見てください
