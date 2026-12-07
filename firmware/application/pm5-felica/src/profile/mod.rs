//! Serializable card profile for the standalone emulator.
//!
//! Each System is a flat list of Nodes (System, Area, Service) ordered by Node
//! Code, plus the Block pool the Services index into. `postcard` encodes it for
//! flash storage; the stored form adds a magic, a format version, a length, and
//! a CRC so a torn or stale sector is rejected before the profile is used.

use heapless::Vec;
use serde::{Deserialize, Serialize};

/// Number of Systems in a profile.
pub const MAX_SYSTEMS: usize = 2;
/// Number of Nodes in a System, including the FFFFh System node.
pub const MAX_NODES: usize = 48;
/// Number of Blocks in a System's shared Block pool.
pub const MAX_TOTAL_BLOCKS: usize = 96;
/// Number of Blocks in a Service.
pub const MAX_BLOCKS: usize = 16;
/// Block size in bytes.
pub const BLOCK_SIZE: usize = 16;
/// Code of the System node.
pub const SYSTEM_NODE_CODE: u16 = 0xFFFF;
/// Key Version that means the specified Node does not exist.
pub const NO_KEY_VERSION: u16 = 0xFFFF;
/// Maximum Get System Status data bytes stored for one System.
pub const MAX_SYSTEM_STATUS_DATA: usize = 32;
/// Maximum Request Product Information data bytes stored for a card.
pub const MAX_PRODUCT_INFORMATION: usize = 32;
/// Maximum Request Specification Version data bytes stored for a card.
pub const MAX_SPECIFICATION_VERSION: usize = 32;

/// The kind of a Node, derived from its Node Code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeKind {
    /// The System itself (Node Code FFFFh).
    System,
    /// An Area and the inclusive end of the Node Code range it covers.
    Area {
        /// Inclusive upper bound of the Area's Node Code range.
        end_service_code: u16,
    },
    /// A Service and the Blocks it owns in the System's Block pool.
    Service {
        /// First Block index in the System's Block pool.
        block_start: u8,
        /// Number of Blocks owned by the Service.
        block_count: u8,
    },
}

/// One Node in a System.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeEntry {
    /// Node Code: FFFFh for System, Area Code, or Service Code.
    pub code: u16,
    /// DES key used for Authentication1 key derivation.
    pub key: [u8; 8],
    /// Key Version reported by Request Service.
    pub key_version: u16,
    /// The kind of Node.
    pub kind: NodeKind,
}

impl NodeEntry {
    /// Service Attribute, meaningful only for a Service.
    pub fn service_attribute(&self) -> u8 {
        (self.code & 0x3F) as u8
    }

    /// True when a Service needs a key for access.
    pub fn requires_key(&self) -> bool {
        self.service_attribute() & 0x01 == 0
    }

    /// True when blocks of this Service may be written at all. The kind bits
    /// are the service attribute without its authentication bit (Table 3-2):
    /// Random/Cyclic read-write and the three writable Purse attributes.
    pub fn allows_write(&self) -> bool {
        matches!(
            (self.code & 0x3F) >> 1,
            0b00100 | 0b00110 | 0b01000 | 0b01001 | 0b01010
        )
    }
}

/// Configuration state reported by Get System Status for one System.
///
/// The flag and data bytes are product-defined. A card that does not provide
/// this information stores `None` instead of a `SystemStatus`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemStatus {
    /// Product-defined system-status flag.
    pub flag: u8,
    /// Product-defined system-status data.
    pub data: Vec<u8, MAX_SYSTEM_STATUS_DATA>,
}

/// One System and its Nodes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemProfile {
    /// System Code. Not a Node Code.
    pub code: u16,
    /// IDm of this System.
    pub idm: [u8; 8],
    /// PMm of this System.
    pub pmm: [u8; 8],
    /// Nodes, ordered by Node Code.
    pub nodes: Vec<NodeEntry, MAX_NODES>,
    /// Block pool shared by the Services.
    pub blocks: Vec<[u8; BLOCK_SIZE], MAX_TOTAL_BLOCKS>,
    /// Get System Status result for this System, when the card provides it.
    pub system_status: Option<SystemStatus>,
}

impl SystemProfile {
    /// Looks up a Node by Node Code.
    pub fn node(&self, code: u16) -> Option<&NodeEntry> {
        self.nodes
            .binary_search_by_key(&code, |node| node.code)
            .ok()
            .map(|index| &self.nodes[index])
    }

    /// Looks up a Service by Service Code.
    pub fn service(&self, code: u16) -> Option<&NodeEntry> {
        self.node(code)
            .filter(|node| matches!(node.kind, NodeKind::Service { .. }))
    }

    /// Looks up an Area by Area Code.
    pub fn area(&self, code: u16) -> Option<&NodeEntry> {
        self.node(code)
            .filter(|node| matches!(node.kind, NodeKind::Area { .. }))
    }

    /// Looks up the System node (Node Code FFFFh).
    pub fn system_node(&self) -> Option<&NodeEntry> {
        self.node(SYSTEM_NODE_CODE)
    }

    /// Blocks owned by a Service.
    pub fn service_blocks(&self, service: &NodeEntry) -> &[[u8; BLOCK_SIZE]] {
        let NodeKind::Service {
            block_start,
            block_count,
        } = service.kind
        else {
            panic!("node is not a service");
        };
        let start = block_start as usize;
        &self.blocks[start..start + block_count as usize]
    }
}

impl NodeEntry {
    /// Constructs a Node from its code and metadata, deriving the kind.
    pub fn from_code(
        code: u16,
        key: [u8; 8],
        key_version: u16,
        end_service_code: u16,
        block_start: u8,
        block_count: u8,
    ) -> Option<Self> {
        let kind = if code == SYSTEM_NODE_CODE {
            NodeKind::System
        } else if code & 0x3F <= 0x01 {
            NodeKind::Area { end_service_code }
        } else if (0x08..=0x17).contains(&(code & 0x3F)) {
            NodeKind::Service {
                block_start,
                block_count,
            }
        } else {
            return None;
        };
        Some(Self {
            code,
            key,
            key_version,
            kind,
        })
    }
}

/// Card profile stored in flash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardProfile {
    /// Format version.
    pub version: u8,
    /// Slot-0 offset in SSC ticks.
    pub slot_offset: i16,
    /// BOOST PWM low-count.
    pub pwm: u16,
    /// Systems in the card.
    pub systems: Vec<SystemProfile, MAX_SYSTEMS>,
    /// Product information reported by Request Product Information, when the
    /// card provides it. The bytes are product-defined.
    pub product_information: Option<Vec<u8, MAX_PRODUCT_INFORMATION>>,
    /// Specification-version data reported by Request Specification Version,
    /// when the card provides it. The bytes are the response data after the
    /// status flags: format version, basic version, option count, and option
    /// versions.
    pub specification_version: Option<Vec<u8, MAX_SPECIFICATION_VERSION>>,
}

impl CardProfile {
    /// Builds the fixed target profile used by the library tests.
    #[cfg(test)]
    pub fn target() -> Self {
        use crate::target::{
            TARGET_IDM, TARGET_PMM, TARGET_READ_ONLY_BLOCKS, TARGET_READ_WRITE_BLOCKS,
            TARGET_SERVICE_READ_ONLY, TARGET_SERVICE_READ_WRITE, TARGET_SYSTEM_CODE,
        };

        let mut system = SystemProfile {
            code: TARGET_SYSTEM_CODE,
            idm: TARGET_IDM,
            pmm: TARGET_PMM,
            nodes: Vec::new(),
            blocks: Vec::new(),
            system_status: None,
        };

        let mut nodes = Vec::new();
        let _ =
            nodes.push(NodeEntry::from_code(SYSTEM_NODE_CODE, [0; 8], 0x0001, 0, 0, 0).unwrap());
        let _ = nodes.push(NodeEntry::from_code(0x0000, [0; 8], 0x0001, 0xFFFE, 0, 0).unwrap());

        let read_only_start = system.blocks.len() as u8;
        for block in TARGET_READ_ONLY_BLOCKS {
            let _ = system.blocks.push(block);
        }
        let _ = nodes.push(
            NodeEntry::from_code(
                TARGET_SERVICE_READ_ONLY,
                [0; 8],
                0x0000,
                0,
                read_only_start,
                TARGET_READ_ONLY_BLOCKS.len() as u8,
            )
            .unwrap(),
        );

        let read_write_start = system.blocks.len() as u8;
        for block in TARGET_READ_WRITE_BLOCKS {
            let _ = system.blocks.push(block);
        }
        let _ = nodes.push(
            NodeEntry::from_code(
                TARGET_SERVICE_READ_WRITE,
                [0; 8],
                0x0000,
                0,
                read_write_start,
                TARGET_READ_WRITE_BLOCKS.len() as u8,
            )
            .unwrap(),
        );

        nodes.sort_unstable_by_key(|node| node.code);
        system.nodes = nodes;

        let mut systems = Vec::new();
        let _ = systems.push(system);
        Self {
            version: PROFILE_VERSION,
            slot_offset: 0,
            pwm: 0x0400,
            systems,
            product_information: None,
            specification_version: None,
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
