#ifndef PM5_BOARD_H
#define PM5_BOARD_H

#include <stdint.h>

/* Latch the PM5 power supply, switch the core to 288 MHz, and initialise
 * the LEDs. Must run before any other peripheral setup. */
void board_init(void);

/* LED A is active low. */
void board_led_a(int on);

/* Ask the PM5 bootrom to enter flash mode on the next boot. Does not return. */
void board_reboot_to_bootloader(void);

/* Rough busy-wait delay for the board clock. */
void board_delay_ms(uint32_t ms);

#endif
