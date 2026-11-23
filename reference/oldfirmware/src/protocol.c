#include "protocol.h"

#include <string.h>

#define PM5_MAGIC0          0xa5
#define PM5_MAGIC1          0x5a
#define PM5_VERSION         1
#define PM5_HEADER_SIZE     7
#define PM5_CRC_SIZE        2
#define PM5_MAX_PAYLOAD     4096
#define PM5_MAX_FRAME       (PM5_HEADER_SIZE + PM5_MAX_PAYLOAD + PM5_CRC_SIZE)

#define PM5_CMD_PING               0x01
#define PM5_CMD_GET_INFO           0x02
#define PM5_CMD_REBOOT_BOOTLOADER  0x0f
#define PM5_CMD_FELICA_POLL        0x10
#define PM5_CMD_FPGA_INFO          0x30
#define PM5_CMD_FPGA_SSC_TEST      0x31
#define PM5_RESPONSE_FLAG          0x80

static uint8_t rx_buf[PM5_MAX_FRAME];
static size_t rx_len;
static uint8_t tx_buf[PM5_MAX_FRAME];
static pm5_write_fn write_fn;
static pm5_reboot_fn reboot_fn;
static pm5_fpga_info_fn fpga_info_fn;
static pm5_fpga_ssc_fn fpga_ssc_fn;
static pm5_felica_poll_fn felica_poll_fn;

static void put_u16_le(uint8_t *p, uint16_t value) {
    p[0] = (uint8_t)(value & 0xff);
    p[1] = (uint8_t)((value >> 8) & 0xff);
}

static void put_u32_le(uint8_t *p, uint32_t value) {
    p[0] = (uint8_t)(value & 0xff);
    p[1] = (uint8_t)((value >> 8) & 0xff);
    p[2] = (uint8_t)((value >> 16) & 0xff);
    p[3] = (uint8_t)((value >> 24) & 0xff);
}

static uint16_t crc16_ccitt_false(const uint8_t *data, size_t len) {
    uint16_t crc = 0xffff;

    for (size_t i = 0; i < len; i++) {
        crc ^= (uint16_t)data[i] << 8;
        for (int bit = 0; bit < 8; bit++) {
            if (crc & 0x8000) {
                crc = (uint16_t)((crc << 1) ^ 0x1021);
            } else {
                crc = (uint16_t)(crc << 1);
            }
        }
    }
    return crc;
}

static void consume(size_t n) {
    if (n >= rx_len) {
        rx_len = 0;
        return;
    }
    memmove(rx_buf, rx_buf + n, rx_len - n);
    rx_len -= n;
}

static void send_response(uint8_t command, uint8_t sequence, const uint8_t *payload, uint16_t len) {
    uint16_t crc;

    tx_buf[0] = PM5_MAGIC0;
    tx_buf[1] = PM5_MAGIC1;
    tx_buf[2] = PM5_VERSION;
    tx_buf[3] = (uint8_t)(command | PM5_RESPONSE_FLAG);
    tx_buf[4] = sequence;
    tx_buf[5] = (uint8_t)(len & 0xff);
    tx_buf[6] = (uint8_t)(len >> 8);
    if (len > 0) {
        memcpy(&tx_buf[PM5_HEADER_SIZE], payload, len);
    }

    crc = crc16_ccitt_false(tx_buf, PM5_HEADER_SIZE + len);
    tx_buf[PM5_HEADER_SIZE + len] = (uint8_t)(crc & 0xff);
    tx_buf[PM5_HEADER_SIZE + len + 1] = (uint8_t)(crc >> 8);

    if (write_fn != 0) {
        (void)write_fn(tx_buf, (uint16_t)(PM5_HEADER_SIZE + len + PM5_CRC_SIZE));
    }
}

static void handle_frame(uint8_t command, uint8_t sequence, const uint8_t *payload, uint16_t len) {
    static const uint8_t info[] =
        "{\"name\":\"pm5-felica-nfcb\",\"felica\":false,\"nfcb\":false}";

    (void)payload;
    (void)len;

    if (command & PM5_RESPONSE_FLAG) {
        return;
    }

    switch (command) {
        case PM5_CMD_PING:
            send_response(command, sequence, NULL, 0);
            break;
        case PM5_CMD_GET_INFO:
            send_response(command, sequence, info, (uint16_t)(sizeof(info) - 1));
            break;
        case PM5_CMD_REBOOT_BOOTLOADER:
            send_response(command, sequence, NULL, 0);
            if (reboot_fn != 0) {
                reboot_fn();
            }
            break;
        case PM5_CMD_FELICA_POLL: {
            uint16_t system_code = 0xffff;
            uint8_t idm[8] = {0};
            uint8_t pmm[8] = {0};
            uint8_t out[38];
            fpga_felica_poll_result_t result;
            int rc = 1;

            memset(&result, 0, sizeof(result));
            result.status = 1;
            if (len >= 2) {
                system_code = (uint16_t)payload[0] | (uint16_t)((uint16_t)payload[1] << 8);
            }
            if (felica_poll_fn != 0) {
                rc = felica_poll_fn(system_code, idm, pmm, &result);
            }
            if (rc < 0) {
                result.status = 2;
            } else if (rc > 0) {
                result.status = 1;
            } else {
                result.status = 0;
            }
            out[0] = result.status;
            out[1] = result.state;
            put_u16_le(&out[2], result.len);
            out[4] = result.crc_ok;
            out[5] = result.raw_len;
            memcpy(&out[6], result.raw, sizeof(result.raw));
            memcpy(&out[22], idm, sizeof(idm));
            memcpy(&out[30], pmm, sizeof(pmm));
            send_response(command, sequence, out, sizeof(out));
            break;
        }
        case PM5_CMD_FPGA_INFO: {
            uint32_t idcode = 0;
            uint32_t usercode = 0;
            uint32_t status = 0xffffffffu;
            uint8_t payload[12];

            if (fpga_info_fn != 0) {
                (void)fpga_info_fn(&idcode, &usercode, &status);
            }
            put_u32_le(&payload[0], idcode);
            put_u32_le(&payload[4], usercode);
            put_u32_le(&payload[8], status);
            send_response(command, sequence, payload, sizeof(payload));
            break;
        }
        case PM5_CMD_FPGA_SSC_TEST: {
            uint16_t captured = 0;
            uint16_t remaining = 0;
            uint8_t mode = len > 0 ? payload[0] : 0;
            uint8_t sample[32];
            uint8_t out[4 + sizeof(sample)];

            memset(sample, 0xff, sizeof(sample));
            if (fpga_ssc_fn != 0) {
                (void)fpga_ssc_fn(mode, &captured, &remaining, sample, sizeof(sample));
            }
            put_u16_le(&out[0], captured);
            put_u16_le(&out[2], remaining);
            memcpy(&out[4], sample, sizeof(sample));
            send_response(command, sequence, out, sizeof(out));
            break;
        }
        default:
            break;
    }
}

static void process(void) {
    for (;;) {
        uint16_t payload_len;
        size_t frame_len;
        uint16_t want_crc;
        uint16_t got_crc;

        if (rx_len < 2) {
            return;
        }
        if (rx_buf[0] != PM5_MAGIC0 || rx_buf[1] != PM5_MAGIC1) {
            consume(1);
            continue;
        }
        if (rx_len < PM5_HEADER_SIZE) {
            return;
        }
        if (rx_buf[2] != PM5_VERSION) {
            consume(1);
            continue;
        }

        payload_len = (uint16_t)rx_buf[5] | (uint16_t)((uint16_t)rx_buf[6] << 8);
        if (payload_len > PM5_MAX_PAYLOAD) {
            consume(1);
            continue;
        }

        frame_len = PM5_HEADER_SIZE + payload_len + PM5_CRC_SIZE;
        if (rx_len < frame_len) {
            return;
        }

        want_crc = crc16_ccitt_false(rx_buf, PM5_HEADER_SIZE + payload_len);
        got_crc = (uint16_t)rx_buf[PM5_HEADER_SIZE + payload_len] |
                  (uint16_t)((uint16_t)rx_buf[PM5_HEADER_SIZE + payload_len + 1] << 8);
        if (want_crc != got_crc) {
            consume(1);
            continue;
        }

        handle_frame(rx_buf[3], rx_buf[4], &rx_buf[PM5_HEADER_SIZE], payload_len);
        consume(frame_len);
    }
}

void protocol_init(pm5_write_fn fn, pm5_reboot_fn rfn, pm5_fpga_info_fn ffn,
                   pm5_fpga_ssc_fn sfn, pm5_felica_poll_fn pfn) {
    write_fn = fn;
    reboot_fn = rfn;
    fpga_info_fn = ffn;
    fpga_ssc_fn = sfn;
    felica_poll_fn = pfn;
    rx_len = 0;
}

void protocol_feed(const uint8_t *data, size_t len) {
    while (len > 0) {
        size_t space = sizeof(rx_buf) - rx_len;
        size_t chunk;

        if (space == 0) {
            consume(1);
            continue;
        }

        chunk = len < space ? len : space;
        memcpy(rx_buf + rx_len, data, chunk);
        rx_len += chunk;
        data += chunk;
        len -= chunk;

        process();
    }
}
