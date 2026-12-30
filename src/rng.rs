//! Random numbers from the chip's hardware generator, through ESP-IDF.
//!
//! Up to v1.7.0 this file read a register address by hand, and the address
//! was wrong: the "random" values repeated. Never read the register
//! directly; `esp_fill_random` knows where it is and how fast it refills.

pub fn fill_random(dest: &mut [u8]) {
    unsafe {
        esp_idf_sys::esp_fill_random(dest.as_mut_ptr() as *mut _, dest.len());
    }
}

pub fn random_u32() -> u32 {
    unsafe { esp_idf_sys::esp_random() }
}

/// The generator is delivering changing values. Eight equal words in a row
/// do not happen by chance.
pub fn is_healthy() -> bool {
    let first = random_u32();
    (0..8).any(|_| random_u32() != first)
}

/// For keys: refuses (false) if the generator is stuck.
pub fn fill_random_checked(dest: &mut [u8]) -> bool {
    if !is_healthy() {
        return false;
    }
    fill_random(dest);
    true
}
