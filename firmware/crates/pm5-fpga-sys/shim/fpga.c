#include "fpga.h"

#include "fpga_compat.h"
#include "fpga_gw_jtag.h"

#include "at32f435_437_crm.h"
#include "at32f435_437_gpio.h"

static const uint8_t *bitstream;
static uint32_t bitstream_len;
static int fpga_loaded;

void fpga_set_bitstream(const uint8_t *data, uint32_t len) {
    bitstream = data;
    bitstream_len = len;
}

static void fpga_24mhz_init(void) {
    gpio_init_type init;

    crm_periph_clock_enable(CRM_GPIOA_PERIPH_CLOCK, TRUE);

    gpio_default_para_init(&init);
    init.gpio_drive_strength = GPIO_DRIVE_STRENGTH_STRONGER;
    init.gpio_out_type = GPIO_OUTPUT_PUSH_PULL;
    init.gpio_mode = GPIO_MODE_MUX;
    init.gpio_pull = GPIO_PULL_NONE;
    init.gpio_pins = GPIO_PINS_8;
    gpio_pin_mux_config(GPIOA, GPIO_PINS_SOURCE8, GPIO_MUX_0);
    gpio_init(GPIOA, &init);

    /* 288 MHz / 3 / 4 = 24 MHz. */
    crm_clkout_div_set(CRM_CLKOUT_INDEX_1, CRM_CLKOUT_DIV1_3, CRM_CLKOUT_DIV2_4);
    crm_clock_out1_set(CRM_CLKOUT1_PLL);
}

static void fpga_jtag_gpio_init(void) {
    gpio_init_type init;

    crm_periph_clock_enable(CRM_GPIOA_PERIPH_CLOCK, TRUE);
    crm_periph_clock_enable(CRM_GPIOC_PERIPH_CLOCK, TRUE);
    crm_periph_clock_enable(CRM_GPIOD_PERIPH_CLOCK, TRUE);

    gpio_default_para_init(&init);
    init.gpio_out_type = GPIO_OUTPUT_PUSH_PULL;
    init.gpio_drive_strength = GPIO_DRIVE_STRENGTH_STRONGER;
    init.gpio_mode = GPIO_MODE_OUTPUT;

    init.gpio_pull = GPIO_PULL_DOWN;
    init.gpio_pins = AT32_GPIO_FPGA_JTAG_TCK_PIN;
    gpio_init(AT32_GPIO_FPGA_JTAG_TCK, &init);

    init.gpio_pull = GPIO_PULL_UP;
    init.gpio_pins = AT32_GPIO_FPGA_JTAG_TMS_PIN;
    gpio_init(AT32_GPIO_FPGA_JTAG_TMS, &init);

    init.gpio_pins = AT32_GPIO_FPGA_JTAG_TDI_PIN;
    gpio_init(AT32_GPIO_FPGA_JTAG_TDI, &init);

    init.gpio_pins = AT32_GPIO_FPGA_JTAG_SEL_PIN;
    gpio_init(AT32_GPIO_FPGA_JTAG_SEL, &init);

    init.gpio_mode = GPIO_MODE_INPUT;
    init.gpio_pull = GPIO_PULL_NONE;
    init.gpio_pins = AT32_GPIO_FPGA_JTAG_TDO_PIN;
    gpio_init(AT32_GPIO_FPGA_JTAG_TDO, &init);
}

int fpga_load(void) {
    gowin_config_ctx_t ctx = {0};

    if (fpga_loaded) {
        return 0;
    }

    if (bitstream == 0 || bitstream_len == 0) {
        return -1;
    }

    fpga_24mhz_init();
    fpga_jtag_gpio_init();

    ctx.tx_pos = 0;
    ctx.tx_total = bitstream_len;
    ctx.is_cfg_sram = true;

    gowin_jtag_start_config(&ctx);
    if (ctx.status != GOWIN_JTAG_OK) {
        return -1;
    }

    gowin_jtag_config_write((uint8_t *)bitstream, bitstream_len, &ctx);
    if (ctx.status != GOWIN_JTAG_OK) {
        return -1;
    }

    gowin_jtag_stop_config(&ctx);
    if (ctx.status != GOWIN_JTAG_OK) {
        return -1;
    }

    fpga_loaded = 1;
    return 0;
}

int fpga_read_info(uint32_t *idcode, uint32_t *usercode, uint32_t *status) {
    if (fpga_load() != 0) {
        return -1;
    }

    /* The SSC/command test can leave the shared PC10-PC12/PA15 pins in SPI
     * mode, so restore the JTAG GPIO configuration before every read. */
    fpga_jtag_gpio_init();
    if (gowin_jtag_init() != GOWIN_JTAG_OK) {
        return -1;
    }

    *idcode = gowin_jtag_get_idcode();
    *usercode = gowin_jtag_read_usercode();
    *status = gowin_jtag_read_status();

    gowin_jtag_deinit();
    return 0;
}
