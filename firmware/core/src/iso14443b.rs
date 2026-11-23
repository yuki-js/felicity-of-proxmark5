//! ISO14443B (Type B) framing and commands.
//!
//! This module is reserved for the ABF implementation. The host protocol
//! already defines `ISO14443B_REQB`; the BSP and the frame codec will be
//! added after the FeliCa path is stable. ISO14443B keeps its own frame
//! types and CRC-B, not the FeliCa parser.
