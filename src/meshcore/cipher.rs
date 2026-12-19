//! MeshCore payload crypto (`src/Utils.cpp` upstream).
//!
//! AES-128-ECB with zero padding, then a 2-byte truncated HMAC-SHA256 over
//! the ciphertext. The AES key is the first 16 bytes of the 32-byte secret;
//! the HMAC key is all 32 bytes.

use crate::crypto::aes::Aes128;
use crate::crypto::hmac::HmacSha256;

pub const CIPHER_MAC_SIZE: usize = 2;
pub const CIPHER_BLOCK_SIZE: usize = 16;

fn aes_for(secret: &[u8; 32]) -> Aes128 {
    let mut key = [0u8; 16];
    key.copy_from_slice(&secret[..16]);
    Aes128::new(&key)
}

/// Encrypt `src` into `dest` as MAC(2) || ciphertext. Returns the number of
/// bytes written (0 if `dest` is too small).
pub fn encrypt_then_mac(secret: &[u8; 32], dest: &mut [u8], src: &[u8]) -> usize {
    let enc_len = ((src.len() + CIPHER_BLOCK_SIZE - 1) / CIPHER_BLOCK_SIZE) * CIPHER_BLOCK_SIZE;
    if dest.len() < CIPHER_MAC_SIZE + enc_len {
        return 0;
    }
    let aes = aes_for(secret);
    let mut off = 0;
    while off < src.len() {
        let mut block = [0u8; 16];
        let n = (src.len() - off).min(16);
        block[..n].copy_from_slice(&src[off..off + n]);
        aes.encrypt_block(&mut block);
        dest[CIPHER_MAC_SIZE + off..CIPHER_MAC_SIZE + off + 16].copy_from_slice(&block);
        off += 16;
    }
    let mac = HmacSha256::mac(secret, &dest[CIPHER_MAC_SIZE..CIPHER_MAC_SIZE + enc_len]);
    dest[..CIPHER_MAC_SIZE].copy_from_slice(&mac[..CIPHER_MAC_SIZE]);
    CIPHER_MAC_SIZE + enc_len
}

/// Verify the MAC and decrypt. Returns the plaintext length (a multiple of
/// 16, zero padded) or 0 when the MAC does not match / input is malformed.
pub fn mac_then_decrypt(secret: &[u8; 32], dest: &mut [u8], src: &[u8]) -> usize {
    if src.len() <= CIPHER_MAC_SIZE {
        return 0;
    }
    let enc = &src[CIPHER_MAC_SIZE..];
    if enc.len() % CIPHER_BLOCK_SIZE != 0 || dest.len() < enc.len() {
        return 0;
    }
    let mac = HmacSha256::mac(secret, enc);
    if mac[..CIPHER_MAC_SIZE] != src[..CIPHER_MAC_SIZE] {
        return 0;
    }
    let aes = aes_for(secret);
    let mut off = 0;
    while off < enc.len() {
        let mut block = [0u8; 16];
        block.copy_from_slice(&enc[off..off + 16]);
        aes.decrypt_block(&mut block);
        dest[off..off + 16].copy_from_slice(&block);
        off += 16;
    }
    enc.len()
}

/// Region-scope transport code: first two bytes of
/// HMAC-SHA256(key, type || payload), avoiding the reserved 0x0000/0xFFFF.
pub fn transport_code(key: &[u8; 16], payload_type: u8, payload: &[u8]) -> u16 {
    let mut h = HmacSha256::new(key);
    h.update(&[payload_type]);
    h.update(payload);
    let d = h.finalize();
    let code = u16::from_le_bytes([d[0], d[1]]);
    match code {
        0 => 1,
        0xFFFF => 0xFFFE,
        c => c,
    }
}

/// Minimal base64 decoder (standard alphabet, optional padding) for channel
/// PSKs. Returns the decoded length.
pub fn base64_decode(input: &str, out: &mut [u8]) -> usize {
    let mut acc: u32 = 0;
    let mut bits = 0;
    let mut n = 0;
    for c in input.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => continue,
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            if n < out.len() {
                out[n] = (acc >> bits) as u8;
                n += 1;
            }
        }
    }
    n
}
