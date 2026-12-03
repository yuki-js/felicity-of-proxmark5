//! USART/UART SPL wrappers from `at32f435_437_usart.h`.
//!
//! Only the polled functions needed by the BWM UART spike are exposed. The
//! real BWM driver should add DMA and a ring buffer instead of growing this
//! module.

use core::ffi::c_void;

/// `UART4_BASE`: `APB1PERIPH_BASE + 0x4C00`.
pub const UART4_BASE: usize = 0x4000_4C00;

/// `USART_DATA_8BITS`.
pub const USART_DATA_8BITS: u32 = 0x01;
/// `USART_STOP_1_BIT`.
pub const USART_STOP_1_BIT: u32 = 0x00;
/// `USART_PARITY_NONE`.
pub const USART_PARITY_NONE: u32 = 0x00;

/// `USART_ROERR_FLAG`: receiver overrun error.
pub const USART_ROERR_FLAG: u32 = 0x0000_0008;
/// `USART_RDBF_FLAG`: receive data buffer full.
pub const USART_RDBF_FLAG: u32 = 0x0000_0020;
/// `USART_TDC_FLAG`: transmit data complete.
pub const USART_TDC_FLAG: u32 = 0x0000_0040;
/// `USART_TDBE_FLAG`: transmit data buffer empty.
pub const USART_TDBE_FLAG: u32 = 0x0000_0080;

unsafe extern "C" {
    /// Initialises the frame format and the baud divider.
    pub fn usart_init(usart: *mut c_void, baud_rate: u32, data_bit: u32, stop_bit: u32);

    /// Sets the parity mode.
    pub fn usart_parity_selection_config(usart: *mut c_void, parity: u32);

    /// Enables or disables the USART.
    pub fn usart_enable(usart: *mut c_void, state: u32);

    /// Enables or disables the transmitter.
    pub fn usart_transmitter_enable(usart: *mut c_void, state: u32);

    /// Enables or disables the receiver.
    pub fn usart_receiver_enable(usart: *mut c_void, state: u32);

    /// Enables or disables the DMA receiver request.
    pub fn usart_dma_receiver_enable(usart: *mut c_void, state: u32);

    /// Writes one data word.
    pub fn usart_data_transmit(usart: *mut c_void, data: u16);

    /// Reads one data word.
    pub fn usart_data_receive(usart: *mut c_void) -> u16;

    /// Reads one status flag.
    pub fn usart_flag_get(usart: *mut c_void, flag: u32) -> u32;
}
