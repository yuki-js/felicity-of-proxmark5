#ifndef PM5_FPGA_SSC_H
#define PM5_FPGA_SSC_H

#include <stdint.h>

/* Configure the FPGA for ISO18092 listening, capture a short SSC/DMA
 * window, and return the captured byte count, the DMA remaining count, and
 * a sample of the received bytes. Returns 0 if the capture ran. */
int fpga_ssc_test(uint16_t *captured, uint16_t *remaining, uint8_t *sample, uint16_t sample_len);

#endif
