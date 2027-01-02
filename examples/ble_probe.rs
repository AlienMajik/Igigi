//! Test tool, not part of Igigi: turns a spare board into a Bluetooth
//! central that tries to use another Igigi board like a phone would, with
//! and without pairing. Driven by tools/onair/ble_pairing.py over USB.
//!
//! Commands: `c<name>` connect, `t` try every way in, `p` pair,
//! `n`/`k` pretend to have no keyboard / have one,
//! `b`/`o` bond / forget, `r` random address and bonding like a phone, six digits = the PIN to type, `d` disconnect.

use core::ffi::{c_int, c_void};
use core::sync::atomic::{AtomicU16, Ordering::SeqCst};
use esp_idf_sys::*;
use std::sync::Mutex;

const NONE: u16 = 0xFFFF;
/// Own address type: 0 = the fixed one, 2 = random ones that change, as phones do.
static OWN_ADDR: AtomicU16 = AtomicU16::new(0);
static CONN: AtomicU16 = AtomicU16::new(NONE);
// nus rx, nus tx, to radio, from radio, from num
static H: [AtomicU16; 5] = [const { AtomicU16::new(0) }; 5];
static TARGET: Mutex<String> = Mutex::new(String::new());
static IRK: Mutex<[u8; 16]> = Mutex::new([0; 16]);
/// The device to connect to, for the main loop: not possible from a callback.
static FOUND: Mutex<Option<(u8, [u8; 6])>> = Mutex::new(None);

const NUS: [u8; 12] = [0x9e, 0xca, 0xdc, 0x24, 0x0e, 0xe5, 0xa9, 0xe0, 0x93, 0xf3, 0xa3, 0xb5];
const FIRST: [(usize, [u8; 4]); 3] =
    [(2, [0xe7, 0x01, 0x44, 0x12]), (3, [0x02, 0x00, 0x12, 0xac]), (4, [0x53, 0x44, 0xe3, 0x47])];

unsafe extern "C" fn on_chr(_c: u16, e: *const ble_gatt_error, chr: *const ble_gatt_chr, _a: *mut c_void) -> c_int {
    if (*e).status != 0 || chr.is_null() {
        println!("@discovered {}", H.iter().all(|h| h.load(SeqCst) != 0));
        return 0;
    }
    let u = (*chr).uuid.u128_.value;
    if u[..12] == NUS && (u[12] == 2 || u[12] == 3) {
        H[u[12] as usize - 2].store((*chr).val_handle, SeqCst);
    }
    for (i, f) in FIRST {
        if u[..4] == f {
            H[i].store((*chr).val_handle, SeqCst);
        }
    }
    0
}

unsafe extern "C" fn on_attr(_c: u16, e: *const ble_gatt_error, a: *mut ble_gatt_attr, arg: *mut c_void) -> c_int {
    let len = if (*e).status == 0 && !a.is_null() && !(*a).om.is_null() { (*(*a).om).om_len } else { 0 };
    println!("@op {} status 0x{:03x} bytes {}", arg as usize as u8 as char, (*e).status, len);
    0
}

unsafe extern "C" fn on_gap(ev: *mut ble_gap_event, _a: *mut c_void) -> c_int {
    let e = &(*ev).__bindgen_anon_1;
    match (*ev).type_ as u32 {
        BLE_GAP_EVENT_DISC => {
            let d = e.disc;
            let adv = core::slice::from_raw_parts(d.data, d.length_data as usize);
            let name = TARGET.lock().unwrap().clone();
            if !name.is_empty() && adv.windows(name.len()).any(|w| w == name.as_bytes()) {
                ble_gap_disc_cancel();
                *FOUND.lock().unwrap() = Some((d.addr.type_, d.addr.val));
            }
        }
        BLE_GAP_EVENT_CONNECT => {
            println!("@connected status {}", e.connect.status);
            if e.connect.status == 0 {
                CONN.store(e.connect.conn_handle, SeqCst);
                let mut d: ble_gap_conn_desc = core::mem::zeroed();
                ble_gap_conn_find(e.connect.conn_handle, &mut d);
                println!("@address random {}", d.our_ota_addr.val != d.our_id_addr.val);
                ble_gattc_disc_all_chrs(e.connect.conn_handle, 1, 0xFFFF, Some(on_chr), core::ptr::null_mut());
            }
        }
        BLE_GAP_EVENT_DISCONNECT => {
            CONN.store(NONE, SeqCst);
            println!("@disconnected reason {}", e.disconnect.reason);
        }
        BLE_GAP_EVENT_ENC_CHANGE => println!("@encryption status {}", e.enc_change.status),
        BLE_GAP_EVENT_PASSKEY_ACTION => println!("@pin wanted action {}", e.passkey.params.action),
        BLE_GAP_EVENT_NOTIFY_RX => {
            let n = e.notify_rx;
            let who = H.iter().position(|h| h.load(SeqCst) == n.attr_handle);
            println!("@notified {:?} bytes {}", who, (*n.om).om_len);
        }
        _ => {}
    }
    0
}

extern "C" {
    fn ble_store_config_init();
    fn ble_hs_pvcy_set_our_irk(irk: *const u8) -> c_int;
    fn ble_hs_pvcy_add_entry(addr: *const u8, addr_type: u8, irk: *const u8) -> c_int;
}

unsafe extern "C" fn keep_bonds(_e: *mut ble_store_status_event, _a: *mut c_void) -> c_int {
    0
}

unsafe extern "C" fn on_sync() {
    println!("@ready");
}

unsafe extern "C" fn host(_: *mut c_void) {
    nimble_port_run();
}

fn write(op: u8, h: u16, data: &[u8]) {
    let rc = unsafe {
        ble_gattc_write_flat(CONN.load(SeqCst), h, data.as_ptr() as _, data.len() as u16, Some(on_attr), op as usize as _)
    };
    if rc != 0 {
        println!("@op {} rc {}", op as char, rc);
    }
}

fn connect(addr: &ble_addr_t) {
    unsafe {
        if OWN_ADDR.load(SeqCst) != 0 {
            // The controller makes random addresses only for devices on its
            // list. Setting the key empties the list: an entry left from
            // pairing would keep it from answering the board.
            ble_hs_pvcy_set_our_irk(IRK.lock().unwrap().as_ptr());
            let rc = ble_hs_pvcy_add_entry(addr.val.as_ptr(), addr.type_, [0u8; 16].as_ptr());
            println!("@listed rc {}", rc);
        }
        let own = OWN_ADDR.load(SeqCst) as u8;
        let rc = ble_gap_connect(own, addr, 10_000, core::ptr::null(), Some(on_gap), core::ptr::null_mut());
        println!("@found rc {}", rc);
    }
}

fn command(l: &str) {
    let conn = CONN.load(SeqCst);
    let nap = || std::thread::sleep(std::time::Duration::from_millis(250));
    let h: Vec<u16> = H.iter().map(|h| h.load(SeqCst)).collect();
    unsafe {
        if let Some(name) = l.strip_prefix('c') {
            *TARGET.lock().unwrap() = name.into();
            let mut p: ble_gap_disc_params = core::mem::zeroed();
            p.set_filter_duplicates(0);
            println!("@scan rc {}", ble_gap_disc(0, 20_000, &p, Some(on_gap), core::ptr::null_mut()));
        } else if l == "t" {
            // Subscribe to every notification; the descriptor follows the value.
            write(b's', h[1] + 1, &[1, 0]);
            nap();
            write(b'n', h[4] + 1, &[1, 0]);
            nap();
            // want_config_id
            write(b'w', h[2], &[0x18, 5]);
            nap();
            ble_gattc_write_no_rsp_flat(conn, h[2], [0x18u8, 6].as_ptr() as _, 2);
            nap();
            ble_gattc_read(conn, h[3], Some(on_attr), b'r' as usize as _);
            nap();
            write(b'u', h[0], b"ATI\r\n");
            nap();
            ble_gattc_write_no_rsp_flat(conn, h[0], b"ATI\r\n".as_ptr() as _, 5);
            nap();
            // MeshCore: device query
            write(b'q', h[0], &[22, 3]);
            std::thread::sleep(std::time::Duration::from_millis(1500));
            println!("@tried");
        } else if l == "n" || l == "k" {
            // `n`: claim to have neither keyboard nor display, so pairing
            // needs no PIN ("just works"), as an intruder would.
            let cfg = &mut *core::ptr::addr_of_mut!(ble_hs_cfg);
            let intruder = l == "n";
            cfg.sm_io_cap = if intruder { BLE_HS_IO_NO_INPUT_OUTPUT } else { BLE_HS_IO_KEYBOARD_ONLY } as u8;
            cfg.set_sm_mitm(!intruder as _);
            println!("@no-pin {}", intruder);
        } else if l == "b" || l == "o" {
            // `b`: keep keys (bond) from now on. `o`: stop, and forget the
            // keys of the connected board only.
            (*core::ptr::addr_of_mut!(ble_hs_cfg)).set_sm_bonding((l == "b") as _);
            let keys = if l == "b" { BLE_SM_PAIR_KEY_DIST_ENC } else { 0 };
            (*core::ptr::addr_of_mut!(ble_hs_cfg)).sm_our_key_dist = keys as u8;
            (*core::ptr::addr_of_mut!(ble_hs_cfg)).sm_their_key_dist = keys as u8;
            let mut d: ble_gap_conn_desc = core::mem::zeroed();
            if l == "o" && ble_gap_conn_find(conn, &mut d) == 0 {
                println!("@forgot rc {}", ble_store_util_delete_peer(&d.peer_id_addr));
            }
        } else if l == "r" {
            // Like a phone from now on: a changing random address, and when
            // bonding the key to recognise it by.
            OWN_ADDR.store(BLE_OWN_ADDR_RPA_PUBLIC_DEFAULT as u16, SeqCst);
            let cfg = &mut *core::ptr::addr_of_mut!(ble_hs_cfg);
            let keys = (BLE_SM_PAIR_KEY_DIST_ENC | BLE_SM_PAIR_KEY_DIST_ID) as u8;
            cfg.set_sm_bonding(1);
            cfg.sm_our_key_dist = keys;
            cfg.sm_their_key_dist = keys;
            // A new identity key each time, as Android has after forgetting
            // its last device.
            esp_fill_random(IRK.lock().unwrap().as_mut_ptr().cast(), 16);
            println!("@irk rc {}", ble_hs_pvcy_set_our_irk(IRK.lock().unwrap().as_ptr()));
            println!("@phone-like");
        } else if l == "p" {
            println!("@pair rc {}", ble_gap_security_initiate(conn));
        } else if l == "d" {
            ble_gap_terminate(conn, 0x13);
        } else if let Ok(pin) = l.parse::<u32>() {
            let mut io: ble_sm_io = core::mem::zeroed();
            io.action = BLE_SM_IOACT_INPUT as u8;
            io.__bindgen_anon_1.passkey = pin;
            println!("@pin rc {}", ble_sm_inject_io(conn, &mut io));
        }
    }
}

fn main() {
    link_patches();
    unsafe {
        nvs_flash_init();
        nimble_port_init();
        let cfg = &mut *core::ptr::addr_of_mut!(ble_hs_cfg);
        cfg.sync_cb = Some(on_sync);
        // A keyboard: it types the PIN the other side shows. No bonding,
        // so nothing is stored on either board.
        cfg.sm_io_cap = BLE_HS_IO_KEYBOARD_ONLY as u8;
        cfg.set_sm_bonding(0);
        cfg.set_sm_mitm(1);
        cfg.set_sm_sc(1);
        // NimBLE will not pair without a key store. Never make room by
        // deleting: this board's own bonds are in it.
        cfg.store_status_cb = Some(keep_bonds);
        ble_store_config_init();
        nimble_port_freertos_init(Some(host));
    }
    let base = DR_REG_USB_SERIAL_JTAG_BASE as *mut u32;
    let mut line = String::new();
    loop {
        while unsafe { base.add(1).read_volatile() } & 4 != 0 {
            match unsafe { base.read_volatile() } as u8 {
                b'\n' => command(core::mem::take(&mut line).trim()),
                c => line.push(c as char),
            }
        }
        let found = FOUND.lock().unwrap().take();
        if let Some((type_, val)) = found {
            connect(&ble_addr_t { type_, val });
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
