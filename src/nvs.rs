//! Small helpers around the ESP-IDF NVS C API for the "lunarcore" namespace.

const NAMESPACE: &[u8] = b"lunarcore\0";

fn open(write: bool) -> Option<esp_idf_sys::nvs_handle_t> {
    unsafe {
        let mut handle: esp_idf_sys::nvs_handle_t = 0;
        let mode = if write {
            esp_idf_sys::nvs_open_mode_t_NVS_READWRITE
        } else {
            esp_idf_sys::nvs_open_mode_t_NVS_READONLY
        };
        let err = esp_idf_sys::nvs_open(NAMESPACE.as_ptr() as *const _, mode, &mut handle);
        if err == esp_idf_sys::ESP_OK {
            Some(handle)
        } else {
            None
        }
    }
}

fn key_c(key: &str) -> [u8; 16] {
    // NVS keys are at most 15 characters.
    let mut k = [0u8; 16];
    let n = key.len().min(15);
    k[..n].copy_from_slice(&key.as_bytes()[..n]);
    k
}

pub fn get_blob(key: &str) -> Option<Vec<u8>> {
    let handle = open(false)?;
    let k = key_c(key);
    unsafe {
        let mut len: usize = 0;
        let err = esp_idf_sys::nvs_get_blob(handle, k.as_ptr() as *const _, core::ptr::null_mut(), &mut len);
        if err != esp_idf_sys::ESP_OK || len == 0 || len > 64 * 1024 {
            esp_idf_sys::nvs_close(handle);
            return None;
        }
        let mut buf = vec![0u8; len];
        let err = esp_idf_sys::nvs_get_blob(handle, k.as_ptr() as *const _, buf.as_mut_ptr() as *mut _, &mut len);
        esp_idf_sys::nvs_close(handle);
        if err == esp_idf_sys::ESP_OK {
            buf.truncate(len);
            Some(buf)
        } else {
            None
        }
    }
}

pub fn set_blob(key: &str, data: &[u8]) -> bool {
    let Some(handle) = open(true) else {
        return false;
    };
    let k = key_c(key);
    unsafe {
        let err = if data.is_empty() {
            let e = esp_idf_sys::nvs_erase_key(handle, k.as_ptr() as *const _);
            if e == esp_idf_sys::ESP_ERR_NVS_NOT_FOUND as i32 { esp_idf_sys::ESP_OK } else { e }
        } else {
            esp_idf_sys::nvs_set_blob(handle, k.as_ptr() as *const _, data.as_ptr() as *const _, data.len())
        };
        let ok = err == esp_idf_sys::ESP_OK && esp_idf_sys::nvs_commit(handle) == esp_idf_sys::ESP_OK;
        esp_idf_sys::nvs_close(handle);
        ok
    }
}

pub fn get_u8(key: &str) -> Option<u8> {
    let handle = open(false)?;
    let k = key_c(key);
    unsafe {
        let mut v: u8 = 0;
        let err = esp_idf_sys::nvs_get_u8(handle, k.as_ptr() as *const _, &mut v);
        esp_idf_sys::nvs_close(handle);
        if err == esp_idf_sys::ESP_OK {
            Some(v)
        } else {
            None
        }
    }
}

pub fn set_u8(key: &str, value: u8) -> bool {
    let Some(handle) = open(true) else {
        return false;
    };
    let k = key_c(key);
    unsafe {
        let ok = esp_idf_sys::nvs_set_u8(handle, k.as_ptr() as *const _, value) == esp_idf_sys::ESP_OK
            && esp_idf_sys::nvs_commit(handle) == esp_idf_sys::ESP_OK;
        esp_idf_sys::nvs_close(handle);
        ok
    }
}

pub fn erase_key(key: &str) {
    if let Some(handle) = open(true) {
        let k = key_c(key);
        unsafe {
            esp_idf_sys::nvs_erase_key(handle, k.as_ptr() as *const _);
            esp_idf_sys::nvs_commit(handle);
            esp_idf_sys::nvs_close(handle);
        }
    }
}
