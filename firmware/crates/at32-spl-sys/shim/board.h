#ifndef PM5_BOARD_H
#define PM5_BOARD_H

#include <stdint.h>

/* Latch the PM5 power supply, switch the core to 288 MHz, and initialise
 * the LEDs. Must run before any other peripheral setup. */
void board_init(void);

/* Drive one LED. 0 = A, 1 = B, 2 = C, 3 = D. The LEDs are active low. */
void board_led_set(int led, int on);

/* Returns non-zero while the board button is pressed. */
int board_button_pressed(void);

/* Ask the PM5 bootrom to enter flash mode on the next boot. Does not return. */
void board_reboot_to_bootloader(void);

/* Release the PM5 power latch. Does not return. */
void board_power_off(void);

/* Rough busy-wait delay for the board clock. */
void board_delay_ms(uint32_t ms);

#endif
