#include "board.h"

#include "at32f435_437_crm.h"
#include "at32f435_437_flash.h"
#include "at32f435_437_gpio.h"
#include "at32f435_437_pwc.h"

/* PM5 pin map, from the upstream PM5 GPIO configuration. */
#define POWER_GPIO              GPIOB
#define POWER_GPIO_CLOCK        CRM_GPIOB_PERIPH_CLOCK
#define POWER_PIN               GPIO_PINS_0

#define LED_GPIO                GPIOC
#define LED_GPIO_CLOCK          CRM_GPIOC_PERIPH_CLOCK
#define LED_PIN_A               GPIO_PINS_3
#define LED_PIN_B               GPIO_PINS_15
#define LED_PIN_C               GPIO_PINS_14
#define LED_PIN_D               GPIO_PINS_13
#define LED_PINS                (LED_PIN_A | LED_PIN_B | LED_PIN_C | LED_PIN_D)

#define BUTTON_GPIO             GPIOB
#define BUTTON_GPIO_CLOCK       CRM_GPIOB_PERIPH_CLOCK
#define BUTTON_PIN              GPIO_PINS_12

static void power_latch_init(void) {
    gpio_init_type init;

    crm_periph_clock_enable(POWER_GPIO_CLOCK, TRUE);

    /* Set the output data before changing the pin to output, so PB0 never
     * glitches low and releases the power latch. */
    gpio_bits_set(POWER_GPIO, POWER_PIN);

    gpio_default_para_init(&init);
    init.gpio_mode = GPIO_MODE_OUTPUT;
    init.gpio_out_type = GPIO_OUTPUT_PUSH_PULL;
    init.gpio_pull = GPIO_PULL_NONE;
    init.gpio_drive_strength = GPIO_DRIVE_STRENGTH_STRONGER;
    init.gpio_pins = POWER_PIN;
    gpio_init(POWER_GPIO, &init);
}

static void leds_init(void) {
    gpio_init_type init;

    crm_periph_clock_enable(LED_GPIO_CLOCK, TRUE);

    /* The LEDs are active low. Set them high before driving the pins. */
    gpio_bits_set(LED_GPIO, LED_PINS);

    gpio_default_para_init(&init);
    init.gpio_mode = GPIO_MODE_OUTPUT;
    init.gpio_out_type = GPIO_OUTPUT_OPEN_DRAIN;
    init.gpio_pull = GPIO_PULL_NONE;
    init.gpio_drive_strength = GPIO_DRIVE_STRENGTH_STRONGER;
    init.gpio_pins = LED_PINS;
    gpio_init(LED_GPIO, &init);
}

static void button_init(void) {
    gpio_init_type init;

    crm_periph_clock_enable(BUTTON_GPIO_CLOCK, TRUE);

    gpio_default_para_init(&init);
    init.gpio_mode = GPIO_MODE_INPUT;
    init.gpio_pull = GPIO_PULL_DOWN;
    init.gpio_pins = BUTTON_PIN;
    gpio_init(BUTTON_GPIO, &init);
}

/* 288 MHz from the 8 MHz crystal, as used by the PM5 bootrom and upstream
 * firmware. APB1/APB2 run at 144 MHz. */
static void clock_init(void) {
    crm_reset();

    crm_periph_clock_enable(CRM_PWC_PERIPH_CLOCK, TRUE);
    pwc_ldo_output_voltage_set(PWC_LDO_OUTPUT_1V3);
    flash_clock_divider_set(FLASH_CLOCK_DIV_3);

    crm_clock_source_enable(CRM_CLOCK_SOURCE_HEXT, TRUE);
    while (crm_hext_stable_wait() == ERROR) {
    }

    crm_pll_config(CRM_PLL_SOURCE_HEXT, 144, 1, CRM_PLL_FR_4);
    crm_clock_source_enable(CRM_CLOCK_SOURCE_PLL, TRUE);
    while (crm_flag_get(CRM_PLL_STABLE_FLAG) != SET) {
    }

    crm_ahb_div_set(CRM_AHB_DIV_1);
    crm_apb2_div_set(CRM_APB2_DIV_2);
    crm_apb1_div_set(CRM_APB1_DIV_2);

    crm_auto_step_mode_enable(TRUE);
    crm_sysclk_switch(CRM_SCLK_PLL);
    while (crm_sysclk_switch_status_get() != CRM_SCLK_PLL) {
    }
    crm_auto_step_mode_enable(FALSE);

    system_core_clock_update();
    flash_continue_read_enable(TRUE);
}

void board_init(void) {
    power_latch_init();
    clock_init();
    leds_init();
    button_init();
}

/* LED numbers: 0 = A (PC3), 1 = B (PC15), 2 = C (PC14), 3 = D (PC13). */
void board_led_set(int led, int on) {
    uint16_t pin;

    switch (led) {
    case 0:
        pin = LED_PIN_A;
        break;
    case 1:
        pin = LED_PIN_B;
        break;
    case 2:
        pin = LED_PIN_C;
        break;
    case 3:
        pin = LED_PIN_D;
        break;
    default:
        return;
    }

    /* The LEDs are active low. */
    if (on) {
        gpio_bits_reset(LED_GPIO, pin);
    } else {
        gpio_bits_set(LED_GPIO, pin);
    }
}

int board_button_pressed(void) {
    return gpio_input_data_bit_read(BUTTON_GPIO, BUTTON_PIN) == SET;
}

void board_power_off(void) {
    /* LEDs are active low. */
    gpio_bits_set(LED_GPIO, LED_PINS);
    __disable_irq();
    gpio_bits_reset(POWER_GPIO, POWER_PIN);
    for (;;) {
        __WFI();
    }
}

void board_delay_ms(uint32_t ms) {
    /* SysTick on AHB/8: 288 MHz / 8 = 36 MHz, or 36 ticks per microsecond.
     * This is the same clock source the Gowin JTAG code reconfigures. */
    uint32_t fac_us = system_core_clock / 8U / 1000000U;

    if (fac_us == 0) {
        fac_us = 1;
    }

    while (ms--) {
        uint32_t temp;

        SysTick->CTRL &= ~SysTick_CTRL_ENABLE_Msk;
        SysTick->CTRL &= ~SysTick_CTRL_CLKSOURCE_Msk;
        (void)SysTick->CTRL; /* clear a stale COUNTFLAG */
        SysTick->VAL = 0;
        SysTick->LOAD = 1000U * fac_us;
        SysTick->CTRL |= SysTick_CTRL_ENABLE_Msk;

        do {
            temp = SysTick->CTRL;
        } while ((temp & SysTick_CTRL_ENABLE_Msk) &&
                 !(temp & SysTick_CTRL_COUNTFLAG_Msk));

        SysTick->CTRL &= ~SysTick_CTRL_ENABLE_Msk;
        SysTick->VAL = 0;
    }
}

/* The bootrom keeps a 32-byte common area at the top of SRAM. */
#define PM5_COMMON_AREA_ADDR 0x2007ffe0u
#define PM5_COMMON_AREA_MAGIC 0x43334d50u /* "PM3C" */
#define PM5_COMMON_AREA_VERSION 1
#define PM5_COMMON_AREA_CMD_ENTER_FLASH_MODE 1

void board_reboot_to_bootloader(void) {
    volatile uint8_t *area = (volatile uint8_t *)PM5_COMMON_AREA_ADDR;

    /* Give the USB stack time to hand the acknowledgement to the host. */
    board_delay_ms(100);

    *(volatile uint32_t *)area = PM5_COMMON_AREA_MAGIC;
    area[4] = PM5_COMMON_AREA_VERSION;
    area[5] = PM5_COMMON_AREA_CMD_ENTER_FLASH_MODE;

    __DSB();
    __ISB();
    NVIC_SystemReset();

    for (;;) {
    }
}
