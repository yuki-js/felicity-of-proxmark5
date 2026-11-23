#ifndef PM5_FPGA_H
#define PM5_FPGA_H

#include <stdint.h>

/* Register the bitstream that fpga_load() writes into the Gowin SRAM. The
 * pointer must stay valid; the Rust side points at include_bytes! data. */
void fpga_set_bitstream(const uint8_t *data, uint32_t len);

/* Load the registered bitstream into the Gowin FPGA SRAM if it is not loaded
 * yet. Returns 0 on success. */
int fpga_load(void);

/* Read the Gowin IDCODE, USERCODE, and raw status register over JTAG. This
 * loads the bitstream first when necessary. Returns 0 on success. */
int fpga_read_info(uint32_t *idcode, uint32_t *usercode, uint32_t *status);

#endif
