---
title: 遅延とロス（講師のデモ）
description: ブローカーへの通信に遅延とパケットロスを入れたときの挙動を見る
sidebar:
  order: 6
---

講師のMacで、[ブローカー](glossary:ブローカー)宛ての通信に遅延と[パケットロス](glossary:パケットロス)を入れます。
受講者はプロジェクタに映したWiresharkを見ながら、何が起きるかを予想してください。

## 遅延とロスを入れる

macOSの[dummynet](glossary:dummynet)を使います。
dummynetは、パケットフィルタ（pf）で選んだ通信を「パイプ」に通し、パイプで遅延やロスを加える仕組みです。
Linuxでは、同じことを`tc`コマンドの[netem](glossary:netem)で行えます。
次のコマンドは、ブローカー宛ての通信に200ミリ秒の遅延と20%のロスを入れます。

```sh
sudo infra/mac/netem.sh on 200 0.2
```

元に戻すときは次のコマンドを実行します。

```sh
sudo infra/mac/netem.sh off
```

## 観察すること

### TCPの再送でメッセージが届く

ロスを入れた状態で、受講者にCoreS3の画面をゆっくりタッチしてもらいます。
TCPの接続が続いていれば、失われたセグメントは再送され、タッチの座標は遅れてブローカーに届きます。
CoreS3は送信待ちのタッチを4件までしか保持しないので、連続でタッチすると、あふれた分は捨てられます。

Wiresharkの[表示フィルタ](glossary:表示フィルタ)に`tcp.analysis.retransmission`を指定すると、TCPの再送が見えます。
届くのは、MQTTの[QoS](glossary:QoS)ではなくTCPの再送のおかげです。

```mermaid
sequenceDiagram
  participant cores3 as CoreS3
  participant mac as 講師のMac
  cores3-xmac: PUBLISH ws/03/touch（ロスで消える）
  Note over cores3: ACKが来ないのでTCPが再送
  cores3->>mac: PUBLISH ws/03/touch（再送）
  mac->>cores3: TCPのACK
  mac->>cores3: PUBACK
```

### 接続が切れるとWillが届く

ロスを100%にすると、ブローカーにはCoreS3から何も届かなくなります。

```sh
sudo infra/mac/netem.sh on 0 1
```

ロスを入れてから30〜45秒ほどで、全台の`ws/<id>/status`に`offline`が届きます。
元に戻すと、CoreS3がつなぎ直して`online`に戻ります。

## QoS 1でも失われる場合

CoreS3は[Clean Session](glossary:Clean%20Session)で接続しています。
そのため、接続が切れてつなぎ直すと、ブローカーとCoreS3はどちらも前の接続の状態を引き継ぎません。
接続が切れる直前に送ったタッチについて、CoreS3はPUBACKを受け取れません。
ブローカーには届いていて、PUBACKだけが失われた可能性もあります。
送った側からは、ブローカーに届いたかどうかを判定できず、CoreS3は送り直しもしません。

Clean Sessionを0にして接続すると、ブローカーとクライアントは確認の取れていないメッセージを覚えておきます。
つなぎ直したあとに、そのメッセージを送り直すことで、重複はあっても少なくとも1回は届けられます。
これが、TCPの再送だけでは実現できないQoS 1の役割です。

## まとめで話すこと

- TCPは、1本の接続の中では再送で信頼性を保証します
- MQTTのQoSは、クライアントとブローカーの区間ごとに、相手に受け渡したことを確認する仕組みです
- Clean Sessionを0にすれば、接続が切れても、確認の取れていないメッセージをつなぎ直したあとに送り直せます
- [Keep Alive](glossary:Keep%20Alive)と[Will](glossary:Will)は、TCPだけでは気付けない「相手がいなくなったこと」を検出するための仕組みです
