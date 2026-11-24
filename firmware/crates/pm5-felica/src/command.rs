//! FeliCa command and response numbers.

/// Polling request command.
pub const CMD_POLLING: u8 = 0x00;
/// Polling response command.
pub const RES_POLLING: u8 = 0x01;
/// Request Service command (U-MAN 4.4.3).
pub const CMD_REQUEST_SERVICE: u8 = 0x02;
/// Request Service response (U-MAN 4.4.3).
pub const RES_REQUEST_SERVICE: u8 = 0x03;
/// Request Response command (U-MAN 4.4.4).
pub const CMD_REQUEST_RESPONSE: u8 = 0x04;
/// Request Response response (U-MAN 4.4.4).
pub const RES_REQUEST_RESPONSE: u8 = 0x05;
/// Read Without Encryption command (U-MAN 4.4.5).
pub const CMD_READ_WITHOUT_ENCRYPTION: u8 = 0x06;
/// Read Without Encryption response (U-MAN 4.4.5).
pub const RES_READ_WITHOUT_ENCRYPTION: u8 = 0x07;
