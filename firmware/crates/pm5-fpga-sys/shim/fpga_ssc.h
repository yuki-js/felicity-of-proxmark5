#ifndef PM5_FPGA_SSC_H
#define PM5_FPGA_SSC_H

#include <stdint.h>

enum {
    PM5_FPGA_SSC_HF_READER = 0,
    PM5_FPGA_SSC_SNIFF = 1,
    PM5_FPGA_SSC_PROBE = 2,
    PM5_FPGA_SSC_LISTEN = 3,
};

/* Load the FPGA bitstream and configure the HF pins, command SPI, and SSC.
 * Idempotent. Returns 0 on success. */
int fpga_hf_init(void);

/* Field on in ISO18092 reader mode without modulation, and start the SSC
 * clock. The caller waits for the card startup time. */
int fpga_hf_field_on(void);

/* Send the caller's full request bytes through the SSC, switch to listening,
 * and capture up to max_len bytes. The caller owns the preamble and trailing
 * bytes. Returns 0 when the transaction ran. */
int fpga_hf_transceive(const uint8_t *tx, uint16_t tx_len, uint8_t *rx,
                       uint16_t max_len, uint16_t *out_len);

/* Turn the HF field off. */
void fpga_hf_field_off(void);

/* Set the PM5 BOOST PWM low-count (12 bits). Returns 0 on success. */
int fpga_hf_set_pwm(uint16_t duty);

/* Start ISO18092 target listen mode: no reader field, modulation disabled,
 * SSC clock running. Returns 0 on success. */
int fpga_hf_target_start(void);

/* Read one demodulated SSC byte and the TMR2 clock at the read. Returns 1
 * when a byte was read, 0 when the SSC has no data, and -1 on bad arguments. */
int fpga_hf_target_read(uint8_t *value, uint32_t *clock);

/* Current TMR2 clock, in SSC bit ticks. */
uint32_t fpga_hf_target_clock(void);

/* Wait until start_clock, switch to target transmit (load modulation), send
 * the caller's preamble and frame bytes, then return to listen. Returns 0 on
 * success. */
int fpga_hf_target_send_at(uint32_t start_clock, const uint8_t *tx, uint16_t tx_len);

/* Stop target mode and turn the FPGA off. */
void fpga_hf_target_stop(void);

/* Configure the FPGA for the requested diagnostic mode, capture a short
 * SSC/DMA window, and return the captured byte count, the DMA remaining byte
 * count, and a sample of the received bytes. Returns 0 if the capture ran. */
int fpga_ssc_test(uint8_t mode, uint16_t *captured, uint16_t *remaining,
                  uint8_t *sample, uint16_t sample_len);

#endif
