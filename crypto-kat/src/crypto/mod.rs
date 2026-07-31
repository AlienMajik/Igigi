//! rnode.rs refers to `crate::crypto::sha256`; mirror that layout so the
//! real firmware source compiles unmodified on the host.

#[path = "../../../src/crypto/sha256.rs"]
pub mod sha256;
