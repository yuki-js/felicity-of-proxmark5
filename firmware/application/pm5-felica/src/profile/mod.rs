//! Serializable card profile for the standalone emulator.
//!
//! The profile holds every System and its file-system nodes that the emulator
//! should answer. In FeliCa, System/Area/Service/Block are nodes; the System
//! node is represented by node code 0xFFFF. Area and Service nodes form the
//! file-system hierarchy by their code ranges.
//! `postcard` encodes it for flash storage; the stored form adds a magic, a
//! format version, a length, and a CRC so a torn or stale sector is rejected
//! before the profile is used.

use heapless::Vec;
use serde::{Deserialize, Serialize};

use crate::command::SYSTEM_NODE_CODE;

/// Number of Systems in a profile.
pub const MAX_SYSTEMS: usize = 2;
/// Number of nodes in a System (including the System node).
pub const MAX_NODES: usize = 64;
/// Number of Blocks in a Service.
pub const MAX_BLOCKS: usize = 16;
/// Block size in bytes.
pub const BLOCK_SIZE: usize = 16;

/// The System node (node code 0xFFFF).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemNode {
    /// Key version reported by Request Service.
    pub key_version: u16,
    /// DES key. Root key for Authentication1 key derivation.
    pub key: [u8; 8],
}

/// An Area node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AreaNode {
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
pub struct ServiceNode {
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

impl ServiceNode {
    /// True when the Service Attribute says the Service needs a key.
    pub fn requires_key(&self) -> bool {
        self.attribute & 0x01 == 0
    }
}

/// A file-system node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Node {
    /// The System node (0xFFFF).
    System(SystemNode),
    /// An Area node.
    Area(AreaNode),
    /// A Service node.
    Service(ServiceNode),
}

impl Node {
    /// Returns the node code.
    pub fn code(&self) -> u16 {
        match self {
            Node::System(_) => SYSTEM_NODE_CODE,
            Node::Area(a) => a.area_code,
            Node::Service(s) => s.service_code,
        }
    }

    /// Returns the key version reported by Request Service.
    pub fn key_version(&self) -> u16 {
        match self {
            Node::System(n) => n.key_version,
            Node::Area(a) => a.key_version,
            Node::Service(s) => s.key_version,
        }
    }
}

/// One System and its file-system nodes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemProfile {
    /// System Code.
    pub system_code: u16,
    /// Nodes in this System, including the System node (0xFFFF).
    pub nodes: Vec<Node, MAX_NODES>,
}

impl SystemProfile {
    /// Returns the System node (0xFFFF).
    pub fn system_node(&self) -> Option<&SystemNode> {
        self.nodes.iter().find_map(|n| match n {
            Node::System(s) => Some(s),
            _ => None,
        })
    }

    /// Returns the DES key of the System node (0xFFFF).
    pub fn system_node_key(&self) -> Option<&[u8; 8]> {
        self.system_node().map(|n| &n.key)
    }

    /// Looks up a Service node by its full Service Code.
    pub fn service(&self, code: u16) -> Option<&ServiceNode> {
        self.nodes.iter().find_map(|n| match n {
            Node::Service(s) if s.service_code == code => Some(s),
            _ => None,
        })
    }

    /// Looks up an Area node by its Area Code.
    pub fn area(&self, code: u16) -> Option<&AreaNode> {
        self.nodes.iter().find_map(|n| match n {
            Node::Area(a) if a.area_code == code => Some(a),
            _ => None,
        })
    }

    /// Returns the key version for a node code known by this system.
    pub fn node_key_version(&self, node_code: u16) -> Option<u16> {
        self.nodes.iter().find(|n| n.code() == node_code).map(Node::key_version)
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
            nodes: Vec::new(),
        };
        let _ = system.nodes.push(Node::System(SystemNode {
            key_version: 0x0001,
            key: [0u8; 8],
        }));
        let _ = system.nodes.push(Node::Area(AreaNode {
            area_code: 0x0000,
            end_service_code: 0xFFFE,
            key_version: 0x0001,
            key: [0u8; 8],
        }));

        let mut read_only_blocks = Vec::new();
        for block in crate::target::TARGET_READ_ONLY_BLOCKS {
            let _ = read_only_blocks.push(block);
        }
        let _ = system.nodes.push(Node::Service(ServiceNode {
            service_code: crate::target::TARGET_SERVICE_READ_ONLY,
            attribute: 0x0B,
            key_version: 0x0000,
            key: [0u8; 8],
            blocks: read_only_blocks,
        }));

        let mut read_write_blocks = Vec::new();
        for block in crate::target::TARGET_READ_WRITE_BLOCKS {
            let _ = read_write_blocks.push(block);
        }
        let _ = system.nodes.push(Node::Service(ServiceNode {
            service_code: crate::target::TARGET_SERVICE_READ_WRITE,
            attribute: 0x09,
            key_version: 0x0000,
            key: [0u8; 8],
            blocks: read_write_blocks,
        }));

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
