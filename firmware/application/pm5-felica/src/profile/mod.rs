//! Serializable card profile for the standalone emulator.
//!
//! The profile holds every System, Area, Service, and readable Block that the
//! emulator should answer. `postcard` encodes it for flash storage; the stored
//! form adds a magic, a format version, a length, and a CRC so a torn or stale
//! sector is rejected before the profile is used.

use heapless::Vec;
use serde::{Deserialize, Serialize};

/// Number of Systems in a profile.
pub const MAX_SYSTEMS: usize = 2;
/// Number of Areas in a System.
pub const MAX_AREAS: usize = 24;
/// Number of Services in a System.
pub const MAX_SERVICES: usize = 24;
/// Number of Blocks in a Service.
pub const MAX_BLOCKS: usize = 16;
/// Block size in bytes.
pub const BLOCK_SIZE: usize = 16;
/// One Area and the inclusive end of the Service Code range it covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AreaProfile {
    /// Area Code, including its Area Attribute bits.
    pub code: u16,
    /// Inclusive upper bound of the Area's Service Code range.
    pub end_service_code: u16,
    /// DES area key used for Authentication1 key derivation.
    pub key: [u8; 8],
}

/// One Service, its raw attribute, key version, and readable Blocks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceProfile {
    /// Service Code, including its Service Attribute bits.
    pub code: u16,
    /// Raw six-bit Service Attribute.
    pub attribute: u8,
    /// Key Version reported by Request Service.
    pub key_version: u16,
    /// DES service key used for Authentication1 key derivation.
    pub key: [u8; 8],
    /// Readable Blocks. The index is the Block number.
    pub blocks: Vec<[u8; BLOCK_SIZE], MAX_BLOCKS>,
}

impl ServiceProfile {
    /// True when the Service Attribute says the Service needs a key.
    pub fn requires_key(&self) -> bool {
        self.attribute & 0x01 == 0
    }
}

/// One System and its Areas and Services.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemProfile {
    /// System Code.
    pub code: u16,
    /// Key version for the System node (node code 0xFFFF).
    pub ffff_key_version: u16,
    /// DES key for the System node (node code 0xFFFF).
    ///
    /// The System node is represented by node code 0xFFFF. This key is the
    /// root of the DES Authentication1 key-derivation chain.
    pub ffff_key: [u8; 8],
    /// Areas in the System.
    pub areas: Vec<AreaProfile, MAX_AREAS>,
    /// Services in the System.
    pub services: Vec<ServiceProfile, MAX_SERVICES>,
}

impl SystemProfile {
    /// Looks up a Service by its full Service Code.
    pub fn service(&self, code: u16) -> Option<&ServiceProfile> {
        self.services.iter().find(|service| service.code == code)
    }

    /// Returns the key version for a node code known by this system.
    ///
    /// Node code 0xFFFF is the System node. Unknown nodes return `None`.
    pub fn node_key_version(&self, node_code: u16) -> Option<u16> {
        if node_code == crate::command::SYSTEM_NODE_CODE {
            return Some(self.ffff_key_version);
        }
        if let Some(service) = self.service(node_code) {
            return Some(service.key_version);
        }
        if self.areas.iter().any(|area| area.code == node_code) {
            return Some(0x0001);
        }
        None
    }
}

/// Card profile stored in flash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardProfile {
    /// Format version.
    pub version: u8,
    /// IDm.
    pub idm: [u8; 8],
    /// PMm.
    pub pmm: [u8; 8],
    /// Slot-0 offset in SSC ticks.
    pub slot_offset: i16,
    /// BOOST PWM low-count.
    pub pwm: u16,
    /// Systems in the card.
    pub systems: Vec<SystemProfile, MAX_SYSTEMS>,
}

impl CardProfile {
    /// Builds the fixed target profile used by the library tests.
    #[cfg(test)]
    pub fn target() -> Self {
        let mut system = SystemProfile {
            code: crate::target::TARGET_SYSTEM_CODE,
            ffff_key_version: 0x0001,
            ffff_key: [0u8; 8],
            areas: Vec::new(),
            services: Vec::new(),
        };
        let _ = system.areas.push(AreaProfile {
            code: 0x0000,
            end_service_code: 0xFFFE,
            key: [0u8; 8],
        });

        let mut read_only = ServiceProfile {
            code: crate::target::TARGET_SERVICE_READ_ONLY,
            attribute: 0x0B,
            key_version: 0x0000,
            key: [0u8; 8],
            blocks: Vec::new(),
        };
        for block in crate::target::TARGET_READ_ONLY_BLOCKS {
            let _ = read_only.blocks.push(block);
        }
        let _ = system.services.push(read_only);

        let mut read_write = ServiceProfile {
            code: crate::target::TARGET_SERVICE_READ_WRITE,
            attribute: 0x09,
            key_version: 0x0000,
            key: [0u8; 8],
            blocks: Vec::new(),
        };
        for block in crate::target::TARGET_READ_WRITE_BLOCKS {
            let _ = read_write.blocks.push(block);
        }
        let _ = system.services.push(read_write);

        let mut systems = Vec::new();
        let _ = systems.push(system);
        Self {
            version: PROFILE_VERSION,
            idm: crate::target::TARGET_IDM,
            pmm: crate::target::TARGET_PMM,
            slot_offset: 0,
            pwm: 0x0400,
            systems,
        }
    }

    /// Looks up a System by its System Code.
    pub fn system(&self, code: u16) -> Option<&SystemProfile> {
        self.systems.iter().find(|system| system.code == code)
    }

    /// Encodes the profile with `postcard`.
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, postcard::Error> {
        postcard::to_slice(self, out).map(|slice| slice.len())
    }

    /// Decodes a profile written by [`encode`](Self::encode).
    pub fn decode(data: &[u8]) -> Result<Self, postcard::Error> {
        postcard::from_bytes(data)
    }
}

mod store;
pub use store::{PROFILE_MAGIC, PROFILE_VERSION, StoreError, decode_stored, encode_stored};

#[cfg(test)]
mod tests;
