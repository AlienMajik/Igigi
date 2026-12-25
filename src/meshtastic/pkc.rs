//! Meshtastic public-key (PKC) direct-message encryption, as stock firmware
//! `CryptoEngine::encryptCurve25519` / `decryptCurve25519`:
//!
//!   key   = SHA-256( X25519(our private, their public) )
//!   nonce = packet id (4, LE) | extra nonce (4, LE) | sender (4, LE) | 0
//!   wire  = AES-256-CCM ciphertext | 8-byte tag | extra nonce (4, LE)
//!
//! CCM per RFC 3610 with a 13-byte nonce (L = 2), 8-byte tag, no AAD.

extern crate alloc;
use alloc::vec::Vec;

use crate::crypto::aes::Aes256;
use crate::crypto::sha256::Sha256;
use crate::crypto::x25519;

/// Bytes PKC adds to a Data message: tag (8) + extra nonce (4).
pub const PKC_OVERHEAD: usize = 12;
const TAG: usize = 8;

fn ccm_block(flags: u8, nonce: &[u8; 13], counter: u16) -> [u8; 16] {
    let mut b = [0u8; 16];
    b[0] = flags;
    b[1..14].copy_from_slice(nonce);
    b[14..].copy_from_slice(&counter.to_be_bytes());
    b
}

fn ccm_mac(aes: &Aes256, nonce: &[u8; 13], msg: &[u8]) -> [u8; 16] {
    // B0: no AAD, M = 8 -> ((8-2)/2) << 3, L = 2 -> L-1 = 1.
    let mut x = ccm_block(0x19, nonce, msg.len() as u16);
    aes.encrypt_block(&mut x);
    for chunk in msg.chunks(16) {
        for (i, &b) in chunk.iter().enumerate() {
            x[i] ^= b;
        }
        aes.encrypt_block(&mut x);
    }
    x
}

fn ccm_ctr(aes: &Aes256, nonce: &[u8; 13], data: &mut [u8]) {
    for (i, chunk) in data.chunks_mut(16).enumerate() {
        let mut s = ccm_block(0x01, nonce, i as u16 + 1);
        aes.encrypt_block(&mut s);
        for (d, k) in chunk.iter_mut().zip(s.iter()) {
            *d ^= k;
        }
    }
}

/// AES-256-CCM seal: returns ciphertext followed by the 8-byte tag.
pub fn ccm_seal(key: &[u8; 32], nonce: &[u8; 13], plain: &[u8]) -> Vec<u8> {
    let aes = Aes256::new(key);
    let mac = ccm_mac(&aes, nonce, plain);
    let mut out = plain.to_vec();
    ccm_ctr(&aes, nonce, &mut out);
    let mut s0 = ccm_block(0x01, nonce, 0);
    aes.encrypt_block(&mut s0);
    out.extend((0..TAG).map(|i| mac[i] ^ s0[i]));
    out
}

/// AES-256-CCM open: `data` is ciphertext followed by the 8-byte tag.
pub fn ccm_open(key: &[u8; 32], nonce: &[u8; 13], data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < TAG {
        return None;
    }
    let (cipher, tag) = data.split_at(data.len() - TAG);
    let aes = Aes256::new(key);
    let mut plain = cipher.to_vec();
    ccm_ctr(&aes, nonce, &mut plain);
    let mac = ccm_mac(&aes, nonce, &plain);
    let mut s0 = ccm_block(0x01, nonce, 0);
    aes.encrypt_block(&mut s0);
    let mut diff = 0u8;
    for i in 0..TAG {
        diff |= tag[i] ^ mac[i] ^ s0[i];
    }
    if diff != 0 {
        return None;
    }
    Some(plain)
}

fn shared_key(private: &[u8; 32], remote_public: &[u8; 32]) -> Option<[u8; 32]> {
    let shared = x25519::x25519(private, remote_public);
    // A low-order public key yields an all-zero secret: refuse it.
    if shared.iter().all(|&b| b == 0) {
        return None;
    }
    Some(Sha256::hash(&shared))
}

fn nonce(from: u32, packet_id: u32, extra: u32) -> [u8; 13] {
    let mut n = [0u8; 13];
    n[..4].copy_from_slice(&packet_id.to_le_bytes());
    n[4..8].copy_from_slice(&extra.to_le_bytes());
    n[8..12].copy_from_slice(&from.to_le_bytes());
    n
}

/// Our Curve25519 public key.
pub fn public_key(private: &[u8; 32]) -> [u8; 32] {
    x25519::x25519_base(private)
}

/// Encrypt an encoded Data message for `remote_public`.
pub fn encrypt(
    private: &[u8; 32],
    remote_public: &[u8; 32],
    from: u32,
    packet_id: u32,
    extra_nonce: u32,
    plain: &[u8],
) -> Option<Vec<u8>> {
    let key = shared_key(private, remote_public)?;
    let mut out = ccm_seal(&key, &nonce(from, packet_id, extra_nonce), plain);
    out.extend_from_slice(&extra_nonce.to_le_bytes());
    Some(out)
}

/// Decrypt a PKC payload sent by `from` (whose public key we know).
pub fn decrypt(
    private: &[u8; 32],
    remote_public: &[u8; 32],
    from: u32,
    packet_id: u32,
    data: &[u8],
) -> Option<Vec<u8>> {
    if data.len() <= PKC_OVERHEAD {
        return None;
    }
    let (body, extra) = data.split_at(data.len() - 4);
    let extra = u32::from_le_bytes([extra[0], extra[1], extra[2], extra[3]]);
    let key = shared_key(private, remote_public)?;
    ccm_open(&key, &nonce(from, packet_id, extra), body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
    }

    /// Vectors from the Python `cryptography` AESCCM(key, tag_length=8).
    #[test]
    fn ccm_matches_reference_implementation() {
        let mut key = [0u8; 32];
        for (i, k) in key.iter_mut().enumerate() {
            *k = i as u8;
        }
        let mut n = [0u8; 13];
        for (i, b) in n.iter_mut().enumerate() {
            *b = 0x40 + i as u8;
        }
        let pt = b"LunarCore PKC known-answer test vector #1";
        let want = hex("60b4287c739a22025d90b2b179dac5fa0ebd22607fac00d9903baf0a01d6f3b5b568c9ff89e7013402112c532391de9de7");
        assert_eq!(ccm_seal(&key, &n, pt), want);
        assert_eq!(ccm_open(&key, &n, &want).as_deref(), Some(&pt[..]));
        assert_eq!(ccm_seal(&key, &n, b""), hex("f77f6375e9bc3775"));
        let mut bad = want.clone();
        bad[3] ^= 1;
        assert!(ccm_open(&key, &n, &bad).is_none());
        let last = bad.len() - 1;
        bad[3] ^= 1;
        bad[last] ^= 0x80;
        assert!(ccm_open(&key, &n, &bad).is_none());
    }

    #[test]
    fn two_nodes_exchange_a_direct_message() {
        let a_priv = [0x11u8; 32];
        let b_priv = [0x22u8; 32];
        let a_pub = public_key(&a_priv);
        let b_pub = public_key(&b_priv);
        let msg = b"\x08\x01\x12\x05hello";
        let wire = encrypt(&a_priv, &b_pub, 0xAAAA_0001, 0x1234_5678, 0xCAFE_F00D, msg).unwrap();
        assert_eq!(wire.len(), msg.len() + PKC_OVERHEAD);
        assert_eq!(&wire[wire.len() - 4..], &0xCAFE_F00Du32.to_le_bytes());
        let back = decrypt(&b_priv, &a_pub, 0xAAAA_0001, 0x1234_5678, &wire).unwrap();
        assert_eq!(back, msg);
        // Wrong sender, wrong id or a third party's key all fail.
        assert!(decrypt(&b_priv, &a_pub, 0xAAAA_0002, 0x1234_5678, &wire).is_none());
        assert!(decrypt(&b_priv, &a_pub, 0xAAAA_0001, 0x1234_5679, &wire).is_none());
        assert!(decrypt(&[0x33; 32], &a_pub, 0xAAAA_0001, 0x1234_5678, &wire).is_none());
        // All-zero public key is refused outright.
        assert!(encrypt(&a_priv, &[0; 32], 1, 2, 3, msg).is_none());
    }
}
