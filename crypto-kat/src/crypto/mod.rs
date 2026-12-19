//! rnode.rs and the meshtastic modules refer to `crate::crypto::*`; mirror
//! that layout so the real firmware sources compile unmodified on the host.

#[path = "../../../src/crypto/sha256.rs"]
pub mod sha256;

#[path = "../../../src/crypto/aes.rs"]
pub mod aes;

#[path = "../../../src/crypto/hmac.rs"]
pub mod hmac;

#[path = "../../../src/crypto/hkdf.rs"]
pub mod hkdf;

#[path = "../../../src/crypto/chacha20.rs"]
pub mod chacha20;

#[path = "../../../src/crypto/poly1305.rs"]
pub mod poly1305;

pub use crate::ed25519;
pub use crate::x25519;

// Helpers the firmware sources reach via crate::crypto:: / super:: —
// copied verbatim from src/crypto/mod.rs.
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

#[inline]
pub fn secure_zero(data: &mut [u8]) {
    for byte in data.iter_mut() {
        unsafe {
            core::ptr::write_volatile(byte, 0);
        }
    }
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

#[inline]
pub fn secure_zero_u32(data: &mut [u32]) {
    for word in data.iter_mut() {
        unsafe {
            core::ptr::write_volatile(word, 0);
        }
    }
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}
