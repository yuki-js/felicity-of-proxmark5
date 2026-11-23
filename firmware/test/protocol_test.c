#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "protocol.h"

#define MAX_TX 8192

static uint8_t last_tx[MAX_TX];
static size_t last_tx_len;
static int tx_count;
static int reboot_count;

static void fake_reboot(void) {
    reboot_count++;
}

static uint16_t crc16(const uint8_t *data, size_t len) {
    uint16_t crc = 0xffff;
    for (size_t i = 0; i < len; i++) {
        crc ^= (uint16_t)data[i] << 8;
        for (int bit = 0; bit < 8; bit++) {
            crc = (crc & 0x8000) ? (uint16_t)((crc << 1) ^ 0x1021) : (uint16_t)(crc << 1);
        }
    }
    return crc;
}

static int capture(const uint8_t *data, uint16_t len) {
    if (len > sizeof(last_tx)) {
        return -1;
    }
    memcpy(last_tx, data, len);
    last_tx_len = len;
    tx_count++;
    return 0;
}

static size_t make_frame(uint8_t *out, uint8_t cmd, uint8_t seq, const uint8_t *payload, uint16_t len) {
    uint16_t crc;

    out[0] = 0xa5;
    out[1] = 0x5a;
    out[2] = 1;
    out[3] = cmd;
    out[4] = seq;
    out[5] = (uint8_t)(len & 0xff);
    out[6] = (uint8_t)(len >> 8);
    if (len > 0) {
        memcpy(out + 7, payload, len);
    }
    crc = crc16(out, 7 + len);
    out[7 + len] = (uint8_t)(crc & 0xff);
    out[8 + len] = (uint8_t)(crc >> 8);
    return 9 + len;
}

static int check_response(uint8_t cmd, uint8_t seq, const uint8_t *payload, uint16_t len) {
    uint16_t crc;

    if (last_tx_len != (size_t)(9 + len)) {
        fprintf(stderr, "response length: got %zu want %d\n", last_tx_len, 9 + len);
        return -1;
    }
    if (last_tx[0] != 0xa5 || last_tx[1] != 0x5a || last_tx[2] != 1) {
        fprintf(stderr, "response header is wrong\n");
        return -1;
    }
    if (last_tx[3] != (uint8_t)(cmd | 0x80) || last_tx[4] != seq) {
        fprintf(stderr, "response command/sequence: got 0x%02x/%u\n", last_tx[3], last_tx[4]);
        return -1;
    }
    if (((uint16_t)last_tx[5] | ((uint16_t)last_tx[6] << 8)) != len) {
        fprintf(stderr, "response payload length is wrong\n");
        return -1;
    }
    if (len > 0 && memcmp(last_tx + 7, payload, len) != 0) {
        fprintf(stderr, "response payload is wrong\n");
        return -1;
    }
    crc = crc16(last_tx, 7 + len);
    if (last_tx[7 + len] != (uint8_t)(crc & 0xff) || last_tx[8 + len] != (uint8_t)(crc >> 8)) {
        fprintf(stderr, "response crc is wrong\n");
        return -1;
    }
    return 0;
}

static void reset_capture(void) {
    last_tx_len = 0;
    tx_count = 0;
    reboot_count = 0;
}

static int test_ping(void) {
    uint8_t frame[32];
    size_t n = make_frame(frame, 0x01, 7, NULL, 0);

    reset_capture();
    protocol_feed(frame, n);
    if (tx_count != 1) {
        fprintf(stderr, "ping: tx_count = %d\n", tx_count);
        return -1;
    }
    return check_response(0x01, 7, NULL, 0);
}

static int test_ping_byte_by_byte(void) {
    uint8_t frame[32];
    size_t n = make_frame(frame, 0x01, 9, NULL, 0);

    reset_capture();
    for (size_t i = 0; i < n; i++) {
        protocol_feed(&frame[i], 1);
    }
    if (tx_count != 1) {
        fprintf(stderr, "ping bytewise: tx_count = %d\n", tx_count);
        return -1;
    }
    return check_response(0x01, 9, NULL, 0);
}

static int test_get_info(void) {
    static const uint8_t want[] = "{\"name\":\"pm5-felica-nfcb\",\"felica\":false,\"nfcb\":false}";
    uint8_t frame[32];
    size_t n = make_frame(frame, 0x02, 3, NULL, 0);

    reset_capture();
    protocol_feed(frame, n);
    if (tx_count != 1) {
        fprintf(stderr, "get_info: tx_count = %d\n", tx_count);
        return -1;
    }
    return check_response(0x02, 3, want, (uint16_t)(sizeof(want) - 1));
}

static int test_noise_and_resync(void) {
    uint8_t bad[32];
    uint8_t good[32];
    uint8_t stream[64];
    size_t bad_n = make_frame(bad, 0x01, 1, NULL, 0);
    size_t good_n = make_frame(good, 0x01, 4, NULL, 0);
    size_t pos = 0;

    bad[bad_n - 1] ^= 0xff; /* corrupt the last CRC byte */

    stream[pos++] = 0x00;
    stream[pos++] = 0x11;
    memcpy(stream + pos, bad, bad_n);
    pos += bad_n;
    memcpy(stream + pos, good, good_n);
    pos += good_n;

    reset_capture();
    protocol_feed(stream, pos);
    if (tx_count != 1) {
        fprintf(stderr, "resync: tx_count = %d, want 1\n", tx_count);
        return -1;
    }
    return check_response(0x01, 4, NULL, 0);
}

static int test_reboot_bootloader(void) {
    uint8_t frame[32];
    size_t n = make_frame(frame, 0x0f, 11, NULL, 0);

    reset_capture();
    protocol_feed(frame, n);
    if (tx_count != 1) {
        fprintf(stderr, "reboot: tx_count = %d, want 1\n", tx_count);
        return -1;
    }
    if (reboot_count != 1) {
        fprintf(stderr, "reboot: reboot_count = %d, want 1\n", reboot_count);
        return -1;
    }
    return check_response(0x0f, 11, NULL, 0);
}

static int test_ignores_responses(void) {
    uint8_t frame[32];
    size_t n = make_frame(frame, 0x81, 5, NULL, 0);

    reset_capture();
    protocol_feed(frame, n);
    if (tx_count != 0) {
        fprintf(stderr, "response frame produced a reply\n");
        return -1;
    }
    return 0;
}

int main(void) {
    struct {
        const char *name;
        int (*fn)(void);
    } tests[] = {
        {"ping", test_ping},
        {"ping byte by byte", test_ping_byte_by_byte},
        {"get_info", test_get_info},
        {"reboot bootloader", test_reboot_bootloader},
        {"noise and resync", test_noise_and_resync},
        {"ignore responses", test_ignores_responses},
    };

    protocol_init(capture, fake_reboot);
    for (size_t i = 0; i < sizeof(tests) / sizeof(tests[0]); i++) {
        if (tests[i].fn() != 0) {
            fprintf(stderr, "FAIL: %s\n", tests[i].name);
            return 1;
        }
        printf("ok: %s\n", tests[i].name);
    }
    return 0;
}
