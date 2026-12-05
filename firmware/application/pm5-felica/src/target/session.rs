//! FeliCa target session: the active System and command dispatch.
//!
//! The session owns the FeliCa specification state (which System is active)
//! and turns a request frame into a response frame. The application only
//! supplies the profile, feeds frames, and applies its own timing.

use super::auth::{
    authentication1_response_for, authentication2_response_for, read_secure_response_for,
    write_secure_response_for,
};
use super::card::{
    get_system_status_response_for, read_without_encryption_response_for,
    request_response_response_for, request_service_response_for, request_service_v2_response_for,
    request_specification_version_response_for, request_system_code_response_for,
    reset_mode_response_for, search_service_code_response_for, write_without_encryption_response_for,
};
use crate::command::{
    CMD_AUTHENTICATION1, CMD_AUTHENTICATION2, CMD_GET_SYSTEM_STATUS, CMD_POLLING, CMD_READ,
    CMD_READ_WITHOUT_ENCRYPTION, CMD_REQUEST_RESPONSE, CMD_REQUEST_SERVICE, CMD_REQUEST_SERVICE_V2,
    CMD_REQUEST_SPECIFICATION_VERSION, CMD_REQUEST_SYSTEM_CODE, CMD_RESET_MODE,
    CMD_SEARCH_SERVICE_CODE, CMD_WRITE, CMD_WRITE_WITHOUT_ENCRYPTION,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PendingAuth {
    pub(crate) system_code: u16,
    pub(crate) random1: [u8; 8],
    pub(crate) random2: [u8; 8],
    pub(crate) alpha: [u8; 8],
    pub(crate) beta: [u8; 8],
    pub(crate) l: [u8; 8],
    pub(crate) service_codes: [u16; 16],
    pub(crate) service_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SecureSession {
    pub(crate) system_code: u16,
    pub(crate) tn: u16,
    pub(crate) tid: [u8; 6],
    pub(crate) key: [u8; 8], // random2
    pub(crate) service_codes: [u16; 16],
    pub(crate) service_count: usize,
}

/// A FeliCa target session with one active System.
pub struct TargetSession {
    profile: CardProfile,
    active_system: Option<u16>,
    pending_auth: Option<PendingAuth>,
    secure_session: Option<SecureSession>,
    rng_state: u64,
}

impl TargetSession {
    /// Creates a session over `profile`.
    pub fn new(profile: CardProfile) -> Self {
        let seed = u64::from_le_bytes([
            profile.idm[0], profile.idm[1], profile.idm[2], profile.idm[3],
            profile.idm[4], profile.idm[5], profile.idm[6], profile.idm[7],
        ]) ^ u64::from_le_bytes([
            profile.pmm[0], profile.pmm[1], profile.pmm[2], profile.pmm[3],
            profile.pmm[4], profile.pmm[5], profile.pmm[6], profile.pmm[7],
        ]) ^ 0x5a5a_a5a5_1234_5678;
        Self {
            profile,
            active_system: None,
            pending_auth: None,
            secure_session: None,
            rng_state: if seed == 0 { 1 } else { seed },
        }
    }

    pub(crate) fn next_random(&mut self) -> [u8; 8] {
        // xorshift64* for deterministic non-zero pseudo-random bytes.
        let mut x = self.rng_state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng_state = x;
        let v = x.wrapping_mul(0x2545F4914F6CDD1D);
        v.to_le_bytes()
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
            self.pending_auth = None;
            self.secure_session = None;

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
                CMD_AUTHENTICATION1 => {
                    let random2 = self.next_random();
                    let system = self.profile.system(system_code)?;
                    let (tx, len, pending) = authentication1_response_for(frame, &self.profile, system, random2)?;
                    self.pending_auth = Some(pending);
                    self.secure_session = None;
                    Some((tx, len))
                }
                CMD_AUTHENTICATION2 => {
                    let system = self.profile.system(system_code)?;
                    let pending = self.pending_auth?;
                    let (tx, len, session) = authentication2_response_for(frame, &self.profile, system, &pending)?;
                    self.pending_auth = None;
                    self.secure_session = Some(session);
                    Some((tx, len))
                }
                CMD_READ => {
                    let session = self.secure_session.as_mut()?;
                    read_secure_response_for(frame, &self.profile, session)
                }
                CMD_WRITE => {
                    let session = self.secure_session.as_mut()?;
                    write_secure_response_for(frame, &mut self.profile, session)
                }
                CMD_REQUEST_SERVICE_V2 => {
                    let system = self.profile.system(system_code)?;
                    request_service_v2_response_for(frame, &self.profile, system)
                }
                CMD_REQUEST_SPECIFICATION_VERSION => {
                    request_specification_version_response_for(frame, &self.profile)
                }
                CMD_RESET_MODE => {
                    self.pending_auth = None;
                    self.secure_session = None;
                    reset_mode_response_for(frame, &self.profile)
                }
                CMD_GET_SYSTEM_STATUS => get_system_status_response_for(frame, &self.profile),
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
