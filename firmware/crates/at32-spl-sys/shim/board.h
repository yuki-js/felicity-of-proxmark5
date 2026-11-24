#ifndef PM5_BOARD_H
#define PM5_BOARD_H

#include <stdint.h>

/* Millisecond delay. Implemented in Rust (pm5-system) and called from the
 * vendor USB and Gowin shims. */
void board_delay_ms(uint32_t ms);

#endif
