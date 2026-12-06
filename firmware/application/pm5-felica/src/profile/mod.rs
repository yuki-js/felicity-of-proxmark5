//! Serializable card profile for the standalone emulator.
//!
//! The profile holds every System and its Nodes (System node, Areas, Services,
//! and readable Blocks) that the emulator should answer. `postcard` encodes it
//! for flash storage; the stored form adds a magic, a format version, a length,
//! and a CRC so a torn or stale sector is rejected before the profile is used.

use heapless::Vec;
use serde::{Deserialize, Serialize};

use crate::command::SYSTEM_NODE_CODE;

/// Number of Systems in a profile.
pub const MAX_SYSTEMS: usize = 2;
/// Number of Nodes in a System.
pub const MAX_NODES: usize = 40;
/// Number of Blocks in a Service.
pub const MAX_BLOCKS: usize = 16;
/// Block size in bytes.
pub const BLOCK_SIZE: usize = 16;

/// One Node in a FeliCa System.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeProfile {
    /// The System node (node code 0xFFFF).
    System {
        /// Node code. Always 0xFFFF for the System node.
        code: u16,
        /// Key version reported by Request Service.
        key_version: u16,
        /// DES key. This is the root key for Authentication1 key derivation.
        key: [u8; 8],
    },
    /// An Area node.
    Area {
        /// Area Code, including its Area Attribute bits.
        code: u16,
        /// Inclusive upper bound of the Area's Service Code range.
        end_service_code: u16,
        /// Key version reported by Request Service.
        key_version: u16,
        /// DES area key used for Authentication1 key derivation.
        key: [u8; 8],
    },
    /// A Service node.
    Service {
        /// Service Code, including its Service Attribute bits.
        code: u16,
        /// Raw six-bit Service Attribute.
        attribute: u8,
        /// Key version reported by Request Service.
        key_version: u16,
        /// DES service key used for Authentication1 key derivation.
        key: [u8; 8],
        /// Readable Blocks. The index is the Block number.
        blocks: Vec<[u8; BLOCK_SIZE], MAX_BLOCKS>,
    },
}

impl NodeProfile {
    /// Returns the node code.
    pub fn code(&self) -> u16 {
        match self {
            NodeProfile::System { code, .. }
            | NodeProfile::Area { code, .. }
            | NodeProfile::Service { code, .. } => *code,
        }
    }

    /// Returns the key version reported by Request Service.
    pub fn key_version(&self) -> u16 {
        match self {
            NodeProfile::System { key_version, .. }
            | NodeProfile::Area { key_version, .. }
            | NodeProfile::Service { key_version, .. } => *key_version,
        }
    }

    /// Returns the DES key for Authentication1 key derivation.
    pub fn key(&self) -> &[u8; 8] {
        match self {
            NodeProfile::System { key, .. }
            | NodeProfile::Area { key, .. }
            | NodeProfile::Service { key, .. } => key,
        }
    }

    /// Returns service data when this node is a Service.
    pub fn as_service(&self) -> Option<ServiceNodeRef<'_>> {
        match self {
            NodeProfile::Service {
                code,
                attribute,
                key_version,
                key,
                blocks,
            } => Some(ServiceNodeRef {
                code: *code,
                attribute: *attribute,
                key_version: *key_version,
                key,
                blocks,
            }),
            _ => None,
        }
    }

    /// Returns area data when this node is an Area.
    pub fn as_area(&self) -> Option<AreaNodeRef<'_>> {
        match self {
            NodeProfile::Area {
                code,
                end_service_code,
                key_version,
                key,
            } => Some(AreaNodeRef {
                code: *code,
                end_service_code: *end_service_code,
                key_version: *key_version,
                key,
            }),
            _ => None,
        }
    }
}

/// Borrowed view of a Service node.
#[derive(Clone, Copy, Debug)]
pub struct ServiceNodeRef<'a> {
    /// Service Code.
    pub code: u16,
    /// Raw six-bit Service Attribute.
    pub attribute: u8,
    /// Key version reported by Request Service.
    pub key_version: u16,
    /// DES service key.
    pub key: &'a [u8; 8],
    /// Readable Blocks.
    pub blocks: &'a Vec<[u8; BLOCK_SIZE], MAX_BLOCKS>,
}

impl ServiceNodeRef<'_> {
    /// True when the Service Attribute says the Service needs a key.
    pub fn requires_key(&self) -> bool {
        self.attribute & 0x01 == 0
    }
}

/// Borrowed view of an Area node.
#[derive(Clone, Copy, Debug)]
pub struct AreaNodeRef<'a> {
    /// Area Code.
    pub code: u16,
    /// Inclusive upper bound of the Area's Service Code range.
    pub end_service_code: u16,
    /// Key version reported by Request Service.
    pub key_version: u16,
    /// DES area key.
    pub key: &'a [u8; 8],
}

/// One System and its Nodes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemProfile {
    /// System Code.
    pub code: u16,
    /// Nodes in this System.
    pub nodes: Vec<NodeProfile, MAX_NODES>,
}

impl SystemProfile {
    /// Returns the System node (node code 0xFFFF).
    pub fn system_node(&self) -> Option<&NodeProfile> {
        self.node(SYSTEM_NODE_CODE)
    }

    /// Returns the DES key of the System node (0xFFFF).
    pub fn system_node_key(&self) -> Option<&[u8; 8]> {
        self.system_node().map(NodeProfile::key)
    }

    /// Looks up a Service node by its full Service Code.
    pub fn service(&self, code: u16) -> Option<ServiceNodeRef<'_>> {
        self.nodes.iter().find_map(|node| match node {
            NodeProfile::Service { .. } if node.code() == code => node.as_service(),
            _ => None,
        })
    }

    /// Looks up an Area node by its Area Code.
    pub fn area(&self, code: u16) -> Option<AreaNodeRef<'_>> {
        self.nodes.iter().find_map(|node| match node {
            NodeProfile::Area { .. } if node.code() == code => node.as_area(),
            _ => None,
        })
    }

    /// Looks up any node by node code.
    pub fn node(&self, code: u16) -> Option<&NodeProfile> {
        self.nodes.iter().find(|node| node.code() == code)
    }

    /// Returns the key version for a node code known by this system.
    pub fn node_key_version(&self, node_code: u16) -> Option<u16> {
        self.node(node_code).map(NodeProfile::key_version)
    }

    /// Iterates nodes that are visible to Search Service Code (Area/Service).
    pub fn searchable_nodes(&self) -> impl Iterator<Item = &NodeProfile> {
        self.nodes
            .iter()
            .filter(|node| !matches!(node, NodeProfile::System { .. }))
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
            nodes: Vec::new(),
        };
        let _ = system.nodes.push(NodeProfile::System {
            code: SYSTEM_NODE_CODE,
            key_version: 0x0001,
            key: [0u8; 8],
        });
        let _ = system.nodes.push(NodeProfile::Area {
            code: 0x0000,
            end_service_code: 0xFFFE,
            key_version: 0x0001,
            key: [0u8; 8],
        });

        let mut read_only_blocks = Vec::new();
        for block in crate::target::TARGET_READ_ONLY_BLOCKS {
            let _ = read_only_blocks.push(block);
        }
        let _ = system.nodes.push(NodeProfile::Service {
            code: crate::target::TARGET_SERVICE_READ_ONLY,
            attribute: 0x0B,
            key_version: 0x0000,
            key: [0u8; 8],
            blocks: read_only_blocks,
        });

        let mut read_write_blocks = Vec::new();
        for block in crate::target::TARGET_READ_WRITE_BLOCKS {
            let _ = read_write_blocks.push(block);
        }
        let _ = system.nodes.push(NodeProfile::Service {
            code: crate::target::TARGET_SERVICE_READ_WRITE,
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
