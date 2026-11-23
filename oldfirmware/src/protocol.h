#ifndef PM5_PROTOCOL_H
#define PM5_PROTOCOL_H

#include <stddef.h>
#include <stdint.h>

#include "fpga_ssc.h"

typedef int (*pm5_write_fn)(const uint8_t *data, uint16_t len);
typedef void (*pm5_reboot_fn)(void);
typedef int (*pm5_fpga_info_fn)(uint32_t *idcode, uint32_t *usercode, uint32_t *status);
typedef int (*pm5_fpga_ssc_fn)(uint8_t mode, uint16_t *captured, uint16_t *remaining,
                              uint8_t *sample, uint16_t sample_len);
typedef int (*pm5_felica_poll_fn)(uint16_t system_code, uint8_t *idm, uint8_t *pmm,
                                 fpga_felica_poll_result_t *result);

void protocol_init(pm5_write_fn write_fn, pm5_reboot_fn reboot_fn,
                   pm5_fpga_info_fn fpga_info_fn, pm5_fpga_ssc_fn fpga_ssc_fn,
                   pm5_felica_poll_fn felica_poll_fn);

/* Feed bytes from USB CDC in any chunking. Complete frames are answered by
 * calling the write function passed to protocol_init(). */
void protocol_feed(const uint8_t *data, size_t len);

#endif
