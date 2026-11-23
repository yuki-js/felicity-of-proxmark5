#ifndef PM5_FPGA_COMPAT_H
#define PM5_FPGA_COMPAT_H

#include <stdbool.h>
#include <stdint.h>

#include "board.h"
#include "at32f435_437_gpio.h"

#define ARRAYLEN(x) (sizeof(x) / sizeof((x)[0]))
/* The FPGA SRAM configuration does not program the MCU flash, so the JTAG
 * bit-banger can run from flash. Keep the attribute empty instead of adding a
 * .ramfunc copy section to the Rust linker script. */
#define RAMFUNC

/* PM5 FPGA JTAG pins. */
#define AT32_GPIO_FPGA_JTAG_TCK      GPIOC
#define AT32_GPIO_FPGA_JTAG_TCK_PIN  GPIO_PINS_10
#define AT32_GPIO_FPGA_JTAG_TMS      GPIOA
#define AT32_GPIO_FPGA_JTAG_TMS_PIN  GPIO_PINS_15
#define AT32_GPIO_FPGA_JTAG_TDO      GPIOC
#define AT32_GPIO_FPGA_JTAG_TDO_PIN  GPIO_PINS_11
#define AT32_GPIO_FPGA_JTAG_TDI      GPIOC
#define AT32_GPIO_FPGA_JTAG_TDI_PIN  GPIO_PINS_12
#define AT32_GPIO_FPGA_JTAG_SEL      GPIOD
#define AT32_GPIO_FPGA_JTAG_SEL_PIN  GPIO_PINS_2

static inline bool GpioInputStatus(const gpio_type *gpio_x, uint16_t pins) {
    return pins == (pins & gpio_x->idt);
}

#define SpinDelay(ms) board_delay_ms(ms)

#endif
