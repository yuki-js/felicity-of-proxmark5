//! USB device, configuration, and string descriptors for the PM5 CDC ACM
//! interface.
//!
//! The USB host reads these bytes during enumeration, so they are the contract
//! between the firmware and the host driver. The bytes live in Rust and the C
//! shim only wraps the pointer and length pairs in the vendor `usbd_desc_t`
//! type.
//!
//! The VID/PID match the PM5 bootrom so the same host-side rules and
//! `/dev/ttyACM*` handling keep working. The product string identifies this
//! firmware. The manufacturer string stays "proxmark.org" because
//! ModemManager ignores that string.

/// Total length of [`CONFIG_DESCRIPTOR`] in bytes, including the
/// configuration, interface, class, and endpoint descriptors.
pub const CONFIG_DESCRIPTOR_TOTAL_LENGTH: usize = 67;

/// Device descriptor: VID 0x9ac4, PID 0x4b8f, bcdDevice 1.00, one
/// configuration, three strings.
pub static DEVICE_DESCRIPTOR: [u8; 18] = [
    18,   /* bLength */
    0x01, /* DEVICE */
    0x00, 0x02, /* bcdUSB 2.00 */
    0x02, /* class: CDC */
    0x00, /* subclass */
    0x00, /* protocol */
    64,   /* bMaxPacketSize0 */
    0xc4, 0x9a, /* idVendor 0x9ac4 */
    0x8f, 0x4b, /* idProduct 0x4b8f */
    0x00, 0x01, /* bcdDevice 1.00 */
    1,    /* iManufacturer */
    2,    /* iProduct */
    3,    /* iSerialNumber */
    1,    /* bNumConfigurations */
];

/// Configuration descriptor and every descriptor below it: one communication
/// class interface, one data class interface, and three endpoints.
pub static CONFIG_DESCRIPTOR: [u8; CONFIG_DESCRIPTOR_TOTAL_LENGTH] = [
    /* Configuration descriptor. */
    9,
    0x02,
    (CONFIG_DESCRIPTOR_TOTAL_LENGTH & 0xff) as u8,
    (CONFIG_DESCRIPTOR_TOTAL_LENGTH >> 8) as u8,
    2,    /* bNumInterfaces */
    1,    /* bConfigurationValue */
    0,    /* iConfiguration */
    0x80, /* bus powered */
    0xfa, /* 500 mA */
    /* Communication class interface. */
    9,
    0x04,
    0,    /* bInterfaceNumber */
    0,    /* bAlternateSetting */
    1,    /* bNumEndpoints */
    0x02, /* CDC communication */
    0x02, /* ACM */
    0x01, /* V.25ter */
    0,    /* iInterface */
    /* Header functional descriptor. */
    5,
    0x24,
    0x00,
    0x10,
    0x01,
    /* ACM functional descriptor: Set/Get_Line_Coding and serial state. */
    4,
    0x24,
    0x02,
    0x02,
    /* Union functional descriptor: interface 1 is the data interface. */
    5,
    0x24,
    0x06,
    0x00,
    0x01,
    /* Call management functional descriptor. */
    5,
    0x24,
    0x01,
    0x00,
    0x01,
    /* Notification endpoint. This firmware does not send notifications. */
    7,
    0x05,
    0x82,
    0x03,
    0x08,
    0x00,
    0xff,
    /* Data class interface. */
    9,
    0x04,
    1,    /* bInterfaceNumber */
    0,    /* bAlternateSetting */
    2,    /* bNumEndpoints */
    0x0a, /* CDC data */
    0x00, /* subclass */
    0x00, /* protocol */
    0,    /* iInterface */
    /* Bulk OUT endpoint. */
    7,
    0x05,
    0x01,
    0x02,
    0x40,
    0x00,
    0x00,
    /* Bulk IN endpoint. */
    7,
    0x05,
    0x81,
    0x02,
    0x40,
    0x00,
    0x00,
];

/// Supported language IDs: US English.
pub static LANG_DESCRIPTOR: [u8; 4] = [4, 0x03, 0x09, 0x04];

/// "proxmark.org" as UTF-16LE.
pub static MANUFACTURER_DESCRIPTOR: [u8; 26] = [
    26, 0x03, b'p', 0x00, b'r', 0x00, b'o', 0x00, b'x', 0x00, b'm', 0x00, b'a', 0x00, b'r', 0x00,
    b'k', 0x00, b'.', 0x00, b'o', 0x00, b'r', 0x00, b'g', 0x00,
];

/// "PM5 Felicity" as UTF-16LE.
pub static PRODUCT_DESCRIPTOR: [u8; 26] = [
    26, 0x03, b'P', 0x00, b'M', 0x00, b'5', 0x00, b' ', 0x00, b'F', 0x00, b'e', 0x00, b'l', 0x00,
    b'i', 0x00, b'c', 0x00, b'i', 0x00, b't', 0x00, b'y', 0x00,
];

/// "0001" as UTF-16LE.
pub static SERIAL_DESCRIPTOR: [u8; 10] = [10, 0x03, b'0', 0x00, b'0', 0x00, b'0', 0x00, b'1', 0x00];

/// Returns the device descriptor bytes.
#[unsafe(no_mangle)]
pub extern "C" fn usb_descriptor_device_ptr() -> *const u8 {
    DEVICE_DESCRIPTOR.as_ptr()
}

/// Returns the device descriptor length in bytes.
#[unsafe(no_mangle)]
pub extern "C" fn usb_descriptor_device_len() -> u16 {
    DEVICE_DESCRIPTOR.len() as u16
}

/// Returns the configuration descriptor bytes.
#[unsafe(no_mangle)]
pub extern "C" fn usb_descriptor_config_ptr() -> *const u8 {
    CONFIG_DESCRIPTOR.as_ptr()
}

/// Returns the configuration descriptor length in bytes.
#[unsafe(no_mangle)]
pub extern "C" fn usb_descriptor_config_len() -> u16 {
    CONFIG_DESCRIPTOR.len() as u16
}

/// Returns the language ID descriptor bytes.
#[unsafe(no_mangle)]
pub extern "C" fn usb_descriptor_lang_ptr() -> *const u8 {
    LANG_DESCRIPTOR.as_ptr()
}

/// Returns the language ID descriptor length in bytes.
#[unsafe(no_mangle)]
pub extern "C" fn usb_descriptor_lang_len() -> u16 {
    LANG_DESCRIPTOR.len() as u16
}

/// Returns the manufacturer string descriptor bytes.
#[unsafe(no_mangle)]
pub extern "C" fn usb_descriptor_manufacturer_ptr() -> *const u8 {
    MANUFACTURER_DESCRIPTOR.as_ptr()
}

/// Returns the manufacturer string descriptor length in bytes.
#[unsafe(no_mangle)]
pub extern "C" fn usb_descriptor_manufacturer_len() -> u16 {
    MANUFACTURER_DESCRIPTOR.len() as u16
}

/// Returns the product string descriptor bytes.
#[unsafe(no_mangle)]
pub extern "C" fn usb_descriptor_product_ptr() -> *const u8 {
    PRODUCT_DESCRIPTOR.as_ptr()
}

/// Returns the product string descriptor length in bytes.
#[unsafe(no_mangle)]
pub extern "C" fn usb_descriptor_product_len() -> u16 {
    PRODUCT_DESCRIPTOR.len() as u16
}

/// Returns the serial number string descriptor bytes.
#[unsafe(no_mangle)]
pub extern "C" fn usb_descriptor_serial_ptr() -> *const u8 {
    SERIAL_DESCRIPTOR.as_ptr()
}

/// Returns the serial number string descriptor length in bytes.
#[unsafe(no_mangle)]
pub extern "C" fn usb_descriptor_serial_len() -> u16 {
    SERIAL_DESCRIPTOR.len() as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decodes the UTF-16LE payload that follows the two-byte string
    /// descriptor header.
    fn utf16le_text(descriptor: &[u8]) -> std::string::String {
        let units: std::vec::Vec<u16> = descriptor[2..]
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        std::string::String::from_utf16(&units).expect("valid UTF-16")
    }

    #[test]
    fn device_descriptor_identifies_pm5() {
        assert_eq!(DEVICE_DESCRIPTOR.len(), 18);
        assert_eq!(usb_descriptor_device_len(), 18);
        assert_eq!(usb_descriptor_device_ptr(), DEVICE_DESCRIPTOR.as_ptr());
        assert_eq!(DEVICE_DESCRIPTOR[0], 18); /* bLength */
        assert_eq!(DEVICE_DESCRIPTOR[1], 0x01); /* DEVICE */
        assert_eq!(&DEVICE_DESCRIPTOR[8..10], &[0xc4, 0x9a]); /* VID 0x9ac4 */
        assert_eq!(&DEVICE_DESCRIPTOR[10..12], &[0x8f, 0x4b]); /* PID 0x4b8f */
        assert_eq!(DEVICE_DESCRIPTOR[17], 1); /* bNumConfigurations */
    }

    #[test]
    fn configuration_descriptor_declares_its_total_length() {
        assert_eq!(CONFIG_DESCRIPTOR.len(), CONFIG_DESCRIPTOR_TOTAL_LENGTH);
        assert_eq!(
            usb_descriptor_config_len() as usize,
            CONFIG_DESCRIPTOR_TOTAL_LENGTH
        );
        assert_eq!(usb_descriptor_config_ptr(), CONFIG_DESCRIPTOR.as_ptr());
        assert_eq!(CONFIG_DESCRIPTOR[0], 9); /* bLength */
        assert_eq!(CONFIG_DESCRIPTOR[1], 0x02); /* CONFIGURATION */
        /* wTotalLength is little endian. */
        let total = u16::from_le_bytes([CONFIG_DESCRIPTOR[2], CONFIG_DESCRIPTOR[3]]);
        assert_eq!(total as usize, CONFIG_DESCRIPTOR_TOTAL_LENGTH);
        assert_eq!(CONFIG_DESCRIPTOR[4], 2); /* bNumInterfaces */
    }

    #[test]
    fn string_descriptors_carry_the_expected_text() {
        assert_eq!(usb_descriptor_lang_len(), 4);
        assert_eq!(LANG_DESCRIPTOR, [4, 0x03, 0x09, 0x04]);
        assert_eq!(usb_descriptor_lang_ptr(), LANG_DESCRIPTOR.as_ptr());

        assert_eq!(usb_descriptor_manufacturer_len(), 26);
        assert_eq!(MANUFACTURER_DESCRIPTOR[0], 26); /* bLength */
        assert_eq!(MANUFACTURER_DESCRIPTOR[1], 0x03); /* STRING */
        assert_eq!(utf16le_text(&MANUFACTURER_DESCRIPTOR), "proxmark.org");

        assert_eq!(usb_descriptor_product_len(), 26);
        assert_eq!(PRODUCT_DESCRIPTOR[0], 26); /* bLength */
        assert_eq!(PRODUCT_DESCRIPTOR[1], 0x03); /* STRING */
        assert_eq!(utf16le_text(&PRODUCT_DESCRIPTOR), "PM5 Felicity");

        assert_eq!(usb_descriptor_serial_len(), 10);
        assert_eq!(SERIAL_DESCRIPTOR[0], 10); /* bLength */
        assert_eq!(SERIAL_DESCRIPTOR[1], 0x03); /* STRING */
        assert_eq!(utf16le_text(&SERIAL_DESCRIPTOR), "0001");
    }
}
