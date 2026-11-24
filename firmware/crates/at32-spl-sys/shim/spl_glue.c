#include <stdint.h>

#include "at32f435_437_crm.h"
#include "at32f435_437_flash.h"
#include "at32f435_437_gpio.h"
#include "at32f435_437_pwc.h"

/* Thin wrappers around SPL macros and static inline helpers. No board or
 * protocol logic lives here. */

static gpio_type *gpio_port(uint8_t port) {
    switch (port) {
    case 0:
        return GPIOA;
    case 1:
        return GPIOB;
    case 2:
        return GPIOC;
    default:
        return GPIOD;
    }
}

void spl_gpio_clock_enable(uint8_t port) {
    crm_periph_clock_type clock;

    switch (port) {
    case 0:
        clock = CRM_GPIOA_PERIPH_CLOCK;
        break;
    case 1:
        clock = CRM_GPIOB_PERIPH_CLOCK;
        break;
    case 2:
        clock = CRM_GPIOC_PERIPH_CLOCK;
        break;
    default:
        clock = CRM_GPIOD_PERIPH_CLOCK;
        break;
    }
    crm_periph_clock_enable(clock, TRUE);
}

void spl_gpio_set(uint8_t port, uint32_t pins) {
    gpio_bits_set(gpio_port(port), (uint16_t)pins);
}

void spl_gpio_reset(uint8_t port, uint32_t pins) {
    gpio_bits_reset(gpio_port(port), (uint16_t)pins);
}

uint32_t spl_gpio_read(uint8_t port) {
    return gpio_port(port)->idt;
}

void spl_gpio_output_init(uint8_t port, uint32_t pins, uint8_t open_drain,
                          uint8_t pull) {
    gpio_init_type init;

    gpio_default_para_init(&init);
    init.gpio_mode = GPIO_MODE_OUTPUT;
    init.gpio_out_type = open_drain ? GPIO_OUTPUT_OPEN_DRAIN : GPIO_OUTPUT_PUSH_PULL;
    init.gpio_pull = (gpio_pull_type)pull;
    init.gpio_drive_strength = GPIO_DRIVE_STRENGTH_STRONGER;
    init.gpio_pins = pins;
    gpio_init(gpio_port(port), &init);
}

void spl_gpio_input_init(uint8_t port, uint32_t pins, uint8_t pull) {
    gpio_init_type init;

    gpio_default_para_init(&init);
    init.gpio_mode = GPIO_MODE_INPUT;
    init.gpio_out_type = GPIO_OUTPUT_PUSH_PULL;
    init.gpio_pull = (gpio_pull_type)pull;
    init.gpio_drive_strength = GPIO_DRIVE_STRENGTH_STRONGER;
    init.gpio_pins = pins;
    gpio_init(gpio_port(port), &init);
}

void spl_gpio_mux_init(uint8_t port, uint32_t pins, uint8_t pull) {
    gpio_init_type init;

    gpio_default_para_init(&init);
    init.gpio_mode = GPIO_MODE_MUX;
    init.gpio_out_type = GPIO_OUTPUT_PUSH_PULL;
    init.gpio_pull = (gpio_pull_type)pull;
    init.gpio_drive_strength = GPIO_DRIVE_STRENGTH_STRONGER;
    init.gpio_pins = pins;
    gpio_init(gpio_port(port), &init);
}

void spl_gpio_mux(uint8_t port, uint8_t source, uint8_t mux) {
    gpio_pin_mux_config(gpio_port(port), (gpio_pins_source_type)source,
                        (gpio_mux_sel_type)mux);
}

void spl_pwc_ldo_1v3(void) {
    pwc_ldo_output_voltage_set(PWC_LDO_OUTPUT_1V3);
}

void spl_flash_div_3(void) {
    flash_clock_divider_set(FLASH_CLOCK_DIV_3);
}

uint32_t spl_system_core_clock(void) {
    return system_core_clock;
}
