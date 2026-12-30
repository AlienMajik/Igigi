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

/// Second NVS partition for bulk data (the Meshtastic node list): the main
/// one is only 24 KB and also holds the node's identity.
const BULK_PARTITION: &[u8] = b"mtnodes\0";
static BULK_STATE: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(0);

fn open_bulk(write: bool) -> Option<esp_idf_sys::nvs_handle_t> {
    use core::sync::atomic::Ordering;
    unsafe {
        let part = BULK_PARTITION.as_ptr() as *const _;
        if BULK_STATE.load(Ordering::Relaxed) == 0 {
            let mut err = esp_idf_sys::nvs_flash_init_partition(part);
            if err == esp_idf_sys::ESP_ERR_NVS_NO_FREE_PAGES as i32
                || err == esp_idf_sys::ESP_ERR_NVS_NEW_VERSION_FOUND as i32
            {
                esp_idf_sys::nvs_flash_erase_partition(part);
                err = esp_idf_sys::nvs_flash_init_partition(part);
            }
            // 1 = usable, 2 = not there (older partition table).
            BULK_STATE.store(if err == esp_idf_sys::ESP_OK { 1 } else { 2 }, Ordering::Relaxed);
        }
        if BULK_STATE.load(Ordering::Relaxed) != 1 {
            return None;
        }
        let mut handle: esp_idf_sys::nvs_handle_t = 0;
        let mode = if write {
            esp_idf_sys::nvs_open_mode_t_NVS_READWRITE
        } else {
            esp_idf_sys::nvs_open_mode_t_NVS_READONLY
        };
        let err = esp_idf_sys::nvs_open_from_partition(part, NAMESPACE.as_ptr() as *const _, mode, &mut handle);
        if err == esp_idf_sys::ESP_OK {
            Some(handle)
        } else {
            None
        }
    }
}

/// True when the bulk partition exists in this board's partition table.
pub fn bulk_available() -> bool {
    let h = open_bulk(true);
    if let Some(h) = h {
        unsafe { esp_idf_sys::nvs_close(h) };
    }
    BULK_STATE.load(core::sync::atomic::Ordering::Relaxed) == 1
}

pub fn get_bulk_blob(key: &str) -> Option<Vec<u8>> {
    get_blob_from(open_bulk(false)?, key)
}

pub fn set_bulk_blob(key: &str, data: &[u8]) -> bool {
    match open_bulk(true) {
        Some(h) => set_blob_to(h, key, data),
        None => false,
    }
}

pub fn get_blob(key: &str) -> Option<Vec<u8>> {
    get_blob_from(open(false)?, key)
}

fn get_blob_from(handle: esp_idf_sys::nvs_handle_t, key: &str) -> Option<Vec<u8>> {
    let k = key_c(key);
    unsafe {
        let mut len: usize = 0;
        let err = esp_idf_sys::nvs_get_blob(handle, k.as_ptr() as *const _, core::ptr::null_mut(), &mut len);
        if err != esp_idf_sys::ESP_OK || len == 0 || len > 128 * 1024 {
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
    set_blob_to(handle, key, data)
}

fn set_blob_to(handle: esp_idf_sys::nvs_handle_t, key: &str, data: &[u8]) -> bool {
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
