#ifndef PM5_FPGA_H
#define PM5_FPGA_H

#include <stdint.h>

/* Load the embedded bitstream if needed. Implemented in Rust; the SSC shim
 * calls it before any HF transaction. Returns 0 on success. */
int fpga_load(void);

#endif
