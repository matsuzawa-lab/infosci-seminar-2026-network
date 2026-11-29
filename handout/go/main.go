// MQTT 3.1.1のCONNECTとPUBLISHをRawなTCPソケットで送るクライアント（解答例）。
//
// 使い方: go run . <host> <port> <client-id> <topic> <message>
package main

import (
	"context"
	"encoding/binary"
	"errors"
	"fmt"
	"io"
	"math"
	"net"
	"os"
	"time"
)

const (
	packetConnect    = 0x10
	packetConnack    = 0x20
	packetPublish    = 0x30
	packetDisconnect = 0xE0

	protocolLevel           = 0x04
	connectFlagCleanSession = 0x02
	keepAliveSeconds        = 60
	connackLength           = 4
	connackRemainingLength  = 0x02

	remainingLengthBase     = 128
	continuationBit         = 0x80
	maxRemainingLengthBytes = 4
	maxRemainingLength      = 268_435_455
	timeout                 = 10 * time.Second

	argc      = 6
	exitError = 1
	exitUsage = 2
)

var (
	errRemainingLengthOutOfRange = errors.New("remaining length out of range")
	errStringTooLong             = errors.New("string too long")
	errUnexpectedResponse        = errors.New("unexpected response")
	errConnectionRefused         = errors.New("connection refused by broker")
)

// encodeRemainingLength はRemaining Lengthを可変長整数（1〜4バイト）にエンコードする。
// 下位7ビットずつ取り出し、続きがあるときは最上位ビットを1にする。
// 例: 0 -> 00, 127 -> 7f, 128 -> 80 01, 321 -> c1 02.
func encodeRemainingLength(length int) ([]byte, error) {
	if length < 0 || length > maxRemainingLength {
		return nil, fmt.Errorf("%w: %d", errRemainingLengthOutOfRange, length)
	}

	out := make([]byte, 0, maxRemainingLengthBytes)

	for {
		b := byte(length % remainingLengthBase)
		length /= remainingLengthBase

		if length > 0 {
			b |= continuationBit
		}

		out = append(out, b)

		if length == 0 {
			return out, nil
		}
	}
}

// encodeString は文字列の前に2バイト（ビッグエンディアン）の長さを付ける。
// 例: "MQTT" -> 00 04 4d 51 54 54.
func encodeString(value string) ([]byte, error) {
	length := len(value)
	if length > math.MaxUint16 {
		return nil, fmt.Errorf("%w: %d bytes", errStringTooLong, length)
	}

	return append(binary.BigEndian.AppendUint16(nil, uint16(length)), value...), nil
}

// buildPacket は固定ヘッダ（制御パケットの種類とRemaining Length）を付けて制御パケットにする。
func buildPacket(packetType byte, body []byte) ([]byte, error) {
	remainingLength, err := encodeRemainingLength(len(body))
	if err != nil {
		return nil, err
	}

	packet := append([]byte{packetType}, remainingLength...)

	return append(packet, body...), nil
}

// buildConnect はCONNECTの制御パケットを組み立てる。
func buildConnect(clientID string) ([]byte, error) {
	protocolName, err := encodeString("MQTT")
	if err != nil {
		return nil, err
	}

	id, err := encodeString(clientID)
	if err != nil {
		return nil, err
	}

	body := make([]byte, 0, len(protocolName)+4+len(id))
	body = append(body, protocolName...)
	body = append(body, protocolLevel, connectFlagCleanSession)
	body = binary.BigEndian.AppendUint16(body, keepAliveSeconds)
	body = append(body, id...)

	return buildPacket(packetConnect, body)
}

// buildPublish はQoS 0のPUBLISHの制御パケットを組み立てる。
// 可変ヘッダはトピック名（長さ付き文字列）だけで、ペイロードはメッセージのバイト列そのもの。
func buildPublish(topic, message string) ([]byte, error) {
	topicName, err := encodeString(topic)
	if err != nil {
		return nil, err
	}

	return buildPacket(packetPublish, append(topicName, message...))
}

func handshake(conn net.Conn, clientID string) error {
	connect, err := buildConnect(clientID)
	if err != nil {
		return err
	}

	_, err = conn.Write(connect)
	if err != nil {
		return fmt.Errorf("send CONNECT: %w", err)
	}

	connack := make([]byte, connackLength)

	_, err = io.ReadFull(conn, connack)
	if err != nil {
		return fmt.Errorf("receive CONNACK: %w", err)
	}

	if connack[0] != packetConnack || connack[1] != connackRemainingLength {
		return fmt.Errorf("%w: % x", errUnexpectedResponse, connack)
	}

	if connack[3] != 0 {
		return fmt.Errorf("%w: return code %d", errConnectionRefused, connack[3])
	}

	return nil
}

func publish(ctx context.Context, address, clientID, topic, message string) error {
	dialer := net.Dialer{Timeout: timeout}

	conn, err := dialer.DialContext(ctx, "tcp", address)
	if err != nil {
		return fmt.Errorf("connect: %w", err)
	}

	defer func() { _ = conn.Close() }()

	err = conn.SetDeadline(time.Now().Add(timeout))
	if err != nil {
		return fmt.Errorf("set deadline: %w", err)
	}

	err = handshake(conn, clientID)
	if err != nil {
		return err
	}

	packet, err := buildPublish(topic, message)
	if err != nil {
		return err
	}

	_, err = conn.Write(packet)
	if err != nil {
		return fmt.Errorf("send PUBLISH: %w", err)
	}

	_, err = conn.Write([]byte{packetDisconnect, 0x00})
	if err != nil {
		return fmt.Errorf("send DISCONNECT: %w", err)
	}

	return nil
}

func run(ctx context.Context, args []string, stdout, stderr io.Writer) int {
	if len(args) != argc {
		_, _ = fmt.Fprintf(stderr, "usage: %s <host> <port> <client-id> <topic> <message>\n", args[0])

		return exitUsage
	}

	host, port, clientID, topic, message := args[1], args[2], args[3], args[4], args[5]

	err := publish(ctx, net.JoinHostPort(host, port), clientID, topic, message)
	if err != nil {
		_, _ = fmt.Fprintf(stderr, "error: %v\n", err)

		return exitError
	}

	_, _ = fmt.Fprintf(stdout, "published to %s\n", topic)

	return 0
}

func main() {
	os.Exit(run(context.Background(), os.Args, os.Stdout, os.Stderr))
}
