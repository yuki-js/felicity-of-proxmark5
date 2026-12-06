//! Serializable card profile for the standalone emulator.
//!
//! The profile holds every System and its file-system nodes (System node,
//! Areas, Services, and readable Blocks) that the emulator should answer.
//! `postcard` encodes it for flash storage; the stored form adds a magic, a
//! format version, a length, and a CRC so a torn or stale sector is rejected
//! before the profile is used.

use heapless::Vec;
use serde::{Deserialize, Serialize};

use crate::command::SYSTEM_NODE_CODE;

/// Number of Systems in a profile.
pub const MAX_SYSTEMS: usize = 2;
/// Number of Areas in a System.
pub const MAX_AREAS: usize = 32;
/// Number of Services in a System.
pub const MAX_SERVICES: usize = 32;
/// Number of Blocks in a Service.
pub const MAX_BLOCKS: usize = 16;
/// Block size in bytes.
pub const BLOCK_SIZE: usize = 16;

/// An Area node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AreaProfile {
    /// Area Code, including its Area Attribute bits.
    pub area_code: u16,
    /// Inclusive upper bound of the Area's Service Code range.
    pub end_service_code: u16,
    /// Key version reported by Request Service.
    pub key_version: u16,
    /// DES area key used for Authentication1 key derivation.
    pub key: [u8; 8],
}

/// A Service node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceProfile {
    /// Service Code, including its Service Attribute bits.
    pub service_code: u16,
    /// Raw six-bit Service Attribute.
    pub attribute: u8,
    /// Key version reported by Request Service.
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

/// One System and its file-system nodes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemProfile {
    /// System Code.
    pub system_code: u16,
    /// System node (0xFFFF) key version.
    pub system_key_version: u16,
    /// System node (0xFFFF) DES key. Root key for Authentication1 key derivation.
    pub system_key: [u8; 8],
    /// Area nodes in this System.
    pub areas: Vec<AreaProfile, MAX_AREAS>,
    /// Service nodes in this System.
    pub services: Vec<ServiceProfile, MAX_SERVICES>,
}

impl SystemProfile {
    /// Returns the DES key of the System node (0xFFFF).
    pub fn system_node_key(&self) -> Option<&[u8; 8]> {
        Some(&self.system_key)
    }

    /// Looks up a Service node by its full Service Code.
    pub fn service(&self, code: u16) -> Option<&ServiceProfile> {
        self.services.iter().find(|s| s.service_code == code)
    }

    /// Looks up an Area node by its Area Code.
    pub fn area(&self, code: u16) -> Option<&AreaProfile> {
        self.areas.iter().find(|a| a.area_code == code)
    }

    /// Returns the key version for a node code known by this system.
    pub fn node_key_version(&self, node_code: u16) -> Option<u16> {
        if node_code == SYSTEM_NODE_CODE {
            return Some(self.system_key_version);
        }
        if let Some(area) = self.area(node_code) {
            return Some(area.key_version);
        }
        self.service(node_code).map(|s| s.key_version)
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
    /// Encodes this profile into `out`.
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, postcard::Error> {
        let used = postcard::to_slice(self, out)?;
        Ok(used.len())
    }

    /// Decodes a profile from bytes.
    pub fn decode(data: &[u8]) -> Result<Self, postcard::Error> {
        postcard::from_bytes(data)
    }

    /// Builds the fixed target profile used by the library tests.
    #[cfg(test)]
    pub fn target() -> Self {
        let mut system = SystemProfile {
            system_code: crate::target::TARGET_SYSTEM_CODE,
            system_key_version: 0x0001,
            system_key: [0u8; 8],
            areas: Vec::new(),
            services: Vec::new(),
        };
        let _ = system.areas.push(AreaProfile {
            area_code: 0x0000,
            end_service_code: 0xFFFE,
            key_version: 0x0001,
            key: [0u8; 8],
        });

        let mut read_only_blocks = Vec::new();
        for block in crate::target::TARGET_READ_ONLY_BLOCKS {
            let _ = read_only_blocks.push(block);
        }
        let _ = system.services.push(ServiceProfile {
            service_code: crate::target::TARGET_SERVICE_READ_ONLY,
            attribute: 0x0B,
            key_version: 0x0000,
            key: [0u8; 8],
            blocks: read_only_blocks,
        });

        let mut read_write_blocks = Vec::new();
        for block in crate::target::TARGET_READ_WRITE_BLOCKS {
            let _ = read_write_blocks.push(block);
        }
        let _ = system.services.push(ServiceProfile {
            service_code: crate::target::TARGET_SERVICE_READ_WRITE,
            attribute: 0x09,
            key_version: 0x0000,
            key: [0u8; 8],
            blocks: read_write_blocks,
        });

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
        self.systems.iter().find(|system| system.system_code == code)
    }

    /// Returns all System Codes in the profile.
    pub fn system_codes(&self) -> Vec<u16, MAX_SYSTEMS> {
        let mut codes = Vec::new();
        for system in &self.systems {
            let _ = codes.push(system.system_code);
        }
        codes
    }
}

mod store;
#[cfg(test)]
mod tests;

pub use store::{decode_stored, encode_stored, StoreError, PROFILE_MAGIC, PROFILE_VERSION};
