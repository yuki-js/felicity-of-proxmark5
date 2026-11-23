//! ISO14443A (Type A) framing and commands.
//!
//! This module is reserved for the ABF implementation. The host protocol
//! has a command number for REQA, but the FPGA mode and SSC sequence are
//! not implemented yet. FeliCa comes first; ISO14443B follows on the same
//! RF transport. ISO14443A will use its own frame types and CRC, not the
//! FeliCa parser.
