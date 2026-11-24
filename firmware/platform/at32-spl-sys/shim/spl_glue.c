#include <stdint.h>
#include <stddef.h>

#include "at32f435_437_crm.h"
#include "at32f435_437_dma.h"
#include "at32f435_437_flash.h"
#include "at32f435_437_gpio.h"
#include "at32f435_437_pwc.h"
#include "at32f435_437_spi.h"
#include "at32f435_437_tmr.h"

/* Compile-time checks for the Rust mirrors in src/lib.rs.
 *
 * arm-none-eabi-gcc uses short enums, so every vendor enum takes only as many
 * bytes as its declared values need. `dma_dir_type` holds
 * DMA_DIR_MEMORY_TO_MEMORY = 0x4000, so it is two bytes; the other enums used
 * in the init structs stay within a byte. These asserts fail the build if the
 * layout, an enum width, or a field order stops matching the vendor headers. */
_Static_assert(sizeof(confirm_state) == 1, "confirm_state is one byte");
_Static_assert(sizeof(dma_dir_type) == 2,
               "dma_dir_type is two bytes (DMA_DIR_MEMORY_TO_MEMORY = 0x4000)");
_Static_assert(sizeof(dma_peripheral_data_size_type) == 1,
               "dma_peripheral_data_size_type is one byte");
_Static_assert(sizeof(dma_memory_data_size_type) == 1,
               "dma_memory_data_size_type is one byte");
_Static_assert(sizeof(dma_priority_level_type) == 1,
               "dma_priority_level_type is one byte");
_Static_assert(sizeof(tmr_channel_select_type) == 1,
               "tmr_channel_select_type is one byte");
_Static_assert(sizeof(tmr_input_polarity_type) == 1,
               "tmr_input_polarity_type is one byte");
_Static_assert(sizeof(tmr_input_direction_mapped_type) == 1,
               "tmr_input_direction_mapped_type is one byte");

_Static_assert(sizeof(dma_init_type) == 20, "dma_init_type size");
_Static_assert(offsetof(dma_init_type, peripheral_base_addr) == 0,
               "dma_init_type peripheral_base_addr offset");
_Static_assert(offsetof(dma_init_type, memory_base_addr) == 4,
               "dma_init_type memory_base_addr offset");
_Static_assert(offsetof(dma_init_type, direction) == 8,
               "dma_init_type direction offset");
_Static_assert(offsetof(dma_init_type, buffer_size) == 10,
               "dma_init_type buffer_size offset");
_Static_assert(offsetof(dma_init_type, peripheral_inc_enable) == 12,
               "dma_init_type peripheral_inc_enable offset");
_Static_assert(offsetof(dma_init_type, memory_inc_enable) == 13,
               "dma_init_type memory_inc_enable offset");
_Static_assert(offsetof(dma_init_type, peripheral_data_width) == 14,
               "dma_init_type peripheral_data_width offset");
_Static_assert(offsetof(dma_init_type, memory_data_width) == 15,
               "dma_init_type memory_data_width offset");
_Static_assert(offsetof(dma_init_type, loop_mode_enable) == 16,
               "dma_init_type loop_mode_enable offset");
_Static_assert(offsetof(dma_init_type, priority) == 17,
               "dma_init_type priority offset");

_Static_assert(sizeof(tmr_input_config_type) == 4, "tmr_input_config_type size");
_Static_assert(offsetof(tmr_input_config_type, input_channel_select) == 0,
               "tmr_input_config_type input_channel_select offset");
_Static_assert(offsetof(tmr_input_config_type, input_polarity_select) == 1,
               "tmr_input_config_type input_polarity_select offset");
_Static_assert(offsetof(tmr_input_config_type, input_mapped_select) == 2,
               "tmr_input_config_type input_mapped_select offset");
_Static_assert(offsetof(tmr_input_config_type, input_filter_value) == 3,
               "tmr_input_config_type input_filter_value offset");

_Static_assert(sizeof(spi_init_type) == 8, "spi_init_type size");
_Static_assert(offsetof(spi_init_type, transmission_mode) == 0,
               "spi_init_type transmission_mode offset");
_Static_assert(offsetof(spi_init_type, master_slave_mode) == 1,
               "spi_init_type master_slave_mode offset");
_Static_assert(offsetof(spi_init_type, mclk_freq_division) == 2,
               "spi_init_type mclk_freq_division offset");
_Static_assert(offsetof(spi_init_type, first_bit_transmission) == 3,
               "spi_init_type first_bit_transmission offset");
_Static_assert(offsetof(spi_init_type, frame_bit_num) == 4,
               "spi_init_type frame_bit_num offset");
_Static_assert(offsetof(spi_init_type, clock_polarity) == 5,
               "spi_init_type clock_polarity offset");
_Static_assert(offsetof(spi_init_type, clock_phase) == 6,
               "spi_init_type clock_phase offset");
_Static_assert(offsetof(spi_init_type, cs_mode_selection) == 7,
               "spi_init_type cs_mode_selection offset");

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
