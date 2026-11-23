#ifndef PM5_BOARD_H
#define PM5_BOARD_H

#include <stdint.h>

/* board_init() latches the PM5 power supply, switches the core to 288 MHz,
 * and initialises the LEDs and the power button. It must run before USB. */
void board_init(void);

/* LED A is active low. It is used as a USB-configured indicator. */
void board_led_a(int on);

/* Ask the PM5 bootrom to enter flash mode on the next boot. This writes the
 * bootrom common area and resets the MCU; it does not return. */
void board_reboot_to_bootloader(void);

/* Rough busy-wait delay. It is only used by the USB stack's remote-wakeup
 * path, so it does not need to be precise. */
void board_delay_ms(uint32_t ms);

#endif
