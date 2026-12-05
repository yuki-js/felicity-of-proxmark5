//! FeliCa target session: the active System and command dispatch.
//!
//! The session owns the FeliCa specification state (which System is active)
//! and turns a request frame into a response frame. The application only
//! supplies the profile, feeds frames, and applies its own timing.

use super::card::{
    read_without_encryption_response_for, request_response_response_for,
    request_service_response_for, request_system_code_response_for,
    search_service_code_response_for, write_without_encryption_response_for,
};
use crate::command::{
    CMD_POLLING, CMD_READ_WITHOUT_ENCRYPTION, CMD_REQUEST_RESPONSE, CMD_REQUEST_SERVICE,
    CMD_REQUEST_SYSTEM_CODE, CMD_SEARCH_SERVICE_CODE, CMD_WRITE_WITHOUT_ENCRYPTION,
};
use crate::frame::MAX_FRAME;
use crate::profile::CardProfile;

/// One response from a [`TargetSession`].
pub struct TargetReply {
    /// Response frame, including the target preamble and trailer.
    pub frame: [u8; MAX_FRAME],
    /// Number of valid bytes in [`frame`](Self::frame).
    pub len: usize,
    /// True when the request was a Polling command.
    pub polling: bool,
}

/// A FeliCa target session with one active System.
pub struct TargetSession {
    profile: CardProfile,
    active_system: Option<u16>,
}

impl TargetSession {
    /// Creates a session over `profile`.
    pub fn new(profile: CardProfile) -> Self {
        Self {
            profile,
            active_system: None,
        }
    }

    /// Returns the profile this session answers from.
    pub fn profile(&self) -> &CardProfile {
        &self.profile
    }

    /// Handles one complete request frame and returns the response frame.
    ///
    /// A Polling request selects the active System. Other commands use the
    /// System selected by the last Polling request.
    pub fn handle(&mut self, frame: &[u8]) -> Option<TargetReply> {
        let command = *frame.get(3)?;

        if command == CMD_POLLING {
            if frame.len() != crate::POLL_FRAME_LEN as usize {
                return None;
            }

            let system_code = u16::from_be_bytes([*frame.get(4)?, *frame.get(5)?]);
            let selected = self.profile.system(system_code).or_else(|| {
                if system_code == 0xFFFF {
                    self.profile.systems.first()
                } else {
                    None
                }
            });
            self.active_system = selected.map(|system| system.code);

            let system = selected?;
            let request_code = *frame.get(6)?;
            let response_system = if request_code == 0x01 {
                system.code
            } else {
                system_code
            };
            let (poll, len) = crate::poll_response(
                &self.profile.idm,
                &self.profile.pmm,
                request_code,
                response_system,
            );
            let (tx, len) = crate::target_response_frame(&poll[..len])?;
            Some(TargetReply {
                frame: tx,
                len,
                polling: true,
            })
        } else {
            let system_code = self.active_system?;
            let (tx, len) = match command {
                CMD_REQUEST_SERVICE => {
                    let system = self.profile.system(system_code)?;
                    request_service_response_for(frame, &self.profile, system)
                }
                CMD_REQUEST_RESPONSE => request_response_response_for(frame, &self.profile),
                CMD_READ_WITHOUT_ENCRYPTION => {
                    let system = self.profile.system(system_code)?;
                    read_without_encryption_response_for(frame, &self.profile, system)
                }
                CMD_REQUEST_SYSTEM_CODE => request_system_code_response_for(frame, &self.profile),
                CMD_SEARCH_SERVICE_CODE => {
                    let system = self.profile.system(system_code)?;
                    search_service_code_response_for(frame, &self.profile, system)
                }
                CMD_WRITE_WITHOUT_ENCRYPTION => {
                    write_without_encryption_response_for(frame, &mut self.profile, system_code)
                }
                _ => None,
            }?;
            Some(TargetReply {
                frame: tx,
                len,
                polling: false,
            })
        }
    }
}
