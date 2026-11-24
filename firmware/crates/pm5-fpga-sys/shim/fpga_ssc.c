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
#define FPGA_CMD_SET_PWR_PWM_LOW_COUNT (4u << 12)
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
/* Upper bound for the byte-at-a-time transceive capture loop. The caller's
 * buffer length decides when the RF response window ends; this cap only
 * stops the loop if the SSC stops clocking. */
#define SSC_TRANSCEIVE_TIMEOUT_ITERS 50000000u

static uint16_t ssc_dma_total_units;
/* Cached PM5 BOOST PWM low-count (12 bits). The Rust system owns the policy
 * default and runtime calibration; 0x800 is the FPGA reset value. */
static uint16_t hf_pwm_duty = 0x800;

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

static int hf_setup(void) {
    if (fpga_load() != 0) {
        return -1;
    }

    fpga_switch_init();
    cmd_gpio_init();
    cmd_spi_init();
    ssc_init(1);
    cmd_send(FPGA_CMD_SET_PWR_PWM_LOW_COUNT, hf_pwm_duty);
    return 0;
}

int fpga_hf_init(void) {
    return hf_setup();
}

int fpga_hf_field_on(void) {
    if (hf_setup() != 0) {
        return -1;
    }

    /* Field on without modulation while the card powers up. The caller waits
     * for the card startup time before starting the transaction. */
    cmd_send(FPGA_CMD_SET_CONFREG,
             FPGA_MAJOR_MODE_HF_ISO18092 | FPGA_HF_ISO18092_FLAG_READER |
                 FPGA_HF_ISO18092_FLAG_NOMOD);
    ssc_clock_start();
    return 0;
}

int fpga_hf_transceive(const uint8_t *tx, uint16_t tx_len, uint8_t *rx,
                       uint16_t max_len, uint16_t *out_len) {
    uint16_t captured = 0;

    if (out_len != 0) {
        *out_len = 0;
    }
    if (tx == 0 || tx_len == 0 || rx == 0 || max_len == 0) {
        return -1;
    }

    /* The caller supplies the full ISO18092 request, including preamble and
     * trailing bytes. This function only moves the bytes through the SSC. */
    cmd_send(FPGA_CMD_SET_CONFREG,
             FPGA_MAJOR_MODE_HF_ISO18092 | FPGA_HF_ISO18092_FLAG_READER);

    {
        uint32_t target = (ssc_clock_get() & ~7u) + 8;
        for (uint32_t i = 0; i < 1000000 && ssc_clock_get() < target; i++) {
        }
    }

    for (uint16_t i = 0; i < tx_len; i++) {
        if (ssc_tx_byte(tx[i]) != 0) {
            cmd_send(FPGA_CMD_SET_CONFREG, FPGA_MAJOR_MODE_OFF);
            return -1;
        }
    }

    cmd_send(FPGA_CMD_SET_CONFREG,
             FPGA_MAJOR_MODE_HF_ISO18092 | FPGA_HF_ISO18092_FLAG_READER |
                 FPGA_HF_ISO18092_FLAG_NOMOD);

    if ((SSC_SPI->sts & SPI_I2S_RDBF_FLAG) != 0) {
        (void)SSC_SPI->dt;
    }

    for (uint32_t i = 0; i < SSC_TRANSCEIVE_TIMEOUT_ITERS && captured < max_len; i++) {
        if ((SSC_SPI->sts & SPI_I2S_RDBF_FLAG) == 0) {
            continue;
        }
        rx[captured++] = (uint8_t)SSC_SPI->dt;
    }

    if (out_len != 0) {
        *out_len = captured;
    }
    return 0;
}

void fpga_hf_field_off(void) {
    cmd_send(FPGA_CMD_SET_CONFREG, FPGA_MAJOR_MODE_OFF);
}

int fpga_hf_set_pwm(uint16_t duty) {
    /* Cache the caller's value; hf_setup sends it on every reconfiguration. */
    hf_pwm_duty = duty & 0x0FFFu;
    return hf_setup();
}

int fpga_hf_target_start(void) {
    if (hf_setup() != 0) {
        return -1;
    }

    /* Listen to the external reader's field without driving our own. */
    cmd_send(FPGA_CMD_SET_CONFREG,
             FPGA_MAJOR_MODE_HF_ISO18092 | FPGA_HF_ISO18092_FLAG_NOMOD);
    ssc_clock_start();

    while ((SSC_SPI->sts & SPI_I2S_RDBF_FLAG) != 0) {
        (void)SSC_SPI->dt;
    }
    return 0;
}

int fpga_hf_target_read(uint8_t *value, uint32_t *clock) {
    if (value == 0 || clock == 0) {
        return -1;
    }
    if ((SSC_SPI->sts & SPI_I2S_RDBF_FLAG) == 0) {
        return 0;
    }
    *value = (uint8_t)SSC_SPI->dt;
    *clock = TMR2->cval;
    return 1;
}

uint32_t fpga_hf_target_clock(void) {
    return TMR2->cval;
}

int fpga_hf_target_send_at(uint32_t start_clock, const uint8_t *tx, uint16_t tx_len) {
    if (tx == 0 || tx_len == 0) {
        return -1;
    }

    /* Align the first preamble byte to an SSC byte boundary, as the upstream
     * reader does, then wait for the slot. */
    start_clock = (start_clock & ~7u) + 8u;

    /* Modulation enabled, reader power off: load modulation of the external
     * reader's field. */
    cmd_send(FPGA_CMD_SET_CONFREG, FPGA_MAJOR_MODE_HF_ISO18092);

    for (uint32_t i = 0; i < 20000000u; i++) {
        if ((int32_t)(TMR2->cval - start_clock) >= 0) {
            break;
        }
        if (i == 19999999u) {
            return -1;
        }
    }

    for (uint16_t i = 0; i < tx_len; i++) {
        if (ssc_tx_byte(tx[i]) != 0) {
            cmd_send(FPGA_CMD_SET_CONFREG, FPGA_MAJOR_MODE_OFF);
            return -1;
        }
    }

    cmd_send(FPGA_CMD_SET_CONFREG,
             FPGA_MAJOR_MODE_HF_ISO18092 | FPGA_HF_ISO18092_FLAG_NOMOD);

    while ((SSC_SPI->sts & SPI_I2S_RDBF_FLAG) != 0) {
        (void)SSC_SPI->dt;
    }
    return 0;
}

void fpga_hf_target_stop(void) {
    cmd_send(FPGA_CMD_SET_CONFREG, FPGA_MAJOR_MODE_OFF);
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
    } else if (mode == PM5_FPGA_SSC_LISTEN) {
        /* Target mode: no reader field, modulation disabled, demodulate the
         * external reader's field. */
        conf_word = FPGA_MAJOR_MODE_HF_ISO18092 | FPGA_HF_ISO18092_FLAG_NOMOD;
        wait_ms = 20;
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
    } else if (mode == PM5_FPGA_SSC_LISTEN) {
        for (uint16_t i = 0; i < sizeof(buf); i++) {
            if (buf[i] != 0) {
                sample_offset = i;
                break;
            }
        }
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
