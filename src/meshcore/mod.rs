//! Native MeshCore implementation: packet codec, crypto, mesh routing,
//! chat layer and the companion-radio protocol used by the MeshCore apps.

pub mod cipher;
pub mod companion;
pub mod node;
pub mod packet;

pub use companion::UsbFramer;
pub use node::{LocalIdentity, MeshCore, PREFS_MAGIC, PREFS_MAGIC_V1};

/// Version string reported to the MeshCore app (max 19 chars).
pub const FIRMWARE_VERSION: &str = "v1.19.0-igigi1.7.4";

#[cfg(test)]
mod tests;
