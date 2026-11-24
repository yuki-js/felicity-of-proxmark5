#ifndef PM5_USB_DESCRIPTORS_H
#define PM5_USB_DESCRIPTORS_H

#include <stdint.h>

#include "usbd_core.h"

/* Descriptor bytes, implemented in Rust (`src/descriptors.rs`). Each pair
 * returns the start of the descriptor and its length in bytes. */
const uint8_t *usb_descriptor_device_ptr(void);
uint16_t usb_descriptor_device_len(void);
const uint8_t *usb_descriptor_config_ptr(void);
uint16_t usb_descriptor_config_len(void);
const uint8_t *usb_descriptor_lang_ptr(void);
uint16_t usb_descriptor_lang_len(void);
const uint8_t *usb_descriptor_manufacturer_ptr(void);
uint16_t usb_descriptor_manufacturer_len(void);
const uint8_t *usb_descriptor_product_ptr(void);
uint16_t usb_descriptor_product_len(void);
const uint8_t *usb_descriptor_serial_ptr(void);
uint16_t usb_descriptor_serial_len(void);

extern usbd_desc_handler cdc_desc_handler;

#endif
