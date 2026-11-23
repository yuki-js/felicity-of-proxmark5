#ifndef PM5_USB_CDC_H
#define PM5_USB_CDC_H

#include <stdint.h>

int usb_cdc_init(void);
int usb_cdc_connected(void);

/* Non-blocking: returns the number of bytes copied to buf, or 0. USB CDC
 * packets are at most 64 bytes. */
int usb_cdc_read(uint8_t *buf, uint16_t max_len);

/* Blocking: returns 0 when the whole frame has been handed to the host. */
int usb_cdc_write(const uint8_t *data, uint16_t len);

#endif
