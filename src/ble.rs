//! BLE transport for Igigi.
//!
//! Exposes two GATT services simultaneously so all supported apps can connect:
//!  - Nordic UART Service (NUS): used by MeshCore companion apps and RNode/Reticulum
//!    BLE clients. Raw byte stream; protocol is auto-detected from the first bytes.
//!  - Meshtastic service: toRadio / fromRadio / fromNum characteristics used by the
//!    Meshtastic phone apps.
//!
//! All FFI goes through the bindgen NimBLE bindings in `esp_idf_sys` — no hand-rolled
//! struct mirrors (mismatched ABIs were the cause of the historical StackError crashes).

use core::cell::RefCell;
use core::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use critical_section::Mutex;
use heapless::{Deque, Vec};
use std::collections::VecDeque;
use std::sync::Arc;

use crate::phoneq::PhoneQueue;

pub const MAX_CONNECTIONS: usize = 3;
pub const MAX_MTU: usize = 512;
pub const MAX_ADV_DATA: usize = 31;
pub const MAX_SCAN_RSP: usize = 31;
pub const RX_BUFFER_SIZE: usize = 512;

/// UUIDs in NimBLE little-endian byte order.
pub mod nus {
    // 6E400001-B5A3-F393-E0A9-E50E24DCCA9E
    pub const SERVICE: [u8; 16] = [
        0x9e, 0xca, 0xdc, 0x24, 0x0e, 0xe5, 0xa9, 0xe0,
        0x93, 0xf3, 0xa3, 0xb5, 0x01, 0x00, 0x40, 0x6e,
    ];
    // 6E400002 (RX: central writes to us)
    pub const RX: [u8; 16] = [
        0x9e, 0xca, 0xdc, 0x24, 0x0e, 0xe5, 0xa9, 0xe0,
        0x93, 0xf3, 0xa3, 0xb5, 0x02, 0x00, 0x40, 0x6e,
    ];
    // 6E400003 (TX: we notify the central)
    pub const TX: [u8; 16] = [
        0x9e, 0xca, 0xdc, 0x24, 0x0e, 0xe5, 0xa9, 0xe0,
        0x93, 0xf3, 0xa3, 0xb5, 0x03, 0x00, 0x40, 0x6e,
    ];
}

pub mod meshtastic {
    // 6BA1B218-15A8-461F-9FA8-5DCAE273EAFD
    pub const SERVICE: [u8; 16] = [
        0xfd, 0xea, 0x73, 0xe2, 0xca, 0x5d, 0xa8, 0x9f,
        0x1f, 0x46, 0xa8, 0x15, 0x18, 0xb2, 0xa1, 0x6b,
    ];
    // 2C55E69E-4993-11ED-B878-0242AC120002 (fromRadio)
    pub const FROM_RADIO: [u8; 16] = [
        0x02, 0x00, 0x12, 0xac, 0x42, 0x02, 0x78, 0xb8,
        0xed, 0x11, 0x93, 0x49, 0x9e, 0xe6, 0x55, 0x2c,
    ];
    // F75C76D2-129E-4DAD-A1DD-7866124401E7 (toRadio)
    pub const TO_RADIO: [u8; 16] = [
        0xe7, 0x01, 0x44, 0x12, 0x66, 0x78, 0xdd, 0xa1,
        0xad, 0x4d, 0x9e, 0x12, 0xd2, 0x76, 0x5c, 0xf7,
    ];
    // ED9DA18C-A800-4F66-A670-AA7547E34453 (fromNum)
    pub const FROM_NUM: [u8; 16] = [
        0x53, 0x44, 0xe3, 0x47, 0x75, 0xaa, 0x70, 0xa6,
        0x66, 0x4f, 0x00, 0xa8, 0x8c, 0xa1, 0x9d, 0xed,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionState {
    Connected,
    Subscribed,
    Encrypted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceType {
    Nus,
    Meshtastic,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BleError {
    NotInitialized,
    AlreadyInitialized,
    NotConnected,
    NotSubscribed,
    MtuExceeded,
    QueueFull,
    InvalidHandle,
    NotSynced,
    StackError(i32),
}

#[derive(Debug, Clone)]
pub enum BleEvent {
    Connected { conn_handle: u16 },
    Disconnected { conn_handle: u16, reason: i32 },
    MtuExchange { conn_handle: u16, mtu: u16 },
    Subscribed { conn_handle: u16, service: ServiceType },
    Unsubscribed { conn_handle: u16, service: ServiceType },
    EncryptionChanged { conn_handle: u16, encrypted: bool },
    /// A phone is pairing: show this six-digit PIN to the user.
    PasskeyDisplay { conn_handle: u16, pin: u32, rnode: bool },
}

#[derive(Debug, Clone)]
pub struct BleDataPacket {
    pub conn_handle: u16,
    pub service: ServiceType,
    pub data: Vec<u8, RX_BUFFER_SIZE>,
}

pub struct BleConnection {
    handle: u16,
    state: ConnectionState,
    service: ServiceType,
    mtu: u16,
    nus_tx_notify: bool,
    mesh_from_radio_notify: bool,
    mesh_from_num_notify: bool,
    /// Paired with the PIN: encrypted and authenticated.
    trusted: bool,
    /// A PIN is on the screen for this one.
    pin_shown: bool,
    /// The app was asked to pair.
    asked: bool,
    since_ms: Option<u32>,
}

impl BleConnection {
    pub fn new(handle: u16) -> Self {
        Self {
            handle,
            state: ConnectionState::Connected,
            service: ServiceType::Unknown,
            mtu: 23,
            nus_tx_notify: false,
            mesh_from_radio_notify: false,
            mesh_from_num_notify: false,
            trusted: false,
            pin_shown: false,
            asked: false,
            since_ms: None,
        }
    }

    /// Nothing is accepted from, or sent to, a device that has not paired
    /// with the PIN. The one exception is the owner choosing "no PIN" for
    /// the Meshtastic service; the UART service (MeshCore, Reticulum and
    /// the AT console) is never open.
    pub fn allows(&self, service: ServiceType) -> bool {
        self.trusted || (service == ServiceType::Meshtastic && MESH_OPEN.load(Ordering::SeqCst))
    }

    pub fn is_subscribed(&self) -> bool {
        match self.service {
            ServiceType::Nus => self.nus_tx_notify,
            ServiceType::Meshtastic => self.mesh_from_radio_notify,
            ServiceType::Unknown => false,
        }
    }

    pub fn max_payload(&self) -> usize {
        (self.mtu as usize).saturating_sub(3)
    }
}

const ASK_PAIRING_MS: u32 = 1_500;
const UNPAIRED_LIMIT_MS: u32 = 20_000;
/// Time to type a PIN.
const PIN_LIMIT_MS: u32 = 60_000;
/// With every connection taken, an unpaired one gives way after this.
const FULL_LIMIT_MS: u32 = 5_000;

static BLE_STATE: Mutex<RefCell<Option<BleState>>> = Mutex::new(RefCell::new(None));
static EVENT_QUEUE: Mutex<RefCell<Deque<BleEvent, 24>>> = Mutex::new(RefCell::new(Deque::new()));
/// What apps wrote, until the main loop gets to it. Sending a LoRa packet can
/// keep it away for seconds, and losing a piece breaks a whole frame.
static RX_DATA: std::sync::Mutex<(VecDeque<(u16, ServiceType, std::vec::Vec<u8>)>, usize)> =
    std::sync::Mutex::new((VecDeque::new(), 0));
const RX_DATA_LIMIT: usize = 48 * 1024;

/// False when there is no room: the app is told, instead of losing data.
fn push_data(conn_handle: u16, service: ServiceType, data: &[u8]) -> bool {
    let Ok(mut q) = RX_DATA.lock() else { return false };
    if q.1 + data.len() > RX_DATA_LIMIT || q.0.len() >= 1024 {
        return false;
    }
    q.1 += data.len();
    q.0.push_back((conn_handle, service, data.to_vec()));
    true
}

static ADVERTISING: AtomicBool = AtomicBool::new(false);
static SYNCED: AtomicBool = AtomicBool::new(false);
static CONNECTION_COUNT: AtomicU16 = AtomicU16::new(0);
/// The board runs in Reticulum mode.
static RNODE_PROFILE: AtomicBool = AtomicBool::new(false);
/// The identity being advertised right now. A phone looks for the address it
/// paired with, so both take turns whatever the mode is: opening an app is
/// then enough to switch the board over.
static ADV_RNODE: AtomicBool = AtomicBool::new(false);
static ADV_SINCE: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
const ADV_TURN_MS: u32 = 1_500;
/// Connection that is pairing with the PIN; 0xFFFF = none.
static PAIRING_CONN: AtomicU16 = AtomicU16::new(0xFFFF);
/// The owner allowed Meshtastic apps without a PIN.
/// PINs shown since the last pairing that worked. Every wrong try tells the
/// other side whether one more digit bit was right, so a PIN that stays the
/// same must not be tried often.
static PIN_TRIES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
/// After this many a fixed PIN is replaced by random ones ...
const FIXED_PIN_TRIES: u32 = 3;
/// ... and after this many nobody can pair until the owner opens pairing.
const MAX_PIN_TRIES: u32 = 10;

fn choose_pin() -> u32 {
    match FIXED_PIN.load(Ordering::SeqCst) {
        p if p != 0 && PIN_TRIES.load(Ordering::SeqCst) < FIXED_PIN_TRIES => p,
        _ => 100_000 + crate::rng::random_u32() % 900_000,
    }
}
static MESH_OPEN: AtomicBool = AtomicBool::new(false);
/// PIN chosen by the owner; 0 = a new random one for every pairing.
static FIXED_PIN: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
/// PIN for the pairing in progress or about to start; 0 = pick a new one.
static PAIRING_PIN: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
/// The RNode personality's static random address was accepted by the stack.
static RND_ADDR_OK: AtomicBool = AtomicBool::new(false);

// Characteristic value handles, filled in by the NimBLE stack during service
// registration (via the val_handle out-pointers in the characteristic defs).
static mut NUS_TX_VAL_HANDLE: u16 = 0;
static mut NUS_RX_VAL_HANDLE: u16 = 0;
static mut MESH_TO_RADIO_VAL_HANDLE: u16 = 0;
static mut MESH_FROM_RADIO_VAL_HANDLE: u16 = 0;
static mut MESH_FROM_NUM_VAL_HANDLE: u16 = 0;

fn nus_tx_handle() -> u16 {
    unsafe { core::ptr::addr_of!(NUS_TX_VAL_HANDLE).read_volatile() }
}
fn mesh_from_radio_handle() -> u16 {
    unsafe { core::ptr::addr_of!(MESH_FROM_RADIO_VAL_HANDLE).read_volatile() }
}
fn mesh_from_num_handle() -> u16 {
    unsafe { core::ptr::addr_of!(MESH_FROM_NUM_VAL_HANDLE).read_volatile() }
}

struct BleState {
    connections: [Option<BleConnection>; MAX_CONNECTIONS],
    /// Names of the two identities: Igigi, RNode.
    names: [heapless::String<32>; 2],
    /// FromRadio frames waiting for each connected app, same slots as
    /// `connections`. Every app gets its own copy of what it should see.
    phones: [PhoneQueue; MAX_CONNECTIONS],
}

impl BleState {
    fn new(name: &str) -> Self {
        let n: heapless::String<32> = name.try_into().unwrap_or_default();
        Self {
            connections: [None, None, None],
            names: [n.clone(), n],
            phones: core::array::from_fn(|_| PhoneQueue::new()),
        }
    }

    fn find_connection(&mut self, handle: u16) -> Option<&mut BleConnection> {
        self.connections
            .iter_mut()
            .flatten()
            .find(|c| c.handle == handle)
    }

    fn add_connection(&mut self, handle: u16) {
        for (i, slot) in self.connections.iter_mut().enumerate() {
            if slot.is_none() {
                self.phones[i].clear();
                *slot = Some(BleConnection::new(handle));
                CONNECTION_COUNT.fetch_add(1, Ordering::SeqCst);
                return;
            }
        }
    }

    fn remove_connection(&mut self, handle: u16) {
        for slot in &mut self.connections {
            if slot.as_ref().is_some_and(|c| c.handle == handle) {
                *slot = None;
                CONNECTION_COUNT.fetch_sub(1, Ordering::SeqCst);
                return;
            }
        }
    }

    fn phone(&mut self, handle: u16) -> Option<&mut PhoneQueue> {
        let i = self.connections.iter().position(|c| c.as_ref().is_some_and(|c| c.handle == handle))?;
        self.phones.get_mut(i)
    }

    fn has_meshtastic_client(&self) -> bool {
        self.connections
            .iter()
            .flatten()
            .any(|c| c.service == ServiceType::Meshtastic && c.allows(ServiceType::Meshtastic))
    }
}

pub struct BleManager {
    initialized: bool,
}

impl BleManager {
    pub const fn new() -> Self {
        Self { initialized: false }
    }

    pub fn init(&mut self, device_name: &str) -> Result<(), BleError> {
        if self.initialized {
            return Err(BleError::AlreadyInitialized);
        }
        critical_section::with(|cs| {
            BLE_STATE.borrow(cs).replace(Some(BleState::new(device_name)));
        });
        #[cfg(target_arch = "xtensa")]
        unsafe {
            self.init_nimble(device_name)?;
        }
        self.initialized = true;
        Ok(())
    }

    #[cfg(target_arch = "xtensa")]
    unsafe fn init_nimble(&self, device_name: &str) -> Result<(), BleError> {
        use esp_idf_sys::*;

        ::log::info!("[BLE] nimble_port_init...");
        let rc = nimble_port_init();
        if rc != 0 {
            return Err(BleError::StackError(rc));
        }

        ble_hs_cfg.sync_cb = Some(on_sync);
        ble_hs_cfg.reset_cb = Some(on_reset);
        // Bonds are kept in flash (CONFIG_BT_NIMBLE_NVS_PERSIST).
        ble_hs_cfg.store_status_cb = Some(ble_store_util_status_rr);
        nimble_glue::apply_security();

        // Standard GAP + GATT services (device name, appearance, service-changed).
        ::log::info!("[BLE] gap/gatt svc init...");
        ble_svc_gap_init();
        ble_svc_gatt_init();

        ::log::info!("[BLE] registering Igigi services...");
        register_services()?;
        nimble_glue::store_init();

        let mut name_buf = [0u8; 32];
        let len = device_name.as_bytes().len().min(31);
        name_buf[..len].copy_from_slice(&device_name.as_bytes()[..len]);
        let rc = ble_svc_gap_device_name_set(name_buf.as_ptr() as *const core::ffi::c_char);
        if rc != 0 {
            ::log::warn!("[BLE] device name set failed: {}", rc);
        }

        ::log::info!("[BLE] starting host task...");
        nimble_port_freertos_init(Some(nimble_host_task));
        ::log::info!("[BLE] host task started");
        Ok(())
    }

    pub fn is_synced(&self) -> bool {
        SYNCED.load(Ordering::SeqCst)
    }

    /// To Reticulum apps the board must look like an RNode: name "RNode XXXX",
    /// the Nordic UART service in the advertisement itself, and PIN pairing
    /// with bonding. That identity has its own address, so a phone keeps
    /// "RNode XXXX" and "Igigi XXXX" apart.
    pub fn set_names(&mut self, igigi: &str, rnode: &str) {
        critical_section::with(|cs| {
            if let Some(s) = BLE_STATE.borrow(cs).borrow_mut().as_mut() {
                s.names = [igigi.try_into().unwrap_or_default(), rnode.try_into().unwrap_or_default()];
            }
        });
    }

    /// Follow the mode: its identity is advertised next.
    pub fn set_profile(&mut self, rnode: bool) {
        if !self.initialized {
            return;
        }
        RNODE_PROFILE.store(rnode, Ordering::SeqCst);
        if self.is_advertising() {
            let _ = self.stop_advertising();
        }
        ADV_RNODE.store(rnode, Ordering::SeqCst);
        ::log::info!("[BLE] identity of this mode: {}", if rnode { "RNode" } else { "Igigi" });
    }

    /// Let the two identities take turns. The main loop restarts advertising.
    pub fn service_advertising(&mut self, now: u32) {
        if self.is_advertising() && now.wrapping_sub(ADV_SINCE.load(Ordering::SeqCst)) >= ADV_TURN_MS {
            let _ = self.stop_advertising();
            ADV_RNODE.fetch_xor(true, Ordering::SeqCst);
        }
    }

    pub fn is_rnode_profile(&self) -> bool {
        RNODE_PROFILE.load(Ordering::SeqCst)
    }

    /// Open a pairing: choose the PIN the next phone must enter.
    pub fn begin_pairing(&self) -> u32 {
        PIN_TRIES.store(0, Ordering::SeqCst);
        let pin = choose_pin();
        PAIRING_PIN.store(pin, Ordering::SeqCst);
        pin
    }

    /// `fixed_pin` 0 = random. `mesh_open` lets Meshtastic apps in without.
    pub fn set_pin_policy(&self, fixed_pin: u32, mesh_open: bool) {
        if FIXED_PIN.swap(fixed_pin, Ordering::SeqCst) != fixed_pin {
            PAIRING_PIN.store(0, Ordering::SeqCst);
            PIN_TRIES.store(0, Ordering::SeqCst);
        }
        MESH_OPEN.store(mesh_open, Ordering::SeqCst);
    }

    /// Ask newly connected devices to pair, and drop those that do not, so
    /// strangers cannot occupy the few connections there are. A device that
    /// is already paired just switches encryption on.
    pub fn service_security(&self, now: u32) {
        let (mut ask, mut drop): (Vec<u16, MAX_CONNECTIONS>, Vec<u16, MAX_CONNECTIONS>) = (Vec::new(), Vec::new());
        critical_section::with(|cs| {
            if let Some(state) = BLE_STATE.borrow(cs).borrow_mut().as_mut() {
                // Keep a way in for paired devices: all taken means the
                // oldest unpaired one leaves, those typing a PIN last.
                if state.connections.iter().all(|c| c.is_some()) {
                    let out = state
                        .connections
                        .iter_mut()
                        .flatten()
                        .filter(|c| !c.trusted && !c.allows(c.service))
                        .filter(|c| c.since_ms.is_some_and(|t| now.wrapping_sub(t) > FULL_LIMIT_MS))
                        .max_by_key(|c| (!c.pin_shown, now.wrapping_sub(c.since_ms.unwrap_or(now))));
                    if let Some(c) = out {
                        let _ = drop.push(c.handle);
                        c.since_ms = Some(now);
                    }
                }
                for c in state.connections.iter_mut().flatten() {
                    let age = now.wrapping_sub(*c.since_ms.get_or_insert(now));
                    if c.trusted || c.allows(c.service) {
                        continue;
                    }
                    if age > if c.pin_shown { PIN_LIMIT_MS } else { UNPAIRED_LIMIT_MS } {
                        let _ = drop.push(c.handle);
                        c.since_ms = Some(now);
                    } else if !c.asked && age > ASK_PAIRING_MS {
                        // Not at once: a phone that is pairing already
                        // should not be interrupted.
                        c.asked = true;
                        let _ = ask.push(c.handle);
                    }
                }
            }
        });
        for h in ask {
            #[cfg(target_arch = "xtensa")]
            unsafe {
                let rc = esp_idf_sys::ble_gap_security_initiate(h);
                ::log::info!("[BLE] asking for pairing (handle {}, rc {})", h, rc);
            }
            #[cfg(not(target_arch = "xtensa"))]
            let _ = h;
        }
        for h in drop {
            ::log::info!("[BLE] not paired in time: disconnecting (handle {})", h);
            let _ = self.disconnect(h);
        }
    }

    fn disconnect_all(&self) {
        let mut all: Vec<u16, MAX_CONNECTIONS> = Vec::new();
        critical_section::with(|cs| {
            if let Some(state) = BLE_STATE.borrow(cs).borrow().as_ref() {
                all.extend(state.connections.iter().flatten().map(|c| c.handle));
            }
        });
        for h in all {
            let _ = self.disconnect(h);
        }
    }

    /// Forget every bonded phone or computer, and end their connections.
    pub fn unpair_all(&self) -> bool {
        #[cfg(target_arch = "xtensa")]
        unsafe {
            let ok = esp_idf_sys::ble_store_clear() == 0;
            self.disconnect_all();
            return ok;
        }
        #[cfg(not(target_arch = "xtensa"))]
        false
    }

    /// Number of bonded devices.
    pub fn bond_count(&self) -> u32 {
        #[cfg(target_arch = "xtensa")]
        unsafe {
            let mut n: core::ffi::c_int = 0;
            if esp_idf_sys::ble_store_util_count(
                esp_idf_sys::BLE_STORE_OBJ_TYPE_OUR_SEC as core::ffi::c_int,
                &mut n,
            ) == 0
            {
                return n.max(0) as u32;
            }
        }
        0
    }

    /// Next connection/pairing event.
    pub fn poll_control_event(&self) -> Option<BleEvent> {
        critical_section::with(|cs| EVENT_QUEUE.borrow(cs).borrow_mut().pop_front())
    }

    /// Send a byte stream (Reticulum KISS) to one NUS client, waiting out
    /// momentary buffer shortages so no part of a frame is lost.
    pub fn nus_send_stream(&self, conn_handle: u16, data: &[u8]) -> usize {
        let Some(max_payload) = self.nus_max_payload(conn_handle) else {
            return 0;
        };
        let handle = nus_tx_handle();
        for chunk in data.chunks(max_payload.max(20)) {
            if notify_patient(conn_handle, handle, chunk).is_err() {
                return 0;
            }
        }
        data.len()
    }

    pub fn start_advertising(&mut self) -> Result<(), BleError> {
        if !self.initialized {
            return Err(BleError::NotInitialized);
        }
        if !SYNCED.load(Ordering::SeqCst) {
            return Err(BleError::NotSynced);
        }
        #[cfg(target_arch = "xtensa")]
        unsafe {
            use esp_idf_sys::*;

            let (adv_data, scan_rsp) = critical_section::with(|cs| {
                let state = BLE_STATE.borrow(cs).borrow();
                let rnode = ADV_RNODE.load(Ordering::SeqCst);
                let name = state.as_ref().map(|s| s.names[rnode as usize].clone()).unwrap_or_default();
                if rnode {
                    (build_rnode_adv_data(), build_rnode_scan_rsp(&name))
                } else {
                    (build_adv_data(&name), build_scan_rsp(&name))
                }
            });

            let rc = ble_gap_adv_set_data(adv_data.as_ptr(), adv_data.len() as i32);
            if rc != 0 {
                return Err(BleError::StackError(rc));
            }
            let rc = ble_gap_adv_rsp_set_data(scan_rsp.as_ptr(), scan_rsp.len() as i32);
            if rc != 0 {
                return Err(BleError::StackError(rc));
            }

            let mut adv_params: ble_gap_adv_params = core::mem::zeroed();
            adv_params.conn_mode = BLE_GAP_CONN_MODE_UND as u8;
            adv_params.disc_mode = BLE_GAP_DISC_MODE_GEN as u8;
            adv_params.itvl_min = 160; // 100ms
            adv_params.itvl_max = 320; // 200ms
            adv_params.channel_map = 0x07;

            let own_addr = if ADV_RNODE.load(Ordering::SeqCst) && RND_ADDR_OK.load(Ordering::SeqCst) {
                BLE_OWN_ADDR_RANDOM as u8
            } else {
                BLE_OWN_ADDR_PUBLIC as u8
            };
            let rc = ble_gap_adv_start(
                own_addr,
                core::ptr::null(),
                i32::MAX, // BLE_HS_FOREVER
                &adv_params,
                Some(gap_event_callback),
                core::ptr::null_mut(),
            );
            if rc != 0 && rc != 2 {
                // 2 == BLE_HS_EALREADY
                return Err(BleError::StackError(rc));
            }
        }
        #[cfg(target_arch = "xtensa")]
        ADV_SINCE.store(unsafe { esp_idf_sys::xTaskGetTickCount() }, Ordering::SeqCst);
        ADVERTISING.store(true, Ordering::SeqCst);
        Ok(())
    }

    pub fn stop_advertising(&mut self) -> Result<(), BleError> {
        if !self.initialized {
            return Err(BleError::NotInitialized);
        }
        #[cfg(target_arch = "xtensa")]
        unsafe {
            let rc = esp_idf_sys::ble_gap_adv_stop();
            if rc != 0 && rc != 2 {
                return Err(BleError::StackError(rc));
            }
        }
        ADVERTISING.store(false, Ordering::SeqCst);
        Ok(())
    }

    pub fn is_advertising(&self) -> bool {
        ADVERTISING.load(Ordering::SeqCst)
    }

    pub fn connection_count(&self) -> u16 {
        CONNECTION_COUNT.load(Ordering::SeqCst)
    }

    /// Connections of apps that are allowed in and have used a service.
    /// Strangers do not count.
    pub fn client_count(&self) -> u16 {
        critical_section::with(|cs| {
            BLE_STATE.borrow(cs).borrow().as_ref().map_or(0, |s| {
                s.connections
                    .iter()
                    .flatten()
                    .filter(|c| c.service != ServiceType::Unknown && c.allows(c.service))
                    .count() as u16
            })
        })
    }

    pub fn has_meshtastic_client(&self) -> bool {
        if !self.initialized {
            return false;
        }
        critical_section::with(|cs| {
            BLE_STATE
                .borrow(cs)
                .borrow()
                .as_ref()
                .is_some_and(|s| s.has_meshtastic_client())
        })
    }

    /// Send `data` to every subscribed NUS client, chunked to each connection's MTU.
    pub fn nus_broadcast(&self, data: &[u8]) -> usize {
        if !self.initialized {
            return 0;
        }
        // Snapshot targets inside the critical section, notify outside it: the
        // NimBLE calls may block and must not run with interrupts disabled.
        let mut targets: Vec<(u16, usize), MAX_CONNECTIONS> = Vec::new();
        critical_section::with(|cs| {
            if let Some(state) = BLE_STATE.borrow(cs).borrow().as_ref() {
                for conn in state.connections.iter().flatten() {
                    if conn.service == ServiceType::Nus && conn.nus_tx_notify && conn.trusted {
                        let _ = targets.push((conn.handle, conn.max_payload()));
                    }
                }
            }
        });
        let handle = nus_tx_handle();
        let mut sent = 0;
        for (conn_handle, max_payload) in targets {
            let chunk_size = max_payload.max(20);
            let mut ok = true;
            for chunk in data.chunks(chunk_size) {
                if notify_patient(conn_handle, handle, chunk).is_err() {
                    ok = false;
                    break;
                }
            }
            if ok {
                sent += 1;
            }
        }
        sent
    }

    /// Send `data` to one NUS client, chunked to its MTU. Used for framed
    /// protocols (MeshCore companion) where a specific connection is the target.
    pub fn nus_send(&self, conn_handle: u16, data: &[u8]) -> usize {
        if !self.initialized {
            return 0;
        }
        let max_payload = critical_section::with(|cs| {
            BLE_STATE.borrow(cs).borrow().as_ref().and_then(|state| {
                state
                    .connections
                    .iter()
                    .flatten()
                    .find(|c| c.handle == conn_handle && c.nus_tx_notify && c.trusted)
                    .map(|c| c.max_payload())
            })
        });
        let Some(max_payload) = max_payload else {
            return 0;
        };
        let handle = nus_tx_handle();
        let chunk_size = max_payload.max(20);
        for chunk in data.chunks(chunk_size) {
            if notify(conn_handle, handle, chunk).is_err() {
                return 0;
            }
        }
        data.len()
    }

    /// Largest notification payload for a subscribed NUS client, or None
    /// when that connection is gone / not subscribed.
    pub fn nus_max_payload(&self, conn_handle: u16) -> Option<usize> {
        critical_section::with(|cs| {
            BLE_STATE.borrow(cs).borrow().as_ref().and_then(|state| {
                state
                    .connections
                    .iter()
                    .flatten()
                    .find(|c| c.handle == conn_handle && c.nus_tx_notify && c.trusted)
                    .map(|c| c.max_payload())
            })
        })
    }

    pub fn is_connected(&self, conn_handle: u16) -> bool {
        critical_section::with(|cs| {
            BLE_STATE
                .borrow(cs)
                .borrow()
                .as_ref()
                .map(|state| state.connections.iter().flatten().any(|c| c.handle == conn_handle))
                .unwrap_or(false)
        })
    }

    /// Send one whole frame as a single notification (MeshCore companion
    /// framing is one frame per notification). Returns false if it could not
    /// be sent right now.
    pub fn nus_send_frame(&self, conn_handle: u16, data: &[u8]) -> bool {
        if !self.initialized {
            return false;
        }
        notify(conn_handle, nus_tx_handle(), data).is_ok()
    }

    /// Queue a Meshtastic fromRadio payload for BLE clients (delivered via read
    /// of the fromRadio characteristic after a fromNum notification).
    fn with_phone<R>(&self, conn_handle: u16, f: impl FnOnce(&mut PhoneQueue) -> R) -> Option<R> {
        if !self.initialized {
            return None;
        }
        critical_section::with(|cs| {
            let mut st = BLE_STATE.borrow(cs).borrow_mut();
            st.as_mut().and_then(|s| s.phone(conn_handle)).map(f)
        })
    }

    /// Connections with a Meshtastic app on them.
    pub fn meshtastic_clients(&self) -> Vec<u16, MAX_CONNECTIONS> {
        let mut out = Vec::new();
        if self.initialized {
            critical_section::with(|cs| {
                if let Some(s) = BLE_STATE.borrow(cs).borrow().as_ref() {
                    for c in s.connections.iter().flatten() {
                        if c.service == ServiceType::Meshtastic && c.allows(ServiceType::Meshtastic) {
                            let _ = out.push(c.handle);
                        }
                    }
                }
            });
        }
        out
    }

    /// A reply (setup, queue status, ...) for the app that asked, only.
    pub fn send_reply(&self, conn_handle: u16, data: &[u8], counter: u32) {
        let frame: Arc<[u8]> = Arc::from(data);
        // Allocation and freeing stay outside the critical section.
        let evicted = self.with_phone(conn_handle, |q| q.push_reply(frame));
        drop(evicted);
        self.wake_phone(conn_handle, counter);
    }

    /// Something from the mesh, for every attached app.
    pub fn send_packet_to_all(&self, data: &[u8], counter: u32) {
        let frame: Arc<[u8]> = Arc::from(data);
        for conn in self.meshtastic_clients() {
            let copy = frame.clone();
            let evicted = self.with_phone(conn, |q| q.push_packet(copy));
            drop(evicted);
            self.wake_phone(conn, counter);
        }
    }

    /// The app (re)starts its setup: replies left from an earlier one go,
    /// and mesh packets wait until the setup is complete.
    pub fn begin_setup(&self, conn_handle: u16) {
        while let Some(Some(old)) = self.with_phone(conn_handle, |q| q.begin_setup()) {
            drop(old);
        }
    }

    pub fn end_setup(&self, conn_handle: u16, counter: u32) {
        let _ = self.with_phone(conn_handle, |q| q.end_setup());
        self.wake_phone(conn_handle, counter);
    }

    /// Room for more setup frames for this app?
    pub fn phone_has_room(&self, conn_handle: u16) -> bool {
        self.with_phone(conn_handle, |q| q.has_room()).unwrap_or(false)
    }

    /// Apps read only after a wake-up. One that could not be sent, or that
    /// the app missed, would leave its frames lying here: wake it again.
    pub fn nudge_phones(&self, now_ms: u32, counter: u32) {
        for conn in self.meshtastic_clients() {
            if self.with_phone(conn, |q| q.needs_nudge(now_ms)).unwrap_or(false) {
                self.wake_phone(conn, counter);
            }
        }
    }

    fn wake_phone(&self, conn_handle: u16, counter: u32) {
        let subscribed = self.initialized
            && critical_section::with(|cs| {
                BLE_STATE
                    .borrow(cs)
                    .borrow_mut()
                    .as_mut()
                    .and_then(|s| s.find_connection(conn_handle))
                    .is_some_and(|c| c.mesh_from_num_notify && c.allows(ServiceType::Meshtastic))
            });
        if subscribed && notify(conn_handle, mesh_from_num_handle(), &counter.to_le_bytes()).is_err() {
            let _ = self.with_phone(conn_handle, |q| q.wake_failed());
        }
    }

    /// The next piece of data an app wrote.
    pub fn read_with_service(&self) -> Option<BleDataPacket> {
        let (conn_handle, service, data) = {
            let mut q = RX_DATA.lock().ok()?;
            let d = q.0.pop_front()?;
            q.1 -= d.2.len();
            d
        };
        Some(BleDataPacket { conn_handle, service, data: Vec::from_slice(&data).ok()? })
    }

    pub fn disconnect(&self, conn_handle: u16) -> Result<(), BleError> {
        if !self.initialized {
            return Err(BleError::NotInitialized);
        }
        #[cfg(target_arch = "xtensa")]
        unsafe {
            const BLE_ERR_REM_USER_CONN_TERM: u8 = 0x13;
            let rc = esp_idf_sys::ble_gap_terminate(conn_handle, BLE_ERR_REM_USER_CONN_TERM);
            if rc != 0 {
                return Err(BleError::StackError(rc));
            }
        }
        Ok(())
    }
}

impl Default for BleManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Send a notification on a characteristic. Must NOT be called from within a
/// critical section.
fn notify(conn_handle: u16, chr_val_handle: u16, data: &[u8]) -> Result<(), BleError> {
    if chr_val_handle == 0 {
        return Err(BleError::InvalidHandle);
    }
    #[cfg(target_arch = "xtensa")]
    unsafe {
        use esp_idf_sys::*;
        let om = ble_hs_mbuf_from_flat(data.as_ptr() as *const core::ffi::c_void, data.len() as u16);
        if om.is_null() {
            return Err(BleError::QueueFull);
        }
        let rc = ble_gatts_notify_custom(conn_handle, chr_val_handle, om);
        if rc != 0 {
            return Err(BleError::StackError(rc));
        }
    }
    #[cfg(not(target_arch = "xtensa"))]
    let _ = (conn_handle, data);
    Ok(())
}

/// Like `notify`, but a full transmit buffer is waited out (up to 400 ms)
/// instead of dropping the chunk: a byte stream must arrive whole.
fn notify_patient(conn_handle: u16, chr_val_handle: u16, data: &[u8]) -> Result<(), BleError> {
    let mut tries = 0;
    loop {
        match notify(conn_handle, chr_val_handle, data) {
            Ok(()) => return Ok(()),
            // 7 = BLE_HS_ENOTCONN: the client is gone.
            Err(BleError::StackError(7)) => return Err(BleError::NotConnected),
            Err(e) => {
                tries += 1;
                if tries > 40 {
                    return Err(e);
                }
                #[cfg(target_arch = "xtensa")]
                unsafe {
                    esp_idf_sys::vTaskDelay(10);
                }
            }
        }
    }
}

// ============================ NimBLE glue (device only) ============================

#[cfg(target_arch = "xtensa")]
mod nimble_glue {
    use super::*;
    use core::mem::MaybeUninit;
    use esp_idf_sys::*;

    const fn uuid128(value: [u8; 16]) -> ble_uuid128_t {
        ble_uuid128_t {
            u: ble_uuid_t {
                type_: BLE_UUID_TYPE_128 as u8,
            },
            value,
        }
    }

    static NUS_SVC_UUID: ble_uuid128_t = uuid128(nus::SERVICE);
    static NUS_RX_UUID: ble_uuid128_t = uuid128(nus::RX);
    static NUS_TX_UUID: ble_uuid128_t = uuid128(nus::TX);
    static MESH_SVC_UUID: ble_uuid128_t = uuid128(meshtastic::SERVICE);
    static MESH_TO_RADIO_UUID: ble_uuid128_t = uuid128(meshtastic::TO_RADIO);
    static MESH_FROM_RADIO_UUID: ble_uuid128_t = uuid128(meshtastic::FROM_RADIO);
    static MESH_FROM_NUM_UUID: ble_uuid128_t = uuid128(meshtastic::FROM_NUM);

    // NimBLE keeps pointers to these tables for the lifetime of the stack, so they
    // must live in statics. They contain raw pointers (val_handle out-params), so
    // they are built at runtime inside register_services().
    static mut NUS_CHRS: MaybeUninit<[ble_gatt_chr_def; 3]> = MaybeUninit::uninit();
    static mut MESH_CHRS: MaybeUninit<[ble_gatt_chr_def; 4]> = MaybeUninit::uninit();
    static mut SVC_DEFS: MaybeUninit<[ble_gatt_svc_def; 3]> = MaybeUninit::uninit();

    pub unsafe fn register_services() -> Result<(), BleError> {
        let nus_chrs = &mut *core::ptr::addr_of_mut!(NUS_CHRS);
        nus_chrs.write([
            ble_gatt_chr_def {
                uuid: &NUS_RX_UUID.u,
                access_cb: Some(nus_access_cb),
                arg: core::ptr::null_mut(),
                descriptors: core::ptr::null_mut(),
                // As RNode firmware has it: writes are answered, so an app
                // notices a refused one, and nothing works before the link
                // is encrypted -- an app must not think it is ready sooner.
                flags: (BLE_GATT_CHR_F_WRITE | BLE_GATT_CHR_F_WRITE_ENC | BLE_GATT_CHR_F_WRITE_AUTHEN)
                    as ble_gatt_chr_flags,
                min_key_size: 0,
                val_handle: core::ptr::addr_of_mut!(NUS_RX_VAL_HANDLE),
                cpfd: core::ptr::null_mut(),
            },
            ble_gatt_chr_def {
                uuid: &NUS_TX_UUID.u,
                access_cb: Some(nus_access_cb),
                arg: core::ptr::null_mut(),
                descriptors: core::ptr::null_mut(),
                flags: (BLE_GATT_CHR_F_NOTIFY
                    | BLE_GATT_CHR_F_NOTIFY_INDICATE_ENC
                    | BLE_GATT_CHR_F_NOTIFY_INDICATE_AUTHEN) as ble_gatt_chr_flags,
                min_key_size: 0,
                val_handle: core::ptr::addr_of_mut!(NUS_TX_VAL_HANDLE),
                cpfd: core::ptr::null_mut(),
            },
            core::mem::zeroed(), // terminator
        ]);

        let mesh_chrs = &mut *core::ptr::addr_of_mut!(MESH_CHRS);
        mesh_chrs.write([
            ble_gatt_chr_def {
                uuid: &MESH_TO_RADIO_UUID.u,
                access_cb: Some(mesh_to_radio_cb),
                arg: core::ptr::null_mut(),
                descriptors: core::ptr::null_mut(),
                flags: (BLE_GATT_CHR_F_WRITE | BLE_GATT_CHR_F_WRITE_NO_RSP) as ble_gatt_chr_flags,
                min_key_size: 0,
                val_handle: core::ptr::addr_of_mut!(MESH_TO_RADIO_VAL_HANDLE),
                cpfd: core::ptr::null_mut(),
            },
            ble_gatt_chr_def {
                uuid: &MESH_FROM_RADIO_UUID.u,
                access_cb: Some(mesh_from_radio_cb),
                arg: core::ptr::null_mut(),
                descriptors: core::ptr::null_mut(),
                flags: (BLE_GATT_CHR_F_READ | BLE_GATT_CHR_F_NOTIFY) as ble_gatt_chr_flags,
                min_key_size: 0,
                val_handle: core::ptr::addr_of_mut!(MESH_FROM_RADIO_VAL_HANDLE),
                cpfd: core::ptr::null_mut(),
            },
            ble_gatt_chr_def {
                uuid: &MESH_FROM_NUM_UUID.u,
                access_cb: Some(mesh_from_num_cb),
                arg: core::ptr::null_mut(),
                descriptors: core::ptr::null_mut(),
                flags: (BLE_GATT_CHR_F_READ | BLE_GATT_CHR_F_NOTIFY) as ble_gatt_chr_flags,
                min_key_size: 0,
                val_handle: core::ptr::addr_of_mut!(MESH_FROM_NUM_VAL_HANDLE),
                cpfd: core::ptr::null_mut(),
            },
            core::mem::zeroed(), // terminator
        ]);

        let svcs = &mut *core::ptr::addr_of_mut!(SVC_DEFS);
        svcs.write([
            ble_gatt_svc_def {
                type_: BLE_GATT_SVC_TYPE_PRIMARY as u8,
                uuid: &NUS_SVC_UUID.u,
                includes: core::ptr::null_mut(),
                characteristics: nus_chrs.as_ptr() as *const ble_gatt_chr_def,
            },
            ble_gatt_svc_def {
                type_: BLE_GATT_SVC_TYPE_PRIMARY as u8,
                uuid: &MESH_SVC_UUID.u,
                includes: core::ptr::null_mut(),
                characteristics: mesh_chrs.as_ptr() as *const ble_gatt_chr_def,
            },
            core::mem::zeroed(), // terminator
        ]);

        let defs = svcs.as_ptr() as *const ble_gatt_svc_def;
        let rc = ble_gatts_count_cfg(defs);
        if rc != 0 {
            return Err(BleError::StackError(rc));
        }
        let rc = ble_gatts_add_svcs(defs);
        if rc != 0 {
            return Err(BleError::StackError(rc));
        }
        Ok(())
    }

    pub unsafe extern "C" fn nimble_host_task(_arg: *mut core::ffi::c_void) {
        nimble_port_run();
        nimble_port_freertos_deinit();
    }

    extern "C" {
        fn ble_store_config_init();
        // In no public header.
        fn ble_gap_preempt();
        fn ble_gap_preempt_done();
        fn ble_hs_pvcy_remove_entry(addr_type: u8, addr: *const u8) -> core::ffi::c_int;
    }

    // The conversion depends on this layout.
    const _: () = {
        assert!(core::mem::size_of::<ble_store_value_sec>() == crate::bonds::RECORD);
        assert!(core::mem::offset_of!(ble_store_value_sec, bond_count) == 8);
        assert!(core::mem::offset_of!(ble_store_value_sec, key_size) == 10);
        assert!(core::mem::offset_of!(ble_store_value_sec, ediv) == 12);
        assert!(core::mem::offset_of!(ble_store_value_sec, rand_num) == 16);
    };

    /// Rewrite pairings saved by Igigi up to v1.7.1, see `bonds.rs`. Each
    /// one is replaced in a single step, so a power cut does no harm.
    unsafe fn convert_old_pairings() {
        let mut h: nvs_handle_t = 0;
        if nvs_open(c"nimble_bond".as_ptr(), nvs_open_mode_t_NVS_READWRITE, &mut h) != ESP_OK {
            return;
        }
        let mut done = 0;
        for kind in ["our_sec", "peer_sec"] {
            for i in 1..=CONFIG_BT_NIMBLE_MAX_BONDS as u16 {
                let mut key: heapless::String<16> = heapless::String::new();
                let _ = core::fmt::write(&mut key, format_args!("{}_{}\0", kind, i));
                let mut rec = [0u8; crate::bonds::RECORD];
                let mut len = rec.len();
                if nvs_get_blob(h, key.as_ptr().cast(), rec.as_mut_ptr().cast(), &mut len) != ESP_OK
                    || len != rec.len()
                    || !crate::bonds::convert(&mut rec, i)
                {
                    continue;
                }
                let rc = nvs_set_blob(h, key.as_ptr().cast(), rec.as_ptr().cast(), rec.len());
                if rc == ESP_OK {
                    done += 1;
                } else {
                    ::log::error!("[BLE] could not convert a saved pairing ({})", rc);
                }
            }
        }
        // See store_write: these are not kept any more.
        for i in 1..=CONFIG_BT_NIMBLE_MAX_BONDS {
            let mut key: heapless::String<16> = heapless::String::new();
            let _ = core::fmt::write(&mut key, format_args!("rpa_rec_{}\0", i));
            if nvs_erase_key(h, key.as_ptr().cast()) == ESP_OK {
                let _ = nvs_commit(h);
            }
        }
        if done > 0 {
            let rc = nvs_commit(h);
            ::log::info!("[BLE] converted {} saved pairing keys (rc {})", done, rc);
        }
        nvs_close(h);
    }

    pub unsafe fn store_init() {
        convert_old_pairings();
        ble_store_config_init();
        let cfg = &mut *core::ptr::addr_of_mut!(ble_hs_cfg);
        STORE_READ = cfg.store_read_cb;
        STORE_WRITE = cfg.store_write_cb;
        STORE_DELETE = cfg.store_delete_cb;
        cfg.store_read_cb = Some(store_read);
        cfg.store_write_cb = Some(store_write);
        cfg.store_delete_cb = Some(store_delete);
    }

    // A phone sees "RNode XXXX" and "Igigi XXXX" as two devices and pairs
    // with each, but NimBLE keeps one set of keys per phone, so the second
    // pairing would break the first. Keys made as "Igigi" are therefore
    // stored under a marked address type. Unmarked ones belong to the RNode,
    // which is what all pairings made before v1.7.1 are.
    static mut STORE_READ: ble_store_read_fn = None;
    static mut STORE_WRITE: ble_store_write_fn = None;
    static mut STORE_DELETE: ble_store_delete_fn = None;
    const IGIGI_KEYS: u8 = 0x80;
    /// Deleting must not fall through to the other identity's keys.
    static THIS_IDENTITY_ONLY: AtomicBool = AtomicBool::new(false);

    fn is_keys(obj_type: core::ffi::c_int) -> bool {
        obj_type as u32 == BLE_STORE_OBJ_TYPE_OUR_SEC || obj_type as u32 == BLE_STORE_OBJ_TYPE_PEER_SEC
    }

    /// Mark to use whatever the connections say; 0xFF = none.
    static FORCED_MARK: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(0xFF);

    fn mark_of(rnode: bool) -> u8 {
        if rnode { 0 } else { IGIGI_KEYS }
    }

    /// The identity a device connected to.
    pub unsafe fn is_rnode(conn_handle: u16) -> bool {
        let mut d: ble_gap_conn_desc = core::mem::zeroed();
        if RND_ADDR_OK.load(Ordering::SeqCst) && ble_gap_conn_find(conn_handle, &mut d) == 0 {
            return d.our_id_addr.type_ as u32 == BLE_ADDR_RANDOM;
        }
        RNODE_PROFILE.load(Ordering::SeqCst)
    }

    /// Whose keys NimBLE wants: it only names the device. One phone can be
    /// connected to both identities, so take the connection that is pairing,
    /// or else the newest one that is not encrypted yet.
    unsafe fn mark_for(peer: &ble_addr_t) -> u8 {
        let forced = FORCED_MARK.load(Ordering::SeqCst);
        if forced != 0xFF {
            return forced;
        }
        let mut d: ble_gap_conn_desc = core::mem::zeroed();
        let mut handles: Vec<u16, { MAX_CONNECTIONS + 2 }> = Vec::new();
        let _ = handles.push(PAIRING_CONN.load(Ordering::SeqCst));
        // Finds the newest, also before its connect event.
        if ble_gap_conn_find_by_addr(peer, &mut d) == 0 {
            let _ = handles.push(d.conn_handle);
        }
        critical_section::with(|cs| {
            if let Some(s) = BLE_STATE.borrow(cs).borrow().as_ref() {
                handles.extend(s.connections.iter().flatten().map(|c| c.handle));
            }
        });
        let mut other = None;
        for (i, &h) in handles.iter().enumerate() {
            if h == 0xFFFF || ble_gap_conn_find(h, &mut d) != 0 || d.peer_id_addr.val != peer.val {
                continue;
            }
            if i == 0 || d.sec_state.encrypted() == 0 {
                return mark_of(is_rnode(h));
            }
            other = other.or(Some(h));
        }
        mark_of(other.map_or(RNODE_PROFILE.load(Ordering::SeqCst), |h| is_rnode(h)))
    }

    unsafe extern "C" fn store_read(
        obj_type: core::ffi::c_int,
        key: *const ble_store_key,
        value: *mut ble_store_value,
    ) -> core::ffi::c_int {
        let Some(read) = STORE_READ else { return BLE_HS_ENOTSUP as core::ffi::c_int };
        if !is_keys(obj_type) {
            return read(obj_type, key, value);
        }
        let mut k = *key;
        // An empty address means "any": counting and listing see all keys.
        let a = k.sec.peer_addr;
        let named = a.type_ != 0 || a.val != [0; 6];
        if named {
            k.sec.peer_addr.type_ |= mark_for(&a);
        }
        let rc = read(obj_type, &k, value);
        if named && rc != 0 {
            ::log::info!(
                "[BLE] no {} key for {:02x}/..{:02x}{:02x} (rc {})",
                if k.sec.peer_addr.type_ & IGIGI_KEYS != 0 { "Igigi" } else { "RNode" },
                a.type_, a.val[1], a.val[0], rc
            );
        }
        if rc == 0 {
            (*value).sec.peer_addr.type_ &= !IGIGI_KEYS;
        }
        rc
    }

    unsafe extern "C" fn store_write(
        obj_type: core::ffi::c_int,
        value: *const ble_store_value,
    ) -> core::ffi::c_int {
        let Some(write) = STORE_WRITE else { return BLE_HS_ENOTSUP as core::ffi::c_int };
        if !is_keys(obj_type) {
            // Subscriptions and addresses are kept for paired devices only.
            let peer = match obj_type as u32 {
                BLE_STORE_OBJ_TYPE_CCCD => (*value).cccd.peer_addr,
                // One per random address a phone ever paired with, and
                // never removed. With the table full NimBLE throws out the
                // oldest paired device -- often the one just paired.
                BLE_STORE_OBJ_TYPE_PEER_ADDR => return 0,
                BLE_STORE_OBJ_TYPE_CSFC => (*value).csfc.peer_addr,
                _ => return write(obj_type, value),
            };
            let mut k: ble_store_key = core::mem::zeroed();
            k.sec.peer_addr = peer;
            let mut found: ble_store_value = core::mem::zeroed();
            if store_read(BLE_STORE_OBJ_TYPE_OUR_SEC as core::ffi::c_int, &k, &mut found) != 0 {
                return 0;
            }
            return write(obj_type, value);
        }
        // Pairing without the PIN gives no access, so it is not remembered
        // either: the oldest real pairing would have to make room for it.
        if (*value).sec.authenticated() == 0 {
            return 0;
        }
        let mut v = *value;
        v.sec.peer_addr.type_ |= mark_for(&v.sec.peer_addr);
        // NimBLE writes to flash only when the number of keys changes. New
        // keys in place of old ones would be gone after a restart.
        if let Some(delete) = STORE_DELETE {
            let mut k: ble_store_key = core::mem::zeroed();
            k.sec.peer_addr = v.sec.peer_addr;
            let _ = delete(obj_type, &k);
            if obj_type as u32 == BLE_STORE_OBJ_TYPE_PEER_SEC && v.sec.irk_present() != 0 {
                forget_old_irk(&v.sec, k, delete);
            }
        }
        write(obj_type, &v)
    }

    /// Android makes a new identity key (IRK) after forgetting its last
    /// device. Only with the current one can the board tell which phone is
    /// behind a changing address, and the controller keeps the first it got.
    unsafe fn forget_old_irk(
        new: &ble_store_value_sec,
        mut k: ble_store_key,
        delete: unsafe extern "C" fn(core::ffi::c_int, *const ble_store_key) -> core::ffi::c_int,
    ) {
        // The same phone paired with the other identity before that: the
        // phone has forgotten it, and its old key would be loaded first
        // after a restart.
        k.sec.peer_addr.type_ ^= IGIGI_KEYS;
        let mut other: ble_store_value = core::mem::zeroed();
        let peer_sec = BLE_STORE_OBJ_TYPE_PEER_SEC as core::ffi::c_int;
        if STORE_READ.is_some_and(|read| read(peer_sec, &k, &mut other) == 0) && other.sec.irk != new.irk {
            let _ = delete(peer_sec, &k);
            let _ = delete(BLE_STORE_OBJ_TYPE_OUR_SEC as core::ffi::c_int, &k);
        }
        // NimBLE adds the new key right after this.
        ble_gap_preempt();
        let _ = ble_hs_pvcy_remove_entry(new.peer_addr.type_ & !IGIGI_KEYS, new.peer_addr.val.as_ptr());
        ble_gap_preempt_done();
    }

    unsafe extern "C" fn store_delete(
        obj_type: core::ffi::c_int,
        key: *const ble_store_key,
    ) -> core::ffi::c_int {
        let Some(delete) = STORE_DELETE else { return BLE_HS_ENOTSUP as core::ffi::c_int };
        if !is_keys(obj_type) {
            return delete(obj_type, key);
        }
        let mut k = *key;
        k.sec.peer_addr.type_ |= mark_for(&k.sec.peer_addr);
        let rc = delete(obj_type, &k);
        if rc != BLE_HS_ENOENT as core::ffi::c_int || THIS_IDENTITY_ONLY.load(Ordering::SeqCst) {
            return rc;
        }
        // Making room, or forgetting everything: the oldest entry may be
        // the other kind.
        k.sec.peer_addr.type_ ^= IGIGI_KEYS;
        delete(obj_type, &k)
    }

    /// The board shows a PIN, the phone types it, and the keys are stored
    /// (LE Secure Connections, MITM protection, bonding), in every mode.
    pub unsafe fn apply_security() {
        let cfg = &mut *core::ptr::addr_of_mut!(ble_hs_cfg);
        cfg.sm_io_cap = BLE_HS_IO_DISPLAY_ONLY as u8;
        cfg.set_sm_bonding(1);
        cfg.set_sm_mitm(1);
        cfg.set_sm_sc(1);
        let keys = (BLE_SM_PAIR_KEY_DIST_ENC | BLE_SM_PAIR_KEY_DIST_ID) as u8;
        cfg.sm_our_key_dist = keys;
        cfg.sm_their_key_dist = keys;
    }

    /// Checks every read and write. Refusing with this error is what makes
    /// a phone show its pairing dialog and then try again.
    const REFUSED: core::ffi::c_int = BLE_ATT_ERR_INSUFFICIENT_AUTHEN as core::ffi::c_int;

    fn admit(conn_handle: u16, service: ServiceType) -> bool {
        critical_section::with(|cs| {
            let mut st = BLE_STATE.borrow(cs).borrow_mut();
            match st.as_mut().and_then(|s| s.find_connection(conn_handle)) {
                Some(c) if c.allows(service) => {
                    c.service = service;
                    true
                }
                _ => false,
            }
        })
    }

    pub unsafe extern "C" fn on_sync() {
        // Static random address for the RNode personality, derived from the
        // public one so it never changes (bonds are tied to it).
        let mut addr = [0u8; 6];
        if ble_hs_id_copy_addr(BLE_ADDR_PUBLIC as u8, addr.as_mut_ptr(), core::ptr::null_mut()) == 0 {
            addr[0] ^= 0x52;
            addr[1] ^= 0x4E;
            addr[5] |= 0xC0;
            if ble_hs_id_set_rnd(addr.as_ptr()) == 0 {
                RND_ADDR_OK.store(true, Ordering::SeqCst);
            } else {
                ::log::warn!("[BLE] static address rejected; RNode personality uses the public one");
            }
        }
        SYNCED.store(true, Ordering::SeqCst);
        ::log::info!("[BLE] Host/controller synced");
    }

    pub unsafe extern "C" fn on_reset(reason: core::ffi::c_int) {
        ::log::warn!("[BLE] NimBLE reset: {}", reason);
        SYNCED.store(false, Ordering::SeqCst);
        ADVERTISING.store(false, Ordering::SeqCst);
        CONNECTION_COUNT.store(0, Ordering::SeqCst);
    }

    unsafe fn mbuf_to_vec(om: *const os_mbuf) -> Vec<u8, RX_BUFFER_SIZE> {
        let mut data: Vec<u8, RX_BUFFER_SIZE> = Vec::new();
        let mut cur = om;
        while !cur.is_null() {
            let m = &*cur;
            if !m.om_data.is_null() && m.om_len > 0 {
                let slice = core::slice::from_raw_parts(m.om_data as *const u8, m.om_len as usize);
                let _ = data.extend_from_slice(slice);
            }
            cur = m.om_next.sle_next;
        }
        data
    }

    fn push_event(event: BleEvent) {
        critical_section::with(|cs| {
            let mut q = EVENT_QUEUE.borrow(cs).borrow_mut();
            if q.is_full() {
                let _ = q.pop_front();
            }
            let _ = q.push_back(event);
        });
    }

    /// Keys set aside while a device that says it is already paired pairs
    /// again: (connection, identity mark, ours, theirs). Host task only.
    static mut OLD_KEYS: Option<(u16, u8, ble_store_value_sec, ble_store_value_sec)> = None;

    unsafe fn restore_old_keys(conn_handle: u16) {
        let old = &mut *core::ptr::addr_of_mut!(OLD_KEYS);
        if old.as_ref().is_some_and(|o| o.0 == conn_handle) {
            if let Some((_, m, ours, theirs)) = old.take() {
                FORCED_MARK.store(m, Ordering::SeqCst);
                let _ = ble_store_write_our_sec(&ours);
                let _ = ble_store_write_peer_sec(&theirs);
                FORCED_MARK.store(0xFF, Ordering::SeqCst);
                ::log::info!("[BLE] pairing failed: the old one stays");
            }
        }
    }

    /// Since ESP-IDF 5.2.8 the connect event waits for the other side's
    /// feature list. It can come after other events of the connection, and
    /// its status is that of the list: Bluetooth 4.0 devices do not know the
    /// question and get an error although they are connected. So take a
    /// connection as such when NimBLE knows it.
    unsafe fn note_connection(conn_handle: u16) {
        if ble_gap_conn_find(conn_handle, core::ptr::null_mut()) != 0 {
            return;
        }
        let new = critical_section::with(|cs| {
            let mut st = BLE_STATE.borrow(cs).borrow_mut();
            let Some(s) = st.as_mut() else { return false };
            let new = s.find_connection(conn_handle).is_none();
            if new {
                s.add_connection(conn_handle);
            }
            new
        });
        if new {
            let rnode = is_rnode(conn_handle);
            // Phones read the name again once connected.
            let name = critical_section::with(|cs| {
                BLE_STATE.borrow(cs).borrow().as_ref().map(|s| s.names[rnode as usize].clone())
            });
            if let Some(n) = name {
                let mut buf = [0u8; 33];
                buf[..n.len()].copy_from_slice(n.as_bytes());
                let _ = ble_svc_gap_device_name_set(buf.as_ptr().cast());
            }
            push_event(BleEvent::Connected { conn_handle });
            let mut d: ble_gap_conn_desc = core::mem::zeroed();
            let _ = ble_gap_conn_find(conn_handle, &mut d);
            let (i, o) = (d.peer_id_addr, d.peer_ota_addr);
            ::log::info!(
                "[BLE] Connected to {} (handle {}, device {:02x}/..{:02x}{:02x}, on air {:02x}/..{:02x}{:02x})",
                if rnode { "RNode" } else { "Igigi" }, conn_handle,
                i.type_, i.val[1], i.val[0], o.type_, o.val[1], o.val[0]
            );
        }
    }

    pub unsafe extern "C" fn gap_event_callback(
        event: *mut ble_gap_event,
        _arg: *mut core::ffi::c_void,
    ) -> core::ffi::c_int {
        let event = &*event;
        match event.type_ as u32 {
            BLE_GAP_EVENT_CONNECT => {
                let connect = event.__bindgen_anon_1.connect;
                // Advertising stops on connect regardless of the outcome here;
                // the main loop restarts it while slots remain.
                ADVERTISING.store(false, Ordering::SeqCst);
                note_connection(connect.conn_handle);
            }
            BLE_GAP_EVENT_DISCONNECT => {
                let disconnect = event.__bindgen_anon_1.disconnect;
                let conn_handle = disconnect.conn.conn_handle;
                // There may have been no connect event before.
                if ble_gap_adv_active() == 0 {
                    ADVERTISING.store(false, Ordering::SeqCst);
                }
                critical_section::with(|cs| {
                    if let Some(state) = BLE_STATE.borrow(cs).borrow_mut().as_mut() {
                        state.remove_connection(conn_handle);
                    }
                });
                let _ = PAIRING_CONN.compare_exchange(conn_handle, 0xFFFF, Ordering::SeqCst, Ordering::SeqCst);
                restore_old_keys(conn_handle);
                push_event(BleEvent::Disconnected { conn_handle, reason: disconnect.reason });
                ::log::info!("[BLE] Disconnected (handle {}, reason {})", conn_handle, disconnect.reason);
            }
            BLE_GAP_EVENT_MTU => {
                let mtu_event = event.__bindgen_anon_1.mtu;
                note_connection(mtu_event.conn_handle);
                critical_section::with(|cs| {
                    if let Some(state) = BLE_STATE.borrow(cs).borrow_mut().as_mut() {
                        if let Some(conn) = state.find_connection(mtu_event.conn_handle) {
                            conn.mtu = mtu_event.value;
                        }
                    }
                });
                push_event(BleEvent::MtuExchange {
                    conn_handle: mtu_event.conn_handle,
                    mtu: mtu_event.value,
                });
            }
            BLE_GAP_EVENT_SUBSCRIBE => {
                let subscribe = event.__bindgen_anon_1.subscribe;
                let conn_handle = subscribe.conn_handle;
                note_connection(conn_handle);
                let attr_handle = subscribe.attr_handle;
                let notify_on = subscribe.cur_notify() != 0;
                let nus_tx = nus_tx_handle();
                let from_radio = mesh_from_radio_handle();
                let from_num = mesh_from_num_handle();
                let mut service = ServiceType::Unknown;
                let mut allowed = false;
                critical_section::with(|cs| {
                    if let Some(state) = BLE_STATE.borrow(cs).borrow_mut().as_mut() {
                        if let Some(conn) = state.find_connection(conn_handle) {
                            if attr_handle == nus_tx && nus_tx != 0 {
                                conn.nus_tx_notify = notify_on;
                                conn.service = ServiceType::Nus;
                                service = ServiceType::Nus;
                            } else if attr_handle == from_radio && from_radio != 0 {
                                conn.mesh_from_radio_notify = notify_on;
                                conn.service = ServiceType::Meshtastic;
                                service = ServiceType::Meshtastic;
                            } else if attr_handle == from_num && from_num != 0 {
                                conn.mesh_from_num_notify = notify_on;
                                conn.service = ServiceType::Meshtastic;
                                service = ServiceType::Meshtastic;
                            }
                            allowed = conn.allows(conn.service);
                            if notify_on {
                                conn.state = ConnectionState::Subscribed;
                            }
                        }
                    }
                });
                // Events of strangers would push an app's data out of the queue.
                if service != ServiceType::Unknown && allowed {
                    ::log::info!(
                        "[BLE] {:?} {} (handle {})",
                        service,
                        if notify_on { "subscribed" } else { "unsubscribed" },
                        conn_handle
                    );
                    if notify_on {
                        push_event(BleEvent::Subscribed { conn_handle, service });
                    } else {
                        push_event(BleEvent::Unsubscribed { conn_handle, service });
                    }
                }
            }
            BLE_GAP_EVENT_ENC_CHANGE => {
                let enc = event.__bindgen_anon_1.enc_change;
                note_connection(enc.conn_handle);
                let mut desc: ble_gap_conn_desc = core::mem::zeroed();
                // Encryption alone is not enough: without the PIN anyone
                // could have asked for it.
                let encrypted = enc.status == 0
                    && ble_gap_conn_find(enc.conn_handle, &mut desc) == 0
                    && desc.sec_state.encrypted() != 0
                    && desc.sec_state.authenticated() != 0
                    && desc.sec_state.key_size() == 16;
                let mut by_pin = false;
                critical_section::with(|cs| {
                    if let Some(state) = BLE_STATE.borrow(cs).borrow_mut().as_mut() {
                        if let Some(conn) = state.find_connection(enc.conn_handle) {
                            conn.trusted = encrypted;
                            by_pin = conn.pin_shown;
                            conn.pin_shown = false;
                            if encrypted {
                                conn.state = ConnectionState::Encrypted;
                            }
                        }
                    }
                });
                // The next pairing gets a fresh PIN, above all after a wrong
                // one: every failed try gives away a little of it.
                PAIRING_PIN.store(0, Ordering::SeqCst);
                let _ = PAIRING_CONN.compare_exchange(enc.conn_handle, 0xFFFF, Ordering::SeqCst, Ordering::SeqCst);
                if encrypted {
                    OLD_KEYS = None;
                    if by_pin {
                        PIN_TRIES.store(0, Ordering::SeqCst);
                    }
                } else {
                    restore_old_keys(enc.conn_handle);
                }
                ::log::info!(
                    "[BLE] link encryption {} (handle {}, status {})",
                    if encrypted { "on, PIN verified" } else { "refused" }, enc.conn_handle, enc.status
                );
                push_event(BleEvent::EncryptionChanged { conn_handle: enc.conn_handle, encrypted });
            }
            BLE_GAP_EVENT_PASSKEY_ACTION => {
                let pk = event.__bindgen_anon_1.passkey;
                note_connection(pk.conn_handle);
                let mut io: ble_sm_io = core::mem::zeroed();
                io.action = pk.params.action;
                if pk.params.action as u32 == BLE_SM_IOACT_DISP {
                    if PIN_TRIES.load(Ordering::SeqCst) >= MAX_PIN_TRIES {
                        // Unanswered, this pairing times out.
                        ::log::warn!("[BLE] too many failed pairings: choose Pair Bluetooth on the board");
                        return 0;
                    }
                    let mut pin = PAIRING_PIN.load(Ordering::SeqCst);
                    if pin == 0 {
                        pin = choose_pin();
                    }
                    // Used up, whatever becomes of this try.
                    PAIRING_PIN.store(0, Ordering::SeqCst);
                    PIN_TRIES.fetch_add(1, Ordering::SeqCst);
                    PAIRING_CONN.store(pk.conn_handle, Ordering::SeqCst);
                    critical_section::with(|cs| {
                        if let Some(state) = BLE_STATE.borrow(cs).borrow_mut().as_mut() {
                            if let Some(conn) = state.find_connection(pk.conn_handle) {
                                conn.pin_shown = true;
                                conn.since_ms = None;
                            }
                        }
                    });
                    io.__bindgen_anon_1.passkey = pin;
                    let rc = ble_sm_inject_io(pk.conn_handle, &mut io);
                    ::log::info!("[BLE] pairing PIN on the screen (rc {})", rc);
                    push_event(BleEvent::PasskeyDisplay { conn_handle: pk.conn_handle, pin, rnode: is_rnode(pk.conn_handle) });
                } else if pk.params.action as u32 == BLE_SM_IOACT_NUMCMP {
                    // Cannot happen with a display and no yes/no input; if
                    // it does, nobody has compared the numbers.
                    io.__bindgen_anon_1.numcmp_accept = 0;
                    let _ = ble_sm_inject_io(pk.conn_handle, &mut io);
                }
            }
            BLE_GAP_EVENT_REPEAT_PAIRING => {
                // The phone forgot us but we still hold its keys: drop the
                // old bond and let it pair again.
                let rp = event.__bindgen_anon_1.repeat_pairing;
                if rp.new_authenticated() == 0 {
                    // Someone using a paired phone's address without the PIN.
                    return BLE_GAP_REPEAT_PAIRING_IGNORE as core::ffi::c_int;
                }
                let mut desc: ble_gap_conn_desc = core::mem::zeroed();
                if ble_gap_conn_find(rp.conn_handle, &mut desc) == 0 {
                    // Anyone can claim a phone's address, so the old keys
                    // come back unless the new pairing works.
                    let old = &mut *core::ptr::addr_of_mut!(OLD_KEYS);
                    if old.is_some() {
                        return BLE_GAP_REPEAT_PAIRING_IGNORE as core::ffi::c_int;
                    }
                    let m = mark_of(is_rnode(rp.conn_handle));
                    FORCED_MARK.store(m, Ordering::SeqCst);
                    let mut key: ble_store_key_sec = core::mem::zeroed();
                    key.peer_addr = desc.peer_id_addr;
                    let (mut ours, mut theirs): (ble_store_value_sec, ble_store_value_sec) = core::mem::zeroed();
                    if ble_store_read_our_sec(&key, &mut ours) == 0 && ble_store_read_peer_sec(&key, &mut theirs) == 0 {
                        *old = Some((rp.conn_handle, m, ours, theirs));
                    }
                    THIS_IDENTITY_ONLY.store(true, Ordering::SeqCst);
                    let _ = ble_store_delete_our_sec(&key);
                    let _ = ble_store_delete_peer_sec(&key);
                    THIS_IDENTITY_ONLY.store(false, Ordering::SeqCst);
                    FORCED_MARK.store(0xFF, Ordering::SeqCst);
                    ::log::info!("[BLE] already paired, pairing again (handle {})", rp.conn_handle);
                }
                return BLE_GAP_REPEAT_PAIRING_RETRY as core::ffi::c_int;
            }
            _ => {}
        }
        0
    }

    unsafe extern "C" fn nus_access_cb(
        conn_handle: u16,
        _attr_handle: u16,
        ctxt: *mut ble_gatt_access_ctxt,
        _arg: *mut core::ffi::c_void,
    ) -> core::ffi::c_int {
        let ctxt = &*ctxt;
        if ctxt.op as u32 == BLE_GATT_ACCESS_OP_WRITE_CHR {
            if !admit(conn_handle, ServiceType::Nus) {
                return REFUSED;
            }
            if !push_data(conn_handle, ServiceType::Nus, &mbuf_to_vec(ctxt.om)) {
                ::log::warn!("[BLE] no room for data from an app");
                return BLE_ATT_ERR_INSUFFICIENT_RES as core::ffi::c_int;
            }
        }
        0
    }

    unsafe extern "C" fn mesh_to_radio_cb(
        conn_handle: u16,
        _attr_handle: u16,
        ctxt: *mut ble_gatt_access_ctxt,
        _arg: *mut core::ffi::c_void,
    ) -> core::ffi::c_int {
        let ctxt = &*ctxt;
        if ctxt.op as u32 == BLE_GATT_ACCESS_OP_WRITE_CHR {
            if !admit(conn_handle, ServiceType::Meshtastic) {
                return REFUSED;
            }
            if !push_data(conn_handle, ServiceType::Meshtastic, &mbuf_to_vec(ctxt.om)) {
                ::log::warn!("[BLE] no room for data from an app");
                return BLE_ATT_ERR_INSUFFICIENT_RES as core::ffi::c_int;
            }
        }
        0
    }

    unsafe extern "C" fn mesh_from_radio_cb(
        conn_handle: u16,
        _attr_handle: u16,
        ctxt: *mut ble_gatt_access_ctxt,
        _arg: *mut core::ffi::c_void,
    ) -> core::ffi::c_int {
        let ctxt = &*ctxt;
        if ctxt.op as u32 == BLE_GATT_ACCESS_OP_READ_CHR {
            if !admit(conn_handle, ServiceType::Meshtastic) {
                return REFUSED;
            }
            // A frame longer than the MTU is fetched in pieces, and the
            // stack asks for the whole value again for each piece. Only the
            // first request may move on to the next frame.
            let first = ctxt.offset == 0;
            let (data, _old) = critical_section::with(|cs| {
                let mut st = BLE_STATE.borrow(cs).borrow_mut();
                match st.as_mut().and_then(|s| s.phone(conn_handle)) {
                    Some(q) if first => q.next(),
                    Some(q) => (q.current(), None),
                    None => (None, None),
                }
            });
            if let Some(data) = data {
                let rc = os_mbuf_append(ctxt.om, data.as_ptr() as *const core::ffi::c_void, data.len() as u16);
                if rc != 0 {
                    return BLE_ATT_ERR_INSUFFICIENT_RES as core::ffi::c_int;
                }
            }
            // Empty read (no data queued) is valid: it signals end-of-queue.
        }
        0
    }

    unsafe extern "C" fn mesh_from_num_cb(
        conn_handle: u16,
        _attr_handle: u16,
        ctxt: *mut ble_gatt_access_ctxt,
        _arg: *mut core::ffi::c_void,
    ) -> core::ffi::c_int {
        let ctxt = &*ctxt;
        if ctxt.op as u32 == BLE_GATT_ACCESS_OP_READ_CHR {
            if !admit(conn_handle, ServiceType::Meshtastic) {
                return REFUSED;
            }
            let zero: [u8; 4] = [0; 4];
            let _ = os_mbuf_append(ctxt.om, zero.as_ptr() as *const core::ffi::c_void, 4);
        }
        0
    }
}

#[cfg(target_arch = "xtensa")]
use nimble_glue::{gap_event_callback, nimble_host_task, on_reset, on_sync, register_services};

// =============================== Advertising payloads ===============================

/// Advertisement: flags + Meshtastic 128-bit service UUID (needed for the
/// Meshtastic phone apps' scan filter). 3 + 18 = 21 bytes.
pub fn build_adv_data(_name: &str) -> Vec<u8, MAX_ADV_DATA> {
    let mut data: Vec<u8, MAX_ADV_DATA> = Vec::new();
    // Flags: LE General Discoverable, BR/EDR not supported
    let _ = data.push(0x02);
    let _ = data.push(0x01);
    let _ = data.push(0x06);
    // Incomplete list of 128-bit service UUIDs: Meshtastic
    let _ = data.push(17);
    let _ = data.push(0x06);
    for &b in &meshtastic::SERVICE {
        let _ = data.push(b);
    }
    data
}

/// Scan response: NUS 128-bit UUID + complete local name. 18 + (2+n) bytes.
pub fn build_scan_rsp(name: &str) -> Vec<u8, MAX_SCAN_RSP> {
    let mut data: Vec<u8, MAX_SCAN_RSP> = Vec::new();
    // Incomplete list of 128-bit service UUIDs: NUS
    let _ = data.push(17);
    let _ = data.push(0x06);
    for &b in &nus::SERVICE {
        let _ = data.push(b);
    }
    let name_bytes = name.as_bytes();
    let max_name = MAX_SCAN_RSP - data.len() - 2;
    let name_len = core::cmp::min(name_bytes.len(), max_name);
    if name_len > 0 {
        let _ = data.push((name_len + 1) as u8);
        let _ = data.push(if name_len == name_bytes.len() { 0x09 } else { 0x08 });
        for &b in &name_bytes[..name_len] {
            let _ = data.push(b);
        }
    }
    data
}

/// RNode personality advertisement: flags + the Nordic UART service UUID.
/// Reticulum's scanner and Columba's scan filter both look for the UUID,
/// and a filter only reliably sees what is in the advertisement proper.
pub fn build_rnode_adv_data() -> Vec<u8, MAX_ADV_DATA> {
    let mut data: Vec<u8, MAX_ADV_DATA> = Vec::new();
    let _ = data.extend_from_slice(&[0x02, 0x01, 0x06]);
    // Complete list of 128-bit service UUIDs
    let _ = data.extend_from_slice(&[17, 0x07]);
    let _ = data.extend_from_slice(&nus::SERVICE);
    data
}

/// RNode personality scan response: the complete name ("RNode XXXX") and,
/// when it fits, the Meshtastic service so that app can still find the
/// device and switch it back.
pub fn build_rnode_scan_rsp(name: &str) -> Vec<u8, MAX_SCAN_RSP> {
    let mut data: Vec<u8, MAX_SCAN_RSP> = Vec::new();
    let n = name.as_bytes().len().min(MAX_SCAN_RSP - 2);
    let _ = data.push((n + 1) as u8);
    let _ = data.push(0x09);
    let _ = data.extend_from_slice(&name.as_bytes()[..n]);
    if data.len() + 18 <= MAX_SCAN_RSP {
        let _ = data.extend_from_slice(&[17, 0x07]);
        let _ = data.extend_from_slice(&meshtastic::SERVICE);
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rnode_personality_advertises_nus_and_its_name() {
        let adv = build_rnode_adv_data();
        assert_eq!(adv.len(), 21);
        assert_eq!(&adv[..5], &[0x02, 0x01, 0x06, 17, 0x07]);
        assert_eq!(&adv[5..21], &nus::SERVICE);
        let rsp = build_rnode_scan_rsp("RNode 5A3F");
        assert_eq!(rsp[0] as usize, 1 + 10);
        assert_eq!(rsp[1], 0x09);
        assert_eq!(&rsp[2..12], b"RNode 5A3F");
        assert_eq!(&rsp[12..14], &[17, 0x07]);
        assert_eq!(&rsp[14..], &meshtastic::SERVICE);
        assert_eq!(rsp.len(), 30);
    }

    #[test]
    fn test_nus_uuids() {
        assert_eq!(nus::SERVICE[12], 0x01);
        assert_eq!(nus::RX[12], 0x02);
        assert_eq!(nus::TX[12], 0x03);
    }

    #[test]
    fn test_adv_data_builder() {
        let data = build_adv_data("Igigi");
        assert!(data.len() <= MAX_ADV_DATA);
        assert_eq!(data[0], 0x02);
        assert_eq!(data[1], 0x01);
        assert_eq!(data[2], 0x06);
        // Meshtastic service UUID present
        assert_eq!(data[3], 17);
        assert_eq!(data[4], 0x06);
    }

    #[test]
    fn test_scan_rsp_builder() {
        let data = build_scan_rsp("Igigi");
        assert!(data.len() <= MAX_SCAN_RSP);
        assert_eq!(data[0], 17);
        assert_eq!(data[1], 0x06);
        assert_eq!(&data[2..18], &nus::SERVICE);
    }

    #[test]
    fn test_connection() {
        let conn = BleConnection::new(1);
        assert_eq!(conn.handle, 1);
        assert_eq!(conn.state, ConnectionState::Connected);
        assert_eq!(conn.mtu, 23);
        assert_eq!(conn.max_payload(), 20);
    }
}
