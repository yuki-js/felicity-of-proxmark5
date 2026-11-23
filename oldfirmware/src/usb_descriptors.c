#include "usb_descriptors.h"

#include <stdint.h>

/* USB CDC ACM descriptors for the PM5 application.
 *
 * The VID/PID match the PM5 bootrom so the same host-side rules and
 * /dev/ttyACM* handling keep working. The product string identifies this
 * firmware, and the manufacturer string stays "proxmark.org" because
 * ModemManager ignores that string.
 */

#define USB_CDC_CFG_TOTAL_LENGTH 67

static const uint8_t device_descriptor[18] = {
    18,     /* bLength */
    0x01,   /* DEVICE */
    0x00, 0x02, /* bcdUSB 2.00 */
    0x02,   /* class: CDC */
    0x00,   /* subclass */
    0x00,   /* protocol */
    64,     /* bMaxPacketSize0 */
    0xc4, 0x9a, /* idVendor 0x9ac4 */
    0x8f, 0x4b, /* idProduct 0x4b8f */
    0x00, 0x01, /* bcdDevice 1.00 */
    1,      /* iManufacturer */
    2,      /* iProduct */
    3,      /* iSerialNumber */
    1,      /* bNumConfigurations */
};

static const uint8_t config_descriptor[USB_CDC_CFG_TOTAL_LENGTH] = {
    /* Configuration descriptor. */
    9, 0x02,
    USB_CDC_CFG_TOTAL_LENGTH & 0xff, USB_CDC_CFG_TOTAL_LENGTH >> 8,
    2,      /* bNumInterfaces */
    1,      /* bConfigurationValue */
    0,      /* iConfiguration */
    0x80,   /* bus powered */
    0xfa,   /* 500 mA */

    /* Communication class interface. */
    9, 0x04,
    0,      /* bInterfaceNumber */
    0,      /* bAlternateSetting */
    1,      /* bNumEndpoints */
    0x02,   /* CDC communication */
    0x02,   /* ACM */
    0x01,   /* V.25ter */
    0,      /* iInterface */

    /* Header functional descriptor. */
    5, 0x24, 0x00, 0x10, 0x01,

    /* ACM functional descriptor: Set/Get_Line_Coding and serial state. */
    4, 0x24, 0x02, 0x02,

    /* Union functional descriptor: interface 1 is the data interface. */
    5, 0x24, 0x06, 0x00, 0x01,

    /* Call management functional descriptor. */
    5, 0x24, 0x01, 0x00, 0x01,

    /* Notification endpoint. This firmware does not send notifications. */
    7, 0x05, 0x82, 0x03, 0x08, 0x00, 0xff,

    /* Data class interface. */
    9, 0x04,
    1,      /* bInterfaceNumber */
    0,      /* bAlternateSetting */
    2,      /* bNumEndpoints */
    0x0a,   /* CDC data */
    0x00,   /* subclass */
    0x00,   /* protocol */
    0,      /* iInterface */

    /* Bulk OUT endpoint. */
    7, 0x05, 0x01, 0x02, 0x40, 0x00, 0x00,

    /* Bulk IN endpoint. */
    7, 0x05, 0x81, 0x02, 0x40, 0x00, 0x00,
};

static const uint8_t lang_descriptor[4] = {
    4, 0x03, 0x09, 0x04,
};

/* "proxmark.org" */
static const uint8_t manufacturer_descriptor[26] = {
    26, 0x03,
    'p', 0, 'r', 0, 'o', 0, 'x', 0, 'm', 0, 'a', 0, 'r', 0, 'k', 0, '.', 0, 'o', 0, 'r', 0, 'g', 0,
};

/* "PM5 Felicity" */
static const uint8_t product_descriptor[26] = {
    26, 0x03,
    'P', 0, 'M', 0, '5', 0, ' ', 0, 'F', 0, 'e', 0, 'l', 0, 'i', 0, 'c', 0, 'i', 0, 't', 0, 'y', 0,
};

/* "0001" */
static const uint8_t serial_descriptor[10] = {
    10, 0x03,
    '0', 0, '0', 0, '0', 0, '1', 0,
};

static usbd_desc_t *device_descriptor_get(void) {
    static usbd_desc_t desc = {
        .length = sizeof(device_descriptor),
        .descriptor = (uint8_t *)device_descriptor,
    };
    return &desc;
}

static usbd_desc_t *config_descriptor_get(void) {
    static usbd_desc_t desc = {
        .length = sizeof(config_descriptor),
        .descriptor = (uint8_t *)config_descriptor,
    };
    return &desc;
}

static usbd_desc_t *lang_descriptor_get(void) {
    static usbd_desc_t desc = {
        .length = sizeof(lang_descriptor),
        .descriptor = (uint8_t *)lang_descriptor,
    };
    return &desc;
}

static usbd_desc_t *manufacturer_descriptor_get(void) {
    static usbd_desc_t desc = {
        .length = sizeof(manufacturer_descriptor),
        .descriptor = (uint8_t *)manufacturer_descriptor,
    };
    return &desc;
}

static usbd_desc_t *product_descriptor_get(void) {
    static usbd_desc_t desc = {
        .length = sizeof(product_descriptor),
        .descriptor = (uint8_t *)product_descriptor,
    };
    return &desc;
}

static usbd_desc_t *serial_descriptor_get(void) {
    static usbd_desc_t desc = {
        .length = sizeof(serial_descriptor),
        .descriptor = (uint8_t *)serial_descriptor,
    };
    return &desc;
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
