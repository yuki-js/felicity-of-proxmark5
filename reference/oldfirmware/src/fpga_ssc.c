#include "fpga_ssc.h"

#include <stdbool.h>
#include <string.h>

#include "board.h"
#include "fpga.h"

#include "at32f435_437_crm.h"
#include "at32f435_437_dma.h"
#include "at32f435_437_gpio.h"
#include "at32f435_437_spi.h"
#include "at32f435_437_tmr.h"

/* SSC: SPI4 in TI slave mode, clocked by the FPGA.
 * Command: SPI3 master, 16-bit command/data words. */
#define SSC_SPI             SPI4
#define SSC_SPI_CLOCK       CRM_SPI4_PERIPH_CLOCK
#define SSC_DMA             DMA1
#define SSC_DMA_CHANNEL     DMA1_CHANNEL1
#define SSC_DMA_MUX         DMA1MUX_CHANNEL1
#define SSC_DMA_CLOCK       CRM_DMA1_PERIPH_CLOCK
#define SSC_DMA_REQUEST     DMAMUX_DMAREQ_ID_SPI4_RX
#define SSC_DMA_DONE_FLAG   DMA1_FDT1_FLAG

#define CMD_SPI             SPI3
#define CMD_SPI_CLOCK       CRM_SPI3_PERIPH_CLOCK

#define FPGA_CMD_SET_CONFREG        (1u << 12)
#define FPGA_MAJOR_MODE_HF_SNIFF    (3u << 6)
#define FPGA_MAJOR_MODE_HF_ISO18092 (4u << 6)
#define FPGA_MAJOR_MODE_OFF         (7u << 6)
#define FPGA_HF_ISO18092_FLAG_NOMOD (1u)
#define FPGA_HF_ISO18092_FLAG_READER (4u)
#define FPGA_HF_ISO18092_FLAG_PROBE (8u)

#define SSC_FRAME_PIN       GPIO_PINS_6
#define SSC_FRAME_SOURCE    GPIO_PINS_SOURCE6
#define SSC_CLK_PIN         GPIO_PINS_7
#define SSC_CLK_SOURCE      GPIO_PINS_SOURCE7
#define SSC_DOUT_PIN        GPIO_PINS_8
#define SSC_DOUT_SOURCE     GPIO_PINS_SOURCE8
#define SSC_DIN_PIN         GPIO_PINS_9
#define SSC_DIN_SOURCE      GPIO_PINS_SOURCE9

#define CMD_SCK_GPIO        GPIOC
#define CMD_SCK_PIN         GPIO_PINS_10
#define CMD_SCK_SOURCE      GPIO_PINS_SOURCE10
#define CMD_MISO_GPIO       GPIOC
#define CMD_MISO_PIN        GPIO_PINS_11
#define CMD_MISO_SOURCE     GPIO_PINS_SOURCE11
#define CMD_MOSI_GPIO       GPIOC
#define CMD_MOSI_PIN        GPIO_PINS_12
#define CMD_MOSI_SOURCE     GPIO_PINS_SOURCE12
#define CMD_CS_GPIO         GPIOA
#define CMD_CS_PIN          GPIO_PINS_15

#define FPGA_SWITCH_GPIO    GPIOB
#define FPGA_SWITCH_PIN     GPIO_PINS_5

#define SSC_CAPTURE_BYTES   4096

#define FELICA_MAX_RF_FRAME_SIZE 260
#define FELICA_SYNC_16BIT   0xb24d
#define FELICA_CMD_POLLING  0x00
#define FELICA_RES_POLLING  0x01
/* sync 2 + length 1 + command 1 + IDm 8 + PMm 8 + CRC 2 */
#define FELICA_POLL_RESPONSE_LEN 22

enum {
    FELICA_STATE_UNSYNCD,
    FELICA_STATE_TRYING_SYNC,
    FELICA_STATE_GET_LENGTH,
    FELICA_STATE_GET_DATA,
    FELICA_STATE_GET_CRC,
    FELICA_STATE_FULL,
};

enum {
    FELICA_POLARITY_UNKNOWN = 0,
    FELICA_POLARITY_NORMAL = 1,
    FELICA_POLARITY_INVERTED = 2,
};

typedef struct {
    uint8_t state;
    uint16_t shift_reg;
    uint16_t shift_reg_inv;
    int pos_cnt;
    bool crc_ok;
    int rem_len;
    uint16_t len;
    uint8_t byte_offset;
    uint8_t polarity;
    uint8_t *frame;
} felica_frame_t;

static uint16_t ssc_dma_total_units;

/* The FeliCa frame state machine below is derived from the Proxmark3
 * armsrc/felica.c parser (GPLv3). The FPGA still emits the same LSB-first
 * demodulated byte stream. */
static uint8_t reflect8(uint8_t value) {
    return (uint8_t)(__RBIT(value) >> 24);
}

static uint16_t crc16_xmodem(const uint8_t *data, size_t len) {
    uint16_t crc = 0;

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

static bool felica_check_crc(const uint8_t *data, size_t len) {
    return crc16_xmodem(data, len) == 0;
}

static void felica_frame_reset(felica_frame_t *frame, uint8_t *buffer) {
    frame->state = FELICA_STATE_UNSYNCD;
    frame->shift_reg = 0;
    frame->shift_reg_inv = 0;
    frame->pos_cnt = 0;
    frame->crc_ok = false;
    frame->rem_len = 0;
    frame->len = 0;
    frame->byte_offset = 0;
    frame->polarity = FELICA_POLARITY_UNKNOWN;
    frame->frame = buffer;
}

static void felica_shift_in_byte(felica_frame_t *frame, uint8_t value) {
    for (uint8_t i = 0; i < frame->byte_offset; i++) {
        frame->frame[frame->pos_cnt] = (uint8_t)((frame->frame[frame->pos_cnt] << 1) + (value & 1));
        value >>= 1;
    }
    frame->pos_cnt++;
    frame->rem_len--;
    for (uint8_t i = frame->byte_offset; i < 8; i++) {
        frame->frame[frame->pos_cnt] = (uint8_t)((frame->frame[frame->pos_cnt] << 1) + (value & 1));
        value >>= 1;
    }
}

static void felica_process_byte(felica_frame_t *frame, uint8_t value) {
    switch (frame->state) {
        case FELICA_STATE_UNSYNCD:
            if (value > 0) {
                frame->shift_reg = reflect8(value);
                frame->shift_reg_inv = (uint8_t)~reflect8(value);
                frame->polarity = FELICA_POLARITY_UNKNOWN;
                frame->state = FELICA_STATE_TRYING_SYNC;
            }
            break;

        case FELICA_STATE_TRYING_SYNC: {
            uint8_t normal = value;
            uint8_t inverted = (uint8_t)~value;

            for (uint8_t i = 0; i < 8; i++) {
                bool sync_normal = frame->shift_reg == FELICA_SYNC_16BIT;
                bool sync_inverted = frame->shift_reg_inv == FELICA_SYNC_16BIT;

                if (sync_normal || sync_inverted) {
                    uint8_t shifted = sync_inverted ? inverted : normal;
                    frame->state = FELICA_STATE_GET_LENGTH;
                    frame->frame[0] = 0xb2;
                    frame->frame[1] = 0x4d;
                    frame->frame[2] = 0;
                    frame->byte_offset = i;
                    frame->polarity = sync_inverted ? FELICA_POLARITY_INVERTED : FELICA_POLARITY_NORMAL;
                    for (uint8_t j = i; j < 8; j++) {
                        frame->frame[2] = (uint8_t)((frame->frame[2] << 1) + (shifted & 1));
                        shifted >>= 1;
                    }
                    frame->pos_cnt = 2;
                    return;
                }

                frame->shift_reg = (uint16_t)((frame->shift_reg << 1) + (normal & 1));
                frame->shift_reg_inv = (uint16_t)((frame->shift_reg_inv << 1) + (inverted & 1));
                normal >>= 1;
                inverted >>= 1;
            }
            break;
        }

        case FELICA_STATE_GET_LENGTH:
            if (frame->polarity == FELICA_POLARITY_INVERTED) {
                value = (uint8_t)~value;
            }
            felica_shift_in_byte(frame, value);
            if (frame->frame[2] == 0 || (frame->frame[2] + 4 > FELICA_MAX_RF_FRAME_SIZE)) {
                felica_frame_reset(frame, frame->frame);
                break;
            }
            frame->rem_len = frame->frame[2] - 1;
            frame->len = (uint16_t)(frame->frame[2] + 4);
            frame->state = FELICA_STATE_GET_DATA;
            break;

        case FELICA_STATE_GET_DATA:
            if (frame->polarity == FELICA_POLARITY_INVERTED) {
                value = (uint8_t)~value;
            }
            felica_shift_in_byte(frame, value);
            if (frame->rem_len <= 0) {
                frame->state = FELICA_STATE_GET_CRC;
                frame->rem_len = 2;
            }
            break;

        case FELICA_STATE_GET_CRC:
            if (frame->polarity == FELICA_POLARITY_INVERTED) {
                value = (uint8_t)~value;
            }
            felica_shift_in_byte(frame, value);
            if (frame->rem_len <= 0) {
                frame->rem_len = 0;
                frame->crc_ok = frame->len >= 5 &&
                                felica_check_crc(frame->frame + 2, (size_t)frame->len - 2);
                frame->state = FELICA_STATE_FULL;
            }
            break;

        default:
            break;
    }
}

static void fpga_switch_init(void) {
    gpio_init_type init;

    crm_periph_clock_enable(CRM_GPIOB_PERIPH_CLOCK, TRUE);
    gpio_default_para_init(&init);
    init.gpio_out_type = GPIO_OUTPUT_PUSH_PULL;
    init.gpio_drive_strength = GPIO_DRIVE_STRENGTH_STRONGER;
    init.gpio_mode = GPIO_MODE_OUTPUT;
    init.gpio_pull = GPIO_PULL_NONE;
    init.gpio_pins = FPGA_SWITCH_PIN;
    gpio_init(FPGA_SWITCH_GPIO, &init);
    gpio_bits_set(FPGA_SWITCH_GPIO, FPGA_SWITCH_PIN); /* HF */
}

static void ssc_gpio_init(void) {
    gpio_init_type init;

    crm_periph_clock_enable(CRM_GPIOB_PERIPH_CLOCK, TRUE);

    gpio_default_para_init(&init);
    init.gpio_out_type = GPIO_OUTPUT_PUSH_PULL;
    init.gpio_drive_strength = GPIO_DRIVE_STRENGTH_STRONGER;
    init.gpio_mode = GPIO_MODE_MUX;
    init.gpio_pull = GPIO_PULL_DOWN;

    init.gpio_pins = SSC_FRAME_PIN;
    gpio_init(GPIOB, &init);
    gpio_pin_mux_config(GPIOB, SSC_FRAME_SOURCE, GPIO_MUX_6);

    init.gpio_pins = SSC_CLK_PIN;
    gpio_init(GPIOB, &init);
    gpio_pin_mux_config(GPIOB, SSC_CLK_SOURCE, GPIO_MUX_6);

    init.gpio_pins = SSC_DOUT_PIN;
    gpio_init(GPIOB, &init);
    gpio_pin_mux_config(GPIOB, SSC_DOUT_SOURCE, GPIO_MUX_6);

    init.gpio_pull = GPIO_PULL_UP;
    init.gpio_pins = SSC_DIN_PIN;
    gpio_init(GPIOB, &init);
    gpio_pin_mux_config(GPIOB, SSC_DIN_SOURCE, GPIO_MUX_6);
}

static void ssc_init(uint8_t width) {
    spi_init_type init;

    crm_periph_clock_enable(SSC_SPI_CLOCK, TRUE);
    ssc_gpio_init();

    spi_default_para_init(&init);
    init.transmission_mode = SPI_TRANSMIT_FULL_DUPLEX;
    init.master_slave_mode = SPI_MODE_SLAVE;
    init.mclk_freq_division = SPI_MCLK_DIV_8;
    init.first_bit_transmission = SPI_FIRST_BIT_MSB;
    init.frame_bit_num = width == 2 ? SPI_FRAME_16BIT : SPI_FRAME_8BIT;

    spi_i2s_reset(SSC_SPI);
    spi_init(SSC_SPI, &init);
    spi_ti_mode_enable(SSC_SPI, TRUE);
    spi_i2s_dma_receiver_enable(SSC_SPI, TRUE);

    /* FeliCa and the sniffer both deliver LSB-first samples. */
    SSC_SPI->ctrl1_bit.ltf = SPI_FIRST_BIT_LSB;
    SSC_SPI->ctrl1_bit.spien = TRUE;
}

static void cmd_gpio_init(void) {
    gpio_init_type init;

    crm_periph_clock_enable(CRM_GPIOA_PERIPH_CLOCK, TRUE);
    crm_periph_clock_enable(CRM_GPIOC_PERIPH_CLOCK, TRUE);

    gpio_default_para_init(&init);
    init.gpio_out_type = GPIO_OUTPUT_PUSH_PULL;
    init.gpio_drive_strength = GPIO_DRIVE_STRENGTH_STRONGER;
    init.gpio_mode = GPIO_MODE_MUX;
    init.gpio_pull = GPIO_PULL_NONE;

    init.gpio_pins = CMD_SCK_PIN;
    gpio_init(CMD_SCK_GPIO, &init);
    gpio_pin_mux_config(CMD_SCK_GPIO, CMD_SCK_SOURCE, GPIO_MUX_6);

    init.gpio_pins = CMD_MISO_PIN;
    gpio_init(CMD_MISO_GPIO, &init);
    gpio_pin_mux_config(CMD_MISO_GPIO, CMD_MISO_SOURCE, GPIO_MUX_6);

    init.gpio_pins = CMD_MOSI_PIN;
    gpio_init(CMD_MOSI_GPIO, &init);
    gpio_pin_mux_config(CMD_MOSI_GPIO, CMD_MOSI_SOURCE, GPIO_MUX_6);

    init.gpio_mode = GPIO_MODE_OUTPUT;
    init.gpio_pins = CMD_CS_PIN;
    gpio_init(CMD_CS_GPIO, &init);
    gpio_bits_set(CMD_CS_GPIO, CMD_CS_PIN);
}

static void cmd_spi_init(void) {
    spi_init_type init;

    crm_periph_clock_enable(CMD_SPI_CLOCK, TRUE);

    spi_default_para_init(&init);
    init.transmission_mode = SPI_TRANSMIT_FULL_DUPLEX;
    init.master_slave_mode = SPI_MODE_MASTER;
    init.mclk_freq_division = SPI_MCLK_DIV_4;
    init.first_bit_transmission = SPI_FIRST_BIT_MSB;
    init.frame_bit_num = SPI_FRAME_16BIT;
    init.clock_polarity = SPI_CLOCK_POLARITY_LOW;
    init.clock_phase = SPI_CLOCK_PHASE_1EDGE;
    init.cs_mode_selection = SPI_CS_SOFTWARE_MODE;
    spi_init(CMD_SPI, &init);
    spi_enable(CMD_SPI, TRUE);
}

static void cmd_send(uint16_t command, uint16_t value) {
    SSC_SPI->ctrl1_bit.spien = FALSE;

    gpio_bits_reset(CMD_CS_GPIO, CMD_CS_PIN);
    while (spi_i2s_flag_get(CMD_SPI, SPI_I2S_TDBE_FLAG) == RESET) {
    }
    spi_i2s_data_transmit(CMD_SPI, (uint16_t)(command | value));
    while (spi_i2s_flag_get(CMD_SPI, SPI_I2S_BF_FLAG) != RESET) {
    }
    gpio_bits_set(CMD_CS_GPIO, CMD_CS_PIN);

    SSC_SPI->ctrl1_bit.spien = TRUE;
}

static void dma_rx_start(uint8_t *buf, uint16_t len_bytes, uint8_t width) {
    dma_init_type init;
    uint16_t units = (uint16_t)(len_bytes / width);

    crm_periph_clock_enable(SSC_DMA_CLOCK, TRUE);
    dmamux_enable(SSC_DMA, TRUE);
    dma_reset(SSC_DMA_CHANNEL);

    dma_default_para_init(&init);

    ssc_dma_total_units = units;
    init.buffer_size = units;
    init.memory_inc_enable = TRUE;
    init.peripheral_inc_enable = FALSE;
    init.memory_data_width = width == 2 ? DMA_MEMORY_DATA_WIDTH_HALFWORD : DMA_MEMORY_DATA_WIDTH_BYTE;
    init.peripheral_data_width = width == 2 ? DMA_PERIPHERAL_DATA_WIDTH_HALFWORD : DMA_PERIPHERAL_DATA_WIDTH_BYTE;
    init.priority = DMA_PRIORITY_HIGH;
    init.loop_mode_enable = FALSE;
    init.memory_base_addr = (uint32_t)buf;
    init.peripheral_base_addr = (uint32_t)&SSC_SPI->dt;
    init.direction = DMA_DIR_PERIPHERAL_TO_MEMORY;
    dma_init(SSC_DMA_CHANNEL, &init);
    dmamux_init(SSC_DMA_MUX, SSC_DMA_REQUEST);

    SSC_DMA->clr = SSC_DMA_DONE_FLAG;
    SSC_DMA_CHANNEL->ctrl_bit.chen = 1;
}

static void ssc_clock_start(void) {
    gpio_init_type gpio_init_struct = {0};
    tmr_input_config_type input = {0};

    crm_periph_clock_enable(CRM_GPIOB_PERIPH_CLOCK, TRUE);
    crm_periph_clock_enable(CRM_TMR2_PERIPH_CLOCK, TRUE);

    gpio_init_struct.gpio_mode = GPIO_MODE_MUX;
    gpio_init_struct.gpio_out_type = GPIO_OUTPUT_PUSH_PULL;
    gpio_init_struct.gpio_pull = GPIO_PULL_NONE;
    gpio_init_struct.gpio_drive_strength = GPIO_DRIVE_STRENGTH_STRONGER;
    gpio_init_struct.gpio_pins = GPIO_PINS_3;
    gpio_init(GPIOB, &gpio_init_struct);
    gpio_pin_mux_config(GPIOB, GPIO_PINS_SOURCE3, GPIO_MUX_1);

    input.input_channel_select = TMR_SELECT_CHANNEL_2;
    input.input_mapped_select = TMR_CC_CHANNEL_MAPPED_DIRECT;
    input.input_polarity_select = TMR_INPUT_RISING_EDGE;
    tmr_input_channel_init(TMR2, &input, TMR_CHANNEL_INPUT_DIV_1);
    tmr_trigger_input_select(TMR2, TMR_SUB_INPUT_SEL_C2DF2);
    tmr_sub_mode_select(TMR2, TMR_SUB_EXTERNAL_CLOCK_MODE_A);
    tmr_32_bit_function_enable(TMR2, TRUE);
    tmr_base_init(TMR2, UINT32_MAX - 1, 0);
    tmr_cnt_dir_set(TMR2, TMR_COUNT_UP);
    tmr_counter_enable(TMR2, TRUE);
}

static uint32_t ssc_clock_get(void) {
    return TMR2->cval;
}

static int ssc_tx_byte(uint8_t value) {
    for (uint32_t i = 0; i < 1000000; i++) {
        if ((SSC_SPI->sts & SPI_I2S_TDBE_FLAG) != 0) {
            /* The frame is MSB-first while the SSC is configured LSB-first. */
            SSC_SPI->dt = (uint16_t)(__RBIT(value) >> 24);
            return 0;
        }
    }
    return -1;
}

int fpga_felica_poll(uint16_t system_code, uint8_t *idm, uint8_t *pmm,
                     fpga_felica_poll_result_t *result) {
    uint8_t frame_buffer[FELICA_MAX_RF_FRAME_SIZE];
    felica_frame_t frame;
    uint8_t poll[10] = {0xb2, 0x4d, 0x06, FELICA_CMD_POLLING, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00};
    uint16_t crc;

    if (result != 0) {
        result->status = 1;
        result->state = FELICA_STATE_UNSYNCD;
        result->len = 0;
        result->crc_ok = 0;
        result->raw_len = 0;
        memset(result->raw, 0, sizeof(result->raw));
    }

    if (fpga_load() != 0) {
        if (result != 0) {
            result->status = 2;
        }
        return -1;
    }

    fpga_switch_init();
    cmd_gpio_init();
    cmd_spi_init();
    ssc_init(1);

    /* Field on without modulation while the card powers up, as the upstream
     * reader does. The transmitter is enabled by the conf word written just
     * before the preamble. */
    cmd_send(FPGA_CMD_SET_CONFREG,
             FPGA_MAJOR_MODE_HF_ISO18092 | FPGA_HF_ISO18092_FLAG_READER |
                 FPGA_HF_ISO18092_FLAG_NOMOD);
    board_delay_ms(100);
    ssc_clock_start();

    /* The upstream reader writes the configuration word again immediately
     * before a transfer. This resets the FPGA's modulation/preamble state. */
    cmd_send(FPGA_CMD_SET_CONFREG,
             FPGA_MAJOR_MODE_HF_ISO18092 | FPGA_HF_ISO18092_FLAG_READER);

    /* Start the preamble on an SSC byte boundary, as the upstream reader
     * does, so the FPGA does not sample a partially shifted first byte. */
    {
        uint32_t target = (ssc_clock_get() & ~7u) + 8;
        for (uint32_t i = 0; i < 1000000 && ssc_clock_get() < target; i++) {
        }
    }

    poll[4] = (uint8_t)(system_code >> 8);
    poll[5] = (uint8_t)system_code;
    poll[6] = 0x00;
    poll[7] = 0x00;
    crc = crc16_xmodem(poll + 2, 6);
    poll[8] = (uint8_t)(crc >> 8);
    poll[9] = (uint8_t)(crc & 0xff);

    for (int i = 0; i < 6; i++) {
        if (ssc_tx_byte(0x00) != 0) {
            cmd_send(FPGA_CMD_SET_CONFREG, FPGA_MAJOR_MODE_OFF);
            return -1;
        }
    }
    for (int i = 0; i < (int)sizeof(poll); i++) {
        if (ssc_tx_byte(poll[i]) != 0) {
            cmd_send(FPGA_CMD_SET_CONFREG, FPGA_MAJOR_MODE_OFF);
            return -1;
        }
    }
    /* Two trailing zeros give the FPGA time to finish the last frame byte
     * before the configuration word switches from modulation to listening. */
    for (int i = 0; i < 2; i++) {
        if (ssc_tx_byte(0x00) != 0) {
            cmd_send(FPGA_CMD_SET_CONFREG, FPGA_MAJOR_MODE_OFF);
            return -1;
        }
    }

    cmd_send(FPGA_CMD_SET_CONFREG,
             FPGA_MAJOR_MODE_HF_ISO18092 | FPGA_HF_ISO18092_FLAG_READER | FPGA_HF_ISO18092_FLAG_NOMOD);

    if ((SSC_SPI->sts & SPI_I2S_RDBF_FLAG) != 0) {
        (void)SSC_SPI->dt;
    }

    felica_frame_reset(&frame, frame_buffer);
    uint8_t last_state = FELICA_STATE_UNSYNCD;
    uint16_t last_len = 0;
    uint8_t last_crc_ok = 0;
    bool got_frame = false;

    for (uint32_t i = 0; i < 2000000; i++) {
        if ((SSC_SPI->sts & SPI_I2S_RDBF_FLAG) == 0) {
            continue;
        }
        uint8_t value = (uint8_t)SSC_SPI->dt;
        /* The demodulator outputs zeros until the card answers. Start the
         * sample at the first non-zero byte, where the parser starts looking
         * for the sync pattern. */
        if (result != 0 && result->raw_len < sizeof(result->raw) &&
                (result->raw_len != 0 || value != 0)) {
            result->raw[result->raw_len++] = value;
        }
        felica_process_byte(&frame, value);

        /* The demodulator emits noise before the card answer. A false sync
         * in that noise yields an implausible length or command. Drop it
         * before it consumes the real response. */
        if (frame.state == FELICA_STATE_GET_DATA &&
                (frame.len != FELICA_POLL_RESPONSE_LEN ||
                 (frame.pos_cnt >= 4 && frame.frame[3] != FELICA_RES_POLLING))) {
            felica_frame_reset(&frame, frame_buffer);
            continue;
        }

        if (frame.state == FELICA_STATE_FULL) {
            last_state = frame.state;
            last_len = frame.len;
            last_crc_ok = frame.crc_ok ? 1 : 0;
            if (frame.crc_ok && frame.len == FELICA_POLL_RESPONSE_LEN &&
                    frame.frame[3] == FELICA_RES_POLLING) {
                got_frame = true;
                break;
            }
            /* A CRC failure means a false sync or a corrupt frame. Keep
             * listening for the real response, as the upstream reader does. */
            felica_frame_reset(&frame, frame_buffer);
        }
    }

    cmd_send(FPGA_CMD_SET_CONFREG, FPGA_MAJOR_MODE_OFF);

    if (result != 0) {
        if (last_state == FELICA_STATE_FULL) {
            result->state = last_state;
            result->len = last_len;
            result->crc_ok = last_crc_ok;
        } else {
            result->state = frame.state;
            result->len = frame.len;
            result->crc_ok = frame.crc_ok ? 1 : 0;
        }
    }

    if (!got_frame) {
        return 1;
    }

    memcpy(idm, frame.frame + 4, 8);
    memcpy(pmm, frame.frame + 12, 8);
    if (result != 0) {
        result->status = 0;
    }
    return 0;
}

static uint16_t sniffer_window_offset(const uint8_t *buf, uint16_t units) {
    uint32_t sum = 0;
    uint8_t average;
    uint16_t best = 0;
    int best_delta = -1;

    for (uint16_t i = 0; i < units; i++) {
        uint8_t lo = buf[i * 2];
        uint8_t hi = buf[i * 2 + 1];
        sum += lo > hi ? lo : hi;
    }
    average = (uint8_t)(sum / units);

    for (uint16_t i = 0; i < units; i++) {
        uint8_t lo = buf[i * 2];
        uint8_t hi = buf[i * 2 + 1];
        int value = lo > hi ? lo : hi;
        int delta = value > average ? value - average : average - value;
        if (delta > best_delta) {
            best_delta = delta;
            best = i;
        }
    }

    if (best > 8) {
        return (uint16_t)((best - 8) * 2);
    }
    return 0;
}

int fpga_ssc_test(uint8_t mode, uint16_t *captured, uint16_t *remaining,
                  uint8_t *sample, uint16_t sample_len) {
    uint8_t buf[SSC_CAPTURE_BYTES];
    uint8_t width = mode == PM5_FPGA_SSC_SNIFF ? 2 : 1;
    uint16_t remaining_units;
    uint16_t conf_word;
    uint16_t sample_offset = 0;
    int wait_ms;

    if (fpga_load() != 0) {
        return -1;
    }

    fpga_switch_init();
    cmd_gpio_init();
    cmd_spi_init();
    ssc_init(width);

    if (mode == PM5_FPGA_SSC_SNIFF) {
        conf_word = FPGA_MAJOR_MODE_HF_SNIFF;
        wait_ms = 100;
    } else if (mode == PM5_FPGA_SSC_PROBE) {
        conf_word = FPGA_MAJOR_MODE_HF_ISO18092 | FPGA_HF_ISO18092_FLAG_READER |
                    FPGA_HF_ISO18092_FLAG_NOMOD | FPGA_HF_ISO18092_FLAG_PROBE;
        wait_ms = 100;
    } else {
        conf_word = FPGA_MAJOR_MODE_HF_ISO18092 | FPGA_HF_ISO18092_FLAG_READER | FPGA_HF_ISO18092_FLAG_NOMOD;
        wait_ms = 20;
    }

    cmd_send(FPGA_CMD_SET_CONFREG, conf_word);
    board_delay_ms(wait_ms);

    memset(buf, 0, sizeof(buf));
    dma_rx_start(buf, sizeof(buf), width);

    for (int i = 0; i < 200; i++) {
        if ((SSC_DMA->sts & SSC_DMA_DONE_FLAG) != 0) {
            break;
        }
        board_delay_ms(1);
    }

    remaining_units = (uint16_t)SSC_DMA_CHANNEL->dtcnt_bit.cnt;
    *captured = (uint16_t)((ssc_dma_total_units - remaining_units) * width);
    *remaining = (uint16_t)(remaining_units * width);

    if (mode == PM5_FPGA_SSC_SNIFF && ssc_dma_total_units > 0) {
        sample_offset = sniffer_window_offset(buf, ssc_dma_total_units);
        if (sample_offset + sample_len > sizeof(buf)) {
            sample_offset = (uint16_t)(sizeof(buf) - sample_len);
        }
    }
    if (sample_len > 0) {
        memcpy(sample, buf + sample_offset, sample_len);
    }

    SSC_DMA_CHANNEL->ctrl_bit.chen = 0;
    cmd_send(FPGA_CMD_SET_CONFREG, FPGA_MAJOR_MODE_OFF);

    return 0;
}
