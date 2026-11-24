#![no_std]
//! Raw C ABI for the AT32 USB CDC device library.
//!
//! The C shim (`shim/usb_cdc.c`) owns the vendor USB stack, the interrupt
//! handler, and the CDC ring buffers. Rust only sees a byte pipe.
//!
//! The descriptor bytes and the OTG pin setup are board data, not stack
//! handling, so they live in Rust: `src/descriptors.rs` holds the device,
//! configuration, and string descriptors that the C getters wrap in
//! `usbd_desc_t`, and `src/usb_pins.rs` initialises PB14/PB15 for OTG2.

#[cfg(test)]
extern crate std;

mod descriptors;
/* The SPL symbols only exist in the final firmware image, so the host test
 * build is the only other configuration that compiles this module. */
#[cfg(any(target_os = "none", test))]
mod usb_pins;

unsafe extern "C" {
    /// Initialises the USB pins, clock, device, and CDC class.
    /// Returns 0 on success.
    pub fn usb_cdc_init() -> i32;

    /// Returns non-zero when the host has configured the CDC interface.
    pub fn usb_cdc_connected() -> i32;

    /// Non-blocking read. Returns the number of bytes copied, or 0.
    pub fn usb_cdc_read(buf: *mut u8, max_len: u16) -> i32;

    /// Blocking write. Returns 0 when the whole frame was handed to the host.
    pub fn usb_cdc_write(data: *const u8, len: u16) -> i32;

    /// Last `usbd_init` status. USB_OK is 0.
    pub fn usb_cdc_status_get() -> i32;
}
