#ifndef PM5_FPGA_SSC_H
#define PM5_FPGA_SSC_H

#include <stdint.h>

enum {
    PM5_FPGA_SSC_FELICA = 0,
    PM5_FPGA_SSC_SNIFF = 1,
    PM5_FPGA_SSC_PROBE = 2,
    /* Diagnostic: send one FeliCa poll and return the raw reply window. */
    PM5_FPGA_SSC_POLL = 3,
    /* Diagnostic: send one FeliCa poll and return the probe envelope. */
    PM5_FPGA_SSC_POLL_PROBE = 4,
    /* Diagnostic: stream the probe envelope while the poll is transmitted. */
    PM5_FPGA_SSC_TX_PROBE = 5,
};

/* Configure the FPGA for the requested HF mode, capture a short SSC/DMA
 * window, and return the captured byte count, the DMA remaining byte count,
 * and a sample of the received bytes. Returns 0 if the capture ran. */
int fpga_ssc_test(uint8_t mode, uint16_t *captured, uint16_t *remaining,
                  uint8_t *sample, uint16_t sample_len);

/* Send one FeliCa Polling request and copy the raw SSC reply bytes into buf.
 * The bytes start at the first non-zero sample. Returns 0 when the transaction
 * ran (out_len may be 0), -1 on FPGA or SPI setup failure. */
int fpga_felica_capture(uint16_t system_code, uint8_t *buf, uint16_t max_len,
                        uint16_t *out_len);

/* Same transaction as fpga_felica_capture, but the FPGA streams the envelope
 * peak-to-peak instead of demodulated bits. Used to tell "no card" apart from
 * "demodulator not locking". */
int fpga_felica_probe_capture(uint16_t system_code, uint8_t *buf, uint16_t max_len,
                              uint16_t *out_len);

/* Stream the probe envelope while the polling request is transmitted. */
int fpga_felica_tx_probe(uint16_t system_code, uint8_t *buf, uint16_t max_len,
                         uint16_t *out_len);

#endif
