#ifndef PM5_FPGA_H
#define PM5_FPGA_H

#include <stdint.h>

/* Load fpga_pm5.bin into the Gowin FPGA SRAM if it is not loaded yet.
 * Returns 0 on success. */
int fpga_load(void);

/* Read the Gowin IDCODE, USERCODE, and raw status register over JTAG.
 * This loads the bitstream first when necessary. Returns 0 on success. */
int fpga_read_info(uint32_t *idcode, uint32_t *usercode, uint32_t *status);

#endif
