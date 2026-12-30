//! Pairings saved by ESP-IDF 5.2.1 (Igigi up to v1.7.1), rewritten for 5.2.8.
//!
//! NimBLE saves `struct ble_store_value_sec` as it is in memory. 5.2.8 put a
//! counter in the middle of it. The size stayed at 88 bytes because the
//! counter took the place of padding, so NimBLE does not notice: it would
//! read the key size as 0 and no paired phone could come back.
//!
//! ```text
//! offset   0..7       7         8..10       10        12..14  16..88
//! 5.2.1    peer addr  key size  ediv        -         -       the rest
//! 5.2.8    peer addr  -         bond count  key size  ediv    the same
//! ```

pub const RECORD: usize = 88;

/// Convert one record in place. False: it is in the new format already, or
/// not something we know, and was left alone.
pub fn convert(r: &mut [u8; RECORD], bond_count: u16) -> bool {
    // Exactly one of the two places holds a key size (7 to 16 bytes); in
    // the other format that place is padding, which is written as 0.
    let size = r[7];
    if !(7..=16).contains(&size) || r[10] != 0 {
        return false;
    }
    let ediv = [r[8], r[9]];
    r[7] = 0;
    r[8..10].copy_from_slice(&bond_count.to_le_bytes());
    r[10] = size;
    r[11] = 0;
    r[12..14].copy_from_slice(&ediv);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn old() -> [u8; RECORD] {
        let mut r = [0u8; RECORD];
        for (i, b) in r.iter_mut().enumerate() {
            *b = i as u8 + 100;
        }
        r[7] = 16;
        r[8..10].copy_from_slice(&0x1234u16.to_le_bytes());
        r[10..16].fill(0);
        r
    }

    #[test]
    fn moves_the_fields_and_keeps_the_rest() {
        let mut r = old();
        assert!(convert(&mut r, 3));
        assert_eq!(r[..7], old()[..7]);
        assert_eq!((r[7], u16::from_le_bytes([r[8], r[9]]), r[10]), (0, 3, 16));
        assert_eq!(u16::from_le_bytes([r[12], r[13]]), 0x1234);
        assert_eq!(r[16..], old()[16..]);
    }

    #[test]
    fn a_second_run_changes_nothing() {
        let mut r = old();
        convert(&mut r, 3);
        let once = r;
        assert!(!convert(&mut r, 5));
        assert_eq!(r, once);
        assert!(!convert(&mut [0; RECORD], 1));
        assert!(!convert(&mut [0xFF; RECORD], 1));
    }
}
