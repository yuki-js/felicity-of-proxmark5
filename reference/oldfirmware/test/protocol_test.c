#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "protocol.h"

#define MAX_TX 8192

static uint8_t last_tx[MAX_TX];
static size_t last_tx_len;
static int tx_count;
static int reboot_count;
static int fpga_fail;
static int ssc_fail;
static int poll_fail;
static uint8_t last_ssc_mode;
static uint32_t fpga_idcode;
static uint32_t fpga_usercode;
static uint32_t fpga_status;

static void fake_reboot(void) {
    reboot_count++;
}

static int fake_fpga_info(uint32_t *idcode, uint32_t *usercode, uint32_t *status) {
    if (fpga_fail) {
        return -1;
    }
    *idcode = fpga_idcode;
    *usercode = fpga_usercode;
    *status = fpga_status;
    return 0;
}

static int fake_ssc(uint8_t mode, uint16_t *captured, uint16_t *remaining,
                    uint8_t *sample, uint16_t sample_len) {
    last_ssc_mode = mode;
    if (ssc_fail) {
        return -1;
    }
    *captured = 0x0102;
    *remaining = 0x0304;
    memset(sample, 0, sample_len);
    sample[0] = 0xde;
    sample[1] = 0xad;
    sample[2] = 0xbe;
    sample[3] = 0xef;
    return 0;
}

static int fake_felica_poll(uint16_t system_code, uint8_t *idm, uint8_t *pmm,
                            fpga_felica_poll_result_t *result) {
    (void)system_code;
    memset(result, 0, sizeof(*result));
    if (poll_fail) {
        result->status = 1;
        return 1;
    }
    result->status = 0;
    result->state = 5;
    result->len = 22;
    result->crc_ok = 1;
    result->raw_len = 4;
    result->raw[0] = 0xde;
    result->raw[1] = 0xad;
    result->raw[2] = 0xbe;
    result->raw[3] = 0xef;
    memset(idm, 0x11, 8);
    memset(pmm, 0x22, 8);
    return 0;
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
    fpga_fail = 0;
    ssc_fail = 0;
    poll_fail = 0;
    last_ssc_mode = 0;
    fpga_idcode = 0;
    fpga_usercode = 0;
    fpga_status = 0;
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

static int test_fpga_info(void) {
    uint8_t frame[32];
    uint8_t want[12];
    size_t n = make_frame(frame, 0x30, 12, NULL, 0);

    fpga_idcode = 0x0900281b;
    fpga_usercode = 0x12345678;
    fpga_status = 0x00000001;

    reset_capture();
    fpga_idcode = 0x0900281b;
    fpga_usercode = 0x12345678;
    fpga_status = 0x00000001;
    protocol_feed(frame, n);
    if (tx_count != 1) {
        fprintf(stderr, "fpga_info: tx_count = %d\n", tx_count);
        return -1;
    }
    want[0] = 0x1b;
    want[1] = 0x28;
    want[2] = 0x00;
    want[3] = 0x09;
    want[4] = 0x78;
    want[5] = 0x56;
    want[6] = 0x34;
    want[7] = 0x12;
    want[8] = 0x01;
    want[9] = 0x00;
    want[10] = 0x00;
    want[11] = 0x00;
    return check_response(0x30, 12, want, sizeof(want));
}

static int test_fpga_info_failure(void) {
    uint8_t frame[32];
    uint8_t want[12] = {0};
    size_t n = make_frame(frame, 0x30, 13, NULL, 0);

    reset_capture();
    fpga_fail = 1;
    protocol_feed(frame, n);
    if (tx_count != 1) {
        fprintf(stderr, "fpga_info failure: tx_count = %d\n", tx_count);
        return -1;
    }
    want[8] = 0xff;
    want[9] = 0xff;
    want[10] = 0xff;
    want[11] = 0xff;
    return check_response(0x30, 13, want, sizeof(want));
}

static int test_fpga_ssc(void) {
    uint8_t frame[32];
    uint8_t want[36];
    uint8_t mode = 1;
    size_t n = make_frame(frame, 0x31, 14, &mode, 1);

    reset_capture();
    protocol_feed(frame, n);
    if (tx_count != 1) {
        fprintf(stderr, "fpga_ssc: tx_count = %d\n", tx_count);
        return -1;
    }
    if (last_ssc_mode != 1) {
        fprintf(stderr, "fpga_ssc: mode = %u, want 1\n", last_ssc_mode);
        return -1;
    }
    memset(want, 0, sizeof(want));
    want[0] = 0x02;
    want[1] = 0x01;
    want[2] = 0x04;
    want[3] = 0x03;
    want[4] = 0xde;
    want[5] = 0xad;
    want[6] = 0xbe;
    want[7] = 0xef;
    return check_response(0x31, 14, want, sizeof(want));
}

static int test_fpga_ssc_failure(void) {
    uint8_t frame[32];
    uint8_t want[36];
    uint8_t mode = 0;
    size_t n = make_frame(frame, 0x31, 15, &mode, 1);

    reset_capture();
    ssc_fail = 1;
    protocol_feed(frame, n);
    if (tx_count != 1) {
        fprintf(stderr, "fpga_ssc failure: tx_count = %d\n", tx_count);
        return -1;
    }
    if (last_ssc_mode != 0) {
        fprintf(stderr, "fpga_ssc failure: mode = %u, want 0\n", last_ssc_mode);
        return -1;
    }
    memset(want, 0xff, sizeof(want));
    want[0] = 0;
    want[1] = 0;
    want[2] = 0;
    want[3] = 0;
    return check_response(0x31, 15, want, sizeof(want));
}

static int test_felica_poll(void) {
    uint8_t frame[32];
    uint8_t want[38];
    uint8_t system_code[2] = {0xff, 0xff};
    size_t n = make_frame(frame, 0x10, 16, system_code, sizeof(system_code));

    reset_capture();
    protocol_feed(frame, n);
    if (tx_count != 1) {
        fprintf(stderr, "felica_poll: tx_count = %d\n", tx_count);
        return -1;
    }
    memset(want, 0, sizeof(want));
    want[0] = 0;
    want[1] = 5;
    want[2] = 22;
    want[3] = 0;
    want[4] = 1;
    want[5] = 4;
    want[6] = 0xde;
    want[7] = 0xad;
    want[8] = 0xbe;
    want[9] = 0xef;
    memset(&want[22], 0x11, 8);
    memset(&want[30], 0x22, 8);
    return check_response(0x10, 16, want, sizeof(want));
}

static int test_felica_poll_failure(void) {
    uint8_t frame[32];
    uint8_t want[38] = {0};
    uint8_t system_code[2] = {0xff, 0xff};
    size_t n = make_frame(frame, 0x10, 17, system_code, sizeof(system_code));

    reset_capture();
    poll_fail = 1;
    protocol_feed(frame, n);
    if (tx_count != 1) {
        fprintf(stderr, "felica_poll failure: tx_count = %d\n", tx_count);
        return -1;
    }
    want[0] = 1;
    return check_response(0x10, 17, want, sizeof(want));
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
        {"felica poll", test_felica_poll},
        {"felica poll failure", test_felica_poll_failure},
        {"fpga info", test_fpga_info},
        {"fpga info failure", test_fpga_info_failure},
        {"fpga ssc", test_fpga_ssc},
        {"fpga ssc failure", test_fpga_ssc_failure},
        {"noise and resync", test_noise_and_resync},
        {"ignore responses", test_ignores_responses},
    };

    protocol_init(capture, fake_reboot, fake_fpga_info, fake_ssc, fake_felica_poll);
    for (size_t i = 0; i < sizeof(tests) / sizeof(tests[0]); i++) {
        if (tests[i].fn() != 0) {
            fprintf(stderr, "FAIL: %s\n", tests[i].name);
            return 1;
        }
        printf("ok: %s\n", tests[i].name);
    }
    return 0;
}
