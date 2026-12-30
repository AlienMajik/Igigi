//! Compiles the firmware's real crypto sources for the host so the RFC
//! known-answer vectors in them can actually be executed.

#[path = "../../src/crypto/sha256.rs"]
pub mod sha256;

#[path = "../../src/crypto/ed25519.rs"]
pub mod ed25519;

#[path = "../../src/crypto/x25519.rs"]
pub mod x25519;

/// rnode.rs refers to `crate::crypto::sha256`; mirror that layout so the real
/// source compiles unmodified on the host (same trick as the crypto modules).
pub mod crypto;

#[path = "../../src/rnode.rs"]
pub mod rnode;

#[path = "../../src/phoneq.rs"]
pub mod phoneq;

#[path = "../../src/bonds.rs"]
pub mod bonds;

#[path = "../../src/sniff.rs"]
pub mod sniff;

#[path = "../../src/meshcore/mod.rs"]
pub mod meshcore;

#[path = "../../src/meshtastic/mod.rs"]
pub mod meshtastic;

#[path = "../../src/display.rs"]
pub mod display;

#[path = "../../src/ui.rs"]
pub mod ui;

#[cfg(test)]
mod ui_render;

/// ed25519.rs refers to this as `super::constant_time_eq`; mirrors src/crypto/mod.rs.
#[inline]
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut result: u8 = 0;
    for (x, y) in a.iter().zip(b.iter()) {
        result |= x ^ y;
    }
    result == 0
}
