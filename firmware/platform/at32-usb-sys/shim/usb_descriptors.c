#include "usb_descriptors.h"

/* The USB descriptor bytes live in Rust (`src/descriptors.rs`). These getters
 * only wrap the pointer and length pairs in the `usbd_desc_t` shape the vendor
 * device stack expects.
 *
 * The VID/PID match the PM5 bootrom so the same host-side rules and
 * /dev/ttyACM* handling keep working. The product string identifies this
 * firmware, and the manufacturer string stays "proxmark.org" because
 * ModemManager ignores that string.
 */

static usbd_desc_t device_descriptor;
static usbd_desc_t config_descriptor;
static usbd_desc_t lang_descriptor;
static usbd_desc_t manufacturer_descriptor;
static usbd_desc_t product_descriptor;
static usbd_desc_t serial_descriptor;

static usbd_desc_t *device_descriptor_get(void) {
    device_descriptor.length = usb_descriptor_device_len();
    device_descriptor.descriptor = (uint8_t *)usb_descriptor_device_ptr();
    return &device_descriptor;
}

static usbd_desc_t *config_descriptor_get(void) {
    config_descriptor.length = usb_descriptor_config_len();
    config_descriptor.descriptor = (uint8_t *)usb_descriptor_config_ptr();
    return &config_descriptor;
}

static usbd_desc_t *lang_descriptor_get(void) {
    lang_descriptor.length = usb_descriptor_lang_len();
    lang_descriptor.descriptor = (uint8_t *)usb_descriptor_lang_ptr();
    return &lang_descriptor;
}

static usbd_desc_t *manufacturer_descriptor_get(void) {
    manufacturer_descriptor.length = usb_descriptor_manufacturer_len();
    manufacturer_descriptor.descriptor = (uint8_t *)usb_descriptor_manufacturer_ptr();
    return &manufacturer_descriptor;
}

static usbd_desc_t *product_descriptor_get(void) {
    product_descriptor.length = usb_descriptor_product_len();
    product_descriptor.descriptor = (uint8_t *)usb_descriptor_product_ptr();
    return &product_descriptor;
}

static usbd_desc_t *serial_descriptor_get(void) {
    serial_descriptor.length = usb_descriptor_serial_len();
    serial_descriptor.descriptor = (uint8_t *)usb_descriptor_serial_ptr();
    return &serial_descriptor;
}

usbd_desc_handler cdc_desc_handler = {
    .get_device_descriptor = device_descriptor_get,
    .get_device_qualifier = NULL,
    .get_device_configuration = config_descriptor_get,
    .get_device_other_speed = NULL,
    .get_device_lang_id = lang_descriptor_get,
    .get_device_manufacturer_string = manufacturer_descriptor_get,
    .get_device_product_string = product_descriptor_get,
    .get_device_serial_string = serial_descriptor_get,
    .get_device_interface_string = NULL,
    .get_device_config_string = NULL,
};
