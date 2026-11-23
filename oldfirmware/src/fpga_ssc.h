#ifndef PM5_FPGA_SSC_H
#define PM5_FPGA_SSC_H

#include <stdint.h>

enum {
    PM5_FPGA_SSC_FELICA = 0,
    PM5_FPGA_SSC_SNIFF = 1,
    PM5_FPGA_SSC_PROBE = 2,
};

/* Configure the FPGA for the requested HF mode, capture a short SSC/DMA
 * window, and return the captured byte count, the DMA remaining byte count,
 * and a sample of the received bytes. Returns 0 if the capture ran. */
int fpga_ssc_test(uint8_t mode, uint16_t *captured, uint16_t *remaining,
                  uint8_t *sample, uint16_t sample_len);

typedef struct {
    uint8_t status;
    uint8_t state;
    uint16_t len;
    uint8_t crc_ok;
    uint8_t raw_len;
    uint8_t raw[16];
} fpga_felica_poll_result_t;

/* Send one FeliCa Polling request and copy the IDm/PMm from the response.
 * Returns 0 on success, 1 on no/invalid response, -1 on hardware setup error.
 * The result also carries the parser state and the first raw SSC bytes for
 * diagnostics. */
int fpga_felica_poll(uint16_t system_code, uint8_t *idm, uint8_t *pmm,
                     fpga_felica_poll_result_t *result);

#endif
