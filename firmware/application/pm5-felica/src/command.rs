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
/// Write Without Encryption command.
pub const CMD_WRITE_WITHOUT_ENCRYPTION: u8 = 0x08;
/// Write Without Encryption response.
pub const RES_WRITE_WITHOUT_ENCRYPTION: u8 = 0x09;
/// Search Service Code command.
pub const CMD_SEARCH_SERVICE_CODE: u8 = 0x0A;
/// Search Service Code response.
pub const RES_SEARCH_SERVICE_CODE: u8 = 0x0B;
/// Request System Code command.
pub const CMD_REQUEST_SYSTEM_CODE: u8 = 0x0C;
/// Request System Code response.
pub const RES_REQUEST_SYSTEM_CODE: u8 = 0x0D;
/// Authentication1 command (DES).
pub const CMD_AUTHENTICATION1: u8 = 0x10;
/// Authentication1 response (DES).
pub const RES_AUTHENTICATION1: u8 = 0x11;
/// Authentication2 command (DES).
pub const CMD_AUTHENTICATION2: u8 = 0x12;
/// Authentication2 response (DES).
pub const RES_AUTHENTICATION2: u8 = 0x13;
/// Read command (DES secure messaging).
pub const CMD_READ: u8 = 0x14;
/// Read response (DES secure messaging).
pub const RES_READ: u8 = 0x15;
/// Write command (DES secure messaging).
pub const CMD_WRITE: u8 = 0x16;
/// Write response (DES secure messaging).
pub const RES_WRITE: u8 = 0x17;
/// Request Service v2 command.
pub const CMD_REQUEST_SERVICE_V2: u8 = 0x32;
/// Request Service v2 response.
pub const RES_REQUEST_SERVICE_V2: u8 = 0x33;
/// Get System Status command.
pub const CMD_GET_SYSTEM_STATUS: u8 = 0x38;
/// Get System Status response.
pub const RES_GET_SYSTEM_STATUS: u8 = 0x39;
/// Request Specification Version command.
pub const CMD_REQUEST_SPECIFICATION_VERSION: u8 = 0x3C;
/// Request Specification Version response.
pub const RES_REQUEST_SPECIFICATION_VERSION: u8 = 0x3D;
/// Reset Mode command.
pub const CMD_RESET_MODE: u8 = 0x3E;
/// Reset Mode response.
pub const RES_RESET_MODE: u8 = 0x3F;
