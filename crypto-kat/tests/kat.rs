//! Known-answer tests for LunarCore's curve25519 field arithmetic.
//!
//! Purpose: prove the i128 -> i64 accumulator change in Fe::mul / carry_mul is
//! output-identical and still RFC-correct. Vectors are from RFC 8032 (Ed25519)
//! and RFC 7748 (X25519) -- these are the interop-critical paths.

use crypto_kat::ed25519::Ed25519;
use crypto_kat::x25519::{x25519, x25519_base};

fn hex(s: &str) -> [u8; 32] {
    let b: Vec<u8> = (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect();
    let mut out = [0u8; 32];
    out.copy_from_slice(&b);
    out
}

fn hex64(s: &str) -> [u8; 64] {
    let b: Vec<u8> = (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect();
    let mut out = [0u8; 64];
    out.copy_from_slice(&b);
    out
}

// ---- RFC 8032 section 7.1, Ed25519 ----

#[test]
fn rfc8032_test1_empty_message() {
    let sk = hex("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60");
    let pk = hex("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a");
    let sig = hex64(
        "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
    );
    assert_eq!(Ed25519::public_key(&sk), pk, "pubkey derivation");
    assert_eq!(Ed25519::sign(&sk, b"").0, sig, "signature");
    assert!(Ed25519::verify(&pk, b"", &crypto_kat::ed25519::Signature(sig)));
}

#[test]
fn rfc8032_test2_one_byte_message() {
    let sk = hex("4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb");
    let pk = hex("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c");
    let sig = hex64(
        "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00",
    );
    assert_eq!(Ed25519::public_key(&sk), pk, "pubkey derivation");
    assert_eq!(Ed25519::sign(&sk, &[0x72]).0, sig, "signature");
    assert!(Ed25519::verify(&pk, &[0x72], &crypto_kat::ed25519::Signature(sig)));
}

#[test]
fn rfc8032_test3_two_byte_message() {
    let sk = hex("c5aa8df43f9f837bedb7442f31dcb7b166d38535076f094b85ce3a2e0b4458f7");
    let pk = hex("fc51cd8e6218a1a38da47ed00230f0580816ed13ba3303ac5deb911548908025");
    let sig = hex64(
        "6291d657deec24024827e69c3abe01a30ce548a284743a445e3680d7db5ac3ac18ff9b538d16f290ae67f760984dc6594a7c15e9716ed28dc027beceea1ec40a",
    );
    assert_eq!(Ed25519::public_key(&sk), pk, "pubkey derivation");
    assert_eq!(Ed25519::sign(&sk, &[0xaf, 0x82]).0, sig, "signature");
    assert!(Ed25519::verify(&pk, &[0xaf, 0x82], &crypto_kat::ed25519::Signature(sig)));
}

#[test]
fn ed25519_rejects_tampered_signature() {
    let sk = hex("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60");
    let pk = Ed25519::public_key(&sk);
    let mut sig = Ed25519::sign(&sk, b"lunarcore").0;
    assert!(Ed25519::verify(&pk, b"lunarcore", &crypto_kat::ed25519::Signature(sig)));
    sig[0] ^= 0x01;
    assert!(!Ed25519::verify(&pk, b"lunarcore", &crypto_kat::ed25519::Signature(sig)));
}

// ---- RFC 7748 section 5.2, X25519 scalar multiplication ----

#[test]
fn rfc7748_5_2_vector1() {
    let k = hex("a546e36bf0527c9d3b16154b82465edd62144c0ac1fc5a18506a2244ba449ac4");
    let u = hex("e6db6867583030db3594c1a424b15f7c726624ec26b3353b10a903a6d0ab1c4c");
    let want = hex("c3da55379de9c6908e94ea4df28d084f32eccf03491c71f754b4075577a28552");
    assert_eq!(x25519(&k, &u), want);
}

#[test]
fn rfc7748_5_2_vector2() {
    let k = hex("4b66e9d4d1b4673c5ad22691957d6af5c11b6421e0ea01d42ca4169e7918ba0d");
    let u = hex("e5210f12786811d3f4b7959d0538ae2c31dbe7106fc03c3efc4cd549c715a493");
    let want = hex("95cbde9476e8907d7aade45cb4b873f88b595a68799fa152e6f8f7647aac7957");
    assert_eq!(x25519(&k, &u), want);
}

// ---- RFC 7748 section 6.1, X25519 Diffie-Hellman ----

#[test]
fn rfc7748_6_1_diffie_hellman() {
    let a_priv = hex("77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a");
    let a_pub = hex("8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a");
    let b_priv = hex("5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb");
    let b_pub = hex("de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f");
    let shared = hex("4a5d9d5ba4ce2de1728e3bf480350f25e07e21c947d19e3376f09b3c1e161742");

    // base-point multiplication must reproduce the published public keys
    assert_eq!(x25519_base(&a_priv), a_pub, "alice pubkey");
    assert_eq!(x25519_base(&b_priv), b_pub, "bob pubkey");

    // and the shared secret must agree in both directions
    assert_eq!(x25519(&a_priv, &b_pub), shared, "alice computes shared");
    assert_eq!(x25519(&b_priv, &a_pub), shared, "bob computes shared");
}
