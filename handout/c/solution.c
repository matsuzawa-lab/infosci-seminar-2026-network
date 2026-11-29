/*
 * MQTT 3.1.1のCONNECTとPUBLISHをRawなTCPソケットで送るクライアント（解答例）。
 *
 * ビルド: cc -std=c11 -Wall -Wextra -o client solution.c
 *         (Windows: clang -std=c11 -Wall -Wextra -o client.exe solution.c -lws2_32)
 * 使い方: ./client <host> <port> <client-id> <topic> <message>
 */

#ifndef _WIN32
#define _POSIX_C_SOURCE 200112L
#endif

#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#ifdef _WIN32
#include <winsock2.h>
#include <ws2tcpip.h>
typedef SOCKET socket_t;
#define INVALID_SOCKET_VALUE INVALID_SOCKET
#define close_socket closesocket
#else
#include <netdb.h>
#include <sys/socket.h>
#include <sys/types.h>
#include <unistd.h>
typedef int socket_t;
#define INVALID_SOCKET_VALUE (-1)
#define close_socket close
#endif

enum {
    PACKET_CONNECT = 0x10,
    PACKET_CONNACK = 0x20,
    PACKET_PUBLISH = 0x30,
    PACKET_DISCONNECT = 0xE0,
    PROTOCOL_LEVEL = 0x04,
    CONNECT_FLAG_CLEAN_SESSION = 0x02,
    KEEP_ALIVE_SECONDS = 60,
    CONNACK_LENGTH = 4,
    MAX_STRING_LENGTH = 0xFFFF,
    MAX_BODY_SIZE = 65536,
    MAX_PACKET_SIZE = MAX_BODY_SIZE + 5,
    EXIT_USAGE = 2,
};

#define MAX_REMAINING_LENGTH 268435455UL

/*
 * Remaining Lengthを可変長整数（1〜4バイト）にエンコードしてoutに書き込む。
 * 下位7ビットずつ取り出し、続きがあるときは最上位ビットを1にする。
 * 例: 0 -> 00, 127 -> 7f, 128 -> 80 01, 321 -> c1 02
 * 戻り値: 書き込んだバイト数。範囲外なら0。
 */
static size_t encode_remaining_length(size_t length, uint8_t *out) {
    if (length > MAX_REMAINING_LENGTH) {
        return 0;
    }
    size_t n = 0;
    do {
        uint8_t byte = (uint8_t)(length % 128);
        length /= 128;
        if (length > 0) {
            byte = (uint8_t)(byte | 0x80U);
        }
        out[n++] = byte;
    } while (length > 0);
    return n;
}

/*
 * 文字列の前に2バイト（ビッグエンディアン）の長さを付けてoutに書き込む。
 * 例: "MQTT" -> 00 04 4d 51 54 54
 * 戻り値: 書き込んだバイト数。長すぎるなら0。
 */
static size_t encode_string(const char *value, uint8_t *out) {
    size_t len = strlen(value);
    if (len > MAX_STRING_LENGTH) {
        return 0;
    }
    out[0] = (uint8_t)(len >> 8);
    out[1] = (uint8_t)(len & 0xFFU);
    memcpy(out + 2, value, len);
    return len + 2;
}

/*
 * 固定ヘッダ（制御パケットの種類とRemaining Length）を付けて制御パケットにする。
 * 戻り値: 制御パケットのバイト数。失敗したら0。
 */
static size_t build_packet(uint8_t packet_type, const uint8_t *body, size_t body_len,
                           uint8_t *out) {
    uint8_t remaining_length[4];
    size_t rl_len = encode_remaining_length(body_len, remaining_length);
    if (rl_len == 0) {
        return 0;
    }
    out[0] = packet_type;
    memcpy(out + 1, remaining_length, rl_len);
    memcpy(out + 1 + rl_len, body, body_len);
    return 1 + rl_len + body_len;
}

/* CONNECTの制御パケットを組み立てる。戻り値: 制御パケットのバイト数。失敗したら0。 */
static size_t build_connect(const char *client_id, uint8_t *out) {
    static uint8_t body[MAX_BODY_SIZE];
    if (strlen(client_id) + 12 > sizeof body) {
        return 0;
    }
    size_t n = encode_string("MQTT", body);
    if (n == 0) {
        return 0;
    }
    body[n++] = PROTOCOL_LEVEL;
    body[n++] = CONNECT_FLAG_CLEAN_SESSION;
    body[n++] = 0;
    body[n++] = KEEP_ALIVE_SECONDS;
    size_t id_len = encode_string(client_id, body + n);
    if (id_len == 0) {
        return 0;
    }
    return build_packet(PACKET_CONNECT, body, n + id_len, out);
}

/*
 * QoS 0のPUBLISHの制御パケットを組み立てる。
 * 可変ヘッダはトピック名（長さ付き文字列）だけで、ペイロードはメッセージのバイト列そのもの。
 * 戻り値: 制御パケットのバイト数。失敗したら0。
 */
static size_t build_publish(const char *topic, const char *message, uint8_t *out) {
    static uint8_t body[MAX_BODY_SIZE];
    size_t message_len = strlen(message);
    if (strlen(topic) + 2 + message_len > sizeof body) {
        return 0;
    }
    size_t n = encode_string(topic, body);
    if (n == 0) {
        return 0;
    }
    memcpy(body + n, message, message_len);
    return build_packet(PACKET_PUBLISH, body, n + message_len, out);
}

static int send_all(socket_t sock, const uint8_t *buf, size_t len) {
    while (len > 0) {
#ifdef _WIN32
        int sent = send(sock, (const char *)buf, (int)len, 0);
#else
        ssize_t sent = send(sock, buf, len, 0);
#endif
        if (sent <= 0) {
            return -1;
        }
        buf += sent;
        len -= (size_t)sent;
    }
    return 0;
}

static int recv_exact(socket_t sock, uint8_t *buf, size_t len) {
    while (len > 0) {
#ifdef _WIN32
        int received = recv(sock, (char *)buf, (int)len, 0);
#else
        ssize_t received = recv(sock, buf, len, 0);
#endif
        if (received <= 0) {
            return -1;
        }
        buf += received;
        len -= (size_t)received;
    }
    return 0;
}

static socket_t connect_to(const char *host, const char *port) {
    struct addrinfo hints;
    memset(&hints, 0, sizeof hints);
    hints.ai_family = AF_UNSPEC;
    hints.ai_socktype = SOCK_STREAM;

    struct addrinfo *result = NULL;
    if (getaddrinfo(host, port, &hints, &result) != 0) {
        return INVALID_SOCKET_VALUE;
    }
    socket_t sock = INVALID_SOCKET_VALUE;
    for (struct addrinfo *ai = result; ai != NULL; ai = ai->ai_next) {
        sock = socket(ai->ai_family, ai->ai_socktype, ai->ai_protocol);
        if (sock == INVALID_SOCKET_VALUE) {
            continue;
        }
#ifdef _WIN32
        int connected = connect(sock, ai->ai_addr, (int)ai->ai_addrlen);
#else
        int connected = connect(sock, ai->ai_addr, ai->ai_addrlen);
#endif
        if (connected == 0) {
            break;
        }
        close_socket(sock);
        sock = INVALID_SOCKET_VALUE;
    }
    freeaddrinfo(result);
    return sock;
}

static int publish(const char *host, const char *port, const char *client_id, const char *topic,
                   const char *message) {
    static uint8_t packet[MAX_PACKET_SIZE];
    static const uint8_t disconnect[] = {PACKET_DISCONNECT, 0x00};
    uint8_t connack[CONNACK_LENGTH];

    socket_t sock = connect_to(host, port);
    if (sock == INVALID_SOCKET_VALUE) {
        fprintf(stderr, "error: could not connect to %s:%s\n", host, port);
        return 1;
    }

    int status = 1;
    size_t len = build_connect(client_id, packet);
    if (len == 0) {
        fprintf(stderr, "error: could not build CONNECT\n");
        goto done;
    }
    if (send_all(sock, packet, len) != 0) {
        fprintf(stderr, "error: could not send CONNECT\n");
        goto done;
    }

    if (recv_exact(sock, connack, sizeof connack) != 0) {
        fprintf(stderr, "error: connection closed by broker\n");
        goto done;
    }
    if (connack[0] != PACKET_CONNACK || connack[1] != 0x02) {
        fprintf(stderr, "error: unexpected response\n");
        goto done;
    }
    if (connack[3] != 0) {
        fprintf(stderr, "error: connection refused by broker: return code %u\n", connack[3]);
        goto done;
    }

    len = build_publish(topic, message, packet);
    if (len == 0) {
        fprintf(stderr, "error: could not build PUBLISH\n");
        goto done;
    }
    if (send_all(sock, packet, len) != 0) {
        fprintf(stderr, "error: could not send PUBLISH\n");
        goto done;
    }

    if (send_all(sock, disconnect, sizeof disconnect) != 0) {
        fprintf(stderr, "error: could not send DISCONNECT\n");
        goto done;
    }

    printf("published to %s\n", topic);
    status = 0;

done:
    close_socket(sock);
    return status;
}

int main(int argc, char **argv) {
    if (argc != 6) {
        fprintf(stderr, "usage: %s <host> <port> <client-id> <topic> <message>\n", argv[0]);
        return EXIT_USAGE;
    }
#ifdef _WIN32
    WSADATA wsa;
    if (WSAStartup(MAKEWORD(2, 2), &wsa) != 0) {
        fprintf(stderr, "error: WSAStartup failed\n");
        return 1;
    }
#endif
    int status = publish(argv[1], argv[2], argv[3], argv[4], argv[5]);
#ifdef _WIN32
    WSACleanup();
#endif
    return status;
}
