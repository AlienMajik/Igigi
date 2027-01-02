mod crypto;
mod rng;
mod sx1262;
mod protocol;
mod protocol_router;
mod meshtastic;
mod rnode;
mod ble;
mod bonds;
mod phoneq;
mod display;
mod transport;
mod session;
mod onion;
mod serialio;
mod meshcore;
mod sniff;
mod nvs;
mod ui;

use esp_idf_hal::delay::FreeRtos;
use esp_idf_sys as _;
use esp_idf_hal::prelude::*;
use esp_idf_hal::gpio::*;
use esp_idf_hal::spi::{SpiDeviceDriver, SpiDriverConfig};
use esp_idf_hal::i2c::{I2cConfig, I2cDriver};
use esp_idf_hal::uart::UartDriver;
use esp_idf_hal::adc::attenuation::DB_2_5;
use esp_idf_hal::adc::oneshot::config::{AdcChannelConfig, Calibration};
use esp_idf_hal::adc::oneshot::{AdcDriver, AdcChannelDriver};

use display::StatusDisplay;
use core::sync::atomic::{AtomicU32, Ordering};

use crypto::sha256::Sha256;
use heapless::Vec;

use sx1262::{Sx1262, RadioConfig, RadioState, RadioError};
use protocol::{Frame, FrameParser, Command, MAX_FRAME_SIZE};
use protocol_router::{Protocol, ProtocolRouter, ProtocolDetector, TransportType};
use meshtastic::{MeshtasticParser, MeshtasticFrame, MeshtasticHandler};
use rnode::{KissParser, KissFrame, RNodeHandler, KissCommand};
use ble::{BleManager, ServiceType};
use session::{SessionManager, Session, SessionParams, SessionError, MessageHeader};
use onion::{OnionRouter, OnionRoute, RouteHop, OnionPacket, OnionError, RouteBuilder};
use transport::{WirePacket, AddressTranslator, UniversalAddress};
use serialio::{SerialIo, SerialSource};
use sniff::{Framing, Hello, HelloSniffer};
use ui::{Mode, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CryptoError {
    SessionError,
    EncryptionFailed,
    DecryptionFailed,
    NoSession,
    OnionError,
    InvalidFormat,
    BufferOverflow,
}

pub enum DecryptResult {
    Plaintext(heapless::Vec<u8, 256>),
    Forward {
        next_hop: u16,
        data: heapless::Vec<u8, 237>,
    },
}

const FIRMWARE_VERSION: &str = "Igigi v1.7.4";
const BAUD_RATE: u32 = 115200;
const RX_BUFFER_SIZE: usize = 512;
const DEFAULT_FREQUENCY: u32 = 915_000_000;
// Heltec V4: high-resistance divider behind ADC_CTRL (GPIO37, active HIGH),
// read at 2.5dB attenuation. The ADC driver returns millivolts. Effective multiplier from
// the Meshtastic heltec_v4 variant: 4.9 * 1.045.
const BATTERY_DIVIDER_RATIO: f32 = 4.9 * 1.045;
const BATTERY_LOW_MV: u32 = 3400;
const BATTERY_CRITICAL_MV: u32 = 3200;
const WATCHDOG_TIMEOUT_SEC: u32 = 30;
/// The LED is off except for a blip per packet, at most five a second, and
/// one every 30 s when the battery is nearly empty.
const LED_BLIP_MS: u32 = 20;
const LED_GAP_MS: u32 = 200;
const LED_LOW_BATTERY_MS: u32 = 30_000;

const PIN_SPI_MOSI: i32 = 10;
const PIN_SPI_MISO: i32 = 11;
const PIN_SPI_SCK: i32 = 9;
const PIN_LORA_NSS: i32 = 8;
const PIN_LORA_RST: i32 = 12;
const PIN_LORA_BUSY: i32 = 13;
const PIN_LORA_DIO1: i32 = 14;
const PIN_LED: i32 = 35;
const PIN_VEXT: i32 = 36;
const PIN_BATTERY_ADC: i32 = 1;
const PIN_I2C_SDA: i32 = 17;
const PIN_I2C_SCL: i32 = 18;
const PIN_OLED_RST: i32 = 21;

static SYSTEM_TICKS: AtomicU32 = AtomicU32::new(0);
static LAST_ACTIVITY: AtomicU32 = AtomicU32::new(0);
/// Front-end chip found at boot: 0 unknown, 1 GC1109 (V4.2), 2 KCT8103L (V4.3).
static FEM_TYPE: AtomicU32 = AtomicU32::new(0);

#[derive(Clone)]
struct NodeIdentity {
    node_id: u32,
    mac_address: [u8; 6],
    hardware_serial: [u8; 8],
    public_key: [u8; 32],
    private_key: [u8; 32],
}

const NVS_NAMESPACE: &str = "lunarcore";
const NVS_KEY_NODE_ID: &str = "node_id";
const NVS_KEY_PRIVATE_KEY: &str = "priv_key";

impl NodeIdentity {
    fn from_hardware() -> Self {
        let mac_address = Self::read_mac_address();
        let hardware_serial = Self::read_hardware_serial();
        let (node_id, private_key) = Self::load_or_create_identity(&hardware_serial);
        let public_key = crypto::ed25519::Ed25519::public_key(&private_key);
        Self {
            node_id,
            mac_address,
            hardware_serial,
            public_key,
            private_key,
        }
    }

    fn load_or_create_identity(hardware_serial: &[u8; 8]) -> (u32, [u8; 32]) {
        let nvs_result = unsafe {
            let mut handle: esp_idf_sys::nvs_handle_t = 0;
            let namespace = core::ffi::CStr::from_bytes_with_nul(b"lunarcore\0").unwrap();
            let err = esp_idf_sys::nvs_open(
                namespace.as_ptr(),
                esp_idf_sys::nvs_open_mode_t_NVS_READWRITE,
                &mut handle,
            );
            if err == esp_idf_sys::ESP_OK {
                Some(handle)
            } else {
                esp_idf_sys::nvs_flash_init();
                let err = esp_idf_sys::nvs_open(
                    namespace.as_ptr(),
                    esp_idf_sys::nvs_open_mode_t_NVS_READWRITE,
                    &mut handle,
                );
                if err == esp_idf_sys::ESP_OK {
                    Some(handle)
                } else {
                    None
                }
            }
        };
        if let Some(handle) = nvs_result {
            let mut node_id: u32 = 0;
            let mut private_key = [0u8; 32];
            let mut key_len: usize = 32;
            let node_id_key = core::ffi::CStr::from_bytes_with_nul(b"node_id\0").unwrap();
            let priv_key_key = core::ffi::CStr::from_bytes_with_nul(b"priv_key\0").unwrap();
            let has_node_id = unsafe {
                esp_idf_sys::nvs_get_u32(handle, node_id_key.as_ptr(), &mut node_id) == esp_idf_sys::ESP_OK
            };
            let has_private_key = unsafe {
                esp_idf_sys::nvs_get_blob(
                    handle,
                    priv_key_key.as_ptr(),
                    private_key.as_mut_ptr() as *mut _,
                    &mut key_len,
                ) == esp_idf_sys::ESP_OK && key_len == 32
            };
            if has_node_id && has_private_key {
                log::info!("Loaded existing node identity from NVS");
                unsafe { esp_idf_sys::nvs_close(handle); }
                return (node_id, private_key);
            }
            log::info!("Creating new random node identity (privacy-first)");
            node_id = Self::generate_random_node_id();
            private_key = Self::generate_random_private_key(hardware_serial);
            unsafe {
                esp_idf_sys::nvs_set_u32(handle, node_id_key.as_ptr(), node_id);
                esp_idf_sys::nvs_set_blob(
                    handle,
                    priv_key_key.as_ptr(),
                    private_key.as_ptr() as *const _,
                    32,
                );
                esp_idf_sys::nvs_commit(handle);
                esp_idf_sys::nvs_close(handle);
            }
            log::info!("Stored new identity in NVS");
            (node_id, private_key)
        } else {
            log::warn!("NVS not available, using ephemeral identity");
            let node_id = Self::generate_random_node_id();
            let private_key = Self::generate_random_private_key(hardware_serial);
            (node_id, private_key)
        }
    }

    fn generate_random_node_id() -> u32 {
        let mut random_bytes = [0u8; 4];
        unsafe {
            esp_idf_sys::esp_fill_random(random_bytes.as_mut_ptr() as *mut _, 4);
        }
        let id = u32::from_le_bytes(random_bytes);
        id | 0x80000000
    }

    fn generate_random_private_key(hardware_serial: &[u8; 8]) -> [u8; 32] {
        let mut random_bytes = [0u8; 32];
        unsafe {
            // Runs before Bluetooth starts, when the generator has no radio
            // noise to draw on; this gives it another source.
            esp_idf_sys::bootloader_random_enable();
            esp_idf_sys::esp_fill_random(random_bytes.as_mut_ptr() as *mut _, 32);
            esp_idf_sys::bootloader_random_disable();
        }
        let mut seed_input = [0u8; 40];
        seed_input[0..32].copy_from_slice(&random_bytes);
        seed_input[32..40].copy_from_slice(hardware_serial);
        let mut private_key = Sha256::hash(&seed_input);
        private_key[0] &= 248;
        private_key[31] &= 127;
        private_key[31] |= 64;
        private_key
    }

    #[allow(dead_code)]
    fn factory_reset() -> Option<Self> {
        unsafe {
            let namespace = core::ffi::CStr::from_bytes_with_nul(b"lunarcore\0").unwrap();
            esp_idf_sys::nvs_flash_erase_partition(namespace.as_ptr());
        }
        log::info!("Factory reset: erased old identity, generating new one");
        Some(Self::from_hardware())
    }

    fn read_mac_address() -> [u8; 6] {
        let mut mac = [0u8; 6];
        unsafe {
            esp_idf_sys::esp_efuse_mac_get_default(mac.as_mut_ptr());
        }
        mac
    }

    fn read_hardware_serial() -> [u8; 8] {
        let mut serial = [0u8; 8];
        serial[..6].copy_from_slice(&Self::read_mac_address());
        serial
    }

    fn x25519_pubkey(&self) -> [u8; 32] {
        use crypto::x25519;
        x25519::x25519_base(&self.private_key)
    }
}

struct BatteryState {
    voltage_mv: u32,
    percentage: u8,
    is_charging: bool,
    is_low: bool,
    is_critical: bool,
    /// Divider ratio set in the app, if any.
    ratio: Option<f32>,
}

impl BatteryState {
    fn new() -> Self {
        Self {
            voltage_mv: 0,
            percentage: 0,
            is_charging: false,
            is_low: false,
            is_critical: false,
            ratio: None,
        }
    }

    /// `adc_mv` is the voltage at the pin, in millivolts.
    fn update(&mut self, adc_mv: u32) {
        self.voltage_mv = ((adc_mv as f32) * self.ratio.unwrap_or(BATTERY_DIVIDER_RATIO)) as u32;
        self.percentage = Self::voltage_to_percentage(self.voltage_mv);
        self.is_low = self.voltage_mv < BATTERY_LOW_MV;
        self.is_critical = self.voltage_mv < BATTERY_CRITICAL_MV;
        self.is_charging = self.voltage_mv > 4200;
    }

    /// Without a cell the pin reads far below any Li-ion voltage.
    fn has_cell(&self) -> bool {
        self.voltage_mv > 2_500
    }

    fn voltage_to_percentage(mv: u32) -> u8 {
        const CURVE: [(u32, u8); 11] = [
            (4200, 100),
            (4100, 90),
            (4000, 80),
            (3900, 70),
            (3800, 60),
            (3700, 50),
            (3600, 40),
            (3500, 30),
            (3400, 20),
            (3300, 10),
            (3000, 0),
        ];
        if mv >= CURVE[0].0 {
            return 100;
        }
        if mv <= CURVE[10].0 {
            return 0;
        }
        for i in 0..10 {
            if mv >= CURVE[i + 1].0 && mv <= CURVE[i].0 {
                let v_range = CURVE[i].0 - CURVE[i + 1].0;
                let p_range = CURVE[i].1 - CURVE[i + 1].1;
                let v_offset = mv - CURVE[i + 1].0;
                return CURVE[i + 1].1 + ((v_offset * p_range as u32) / v_range) as u8;
            }
        }
        50
    }
}

struct Stats {
    tx_packets: u32,
    rx_packets: u32,
    tx_errors: u32,
    rx_errors: u32,
    protocol_switches: u32,
    tx_bytes: u64,
    rx_bytes: u64,
    uptime_seconds: u32,
    last_rssi: i16,
    last_snr: i8,
    airtime_ms: u64,
}

impl Stats {
    fn new() -> Self {
        Self {
            tx_packets: 0,
            rx_packets: 0,
            tx_errors: 0,
            rx_errors: 0,
            protocol_switches: 0,
            tx_bytes: 0,
            rx_bytes: 0,
            uptime_seconds: 0,
            last_rssi: 0,
            last_snr: 0,
            airtime_ms: 0,
        }
    }

    fn record_rx(&mut self, len: usize, rssi: i16, snr: i8) {
        self.rx_packets += 1;
        self.rx_bytes += len as u64;
        self.last_rssi = rssi;
        self.last_snr = snr;
    }

    fn record_tx(&mut self, len: usize, airtime_ms: u32) {
        self.tx_packets += 1;
        self.tx_bytes += len as u64;
        self.airtime_ms += airtime_ms as u64;
    }
}

struct LedController {
    is_on: bool,
    pending: bool,
    low_battery: bool,
    /// Kept dark altogether (Meshtastic "LED heartbeat" switched off).
    disabled: bool,
    since: u32,
}

impl LedController {
    fn new() -> Self {
        Self { is_on: false, pending: false, low_battery: false, disabled: false, since: 0 }
    }

    /// One short blip for a packet or command. The LED is dark otherwise.
    fn blip(&mut self) {
        self.pending = !self.disabled;
    }

    /// Returns true when the pin has to change.
    fn update(&mut self, now: u32) -> bool {
        let elapsed = now.wrapping_sub(self.since);
        if self.is_on {
            if elapsed < LED_BLIP_MS {
                return false;
            }
            self.is_on = false;
        } else if self.pending && elapsed >= LED_GAP_MS
            || self.low_battery && !self.disabled && elapsed >= LED_LOW_BATTERY_MS
        {
            self.pending = false;
            self.is_on = true;
        } else {
            return false;
        }
        self.since = now;
        true
    }
}

/// Free header pins for the Meshtastic modules.
struct BoardPins;

impl meshtastic::modules::Gpio for BoardPins {
    fn input(&mut self, pin: u8, pullup: bool) {
        if !meshtastic::modules::pin_free(pin as u32) {
            return;
        }
        unsafe {
            esp_idf_sys::gpio_reset_pin(pin as i32);
            esp_idf_sys::gpio_set_direction(pin as i32, esp_idf_sys::gpio_mode_t_GPIO_MODE_INPUT);
            esp_idf_sys::gpio_set_pull_mode(
                pin as i32,
                if pullup {
                    esp_idf_sys::gpio_pull_mode_t_GPIO_PULLUP_ONLY
                } else {
                    esp_idf_sys::gpio_pull_mode_t_GPIO_FLOATING
                },
            );
        }
    }

    fn output(&mut self, pin: u8, high: bool) {
        if !meshtastic::modules::pin_free(pin as u32) {
            return;
        }
        unsafe {
            esp_idf_sys::gpio_set_level(pin as i32, high as u32);
            esp_idf_sys::gpio_set_direction(pin as i32, esp_idf_sys::gpio_mode_t_GPIO_MODE_INPUT_OUTPUT);
            esp_idf_sys::gpio_set_level(pin as i32, high as u32);
        }
    }

    fn read(&mut self, pin: u8) -> bool {
        unsafe { esp_idf_sys::gpio_get_level(pin as i32) != 0 }
    }
}

fn load_repeater_setting() -> bool {
    unsafe {
        let mut handle: esp_idf_sys::nvs_handle_t = 0;
        let namespace = core::ffi::CStr::from_bytes_with_nul(b"lunarcore\0").unwrap();
        let err = esp_idf_sys::nvs_open(
            namespace.as_ptr(),
            esp_idf_sys::nvs_open_mode_t_NVS_READONLY,
            &mut handle,
        );
        if err != esp_idf_sys::ESP_OK {
            return true;
        }
        let key = core::ffi::CStr::from_bytes_with_nul(b"repeater\0").unwrap();
        let mut val: u8 = 1;
        let result = esp_idf_sys::nvs_get_u8(handle, key.as_ptr(), &mut val);
        esp_idf_sys::nvs_close(handle);
        if result == esp_idf_sys::ESP_OK {
            val != 0
        } else {
            true
        }
    }
}

fn save_repeater_setting(enabled: bool) {
    unsafe {
        let mut handle: esp_idf_sys::nvs_handle_t = 0;
        let namespace = core::ffi::CStr::from_bytes_with_nul(b"lunarcore\0").unwrap();
        let err = esp_idf_sys::nvs_open(
            namespace.as_ptr(),
            esp_idf_sys::nvs_open_mode_t_NVS_READWRITE,
            &mut handle,
        );
        if err != esp_idf_sys::ESP_OK {
            return;
        }
        let key = core::ffi::CStr::from_bytes_with_nul(b"repeater\0").unwrap();
        esp_idf_sys::nvs_set_u8(handle, key.as_ptr(), if enabled { 1 } else { 0 });
        esp_idf_sys::nvs_commit(handle);
        esp_idf_sys::nvs_close(handle);
    }
}

const DEDUP_RING_SIZE: usize = 32;
struct DeduplicatorRing {
    hashes: [u32; DEDUP_RING_SIZE],
    head: usize,
    count: usize,
}

impl DeduplicatorRing {
    fn new() -> Self {
        Self {
            hashes: [0u32; DEDUP_RING_SIZE],
            head: 0,
            count: 0,
        }
    }

    fn check_and_insert(&mut self, data: &[u8]) -> bool {
        let hash = Self::fingerprint(data);
        let entries = self.count.min(DEDUP_RING_SIZE);
        for i in 0..entries {
            if self.hashes[i] == hash {
                return false;
            }
        }
        self.hashes[self.head] = hash;
        self.head = (self.head + 1) % DEDUP_RING_SIZE;
        if self.count < DEDUP_RING_SIZE {
            self.count += 1;
        }
        true
    }

    fn clear(&mut self) {
        self.hashes = [0u32; DEDUP_RING_SIZE];
        self.head = 0;
        self.count = 0;
    }

    fn fingerprint(data: &[u8]) -> u32 {
        let mid = data.len() / 2;
        let hi = protocol::crc16(&data[..mid]) as u32;
        let lo = protocol::crc16(&data[mid..]) as u32;
        (hi << 16) | lo
    }
}

/// Where the MeshCore companion app is attached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum McLink {
    None,
    Serial(SerialSource),
    Ble(u16),
}

/// Gain of the Heltec V4 front-end amplifier for each SX1262 output level
/// 0..=21 dBm (stock Meshtastic `LoRaFEMInterface::powerConversion`). The
/// amplifier compresses near the top, so 21-22 dBm in gives about 28 out.
const GC1109_TX_GAIN: [i8; 22] = [11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 10, 10, 9, 9, 8, 7];
const KCT8103L_TX_GAIN: [i8; 22] = [13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 12, 12, 11, 11, 10, 9, 8, 7];

fn fem_gain_table() -> &'static [i8; 22] {
    if FEM_TYPE.load(Ordering::Relaxed) == 2 {
        &KCT8103L_TX_GAIN
    } else {
        &GC1109_TX_GAIN
    }
}

/// Receive gain of the front end. RNode firmware takes it off every signal
/// level it reports, so a Reticulum host sees the level at the antenna.
fn lna_gain_db() -> i16 {
    if FEM_TYPE.load(Ordering::Relaxed) == 2 { 21 } else { 17 }
}

/// SX1262 output level that puts `antenna_dbm` on the antenna, exactly as
/// stock firmware picks it (asking for more than the amplifier can give
/// drives it at its 22 dBm maximum).
fn sx_power_for(antenna_dbm: i8) -> i8 {
    let table = fem_gain_table();
    let mut out = antenna_dbm;
    for (radio_dbm, &gain) in table.iter().enumerate() {
        let radio_dbm = radio_dbm as i8;
        if radio_dbm + gain > antenna_dbm || radio_dbm as usize == table.len() - 1 {
            out = antenna_dbm - gain;
            break;
        }
    }
    out.clamp(-9, 22)
}

/// Approximate power at the antenna for an SX1262 output level.
fn antenna_power_for(sx_dbm: i8) -> i8 {
    let table = fem_gain_table();
    let i = sx_dbm.clamp(0, 21) as usize;
    sx_dbm + table[i]
}

const NVS_KEY_MODE: &str = "mode";
const NVS_KEY_MC_PREFS: &str = "mc_prefs";
/// Set once the old auto-add default has been corrected.
const NVS_KEY_MC_AUTOADD: &str = "mc_autoadd";
const NVS_KEY_MC_CHANNELS: &str = "mc_chan";
const NVS_KEY_MC_CONTACTS: &str = "mc_contacts";
const NVS_KEY_MC_IDENT: &str = "mc_ident";
const NVS_KEY_MT_OWNER: &str = "mt_owner";
const NVS_KEY_MT_CFG: &str = "mt_cfg";
const NVS_KEY_MT_NODES: &str = "mt_nodes";
/// Module settings and everything else an app may store.
const NVS_KEY_MT_EXT: &str = "mt_ext";
/// Encryption key imported by the app, if any.
const NVS_KEY_MT_KEY: &str = "mt_prv";
/// Settings backup made from the app.
const NVS_KEY_MT_BACKUP: &str = "mt_bak";
/// Frames waiting for their turn to be rebroadcast.
const MAX_RELAYS: usize = 6;
const NVS_KEY_RN_CFG: &str = "rn_cfg";
const NVS_KEY_MC_ADVERTS: &str = "mc_adverts";
/// The advert cache changes with every advert heard; write it rarely.
const MC_ADVERTS_SAVE_MS: u32 = 30 * 60 * 1000;
/// Frames a Reticulum host may have waiting for a clear channel.
const RN_TXQ_MAX: usize = 16;
/// A mode is not taken over by a Reticulum packet this long after use.
const MODE_HOLD_MS: u32 = 2 * 60 * 1000;
/// Our device metrics go to the mesh hourly and to an attached app each minute.
const MT_APP_TELEMETRY_INTERVAL_MS: u32 = 60 * 1000;
/// Node list flash writes: soon after something new, rarely otherwise.
const MT_NODES_SAVE_NEW_MS: u32 = 60 * 1000;
const MT_NODES_SAVE_ANY_MS: u32 = 60 * 60 * 1000;

/// Recently seen Meshtastic (sender, packet id) pairs: duplicate
/// suppression for both app delivery and rebroadcast.
struct MtSeen {
    ring: [(u32, u32); 64],
    head: usize,
}

impl MtSeen {
    fn new() -> Self {
        Self { ring: [(0, 0); 64], head: 0 }
    }

    /// True when (from, id) is new; remembers it either way.
    fn insert(&mut self, from: u32, id: u32) -> bool {
        if self.ring.iter().any(|&e| e == (from, id)) {
            return false;
        }
        self.ring[self.head] = (from, id);
        self.head = (self.head + 1) % self.ring.len();
        true
    }
}

/// Last chat message seen in any mode, for the OLED.
#[derive(Default)]
struct LastMsg {
    from: heapless::String<24>,
    text: heapless::String<96>,
    count: u32,
}

struct Igigi<SPI, NSS, RESET, BUSY, DIO1, CTX = sx1262::NoFemCtx> {
    radio: Sx1262<SPI, NSS, RESET, BUSY, DIO1, CTX>,
    router: ProtocolRouter,
    meshcore_parser: FrameParser,
    meshtastic: MeshtasticHandler,
    rnode: RNodeHandler,
    ble: BleManager,
    stats: Stats,
    identity: NodeIdentity,
    battery: BatteryState,
    led: LedController,
    rx_active: bool,
    serial_protocol: Protocol,
    vext_enabled: bool,
    last_battery_check: u32,
    at_buffer: Vec<u8, 128>,
    last_serial_rx: u32,
    repeater_enabled: bool,
    dedup: DeduplicatorRing,
    relay_count: u32,
    session_manager: SessionManager,
    onion_router: OnionRouter,
    route_builder: RouteBuilder,
    our_address: UniversalAddress,
    mesh_from_ble: bool,
    /// The radio personality currently running (sticky, saved in NVS).
    mode: Mode,
    meshcore: meshcore::MeshCore,
    mc_usb: meshcore::UsbFramer,
    mc_link: McLink,
    mc_ble_wait_since: Option<u32>,
    mc_seen_msg_seq: u32,
    mc_last_rtc_save: u32,
    sniffer: HelloSniffer,
    /// Byte stream the current serial session lives on.
    serial_source: SerialSource,
    /// Bluetooth connection the bytes now being handled came from, and the
    /// one the session belongs to (when `serial_source` is Bluetooth).
    nus_conn: u16,
    nus_session: u16,
    /// Listens to the ports that do not have the session.
    side_sniffer: HelloSniffer,
    side_line: Vec<u8, 128>,
    side_from: (SerialSource, u16),
    /// Last time the app of the current mode was clearly in use.
    mode_used_at: u32,
    /// A LoRa frame is (probably) on the air until this time; hold our TX.
    air_busy_until: u32,
    mt_seen: MtSeen,
    /// Our own Meshtastic frames (acks, node info) waiting for their slot.
    mt_out: heapless::Vec<(u32, Vec<u8, 256>), 16>,
    mt_next_nodeinfo: u32,
    /// The next node-info broadcast asks neighbours to answer with theirs.
    mt_ask_replies: bool,
    mt_last_ask: Option<u32>,
    mt_seen_config_requests: u32,
    mt_air: meshtastic::airtime::AirTime,
    mt_reliable: meshtastic::reliable::Reliable,
    mt_next_telemetry: u32,
    mt_next_app_telemetry: Option<u32>,
    mt_next_position: u32,
    mt_next_metrics: u32,
    mt_cfg_save_due: Option<u32>,
    mt_nodes_saved_at: u32,
    mt_reboot_at: Option<u32>,
    /// Packets not sent because transmit is off or the duty limit is hit.
    mt_tx_blocked: u32,
    mt_last_key_ask: Option<u32>,
    /// Nodes recently asked for their NodeInfo (number, when).
    mt_asked: [(u32, u32); 8],
    mt_asked_head: usize,
    mt_last_nodeinfo_reply: Option<u32>,
    /// Last of our packets the app was told had been heard by the mesh.
    mt_last_implicit_ack: u32,
    last_msg: LastMsg,
    /// Reticulum frames waiting for a clear channel (listen before talk).
    rn_txq: std::collections::VecDeque<std::vec::Vec<u8>>,
    /// When the head of `rn_txq` may go out; None = not scheduled yet.
    rn_tx_due: Option<u32>,
    rn_noise_floor: i16,
    rn_noise_acc: i32,
    rn_last_rssi: i16,
    rn_rssi_at: u32,
    /// Signal history for the Reticulum screen: bar lengths, oldest at `rn_wf_at`.
    rn_wf: [u8; ui::WF_ROWS],
    rn_wf_at: usize,
    /// A pop-up the main loop should show: title, text, milliseconds.
    /// Switch off; non-zero: come back by itself after that many seconds.
    power_off: Option<u32>,
    ui_note: Option<(heapless::String<21>, heapless::String<64>, u32)>,
    /// Set when the Reticulum host drew to the screen.
    rn_fb_dirty: bool,
    /// Set when the Bluetooth identity must follow a mode change.
    ble_profile_stale: bool,
    /// Set when the mode changed, so the main loop shows the splash.
    mode_changed: bool,
    /// When the serial line last went quiet (opens the AT-console window).
    at_gate: Option<u32>,
    /// Received packets waiting for their relay jitter to elapse (due time,
    /// frame); sent by service_pending_relay() so the wait never blocks the
    /// main loop.
    relays: std::vec::Vec<(u32, Vec<u8, 256>)>,
    relays_cancelled: u32,
    mt_mods: meshtastic::modules::Modules,
    mt_dupes: u32,
    /// Direct messages answered lately (sender, id, channel): a sender that
    /// missed the acknowledgement asks again and must get another one.
    mt_acked: [(u32, u32, u8); 8],
    mt_acked_head: usize,
    /// A radio change made by remote control waits for the answer to go out.
    mt_retune_at: Option<u32>,
    /// Answers to strangers' questions still allowed, and since when.
    mt_answers: (u8, u32),
    mt_shutdown_at: Option<u32>,
    mt_ext_save_due: Option<u32>,
    on_battery_since: Option<u32>,
    /// When the "transmit is off" warning was last shown.
    tx_off_warned: Option<u32>,
    /// A pairing PIN is on the screen.
    bt_pin_shown: bool,
}

impl<SPI, NSS, RESET, BUSY, DIO1, CTX, E> Igigi<SPI, NSS, RESET, BUSY, DIO1, CTX>
where
    SPI: embedded_hal::spi::SpiDevice<Error = E>,
    NSS: embedded_hal::digital::OutputPin,
    RESET: embedded_hal::digital::OutputPin,
    BUSY: embedded_hal::digital::InputPin,
    DIO1: embedded_hal::digital::InputPin,
    CTX: embedded_hal::digital::OutputPin,
{
    fn new(radio: Sx1262<SPI, NSS, RESET, BUSY, DIO1, CTX>, identity: NodeIdentity) -> Self {
        let node_id = identity.node_id;
        let x25519_private = {
            let mut key = identity.private_key;
            key[0] &= 248;
            key[31] &= 127;
            key[31] |= 64;
            key
        };
        let onion_router = OnionRouter::new(x25519_private);
        let our_address = AddressTranslator::from_public_key(&identity.public_key);
        // MeshCore identity: an imported key if the app stored one, otherwise
        // derived (domain-separated) from the node's persistent secret.
        let mc_ident = nvs::get_blob(NVS_KEY_MC_IDENT)
            .filter(|b| b.len() == 64)
            .and_then(|b| {
                let mut prv = [0u8; 64];
                prv.copy_from_slice(&b);
                meshcore::LocalIdentity::from_expanded(&prv)
            })
            .unwrap_or_else(|| {
                let mut h = Sha256::new();
                h.update(b"LunarCore MeshCore identity v1");
                h.update(&identity.private_key);
                meshcore::LocalIdentity::from_seed(&h.finalize())
            });
        let mut mc = meshcore::MeshCore::new(mc_ident, rng::fill_random);
        if let Some(mut b) = nvs::get_blob(NVS_KEY_MC_PREFS) {
            // Up to v1.4.0 the stored power was dBm at the antenna; it is
            // now the SX1262 level, as in MeshCore itself. Convert so the
            // radio keeps putting out what it did.
            if b.len() > 43 && b[0] == meshcore::PREFS_MAGIC_V1 {
                b[0] = meshcore::PREFS_MAGIC;
                b[43] = sx_power_for(b[43] as i8) as u8;
                nvs::set_blob(NVS_KEY_MC_PREFS, &b);
                log::info!("[MeshCore] stored TX power converted to radio level {}", b[43] as i8);
            }
            mc.load_prefs(&b);
            // Up to v1.7.0 "overwrite the oldest contact" was on unless the
            // app turned it off, so a stored 1 is not the owner's choice.
            if nvs::get_u8(NVS_KEY_MC_AUTOADD).is_none() && mc.prefs.autoadd_config == meshcore::node::AUTO_ADD_OVERWRITE_OLDEST {
                mc.prefs.autoadd_config = 0;
                mc.prefs_dirty = true;
            }
        }
        if nvs::get_u8(NVS_KEY_MC_AUTOADD).is_none() {
            nvs::set_u8(NVS_KEY_MC_AUTOADD, 1);
        }
        if let Some(b) = nvs::get_blob(NVS_KEY_MC_CHANNELS) {
            mc.load_channels(&b);
        }
        if let Some(b) = nvs::get_bulk_blob(NVS_KEY_MC_CONTACTS).or_else(|| nvs::get_blob(NVS_KEY_MC_CONTACTS)) {
            mc.load_contacts(&b);
        }
        if let Some(b) = nvs::get_bulk_blob(NVS_KEY_MC_ADVERTS) {
            mc.load_advert_blobs(&b);
        }
        let mode = nvs::get_u8(NVS_KEY_MODE)
            .and_then(Mode::from_u8)
            .unwrap_or(Mode::Meshtastic);
        Self {
            radio,
            router: ProtocolRouter::new(),
            meshcore_parser: FrameParser::new(),
            meshtastic: MeshtasticHandler::new(node_id),
            rnode: RNodeHandler::new(),
            ble: BleManager::new(),
            stats: Stats::new(),
            identity,
            battery: BatteryState::new(),
            led: LedController::new(),
            rx_active: false,
            serial_protocol: Protocol::Unknown,
            vext_enabled: true,
            last_battery_check: 0,
            at_buffer: Vec::new(),
            last_serial_rx: 0,
            repeater_enabled: true,
            dedup: DeduplicatorRing::new(),
            relay_count: 0,
            session_manager: SessionManager::new(),
            onion_router,
            route_builder: RouteBuilder::new(),
            our_address,
            mesh_from_ble: false,
            mode,
            meshcore: mc,
            mc_usb: meshcore::UsbFramer::new(),
            mc_link: McLink::None,
            mc_ble_wait_since: None,
            mc_seen_msg_seq: 0,
            mc_last_rtc_save: 0,
            sniffer: HelloSniffer::new(),
            serial_source: SerialSource::Uart,
            nus_conn: 0xFFFF,
            nus_session: 0xFFFF,
            side_sniffer: HelloSniffer::new(),
            side_line: Vec::new(),
            side_from: (SerialSource::Uart, 0xFFFF),
            mode_used_at: 0,
            air_busy_until: 0,
            mt_seen: MtSeen::new(),
            mt_out: heapless::Vec::new(),
            mt_next_nodeinfo: 0,
            mt_ask_replies: true,
            mt_last_ask: None,
            mt_seen_config_requests: 0,
            mt_air: meshtastic::airtime::AirTime::new(),
            mt_reliable: meshtastic::reliable::Reliable::new(),
            mt_next_telemetry: 0,
            mt_next_app_telemetry: None,
            mt_next_position: 0,
            mt_next_metrics: 0,
            mt_cfg_save_due: None,
            mt_nodes_saved_at: 0,
            mt_reboot_at: None,
            mt_tx_blocked: 0,
            mt_last_key_ask: None,
            mt_asked: [(0, 0); 8],
            mt_asked_head: 0,
            mt_last_nodeinfo_reply: None,
            mt_last_implicit_ack: 0,
            last_msg: LastMsg::default(),
            rn_txq: std::collections::VecDeque::new(),
            rn_tx_due: None,
            rn_noise_floor: -120,
            rn_noise_acc: 0,
            rn_last_rssi: -120,
            rn_rssi_at: 0,
            rn_wf: [0; ui::WF_ROWS],
            rn_wf_at: 0,
            power_off: None,
            ui_note: None,
            rn_fb_dirty: false,
            ble_profile_stale: true,
            mode_changed: false,
            at_gate: None,
            relays: std::vec::Vec::new(),
            relays_cancelled: 0,
            mt_mods: meshtastic::modules::Modules::new(),
            mt_dupes: 0,
            mt_acked: [(0, 0, 0); 8],
            mt_acked_head: 0,
            mt_retune_at: None,
            mt_answers: (6, 0),
            mt_shutdown_at: None,
            mt_ext_save_due: None,
            on_battery_since: None,
            tx_off_warned: None,
            bt_pin_shown: false,
        }
    }

    fn identity(&self) -> &NodeIdentity {
        &self.identity
    }

    fn update_battery(&mut self, adc_mv: u32) {
        self.battery.update(adc_mv);
        let has_cell = self.battery.has_cell();
        self.led.low_battery = has_cell && self.battery.is_critical;
        if has_cell && self.battery.is_critical {
            log::warn!("Battery critical: {}mV", self.battery.voltage_mv);
        } else if has_cell && self.battery.is_low {
            log::info!("Battery low: {}mV ({}%)", self.battery.voltage_mv, self.battery.percentage);
        }
    }

    fn app_connected(&self) -> bool {
        self.serial_protocol != Protocol::Unknown || self.ble.connection_count() > 0
    }

    /// Meshtastic nodes rebroadcast whether or not a phone is attached;
    /// MeshCore forwards through its own engine and Reticulum never does.
    fn repeater_active(&self) -> bool {
        self.repeater_enabled && self.mode == Mode::Meshtastic
    }

    /// How (if at all) an app is attached, for the display.
    fn link(&self) -> ui::Link {
        if self.ble.has_meshtastic_client() || matches!(self.mc_link, McLink::Ble(_)) {
            return ui::Link::Ble;
        }
        if self.serial_protocol != Protocol::Unknown && self.serial_protocol != Protocol::AtCommand {
            return if self.serial_source == SerialSource::BleNus { ui::Link::Ble } else { ui::Link::Usb };
        }
        ui::Link::None
    }

    /// End the serial app session and go back to listening for any app's
    /// hello. The radio mode is NOT touched: the board keeps running the
    /// last-used protocol.
    fn reset_protocol(&mut self) {
        let prev = self.serial_protocol;
        self.serial_protocol = Protocol::Unknown;
        self.router.transport(TransportType::UsbSerial).detector.reset();
        self.meshcore_parser.reset();
        self.meshtastic.reset_parser();
        self.rnode.reset_parser();
        if self.rnode.drop_external_framebuffer() {
            self.rn_fb_dirty = true;
        }
        self.at_buffer.clear();
        self.mc_usb.reset();
        self.sniffer.set_framing(Framing::None, &[]);
        if let McLink::Serial(_) = self.mc_link {
            self.mc_link = McLink::None;
            self.meshcore.on_disconnect();
        }
        serialio::hold_mute(false);
        if prev != Protocol::Unknown {
            log::info!("Serial session ended ({}), listening for apps", prev.name());
        }
    }

    /// Switch the radio personality. Idempotent; persists the choice so the
    /// board boots straight back into it.
    fn set_mode(&mut self, mode: Mode) {
        if self.mode != mode {
            log::info!("[MODE] {} -> {}", self.mode.title(), mode.title());
            self.mode = mode;
            self.stats.protocol_switches += 1;
            self.mode_changed = true;
            self.mode_used_at = millis();
            nvs::set_u8(NVS_KEY_MODE, mode.to_u8());
            // Nothing queued for the old network may leak onto the new one.
            self.meshcore.clear_outbound();
            self.relays.clear();
            self.mt_out.clear();
            self.mt_reliable.clear();
            self.rn_txq.clear();
            self.rn_tx_due = None;
            self.rn_noise_acc = 0;
            self.ble_profile_stale = true;
            self.air_busy_until = 0;
            if mode == Mode::Meshtastic {
                // Introduce ourselves shortly after joining the mesh, and
                // ask who else is here.
                self.mt_next_nodeinfo = millis().wrapping_add(4_000);
                self.mt_ask_replies = true;
            } else if mode == Mode::MeshCore {
                self.meshcore.schedule_local_advert(millis());
            }
        }
        self.apply_radio_config();
    }

    fn apply_radio_config(&mut self) {
        let protocol = match self.mode {
            Mode::Meshtastic => Protocol::Meshtastic,
            Mode::MeshCore => Protocol::MeshCore,
            Mode::Reticulum => Protocol::RNode,
        };
        self.configure_radio_for_protocol(protocol);
    }

    /// Transmit one LoRa frame and return to receive.
    fn radio_send(&mut self, data: &[u8]) -> bool {
        self.rx_active = false;
        let ok = self.radio.transmit(data).is_ok();
        if ok {
            self.stats.tx_packets += 1;
            self.stats.tx_bytes += data.len() as u64;
            self.rx_active = true;
        } else {
            self.stats.tx_errors += 1;
            if self.radio.start_rx(0).is_ok() {
                self.rx_active = true;
            }
        }
        self.air_busy_until = millis();
        ok
    }

    /// Time one LoRa symbol takes with the current tuning, in microseconds.
    fn symbol_time_us(&self) -> u32 {
        let bw = sx1262::bandwidth_hz(self.radio.config.bandwidth).unwrap_or(125_000) as u64;
        (((1u64 << self.radio.config.spreading_factor) * 1_000_000) / bw) as u32
    }

    /// Track channel activity from the radio's IRQ flags so we do not key
    /// up on top of a frame that is being received.
    fn note_air_activity(&mut self, irq: u16, now: u32) {
        let sym_us = self.symbol_time_us() as u64;
        if irq & (sx1262::irq::RX_DONE | sx1262::irq::CRC_ERR | sx1262::irq::HEADER_ERR | sx1262::irq::TIMEOUT) != 0 {
            self.air_busy_until = now;
        } else if irq & sx1262::irq::HEADER_VALID != 0 {
            // A real frame: hold off until it ends (the flags above), at
            // most as long as the longest packet lasts -- 7 s at SF11/125.
            let ms = self.airtime_ms(255);
            self.air_busy_until = now.wrapping_add(ms);
        } else if irq & sx1262::irq::PREAMBLE_DETECTED != 0 {
            // Might be noise: only wait long enough for a header to show.
            let ms = ((sym_us * 40) / 1000).min(4000) as u32;
            self.air_busy_until = now.wrapping_add(ms);
        }
    }

    fn air_is_busy(&self, now: u32) -> bool {
        (now.wrapping_sub(self.air_busy_until) as i32) < 0
    }

    /// Time on air of a frame of `len` bytes with the current tuning.
    fn airtime_ms(&self, len: usize) -> u32 {
        let c = &self.radio.config;
        meshtastic::airtime::lora_airtime_ms(
            len,
            c.spreading_factor,
            sx1262::bandwidth_hz(c.bandwidth).unwrap_or(125_000),
            c.coding_rate + 4,
            c.preamble_length,
        )
    }

    /// Meshtastic contention slot for the current tuning, ms.
    fn mt_slot_ms(&self) -> u32 {
        let c = &self.radio.config;
        meshtastic::airtime::slot_time_ms(
            c.spreading_factor,
            sx1262::bandwidth_hz(c.bandwidth).unwrap_or(125_000),
        )
    }

    /// May this node rebroadcast Meshtastic packets? Not when the user
    /// turned relaying off, nor as CLIENT_MUTE / with rebroadcast NONE.
    fn mt_may_relay(&self) -> bool {
        let s = &self.meshtastic.settings;
        self.repeater_active() && s.role != 1 && s.rebroadcast_mode != 4 && s.tx_enabled
    }

    /// Queue a frame for rebroadcast after stock's SNR-weighted delay: a
    /// node that heard the packet weakly (far from the sender) goes first,
    /// and everyone else cancels when they hear it. Clients wait out the
    /// routers' window. The TX happens in service_pending_relay() so the
    /// wait never blocks the main loop.
    fn queue_relay(&mut self, frame: Vec<u8, 256>, from: u32, direct: bool, now: u32) {
        if self.relays.len() >= MAX_RELAYS {
            return;
        }
        use meshtastic::airtime;
        let snr = self.radio.last_snr_q4 as f32 / 4.0;
        let (slot, random) = (self.mt_slot_ms(), rng::random_u32());
        let delay = if self.meshtastic.relays_early(from, direct) {
            airtime::router_delay_ms(snr, slot, random)
        } else {
            airtime::rebroadcast_delay_ms(snr, slot, random)
        };
        self.relays.push((now.wrapping_add(delay), frame));
    }

    /// Queue a received packet for rebroadcast (managed flooding).
    fn maybe_relay_packet(&mut self, data: &[u8], now: u32) -> bool {
        // Only Meshtastic is rebroadcast here: MeshCore forwards through its
        // own engine (and only when the user enables client-repeat), and
        // Reticulum has a transport layer of its own -- re-airing either
        // just makes real nodes hear duplicates.
        if !self.mt_may_relay() {
            return false;
        }
        // Meshtastic header: to(4) from(4) id(4) flags(1) hash(1) next_hop(1) relay(1)
        if data.len() <= 16 {
            return false;
        }
        let to = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
        let from = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
        let hop_limit = data[12] & 0x07;
        let hop_start = data[12] >> 5;
        let me = self.identity.node_id as u8;
        if hop_limit == 0 || from == self.identity.node_id || to == self.identity.node_id {
            return false;
        }
        // A directed packet names its next relay; if that is someone else,
        // it is not ours to repeat.
        if data[14] != 0 && data[14] != me {
            return false;
        }
        let mut buf = Vec::<u8, 256>::new();
        if buf.extend_from_slice(data).is_err() {
            return false;
        }
        // Managed flooding: one hop used up (none between favourite
        // routers), and we are the relayer.
        let direct = hop_start == hop_limit;
        if direct || !self.meshtastic.keeps_hops(data[15]) {
            buf[12] = (data[12] & !0x07) | (hop_limit - 1);
        }
        buf[14] = 0;
        buf[15] = me;
        self.queue_relay(buf, from, direct, now);
        true
    }

    /// Someone else already rebroadcast the packet we were about to relay.
    /// Clients leave it at that; routers repeat it regardless, the "late"
    /// kind after everyone else.
    fn cancel_relay_if(&mut self, from: u32, to: u32, id: u32, now: u32) {
        let Some(i) = self.relays.iter().position(|(_, p)| {
            u32::from_le_bytes([p[4], p[5], p[6], p[7]]) == from
                && u32::from_le_bytes([p[8], p[9], p[10], p[11]]) == id
        }) else {
            return;
        };
        match self.meshtastic.on_overheard_relay(from, to) {
            meshtastic::Overheard::Cancel => {
                self.relays.remove(i);
                self.relays_cancelled += 1;
            }
            meshtastic::Overheard::Late => {
                let slot = self.mt_slot_ms();
                let late = now.wrapping_add(meshtastic::airtime::late_delay_ms(slot));
                if (late.wrapping_sub(self.relays[i].0) as i32) > 0 {
                    self.relays[i].0 = late;
                }
            }
            meshtastic::Overheard::Keep => {}
        }
    }

    #[inline(never)]
    fn service_pending_relay(&mut self, now: u32) {
        let Some(i) = self.relays.iter().position(|(due, _)| (now.wrapping_sub(*due) as i32) >= 0) else {
            return;
        };
        if self.air_is_busy(now) {
            self.relays[i].0 = now.wrapping_add(60);
            return;
        }
        let (_, data) = self.relays.remove(i);
        if self.mt_transmit(&data, now) {
            self.relay_count += 1;
            self.led.blip();
            log::info!("Relayed packet ({} bytes), total relays: {}", data.len(), self.relay_count);
        }
    }

    /// Send what a module produced.
    fn mt_emit(&mut self, out: std::vec::Vec<meshtastic::modules::Out>, now: u32, uart: &SerialIo) {
        for o in out {
            match o {
                meshtastic::modules::Out::Air(f, delay) => self.mt_queue(f, now.wrapping_add(delay)),
                meshtastic::modules::Out::App(f) => self.deliver_fromradio(&f, uart),
            }
        }
    }

    /// Offer a frame to the phone's MQTT connection.
    fn mt_uplink(&mut self, raw: &[u8], uart: &SerialIo) {
        if self.mt_app_attached() {
            if let Some(m) = self.meshtastic.mqtt_uplink(raw) {
                self.deliver_fromradio(&m, uart);
            }
        }
    }

    /// Transmit is switched off, so nothing can be sent: say so, on the
    /// screen and in the app, instead of failing quietly.
    fn warn_tx_off(&mut self, now: u32, uart: &SerialIo) {
        if self.tx_off_warned.map_or(false, |t| now.wrapping_sub(t) < 60_000) {
            return;
        }
        self.tx_off_warned = Some(now);
        self.ui_note = Some((
            "Transmit is OFF".try_into().unwrap_or_default(),
            "Messages cannot be sent. App: LoRa, Transmit enabled".try_into().unwrap_or_default(),
            8_000,
        ));
        let text = "This radio's transmitter is switched off, so messages cannot be sent. Turn on LoRa > Transmit Enabled.";
        if let Some(n) = self.meshtastic.encode_notification(30, 0, text, 0) {
            self.deliver_fromradio(&n, uart);
        }
    }

    /// A canned message picked on the board, to the primary channel.
    fn send_canned(&mut self, text: &str, now: u32, uart: &SerialIo) -> &'static str {
        if self.mode != Mode::Meshtastic {
            return "Meshtastic only";
        }
        if !self.meshtastic.settings.tx_enabled {
            self.warn_tx_off(now, uart);
            return "Transmit is OFF";
        }
        self.meshtastic.tick(now);
        match self.meshtastic.create_canned_message(text) {
            Some((air, copy)) => {
                self.mt_uplink(&air, uart);
                self.mt_queue(air, now);
                self.deliver_fromradio(&copy, uart);
                "Sent"
            }
            None => "Too long",
        }
    }

    #[inline(never)]
    fn process_at_command(&mut self, uart: &SerialIo) {
        let mut cmd_upper = [0u8; 128];
        let len = self.at_buffer.len().min(128);
        for i in 0..len {
            cmd_upper[i] = self.at_buffer[i].to_ascii_uppercase();
        }
        let cmd = &cmd_upper[..len];
        let _ = uart.write(b"\r\n");
        if cmd.starts_with(b"AT+VERSION") || cmd.starts_with(b"ATI") {
            let _ = uart.write(FIRMWARE_VERSION.as_bytes());
            let _ = uart.write(b"\r\n");
            let _ = uart.write(b"Unified Mesh Bridge Firmware\r\n");
            let _ = uart.write(b"Protocols: MeshCore, Meshtastic, RNode/KISS\r\n");
            let _ = uart.write(b"OK\r\n");
        } else if cmd.starts_with(b"AT+STATUS") {
            let _ = uart.write(b"Status: ");
            if self.rx_active {
                let _ = uart.write(b"RX Active\r\n");
            } else {
                let _ = uart.write(b"Idle\r\n");
            }
            let mut buf = [0u8; 32];
            let s = format_battery(&self.battery, &mut buf);
            let _ = uart.write(s.as_bytes());
            let _ = uart.write(b"\r\n");
            let _ = uart.write(b"TX: ");
            write_u32(uart, self.stats.tx_packets);
            let _ = uart.write(b" RX: ");
            write_u32(uart, self.stats.rx_packets);
            let _ = uart.write(b" Errors: ");
            write_u32(uart, self.stats.rx_errors);
            let _ = uart.write(b"\r\n");
            let _ = uart.write(b"OK\r\n");
        } else if cmd.starts_with(b"AT+NODEID") {
            let _ = uart.write(b"Node ID: ");
            write_hex32(uart, self.identity.node_id);
            let _ = uart.write(b"\r\n");
            let _ = uart.write(b"OK\r\n");
        } else if cmd.starts_with(b"AT+MAC") {
            let _ = uart.write(b"MAC: ");
            for (i, &b) in self.identity.mac_address.iter().enumerate() {
                write_hex8(uart, b);
                if i < 5 {
                    let _ = uart.write(b":");
                }
            }
            let _ = uart.write(b"\r\n");
            let _ = uart.write(b"OK\r\n");
        } else if cmd.starts_with(b"AT+FREQ=") {
            if let Some(freq) = parse_u32_from_cmd(&cmd[8..]) {
                log::info!("Setting frequency to {} Hz", freq);
                let mut config = self.radio.config.clone();
                config.frequency = freq;
                if self.radio.configure(&config).is_ok() {
                    let _ = uart.write(b"OK\r\n");
                } else {
                    let _ = uart.write(b"ERROR\r\n");
                }
            } else {
                let _ = uart.write(b"ERROR: Invalid frequency\r\n");
            }
        } else if cmd.starts_with(b"AT+SF=") {
            if let Some(sf) = parse_u32_from_cmd(&cmd[6..]) {
                if sf >= 7 && sf <= 12 {
                    log::info!("Setting SF to {}", sf);
                    let mut config = self.radio.config.clone();
                    config.spreading_factor = sf as u8;
                    if self.radio.configure(&config).is_ok() {
                        let _ = uart.write(b"OK\r\n");
                    } else {
                        let _ = uart.write(b"ERROR\r\n");
                    }
                } else {
                    let _ = uart.write(b"ERROR: SF must be 7-12\r\n");
                }
            } else {
                let _ = uart.write(b"ERROR: Invalid SF\r\n");
            }
        } else if cmd.starts_with(b"AT+TXPOWER=") {
            if let Some(power) = parse_i8_from_cmd(&cmd[11..]) {
                if power >= -9 && power <= 22 {
                    log::info!("Setting TX power to {} dBm (at the antenna)", power);
                    let mut config = self.radio.config.clone();
                    config.tx_power = sx_power_for(power);
                    if self.radio.configure(&config).is_ok() {
                        let _ = uart.write(b"OK\r\n");
                    } else {
                        let _ = uart.write(b"ERROR\r\n");
                    }
                } else {
                    let _ = uart.write(b"ERROR: Power must be -9 to +22\r\n");
                }
            } else {
                let _ = uart.write(b"ERROR: Invalid power\r\n");
            }
        } else if cmd.starts_with(b"AT+POWEROFF") {
            // AT+POWEROFF=n comes back by itself after n seconds.
            let secs = cmd[11..].iter().filter(|c| c.is_ascii_digit())
                .fold(0u32, |a, c| a.saturating_mul(10).saturating_add((c - b'0') as u32));
            let _ = uart.write(b"Switching off\r\nOK\r\n");
            self.power_off = Some(secs);
        } else if cmd.starts_with(b"AT+RESET") {
            if self.radio.init().is_ok() {
                let _ = uart.write(b"OK\r\n");
            } else {
                let _ = uart.write(b"ERROR\r\n");
            }
        } else if cmd.starts_with(b"AT+RX") {
            if self.radio.start_rx(0).is_ok() {
                self.rx_active = true;
                let _ = uart.write(b"OK\r\n");
            } else {
                let _ = uart.write(b"ERROR\r\n");
            }
        } else if cmd.starts_with(b"AT+RSSI") {
            if let Ok(rssi) = self.radio.get_rssi() {
                let _ = uart.write(b"RSSI: ");
                write_i16(uart, rssi);
                let _ = uart.write(b" dBm\r\n");
                let _ = uart.write(b"OK\r\n");
            } else {
                let _ = uart.write(b"ERROR\r\n");
            }
        } else if cmd.starts_with(b"AT+MODE=") {
            let want = match cmd.get(8).copied() {
                Some(b'1') | Some(b'T') => Some(Mode::Meshtastic),
                Some(b'2') | Some(b'C') => Some(Mode::MeshCore),
                Some(b'3') | Some(b'R') => Some(Mode::Reticulum),
                _ => None,
            };
            match want {
                Some(m) => {
                    self.set_mode(m);
                    let _ = uart.write(b"Mode: ");
                    let _ = uart.write(m.title().as_bytes());
                    let _ = uart.write(b"\r\nOK\r\n");
                }
                None => {
                    let _ = uart.write(b"ERROR: 1=Meshtastic 2=MeshCore 3=Reticulum\r\n");
                }
            }
        } else if cmd.starts_with(b"AT+MODE") {
            let _ = uart.write(b"Mode: ");
            let _ = uart.write(self.mode.title().as_bytes());
            let _ = uart.write(b"\r\nFreq: ");
            write_u32(uart, self.radio.config.frequency);
            let _ = uart.write(b" Hz SF");
            write_u32(uart, self.radio.config.spreading_factor as u32);
            let _ = uart.write(b" BW ");
            write_u32(uart, sx1262::bandwidth_hz(self.radio.config.bandwidth).unwrap_or(0));
            let _ = uart.write(b" Hz\r\nOK\r\n");
        } else if cmd.starts_with(b"AT+FEM") {
            let _ = uart.write(match FEM_TYPE.load(Ordering::Relaxed) {
                1 => b"FEM: GC1109 (V4.2)\r\n" as &[u8],
                2 => b"FEM: KCT8103L (V4.3)\r\n",
                _ => b"FEM: unknown\r\n",
            });
            let _ = uart.write(if self.radio.lna_bypass { b"LNA: bypass\r\nOK\r\n" as &[u8] } else { b"LNA: on\r\nOK\r\n" });
        } else if cmd.starts_with(b"AT+LNA=") {
            self.radio.lna_bypass = cmd.get(7) == Some(&b'0');
            let _ = self.radio.start_rx(0);
            let _ = uart.write(b"OK\r\n");
        } else if cmd.starts_with(b"AT+NOISE") {
            let mut sum: i32 = 0;
            let mut n: i32 = 0;
            for _ in 0..64 {
                if let Ok(r) = self.radio.get_rssi() { sum += r as i32; n += 1; }
                FreeRtos::delay_ms(5);
            }
            let _ = uart.write(b"NOISE: ");
            write_i16(uart, if n > 0 { (sum / n) as i16 } else { 0 });
            let _ = uart.write(b" dBm\r\nOK\r\n");
        } else if cmd.starts_with(b"AT+RNG") {
            // Self-test: these must differ every time.
            for _ in 0..4 {
                write_u32(uart, rng::random_u32());
                let _ = uart.write(b"\r\n");
            }
            let _ = uart.write(if rng::is_healthy() { b"OK\r\n" as &[u8] } else { b"ERROR\r\n" });
        } else if cmd.starts_with(b"AT+BTPAIR") {
            let pin = self.bt_pair();
            let _ = uart.write(b"Bluetooth name: ");
            let _ = uart.write(self.current_ble_name().as_bytes());
            let _ = uart.write(b"\r\nPIN: ");
            write_u32(uart, pin);
            let _ = uart.write(b"\r\nOK\r\n");
        } else if cmd.starts_with(b"AT+BTUNPAIR") {
            let ok = self.ble.unpair_all();
            let _ = uart.write(if ok { b"Paired devices forgotten\r\nOK\r\n" } else { b"ERROR\r\n" });
        } else if cmd.starts_with(b"AT+BT") {
            let _ = uart.write(b"Bluetooth name: ");
            if self.ble.is_rnode_profile() {
                let _ = uart.write(self.rnode_ble_name().as_bytes());
                let _ = uart.write(b" (Reticulum)");
            } else {
                let _ = uart.write(self.ble_name("Igigi").as_bytes());
            }
            let _ = uart.write(b"\r\nPaired devices: ");
            write_u32(uart, self.ble.bond_count());
            let _ = uart.write(b"\r\nConnected: ");
            write_u32(uart, self.ble.connection_count() as u32);
            let _ = uart.write(b"\r\nOK\r\n");
        } else if cmd.starts_with(b"AT+RN") {
            let c = self.rnode.config().clone();
            let _ = uart.write(b"RNode radio: ");
            let _ = uart.write(if self.rnode.is_online() { b"online " } else { b"offline " });
            write_u32(uart, c.frequency);
            let _ = uart.write(b" Hz BW ");
            write_u32(uart, c.bandwidth);
            let _ = uart.write(b" SF");
            write_u32(uart, c.spreading_factor as u32);
            let _ = uart.write(b" CR");
            write_u32(uart, c.coding_rate as u32);
            let _ = uart.write(b" ");
            write_i16(uart, c.tx_power as i16);
            let _ = uart.write(if c.ldro { b" dBm LDRO on" } else { b" dBm LDRO off" });
            let _ = uart.write(b"\r\nNoise floor: ");
            write_i16(uart, self.rn_noise_floor - lna_gain_db());
            let _ = uart.write(b" dBm  TX queue: ");
            write_u32(uart, self.rn_txq.len() as u32);
            let _ = uart.write(b"  Saved config: ");
            let _ = uart.write(if nvs::get_blob(NVS_KEY_RN_CFG).is_some() { b"yes" } else { b"no " });
            let _ = uart.write(b"\r\nOK\r\n");
        } else if cmd.starts_with(b"AT+MCINFO") {
            let _ = uart.write(b"MeshCore name: ");
            let _ = uart.write(self.meshcore.prefs.name_str().as_bytes());
            let _ = uart.write(b"\r\nKey: ");
            for i in 0..32 {
                write_hex8(uart, self.meshcore.ident.pub_key[i]);
            }
            let _ = uart.write(b"\r\nContacts: ");
            write_u32(uart, self.meshcore.num_contacts() as u32);
            let _ = uart.write(b" Waiting: ");
            write_u32(uart, self.meshcore.offline_queue_len() as u32);
            let _ = uart.write(b" RX: ");
            write_u32(uart, self.meshcore.stats.n_recv);
            let _ = uart.write(b" TX: ");
            write_u32(uart, self.meshcore.stats.n_sent);
            let _ = uart.write(b"\r\nOK\r\n");
        } else if cmd.starts_with(b"AT+SWITCH") {
            let _ = uart.write(b"Listening for apps\r\n");
            let _ = uart.write(b"OK\r\n");
            self.reset_protocol();
        } else if cmd.starts_with(b"AT+REPEATER=") {
            if cmd.len() > 12 {
                match cmd[12] {
                    b'1' => {
                        self.repeater_enabled = true;
                        save_repeater_setting(true);
                        let _ = uart.write(b"Repeater: ON\r\n");
                        let _ = uart.write(b"OK\r\n");
                    }
                    b'0' => {
                        self.repeater_enabled = false;
                        save_repeater_setting(false);
                        self.dedup.clear();
                        let _ = uart.write(b"Repeater: OFF\r\n");
                        let _ = uart.write(b"OK\r\n");
                    }
                    _ => {
                        let _ = uart.write(b"ERROR: Use 0 or 1\r\n");
                    }
                }
            } else {
                let _ = uart.write(b"ERROR: Use AT+REPEATER=0 or AT+REPEATER=1\r\n");
            }
        } else if cmd.starts_with(b"AT+REPEATER") {
            let _ = uart.write(b"Repeater: ");
            if self.repeater_enabled {
                let _ = uart.write(b"ON");
            } else {
                let _ = uart.write(b"OFF");
            }
            let _ = uart.write(b"\r\nRelayed: ");
            write_u32(uart, self.relay_count);
            let _ = uart.write(b"\r\nOK\r\n");
        } else if cmd == b"AT" {
            let _ = uart.write(b"OK\r\n");
        } else if cmd.starts_with(b"AT+HELP") || cmd.starts_with(b"AT?") {
            let _ = uart.write(b"Available commands:\r\n");
            let _ = uart.write(b" AT - Test\r\n");
            let _ = uart.write(b" ATI - Version info\r\n");
            let _ = uart.write(b" AT+STATUS - System status\r\n");
            let _ = uart.write(b" AT+NODEID - Node ID\r\n");
            let _ = uart.write(b" AT+MAC - MAC address\r\n");
            let _ = uart.write(b" AT+FREQ=Hz - Set frequency\r\n");
            let _ = uart.write(b" AT+SF=n - Set spreading factor\r\n");
            let _ = uart.write(b" AT+TXPOWER=n - Set TX power\r\n");
            let _ = uart.write(b" AT+RX - Start RX mode\r\n");
            let _ = uart.write(b" AT+RSSI - Get RSSI\r\n");
            let _ = uart.write(b" AT+NOISE - Average noise level\r\n");
            let _ = uart.write(b" AT+FEM - Front-end chip and LNA state\r\n");
            let _ = uart.write(b" AT+AGC - Reset receiver gain control\r\n");
            let _ = uart.write(b" AT+RESET - Reset radio\r\n");
            let _ = uart.write(b" AT+POWEROFF - Switch off (RST button turns it on)\r\n");
            let _ = uart.write(b" AT+SWITCH - End session, listen for apps\r\n");
            let _ = uart.write(b" AT+MODE - Show radio mode\r\n");
            let _ = uart.write(b" AT+MODE=n - 1 Meshtastic 2 MeshCore 3 Reticulum\r\n");
            let _ = uart.write(b" AT+MCINFO - MeshCore identity/status\r\n");
            let _ = uart.write(b" AT+REPEATER - Repeater status\r\n");
            let _ = uart.write(b" AT+REPEATER=n - Enable(1)/disable(0)\r\n");
            let _ = uart.write(b" AT+MT - Meshtastic radio, clock, counters\r\n");
            let _ = uart.write(b" AT+RN - Reticulum radio, noise floor, queue\r\n");
            let _ = uart.write(b" AT+BT - Bluetooth name and paired devices\r\n");
            let _ = uart.write(b" AT+BTPAIR - Show a pairing PIN\r\n");
            let _ = uart.write(b" AT+RNG - Random number self-test\r\n");
            let _ = uart.write(b" AT+BTUNPAIR - Forget paired devices\r\n");
            let _ = uart.write(b" AT+NODES - Meshtastic node list\r\n");
            let _ = uart.write(b" AT+NODESAVE - Write node list to flash now\r\n");
            let _ = uart.write(b" AT+NODESCLEAR - Forget all nodes\r\n");
            let _ = uart.write(b"OK\r\n");
        } else if cmd.starts_with(b"AT+NODESAVE") {
            self.mt_save_nodes(millis());
            let _ = uart.write(b"OK\r\n");
        } else if cmd.starts_with(b"AT+NODESCLEAR") {
            self.meshtastic.db.clear();
            self.mt_save_nodes(millis());
            let _ = uart.write(b"OK\r\n");
        } else if cmd.starts_with(b"AT+NODES") {
            use core::fmt::Write;
            let now = millis();
            self.meshtastic.tick(now);
            let mut line: heapless::String<160> = heapless::String::new();
            let _ = write!(line, "Nodes: {}\r\n", self.meshtastic.db.len());
            let _ = uart.write(line.as_bytes());
            for n in self.meshtastic.db.nodes.iter() {
                line.clear();
                let age = n.heard_ms.map(|h| now.wrapping_sub(h) / 1000);
                let _ = write!(line, "!{:08x} ", n.num);
                match n.hops_away {
                    meshtastic::nodedb::HOPS_UNKNOWN => { let _ = write!(line, "hops ? "); }
                    h => { let _ = write!(line, "hops {} ", h); }
                }
                let _ = write!(line, "snr {:.1} rssi {} ", n.snr, n.rssi);
                match age {
                    Some(a) => { let _ = write!(line, "{}s ago ", a); }
                    None => { let _ = write!(line, "saved "); }
                }
                let _ = write!(
                    line,
                    "{}{}{}[{}] {}",
                    if n.public_key().is_some() { "K" } else { "-" },
                    if n.position.is_empty() { "-" } else { "P" },
                    if n.metrics.is_empty() { "-" } else { "T" },
                    n.short_name(),
                    n.long_name()
                );
                let _ = uart.write(line.as_bytes());
                let _ = uart.write(b"\r\n");
            }
            let _ = uart.write(b"OK\r\n");
        } else if cmd.starts_with(b"AT+MT") {
            use core::fmt::Write;
            let now = millis();
            self.meshtastic.tick(now);
            self.refresh_mt_metrics(now);
            let r = self.meshtastic.settings.radio();
            let st = &self.meshtastic.settings;
            let mut line: heapless::String<200> = heapless::String::new();
            let _ = write!(
                line,
                "Region {} preset {} slot {}\r\nFreq {} Hz SF{} BW{} CR4/{}\r\nPower {} dBm (SX1262 {} dBm) hop limit {} tx {}\r\n",
                st.region().name,
                st.default_channel_name(),
                r.slot.wrapping_add(1),
                r.freq_hz, r.sf, r.bw_hz, r.cr,
                r.power_dbm, sx_power_for(r.power_dbm), st.hop_limit,
                if st.tx_enabled { "on" } else { "off" }
            );
            let _ = uart.write(line.as_bytes());
            line.clear();
            let m = self.meshtastic.metrics;
            let _ = write!(
                line,
                "Clock {} ChUtil {:.1}% AirTx {:.2}%\r\nNodes {} decoded {} sent {} relayed {} blocked {} waiting-ack {}\r\nPKC {}\r\n",
                self.meshtastic.epoch_now(),
                m.channel_utilization, m.air_util_tx,
                self.meshtastic.db.len(), self.meshtastic.rx_count, self.meshtastic.tx_count,
                self.relay_count, self.mt_tx_blocked, self.mt_reliable.len(),
                if self.meshtastic.public_key.is_some() { "on" } else { "off" }
            );
            let _ = uart.write(line.as_bytes());
            line.clear();
            let _ = write!(
                line,
                "Role {} rebroadcast {} dupes {} relays cancelled {} bad {} stored {}\r\n",
                st.role, st.rebroadcast_mode, self.mt_dupes, self.relays_cancelled,
                self.stats.rx_errors, self.mt_mods.stored_messages()
            );
            let _ = uart.write(line.as_bytes());
            let _ = uart.write(b"OK\r\n");
        } else {
            let _ = uart.write(b"ERROR: Unknown command\r\n");
        }
    }

    /// Start an app session on the byte stream that is currently active.
    /// `hello` is the opening signature already received; it is replayed
    /// into the new protocol's parser so no byte of the app's first frame
    /// is lost.
    #[inline(never)]
    fn begin_serial_session(&mut self, protocol: Protocol, hello: &[u8], uart: &SerialIo) {
        let prev = self.serial_protocol;
        self.reset_protocol();
        self.serial_protocol = protocol;
        self.serial_source = uart.active();
        self.nus_session = self.nus_conn;
        let framing = match protocol {
            Protocol::Meshtastic => Framing::Meshtastic,
            Protocol::RNode => Framing::Kiss,
            Protocol::Companion => Framing::Companion,
            _ => Framing::None,
        };
        self.sniffer.set_framing(framing, hello);
        // Console text must never land inside an app's data stream.
        serialio::hold_mute(
            self.serial_source == SerialSource::UsbJtag && protocol != Protocol::AtCommand,
        );
        log::info!("App session: {} (was {})", protocol.name(), prev.name());
        match protocol {
            Protocol::Meshtastic => self.set_mode(Mode::Meshtastic),
            Protocol::RNode => self.set_mode(Mode::Reticulum),
            Protocol::Companion => {
                // Any earlier companion link (e.g. a phone on BLE) is replaced.
                self.meshcore.on_disconnect();
                self.mc_link = McLink::Serial(self.serial_source);
                self.set_mode(Mode::MeshCore);
            }
            Protocol::MeshCore => self.set_mode(Mode::MeshCore),
            _ => {}
        }
        for &b in hello {
            self.dispatch_serial_byte(b, uart);
        }
    }

    #[inline(never)]
    fn process_serial_byte(&mut self, byte: u8, uart: &SerialIo) {
        let now = millis();
        let from = (uart.active(), if uart.active() == SerialSource::BleNus { self.nus_conn } else { 0xFFFF });
        let owner = (
            self.serial_source,
            if self.serial_source == SerialSource::BleNus { self.nus_session } else { 0xFFFF },
        );
        if self.serial_protocol != Protocol::Unknown && from != owner {
            self.process_side_byte(byte, from, uart);
            return;
        }
        // "AT" typed between an app's frames after a pause opens the
        // console; inside a frame, or mid-stream, it is just data.
        // The pause opens a short window in which the command may arrive.
        if self.last_serial_rx == 0 || (now.wrapping_sub(self.last_serial_rx) as i32) > 1_000 {
            self.at_gate = Some(now);
        }
        let idle = self.at_gate.map_or(false, |t| now.wrapping_sub(t) < 3_000);
        self.last_serial_rx = now;

        // A different app saying hello takes over the port at once, even
        // while another protocol's session is latched on it.
        if let Some(hello) = self.sniffer.feed(byte, idle) {
            let target = match hello {
                Hello::Meshtastic => Protocol::Meshtastic,
                Hello::RNode => Protocol::RNode,
                Hello::Companion => Protocol::Companion,
                Hello::At => Protocol::AtCommand,
            };
            if target != self.serial_protocol {
                let mut sig = [0u8; 4];
                let hb = self.sniffer.hello_bytes(hello);
                let n = hb.len();
                sig[..n].copy_from_slice(hb);
                self.begin_serial_session(target, &sig[..n], uart);
                return;
            }
        }

        if self.serial_protocol == Protocol::Unknown {
            // Quick single-delimiter detection for KISS, the legacy bridge
            // framing and the AT console; Meshtastic and the MeshCore
            // companion are recognised by the sniffer above.
            let detected = self.router.transport(TransportType::UsbSerial).detector.feed(byte);
            match detected {
                Some(Protocol::RNode) => self.begin_serial_session(Protocol::RNode, &[0xC0], uart),
                Some(Protocol::MeshCore) => {
                    self.begin_serial_session(Protocol::MeshCore, &[0xAA, 0x55], uart)
                }
                Some(Protocol::AtCommand) => {
                    self.begin_serial_session(Protocol::AtCommand, b"AT", uart)
                }
                Some(_) => {
                    self.router.transport(TransportType::UsbSerial).detector.reset();
                }
                None => {}
            }
            return;
        }
        self.dispatch_serial_byte(byte, uart);
    }

    /// A byte from a port other than the one the app session is on. Another
    /// app saying hello there takes over; AT commands are answered on the
    /// side; the rest (a modem probe, a leftover) must not reach the
    /// session's parser.
    #[inline(never)]
    fn process_side_byte(&mut self, byte: u8, from: (SerialSource, u16), uart: &SerialIo) {
        if self.side_from != from {
            self.side_from = from;
            self.side_line.clear();
            self.side_sniffer.set_framing(Framing::None, &[]);
        }
        if let Some(hello) = self.side_sniffer.feed(byte, false) {
            let target = match hello {
                Hello::Meshtastic => Protocol::Meshtastic,
                Hello::RNode => Protocol::RNode,
                Hello::Companion => Protocol::Companion,
                Hello::At => return,
            };
            let mut sig = [0u8; 4];
            sig.copy_from_slice(self.side_sniffer.hello_bytes(hello));
            self.side_line.clear();
            self.side_sniffer.set_framing(Framing::None, &[]);
            self.begin_serial_session(target, &sig, uart);
            return;
        }
        match byte {
            b'\r' | b'\n' => {
                if self.side_line.starts_with(b"AT") {
                    core::mem::swap(&mut self.at_buffer, &mut self.side_line);
                    self.process_at_command(uart);
                    core::mem::swap(&mut self.at_buffer, &mut self.side_line);
                }
                self.side_line.clear();
            }
            0x20..=0x7E => {
                let _ = self.side_line.push(byte);
            }
            _ => self.side_line.clear(),
        }
    }

    #[inline(never)]
    fn dispatch_serial_byte(&mut self, byte: u8, uart: &SerialIo) {
        match self.serial_protocol {
            Protocol::MeshCore => {
                if let Some(frame) = self.meshcore_parser.feed(byte) {
                    self.handle_meshcore_frame(&frame, uart);
                }
            }
            Protocol::Companion => {
                if let Some(frame) = self.mc_usb.push(byte) {
                    self.handle_companion_cmd(&frame);
                }
            }
            Protocol::Meshtastic => {
                if let Some(frame) = self.meshtastic.feed_serial(byte) {
                    self.handle_meshtastic_frame(&frame, uart);
                }
            }
            Protocol::RNode => {
                if let Some(frame) = self.rnode.feed_serial(byte) {
                    self.handle_rnode_frame(&frame, uart);
                }
            }
            Protocol::AtCommand => {
                if byte == b'\r' || byte == b'\n' {
                    if !self.at_buffer.is_empty() {
                        self.process_at_command(uart);
                        self.at_buffer.clear();
                    }
                } else if byte >= 0x20 && byte < 0x7F {
                    let _ = self.at_buffer.push(byte);
                }
            }
            Protocol::Unknown => {}
        }
    }

    /// (frequency kHz, SF, bandwidth Hz, coding-rate denominator, antenna dBm)
    /// as actually programmed into the radio.
    fn radio_summary(&self) -> (u32, u8, u32, u8, i8) {
        let c = &self.radio.config;
        (
            c.frequency / 1000,
            c.spreading_factor,
            sx1262::bandwidth_hz(c.bandwidth).unwrap_or(0),
            c.coding_rate + 4,
            antenna_power_for(c.tx_power),
        )
    }

    #[inline(never)]
    fn configure_radio_for_protocol(&mut self, protocol: Protocol) {
        let config = match protocol {
            // MeshCore: whatever the app last configured (default is the
            // "USA/Canada" preset, 910.525 MHz SF7 BW62.5 CR5). Private sync
            // word 0x12, 16-symbol preamble, like every MeshCore radio.
            Protocol::MeshCore | Protocol::Companion => {
                let p = &self.meshcore.prefs;
                RadioConfig {
                    frequency: p.freq_khz.saturating_mul(1000),
                    spreading_factor: p.sf,
                    bandwidth: sx1262::bandwidth_code(p.bw_hz),
                    coding_rate: p.cr.saturating_sub(4).clamp(1, 4),
                    // The SX1262 level itself, as MeshCore sets it on
                    // this board (10 = about 22 dBm out, 22 = full power).
                    tx_power: p.tx_power_dbm.clamp(-9, 22),
                    sync_word: 0x12,
                    preamble_length: 16,
                    crc_enabled: true,
                    implicit_header: false,
                    ldro: None,
                }
            }
            // Meshtastic: region, preset and frequency slot from the saved
            // settings (default US LongFast: 906.875 MHz, SF11, 250 kHz,
            // CR 4/5), sync word 0x2B, 16-symbol preamble.
            // LDRO must MATCH the sender or nothing decodes: RadioLib enables it
            // only when the symbol time is >= 16 ms, and configure() applies
            // the same rule on top of this `false`.
            Protocol::Meshtastic => {
                let r = self.meshtastic.settings.radio();
                log::info!(
                    "[MT] radio {} Hz SF{} BW{} CR4/{} {} dBm (slot {})",
                    r.freq_hz, r.sf, r.bw_hz, r.cr, r.power_dbm, r.slot.wrapping_add(1)
                );
                RadioConfig {
                    frequency: r.freq_hz,
                    spreading_factor: r.sf,
                    bandwidth: sx1262::bandwidth_code(r.bw_hz),
                    coding_rate: r.cr.saturating_sub(4).clamp(1, 4),
                    tx_power: sx_power_for(r.power_dbm),
                    sync_word: 0x2B,
                    preamble_length: 16,
                    crc_enabled: true,
                    implicit_header: false,
                    ldro: None,
                }
            }
            Protocol::RNode => {
                let cfg = self.rnode.config();
                RadioConfig {
                    frequency: cfg.frequency,
                    spreading_factor: cfg.spreading_factor,
                    bandwidth: sx1262::bandwidth_code(cfg.bandwidth),
                    coding_rate: cfg.coding_rate.saturating_sub(4).clamp(1, 4),
                    tx_power: sx_power_for(cfg.tx_power),
                    sync_word: cfg.sync_word,
                    preamble_length: cfg.preamble_length,
                    crc_enabled: cfg.crc_enabled,
                    implicit_header: cfg.implicit_header,
                    // RNode's own rule (see should_enable_ldro), which
                    // differs from RadioLib's at 16.384 ms symbols.
                    ldro: Some(cfg.ldro),
                }
            }
            _ => return,
        };
        // Receiver options belong to Meshtastic's LoRa settings; the other
        // protocols always listen at full sensitivity.
        let mt = protocol == Protocol::Meshtastic;
        let st = &self.meshtastic.settings;
        self.radio.rx_boost = !mt || st.cfg(6, 13) != 0;
        self.radio.lna_bypass = mt && !st.lna_on();
        if let Err(e) = self.radio.configure(&config) {
            log::error!("Failed to configure radio: {:?}", e);
        }
        self.router.set_lora_protocol(match protocol {
            Protocol::Companion => Protocol::MeshCore,
            p => p,
        });
        self.air_busy_until = 0;

        // The radio may have just retuned; a relay queued for the old channel
        // must not go out on the new one.
        self.relays.clear();

        // configure() leaves the chip in standby. Without re-arming RX here the
        // radio goes deaf the moment an app selects a protocol -- which is what
        // made the node hear nothing over the air.
        self.rx_active = false;
        match self.radio.start_rx(0) {
            Ok(()) => {
                self.rx_active = true;
                log::info!("[RADIO] RX re-armed for {}", protocol.name());
            }
            Err(e) => log::error!("[RADIO] Failed to re-arm RX: {:?}", e),
        }
    }

    #[inline(never)]
    fn handle_meshcore_frame(&mut self, frame: &Frame, uart: &SerialIo) {
        match frame.command {
            Command::Ping => {
                let response = protocol::build_pong(frame.sequence);
                self.send_frame(uart, &response);
            }
            Command::Configure => {
                if let Some(config) = protocol::parse_config(&frame.data) {
                    match self.radio.configure(&config) {
                        Ok(()) => {
                            let response = protocol::build_config_ack(frame.sequence);
                            self.send_frame(uart, &response);
                        }
                        Err(_) => {
                            if let Some(response) = protocol::build_error(frame.sequence, "Config failed") {
                                self.send_frame(uart, &response);
                            }
                        }
                    }
                }
            }
            Command::Transmit => {
                if self.mode != Mode::MeshCore {
                    self.set_mode(Mode::MeshCore);
                }
                self.rx_active = false;
                match self.radio.transmit(&frame.data) {
                    Ok(()) => {
                        self.stats.tx_packets += 1;
                        let response = protocol::build_tx_done(frame.sequence);
                        self.send_frame(uart, &response);
                        let _ = self.radio.start_rx(0);
                        self.rx_active = true;
                    }
                    Err(e) => {
                        self.stats.tx_errors += 1;
                        let code = match e {
                            RadioError::TxTimeout => 1,
                            RadioError::BusyTimeout => 2,
                            _ => 255,
                        };
                        if let Some(response) = protocol::build_tx_error(frame.sequence, code) {
                            self.send_frame(uart, &response);
                        }
                        if self.radio.start_rx(0).is_ok() {
                            self.rx_active = true;
                        }
                    }
                }
            }
            Command::Version => {
                if let Some(response) = protocol::build_version_response(
                    frame.sequence,
                    FIRMWARE_VERSION,
                ) {
                    self.send_frame(uart, &response);
                }
            }
            Command::GetStats => {
                if let Some(response) = protocol::build_stats_response(
                    frame.sequence,
                    self.stats.tx_packets,
                    self.stats.rx_packets,
                    self.stats.tx_errors,
                    self.stats.rx_errors,
                ) {
                    self.send_frame(uart, &response);
                }
            }
            Command::Reset => {
                let _ = self.radio.init();
                self.rx_active = false;
                let response = protocol::build_pong(frame.sequence);
                self.send_frame(uart, &response);
            }
            _ => {
                if let Some(response) = protocol::build_error(frame.sequence, "Unknown command") {
                    self.send_frame(uart, &response);
                }
            }
        }
        if !self.rx_active && self.radio.state() == RadioState::Standby {
            if self.radio.start_rx(0).is_ok() {
                self.rx_active = true;
            }
        }
    }

    #[inline(never)]
    fn handle_meshtastic_frame(&mut self, frame: &MeshtasticFrame, uart: &SerialIo) {
        // A packet to send (ToRadio.packet, tag 0x0A) or a fresh config
        // request (want_config_id, tag 0x18) means the Meshtastic app is in
        // use: make sure the radio is too. Heartbeats alone do not pull the
        // radio away from another mode.
        if self.mode != Mode::Meshtastic
            && matches!(frame.payload.first().copied(), Some(0x0A) | Some(0x18))
        {
            self.set_mode(Mode::Meshtastic);
        }
        if frame.payload.first() == Some(&0x0A) {
            self.mode_used_at = millis();
        }
        self.meshtastic.tick(millis());
        match self.meshtastic.process_toradio(frame) {
            Some(meshtastic::ToRadioResponse::Inject(raw)) => {
                // From the MQTT server, by way of the phone.
                if self.mode == Mode::Meshtastic && self.route_rx_packet(&raw, 0, 0, uart) {
                    self.maybe_relay_packet(&raw, millis());
                }
            }
            Some(meshtastic::ToRadioResponse::LoRaPacket(tx_data)) => {
                self.mt_uplink(&tx_data, uart);
                if tx_data.len() >= 12 {
                    // Remember our own packet so its rebroadcasts by
                    // neighbours are not relayed or shown again.
                    let from = u32::from_le_bytes([tx_data[4], tx_data[5], tx_data[6], tx_data[7]]);
                    let id = u32::from_le_bytes([tx_data[8], tx_data[9], tx_data[10], tx_data[11]]);
                    self.mt_seen.insert(from, id);
                }
                // Wait briefly for a frame in progress to finish.
                let t0 = millis();
                while self.air_is_busy(millis()) && millis().wrapping_sub(t0) < 3000 {
                    if let Ok(irq) = self.radio.get_irq_status() {
                        if irq & (sx1262::irq::RX_DONE | sx1262::irq::CRC_ERR | sx1262::irq::HEADER_ERR) != 0 {
                            break;
                        }
                    }
                    FreeRtos::delay_ms(5);
                }
                let now = millis();
                let id = if tx_data.len() >= 12 {
                    u32::from_le_bytes([tx_data[8], tx_data[9], tx_data[10], tx_data[11]])
                } else {
                    0
                };
                if tx_data.len() >= 16 {
                    let to = u32::from_le_bytes([tx_data[0], tx_data[1], tx_data[2], tx_data[3]]);
                    log::info!(
                        "[MT] app packet {:08x} to !{:08x}: {} bytes, {}",
                        id, to, tx_data.len() - 16,
                        if tx_data[13] == 0 && to != 0xFFFF_FFFF { "public-key encrypted" } else { "channel encrypted" }
                    );
                }
                if self.mt_transmit(&tx_data, now) {
                    if tx_data.len() > 12 && tx_data[12] & 0x08 != 0 {
                        // want_ack: keep trying until someone hears it.
                        let wait = meshtastic::airtime::retransmit_ms(
                            self.airtime_ms(tx_data.len()),
                            self.mt_slot_ms(),
                        );
                        self.mt_reliable.track(id, &tx_data, now, wait);
                    }
                } else if id != 0 {
                    // Not sent (transmit off / duty limit / radio fault):
                    // tell the app instead of leaving the message "sending".
                    let tx_off = !self.meshtastic.settings.tx_enabled;
                    if tx_off {
                        self.warn_tx_off(now, uart);
                    }
                    let reason = if tx_off { meshtastic::ERR_NO_INTERFACE } else { meshtastic::ERR_DUTY_CYCLE };
                    if let Some(nak) = self.meshtastic.encode_app_nak(id, reason) {
                        self.send_meshtastic_response(&nak, uart);
                    }
                }
            }
            Some(meshtastic::ToRadioResponse::FromRadio(response)) => {
                self.send_meshtastic_response(&response, uart);
                self.flush_meshtastic_responses(uart);
            }
            None => {
            }
        }
        // Drain anything queued during handling (QueueStatus, ACKs, replies)
        self.flush_meshtastic_responses(uart);
        if !self.rx_active {
            if self.radio.start_rx(0).is_ok() {
                self.rx_active = true;
            }
        }
    }

    fn send_meshtastic_response(&mut self, response: &[u8], uart: &SerialIo) {
        if !self.mesh_from_ble {
            if let Some(serial_frame) = self.meshtastic.build_serial_frame(response) {
                let _ = uart.write(&serial_frame);
            }
        }
        // Only the app that asked gets the answer.
        if self.mesh_from_ble {
            self.meshtastic.rx_count = self.meshtastic.rx_count.wrapping_add(1);
            self.ble.send_reply(self.meshtastic.client, response, self.meshtastic.rx_count);
        }
    }

    /// One command frame from the MeshCore app (BLE or USB). Replies are
    /// queued inside the MeshCore engine and delivered by service_meshcore().
    #[inline(never)]
    fn handle_companion_cmd(&mut self, frame: &[u8]) {
        let now = millis();
        // Connecting, or asking for something to go on air, means the
        // MeshCore app is the one in use.
        const SENDS: [u8; 14] = [2, 3, 7, 25, 26, 27, 36, 50, 52, 55, 57, 62, 65, 16];
        let code = frame.first().copied().unwrap_or(0);
        if self.mode != Mode::MeshCore
            && (meshcore::MeshCore::looks_like_app_hello(frame) || SENDS.contains(&code))
        {
            self.set_mode(Mode::MeshCore);
        }
        if SENDS.contains(&code) {
            self.mode_used_at = now;
        }
        self.meshcore.stats.battery_mv = self.battery.voltage_mv as u16;
        self.meshcore.handle_cmd(frame, now);
    }

    /// Everything the MeshCore engine needs from the main loop: transmit
    /// what is due, hand frames to the app, persist changed settings.
    #[inline(never)]
    fn service_meshcore(&mut self, now: u32, serial: &SerialIo) {
        if self.mode == Mode::MeshCore && !self.air_is_busy(now) {
            if let Some(raw) = self.meshcore.poll_tx(now) {
                if self.radio_send(&raw) {
                    self.led.blip();
                }
            }
        }

        self.meshcore.pump(now);
        match self.mc_link {
            McLink::Serial(src) => {
                let mut n = 0;
                while let Some(f) = self.meshcore.pop_out_frame() {
                    serial.set_active(src);
                    let _ = serial.write(&meshcore::UsbFramer::encode(&f));
                    n += 1;
                    if n >= 6 {
                        break;
                    }
                }
            }
            McLink::Ble(conn) => {
                if !self.ble.is_connected(conn) {
                    log::info!("[MeshCore] app disconnected");
                    self.mc_link = McLink::None;
                    self.meshcore.on_disconnect();
                } else if let Some(len) = self.meshcore.peek_out_frame().map(|f| f.len()) {
                    // One frame per notification, so it has to fit the MTU;
                    // give the phone a moment to negotiate a bigger one.
                    let fits = match self.ble.nus_max_payload(conn) {
                        Some(mp) => mp >= len,
                        None => false,
                    };
                    let since = *self.mc_ble_wait_since.get_or_insert(now);
                    let waited = now.wrapping_sub(since);
                    if fits || waited > 3000 {
                        let f = self.meshcore.peek_out_frame().cloned().unwrap_or_default();
                        // Only drop the frame from the queue once the stack
                        // has taken it; otherwise retry on the next pass.
                        let sent = if fits {
                            self.ble.nus_send_frame(conn, &f)
                        } else {
                            self.ble.nus_send(conn, &f) > 0
                        };
                        if sent || waited > 6000 {
                            let _ = self.meshcore.pop_out_frame();
                            self.mc_ble_wait_since = None;
                        }
                    }
                } else {
                    self.mc_ble_wait_since = None;
                }
            }
            McLink::None => {
                while self.meshcore.pop_out_frame().is_some() {}
            }
        }

        if self.meshcore.radio_dirty {
            self.meshcore.radio_dirty = false;
            if self.mode == Mode::MeshCore {
                self.apply_radio_config();
                log::info!("[MeshCore] radio retuned by the app");
            }
        }
        if self.meshcore.prefs_dirty {
            self.meshcore.prefs_dirty = false;
            nvs::set_blob(NVS_KEY_MC_PREFS, &self.meshcore.prefs_blob());
            self.mc_last_rtc_save = now;
        }
        if self.meshcore.channels_dirty {
            self.meshcore.channels_dirty = false;
            nvs::set_blob(NVS_KEY_MC_CHANNELS, &self.meshcore.channels_blob());
        }
        if self.meshcore.identity_dirty {
            self.meshcore.identity_dirty = false;
            nvs::set_blob(NVS_KEY_MC_IDENT, &self.meshcore.ident.prv_key);
        }
        if self.meshcore.contacts_save_due(now) {
            self.meshcore.contacts_saved();
            self.save_mc_contacts();
        }
        if let Some(t) = self.meshcore.advert_blobs_dirty_at {
            if now.wrapping_sub(t) > MC_ADVERTS_SAVE_MS {
                self.meshcore.advert_blobs_dirty_at = None;
                nvs::set_bulk_blob(NVS_KEY_MC_ADVERTS, &self.meshcore.advert_blobs_blob());
            }
        }
        // Keep a recent wall-clock value in flash so adverts sent after a
        // reboot (before any app reconnects) are not seen as replays.
        if self.meshcore.clock_set_by_app && now.wrapping_sub(self.mc_last_rtc_save) > 1_800_000 {
            self.mc_last_rtc_save = now;
            nvs::set_blob(NVS_KEY_MC_PREFS, &self.meshcore.prefs_blob());
        }
        if self.meshcore.factory_reset_requested {
            for k in [NVS_KEY_MC_PREFS, NVS_KEY_MC_CHANNELS, NVS_KEY_MC_CONTACTS, NVS_KEY_MC_IDENT] {
                nvs::erase_key(k);
            }
            nvs::set_bulk_blob(NVS_KEY_MC_ADVERTS, &[]);
            nvs::set_bulk_blob(NVS_KEY_MC_CONTACTS, &[]);
            FreeRtos::delay_ms(300);
            unsafe { esp_idf_sys::esp_restart() };
        }
        if self.meshcore.reboot_requested {
            if self.meshcore.contacts_unsaved() {
                self.save_mc_contacts();
            }
            nvs::set_blob(NVS_KEY_MC_PREFS, &self.meshcore.prefs_blob());
            if self.meshcore.advert_blobs_dirty_at.is_some() {
                nvs::set_bulk_blob(NVS_KEY_MC_ADVERTS, &self.meshcore.advert_blobs_blob());
            }
            FreeRtos::delay_ms(200);
            unsafe { esp_idf_sys::esp_restart() };
        }

        if self.meshcore.last_message.seq != self.mc_seen_msg_seq {
            self.mc_seen_msg_seq = self.meshcore.last_message.seq;
            self.last_msg.from = self.meshcore.last_message.from.clone();
            self.last_msg.text = self.meshcore.last_message.text.clone();
            self.last_msg.count = self.last_msg.count.wrapping_add(1);
        }
    }

    /// Handle a raw Meshtastic ToRadio payload written to the BLE toRadio
    /// characteristic (BLE Meshtastic traffic is unframed protobuf, unlike the
    /// 0x94C3 serial framing).
    fn handle_meshtastic_ble(&mut self, conn: u16, data: &[u8], uart: &SerialIo) {
        let mut frame = MeshtasticFrame::new();
        if frame.payload.extend_from_slice(data).is_err() {
            return;
        }
        if data.first() == Some(&0x18) {
            self.ble.begin_setup(conn); // want_config_id
        }
        self.mesh_from_ble = true;
        self.meshtastic.client = conn;
        self.handle_meshtastic_frame(&frame, uart);
        self.meshtastic.client = meshtastic::APP_USB;
        self.mesh_from_ble = false;
    }

    fn flush_meshtastic_responses(&mut self, uart: &SerialIo) {
        while let Some(meshtastic::ToRadioResponse::FromRadio(response)) =
            self.meshtastic.poll_pending_response()
        {
            self.send_meshtastic_response(&response, uart);
            FreeRtos::delay_ms(10);
        }
    }

    #[inline(never)]
    fn handle_rnode_frame(&mut self, frame: &KissFrame, uart: &SerialIo) {
        self.rnode.set_now(millis());
        if frame.command == rnode::RNodeCommand::Detect as u8 {
            // A new host session. If an earlier host stopped reading
            // mid-frame, that half frame is still in the pipe and would
            // swallow this reply: an extra frame delimiter ends it first.
            let _ = uart.write(&[0xC0]);
        }
        if let Some(response) = self.rnode.process_frame(frame) {
            let encoded = response.encode();
            let _ = uart.write(&encoded);
        }
        if let Some(out) = self.rnode.take_output() {
            let _ = uart.write(&out);
        }
        self.rnode_actions();
        // RNS sends freq/bw/sf/cr, then RADIO_STATE(1). Storing them in
        // rnode.config alone leaves the SX1262 on stale parameters while
        // every getter echoes the new ones -- validateRadioState() passes
        // and the radio is on the wrong frequency (deaf, and TXing where
        // nobody listens). Push the config into the radio once online;
        // parameter changes while online reconfigure immediately.
        if self.rnode.take_config_dirty() && self.rnode.is_online() {
            // The host brought the interface up (or retuned it): Reticulum
            // is the app in use.
            self.set_mode(Mode::Reticulum);
        }
        if frame.command == KissCommand::DataFrame as u8 {
            if self.mode != Mode::Reticulum && self.rnode.is_online() {
                // Reticulum also sends by itself, with its app in the
                // background. That must not take the radio away from an app
                // someone is using.
                if millis().wrapping_sub(self.mode_used_at) < MODE_HOLD_MS {
                    log::info!("[RNode] frame dropped: {} is in use", self.mode.title());
                    return;
                }
                self.set_mode(Mode::Reticulum);
            }
            if self.rnode.get_tx_data(frame).is_some() {
                // Sent from service_rnode() once the channel is clear, as
                // RNode firmware does, instead of on top of whoever is
                // talking. A full queue drops the frame (Reticulum retries).
                if self.rn_txq.len() < RN_TXQ_MAX {
                    self.rn_txq.push_back(frame.data.to_vec());
                } else {
                    self.stats.tx_errors += 1;
                    log::warn!("[RNode] TX queue full, frame dropped");
                }
            }
        }
        if self.rnode.is_online() && !self.rx_active {
            if self.radio.start_rx(0).is_ok() {
                self.rx_active = true;
            }
        }
    }

    /// Things a Reticulum host asked for that need the rest of the firmware.
    #[inline(never)]
    fn rnode_actions(&mut self) {
        use rnode::RNodeAction;
        while let Some(action) = self.rnode.take_action() {
            match action {
                RNodeAction::Reset => {
                    log::info!("[RNode] host requested a reset");
                    FreeRtos::delay_ms(100);
                    unsafe { esp_idf_sys::esp_restart() };
                }
                RNodeAction::BtPair => {
                    self.bt_pair();
                }
                RNodeAction::BtUnpair => {
                    let ok = self.ble.unpair_all();
                    log::info!("[BLE] bonds cleared by host: {}", ok);
                }
                // Bluetooth stays up: it also serves the other two apps.
                RNodeAction::BtStart | RNodeAction::BtStop => {}
                RNodeAction::ConfSave => {
                    nvs::set_blob(NVS_KEY_RN_CFG, &self.rnode.conf_blob());
                    log::info!("[RNode] radio configuration saved");
                }
                RNodeAction::ConfDelete => {
                    nvs::erase_key(NVS_KEY_RN_CFG);
                    log::info!("[RNode] saved radio configuration deleted");
                }
                RNodeAction::Display => self.rn_fb_dirty = true,
            }
        }
    }

    /// Name this device advertises under in Reticulum mode.
    fn rnode_ble_name(&self) -> heapless::String<16> {
        self.ble_name("RNode")
    }

    /// Bluetooth name with the end of the node ID, so two boards differ.
    fn ble_name(&self, prefix: &str) -> heapless::String<16> {
        use core::fmt::Write;
        let mut n: heapless::String<16> = heapless::String::new();
        let _ = write!(n, "{} {:04X}", prefix, self.identity.node_id & 0xFFFF);
        n
    }

    fn current_ble_name(&self) -> heapless::String<16> {
        self.ble_name(if self.mode == Mode::Reticulum { "RNode" } else { "Igigi" })
    }

    /// Who may connect, from the settings of the active network's app.
    fn apply_pin_policy(&mut self) {
        let (pin, open) = match self.mode {
            Mode::Meshtastic => self.meshtastic.settings.bluetooth_pin(),
            Mode::MeshCore => (self.meshcore.prefs.ble_pin, false),
            Mode::Reticulum => (0, false),
        };
        self.ble.set_pin_policy(pin, open);
    }

    /// Choose a pairing PIN, show it, and tell a Reticulum host on the
    /// cable (it may pass it to the phone).
    fn bt_pair(&mut self) -> u32 {
        let pin = self.ble.begin_pairing();
        self.show_pin(pin, self.mode == Mode::Reticulum);
        if self.serial_protocol == Protocol::RNode && self.serial_source != SerialSource::BleNus {
            self.rnode.indicate_bt_pin(pin);
        }
        pin
    }

    fn show_pin(&mut self, pin: u32, rnode: bool) {
        use core::fmt::Write;
        let mut title: heapless::String<21> = heapless::String::new();
        let _ = write!(title, "Pair {}", self.ble_name(if rnode { "RNode" } else { "Igigi" }));
        let mut text: heapless::String<64> = heapless::String::new();
        let _ = write!(text, "PIN  {:03} {:03}     Enter it on the  phone or computer", pin / 1000, pin % 1000);
        self.bt_pin_shown = true;
        self.ui_note = Some((title, text, 60_000));
    }

    /// Idle-channel RSSI twice a second, averaged into a noise floor the
    /// way RNode firmware keeps it (x16 fixed point, ~8 s time constant).
    /// Reticulum hosts and the MeshCore app both show it.
    fn sample_noise(&mut self, now: u32) {
        if now.wrapping_sub(self.rn_rssi_at) < 500 || !self.rx_active {
            return;
        }
        self.rn_rssi_at = now;
        if let Ok(r) = self.radio.get_rssi() {
            self.rn_last_rssi = r;
            self.rn_wf_push(ui::wf_bar(r - lna_gain_db()));
            if !self.air_is_busy(now) {
                if self.rn_noise_acc == 0 {
                    self.rn_noise_acc = r as i32 * 16;
                } else {
                    self.rn_noise_acc += r as i32 - self.rn_noise_acc / 16;
                }
                self.rn_noise_floor = (self.rn_noise_acc / 16) as i16;
            }
        }
        self.meshcore.stats.noise_floor = self.rn_noise_floor;
    }

    fn rn_wf_push(&mut self, v: u8) {
        self.rn_wf[self.rn_wf_at] = v;
        self.rn_wf_at = (self.rn_wf_at + 1) % ui::WF_ROWS;
    }

    /// Reticulum housekeeping: channel measurements, the reports RNode
    /// firmware pushes to its host, and the transmit queue.
    #[inline(never)]
    fn service_rnode(&mut self, now: u32, uart: &SerialIo) {
        if self.mode != Mode::Reticulum {
            return;
        }
        self.rnode.set_now(now);
        let busy = self.air_is_busy(now);
        let lna = lna_gain_db();
        self.rnode.set_channel_rssi(self.rn_last_rssi - lna, self.rn_noise_floor - lna);
        let mv = self.battery.voltage_mv;
        self.rnode.set_battery_voltage(mv.min(u16::MAX as u32) as u16);
        // 1 discharging, 2 charging, as RNode firmware reports it.
        self.rnode.set_battery_state(if !self.battery.has_cell() || usb_host_present() { 2 } else { 1 });

        let attached = self.serial_protocol == Protocol::RNode;
        if attached && self.rnode.is_online() {
            self.rnode.periodic(now);
        }
        if let Some(out) = self.rnode.take_output() {
            if attached {
                uart.set_active(self.serial_source);
                let _ = uart.write(&out);
            }
        }
        self.rnode_actions();

        // Transmit queue: wait a DIFS plus a random number of slots after
        // the channel was last busy, then send if it is still clear.
        if self.rn_txq.is_empty() || !self.rnode.is_online() {
            self.rn_tx_due = None;
            return;
        }
        let due = match self.rn_tx_due {
            Some(d) => d,
            None => {
                let d = now.wrapping_add(self.rnode.csma_backoff_ms());
                self.rn_tx_due = Some(d);
                d
            }
        };
        if busy {
            // Someone is on the air: start the wait over once they finish.
            self.rn_tx_due = None;
            return;
        }
        if (now.wrapping_sub(due) as i32) < 0 {
            return;
        }
        if !self.rnode.airtime_allows_tx(now) {
            // The host's airtime limit is reached; look again shortly.
            self.rn_tx_due = Some(now.wrapping_add(250));
            return;
        }
        let Some(data) = self.rn_txq.pop_front() else { return };
        self.rn_tx_due = None;
        // RNode prepends a 1-byte header (sequence + split flag) to every
        // LoRa payload and splits at 254 bytes; without it a real RNode
        // would strip the first payload byte as "header".
        let fragments = self.rnode.make_ota_fragments(&data);
        self.rx_active = false;
        let mut ok = true;
        for frag in &fragments {
            if self.radio.transmit(frag).is_err() {
                ok = false;
                break;
            }
            self.rnode.note_tx(millis(), frag.len());
        }
        if ok {
            self.stats.tx_packets += 1;
            for _ in 0..3 {
                self.rn_wf_push(ui::WF_TX);
            }
        } else {
            self.stats.tx_errors += 1;
        }
        if self.radio.start_rx(0).is_ok() {
            self.rx_active = true;
        }
        self.air_busy_until = millis();
    }

    /// Anyone may ask for our name, position, telemetry or a route. Six
    /// answers in a row, then one every ten seconds, so that nobody can
    /// make this board fill the channel.
    fn mt_may_answer(&mut self, now: u32) -> bool {
        let (left, since) = &mut self.mt_answers;
        let earned = now.wrapping_sub(*since) / 10_000;
        if earned > 0 {
            *left = (*left as u32 + earned).min(6) as u8;
            *since = now;
        }
        let ok = *left > 0;
        *left = left.saturating_sub(1);
        ok
    }

    /// Deliver a received LoRa frame according to the mode the radio is in.
    /// Returns true if the frame may also be rebroadcast.
    #[inline(never)]
    fn route_rx_packet(&mut self, data: &[u8], rssi: i16, snr: i8, uart: &SerialIo) -> bool {
        // Output for the serial app goes to the stream its session is on.
        if self.serial_protocol != Protocol::Unknown {
            uart.set_active(self.serial_source);
        }
        match self.mode {
            Mode::MeshCore => {
                let now = millis();
                let snr_q4 = self.radio.last_snr_q4;
                self.meshcore.on_radio_rx(data, snr_q4, rssi, now);
                // Legacy raw bridge framing, if a host is using it.
                if self.serial_protocol == Protocol::MeshCore {
                    if let Some(frame) = protocol::build_receive(rssi, snr, data) {
                        self.send_frame(uart, &frame);
                    }
                }
                false
            }
            Mode::Meshtastic => {
                let now = millis();
                self.meshtastic.tick(now);
                // Bit 4: the packet came through the internet at some point.
                let via_mqtt = data.len() > 12 && data[12] & 0x10 != 0;
                if rssi != 0 {
                    let airtime = self.airtime_ms(data.len());
                    self.mt_air.add_rx(now, airtime);
                }
                if via_mqtt && self.meshtastic.settings.ignores_mqtt() {
                    return false;
                }
                if data.len() >= 16 {
                    let from = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
                    let id = u32::from_le_bytes([data[8], data[9], data[10], data[11]]);
                    if from == self.identity.node_id {
                        // A neighbour rebroadcasting our own packet: that is
                        // the mesh's implicit acknowledgement. Stop resending
                        // and tell the app.
                        self.mt_reliable.acked(id);
                        if id != self.mt_last_implicit_ack {
                            self.mt_last_implicit_ack = id;
                            if let Some(ack) = self.meshtastic.encode_app_ack(id) {
                                self.deliver_fromradio(&ack, uart);
                            }
                        }
                        return false;
                    }
                    if !self.mt_seen.insert(from, id) {
                        // A rebroadcast of something already handled.
                        self.mt_dupes += 1;
                        let to = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
                        self.cancel_relay_if(from, to, id, now);
                        // ... or its sender asking again, because our
                        // acknowledgement got lost: answer again.
                        let again = data[12] >> 5 == data[12] & 7 && data[12] & 8 != 0;
                        if to == self.identity.node_id && again {
                            if let Some(&(_, _, ch)) =
                                self.mt_acked.iter().find(|&&(f, i, _)| f == from && i == id)
                            {
                                if let Some(ack) = self.meshtastic.create_ack(from, id, ch) {
                                    self.mt_queue(ack, now.wrapping_add(150));
                                    log::info!("[MT] acknowledging {:08x} again", id);
                                }
                            }
                        }
                        return false;
                    }
                }
                // Quarter-dB SNR, as stock reports it.
                let snr_db = self.radio.last_snr_q4 as f32 / 4.0;
                let mut packet = match self.meshtastic.process_lora_packet(data, rssi as i32, snr_db) {
                    Some(p) => p,
                    None => {
                        log::warn!("[MT] LoRa packet dropped (parse failed)");
                        return true;
                    }
                };
                if self.meshtastic.is_ignored(packet.from) || self.meshtastic.settings.ignores(packet.from) {
                    return false;
                }
                self.mt_uplink(data, uart);
                if packet.to == self.identity.node_id {
                    // Remote control, by nodes the owner authorised.
                    if let Some(answer) = self.meshtastic.handle_remote_admin(&packet) {
                        self.mt_queue(answer, now.wrapping_add(150));
                        // Only if it changed something: refused commands
                        // must not hold up the owner's own changes.
                        if self.meshtastic.radio_dirty && self.mt_retune_at.is_none() {
                            self.mt_retune_at = Some(now.wrapping_add(5_000));
                        }
                        return false;
                    }
                }
                let me = self.identity.node_id;
                let for_us = packet.to == me;
                let decoded = match packet.payload {
                    meshtastic::PacketPayload::Decoded(ref d) => Some(d.clone()),
                    _ => None,
                };
                let mut relay_raw = !for_us
                    && self.meshtastic.relay_mode_allows(&packet)
                    && self.mt_mods.worth_relaying(&self.meshtastic, &packet, now);

                if for_us && packet.want_ack {
                    let reply = if decoded.is_some() {
                        // Direct message to this node: acknowledge it so
                        // the sender sees it delivered.
                        self.mt_acked[self.mt_acked_head] = (packet.from, packet.id, packet.channel);
                        self.mt_acked_head = (self.mt_acked_head + 1) % self.mt_acked.len();
                        self.meshtastic.create_ack(packet.from, packet.id, packet.channel)
                    } else if packet.channel == 0 {
                        // Public-key encrypted and we lack the sender's key
                        // (or hold a stale one): say so, and exchange node
                        // info right away so the next message gets through.
                        if self.mt_last_key_ask.map_or(true, |t| now.wrapping_sub(t) > 60_000) {
                            self.mt_last_key_ask = Some(now);
                            if let Some(info) = self.meshtastic.create_node_info_to(packet.from, 0, true) {
                                self.mt_queue(info, now.wrapping_add(900));
                                log::info!("[MT] cannot decrypt DM from !{:08x}: asking for its key", packet.from);
                            }
                        }
                        self.meshtastic.create_data_packet(
                            packet.from,
                            meshtastic::PortNum::Routing,
                            &[0x18, 35],
                            packet.id,
                            false,
                            0,
                        )
                    } else {
                        None
                    };
                    if let Some(r) = reply {
                        self.mt_queue(r, now.wrapping_add(150));
                    }
                }

                // A node we have no name for: ask it directly, as stock
                // firmware does, so the app can show who it is.
                if (decoded.is_some() || for_us)
                    && !self.meshtastic.knows_node(packet.from)
                    && packet.from != 0
                    && !self.mt_asked.iter().any(|&(n, t)| {
                        n == packet.from && now.wrapping_sub(t) < 600_000
                    })
                    && self.mt_out.len() < 4
                    && self.mt_air.channel_utilization(now) < 25.0
                {
                    self.mt_asked[self.mt_asked_head] = (packet.from, now);
                    self.mt_asked_head = (self.mt_asked_head + 1) % self.mt_asked.len();
                    // Stock gives up beyond hop_limit + 2 and otherwise asks
                    // with the default hop limit, which cannot reach a node
                    // four or five hops out. Ask with as many hops as the
                    // node's own packet needed to get here.
                    let cfg_hops = self.meshtastic.settings.hop_limit.clamp(1, 7);
                    let hops = meshtastic::hops_away(&packet);
                    let reachable = hops.map_or(true, |h| h <= cfg_hops + 2);
                    let ask = if reachable {
                        self.meshtastic.create_node_info_to(packet.from, 0, true)
                    } else {
                        None
                    };
                    if let Some(mut info) = ask {
                        if let Some(h) = hops.filter(|&h| h > cfg_hops) {
                            if info.len() > 12 {
                                let h = h.min(7);
                                info[12] = (info[12] & 0x18) | h | (h << 5);
                            }
                        }
                        let jitter = 1500 + (rng::random_u32() % 3000);
                        self.mt_queue(info, now.wrapping_add(jitter));
                        log::info!("[MT] asking !{:08x} for its node info", packet.from);
                    }
                }

                if let Some(ref d) = decoded {
                    use meshtastic::PortNum;
                    match d.port {
                        PortNum::Routing if for_us && d.request_id != 0 => {
                            // The destination's answer (ACK or error) to
                            // one of our packets: no more retries.
                            self.mt_reliable.acked(d.request_id);
                        }
                        PortNum::NodeInfo
                            if d.want_response
                                && self.mt_may_answer(now)
                                && (for_us
                                    || self
                                        .mt_last_nodeinfo_reply
                                        .map_or(true, |t| now.wrapping_sub(t) > 300_000)) =>
                        {
                            self.mt_last_nodeinfo_reply = Some(now);
                            if let Some(info) =
                                self.meshtastic.create_node_info_to(packet.from, packet.id, false)
                            {
                                let jitter = 400 + (rng::random_u32() % 1500);
                                self.mt_queue(info, now.wrapping_add(jitter));
                            }
                        }
                        PortNum::Position if for_us && d.want_response && self.mt_may_answer(now) => {
                            if let Some(p) =
                                self.meshtastic.create_own_position_packet(packet.from, packet.id, packet.channel)
                            {
                                self.mt_queue(p, now.wrapping_add(400));
                            }
                        }
                        PortNum::Telemetry if for_us && d.want_response && self.mt_may_answer(now) => {
                            self.refresh_mt_metrics(now);
                            if let Some(t) =
                                self.meshtastic.create_telemetry_packet(packet.from, packet.id)
                            {
                                self.mt_queue(t, now.wrapping_add(400));
                            }
                        }
                        PortNum::Traceroute => {
                            // Every node on the path records itself and the
                            // SNR it heard, in both directions.
                            if for_us && d.request_id == 0 && self.mt_may_answer(now) {
                                if let Some(r) = self.meshtastic.create_traceroute_reply(&packet) {
                                    self.mt_queue(r, now.wrapping_add(300));
                                    log::info!("[MT] traceroute from !{:08x} answered", packet.from);
                                }
                            }
                            if let Some(route) = self.meshtastic.alter_traceroute(&packet) {
                                if let Some(altered) = self.meshtastic.with_payload(&packet, &route) {
                                    packet = altered;
                                    if relay_raw {
                                        relay_raw = false;
                                        let my_turn = data[14] == 0 || data[14] == me as u8;
                                        if self.mt_may_relay() && my_turn {
                                            if let Some(frame) = self.meshtastic.encode_for_relay(&packet) {
                                                let direct = meshtastic::hops_away(&packet) == Some(0);
                                                self.queue_relay(frame, packet.from, direct, now);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        PortNum::TextMessage | PortNum::Alert | PortNum::DetectionSensor => {
                            use core::fmt::Write;
                            self.last_msg.from.clear();
                            let name = self
                                .meshtastic
                                .db
                                .get(packet.from)
                                .map(|n| n.long_name())
                                .unwrap_or("");
                            if name.is_empty() {
                                let _ = write!(self.last_msg.from, "!{:08x}", packet.from);
                            } else {
                                for c in name.chars() {
                                    if self.last_msg.from.push(c).is_err() {
                                        break;
                                    }
                                }
                            }
                            self.last_msg.text.clear();
                            if let Ok(t) = core::str::from_utf8(&d.payload) {
                                for c in t.chars() {
                                    if self.last_msg.text.push(c).is_err() {
                                        break;
                                    }
                                }
                            }
                            self.last_msg.count = self.last_msg.count.wrapping_add(1);
                        }
                        _ => {}
                    }
                }
                let out = self.mt_mods.on_packet(&mut self.meshtastic, &packet, now, &mut BoardPins);
                self.mt_emit(out, now, uart);
                match meshtastic::encode_fromradio_packet(&packet) {
                    Some(from_radio) => self.deliver_fromradio(&from_radio, uart),
                    None => log::warn!("[MT] decoded but FromRadio encode failed"),
                }
                // Packets addressed to us end here; everything else may be
                // rebroadcast.
                relay_raw
            }
            Mode::Reticulum => {
                // RSSI and SNR first, then the packet: that is the order
                // RNode firmware reports them in, and Reticulum attaches the
                // readings to the packet that follows.
                // process_lora_packet strips the RNode OTA header and returns
                // None while a split packet is still being reassembled.
                self.rnode.note_rx(millis(), data.len());
                // Only while the host has the radio switched on: RNode
                // firmware is silent otherwise.
                if self.serial_protocol == Protocol::RNode && self.rnode.is_online() {
                    if let Some(frame) = self.rnode.process_lora_packet(data, rssi - lna_gain_db(), snr) {
                        let mut stats: Vec<u8, 16> = Vec::new();
                        if let Some(f) = self.rnode.rssi_frame() {
                            let _ = stats.extend_from_slice(&f.encode());
                        }
                        if let Some(f) = self.rnode.snr_frame() {
                            let _ = stats.extend_from_slice(&f.encode());
                        }
                        // The two short frames also tell us whether anyone
                        // is reading; a packet is not written to a host
                        // that has gone away.
                        if uart.write_probe(&stats) {
                            let _ = uart.write(&frame.encode());
                        }
                    }
                }
                false
            }
        }
    }

    /// Hand a FromRadio message to whichever Meshtastic app is attached.
    fn deliver_fromradio(&mut self, from_radio: &[u8], uart: &SerialIo) {
        if self.serial_protocol == Protocol::Meshtastic {
            uart.set_active(self.serial_source);
            if let Some(serial_frame) = self.meshtastic.build_serial_frame(from_radio) {
                let _ = uart.write(&serial_frame);
            }
        }
        if self.ble.has_meshtastic_client() {
            self.meshtastic.rx_count = self.meshtastic.rx_count.wrapping_add(1);
            self.ble.send_packet_to_all(from_radio, self.meshtastic.rx_count);
        }
    }

    /// Queue one of our own Meshtastic frames for transmission at `due`.
    fn mt_queue(&mut self, pkt: Vec<u8, 256>, due: u32) {
        if pkt.len() >= 12 {
            let from = u32::from_le_bytes([pkt[4], pkt[5], pkt[6], pkt[7]]);
            let id = u32::from_le_bytes([pkt[8], pkt[9], pkt[10], pkt[11]]);
            self.mt_seen.insert(from, id);
        }
        let _ = self.mt_out.push((due, pkt));
    }

    /// Transmit a Meshtastic frame, honouring "transmit enabled" and the
    /// region's duty-cycle limit, and account for the airtime.
    fn mt_transmit(&mut self, data: &[u8], now: u32) -> bool {
        let (tx_enabled, duty, override_duty) = {
            let s = &self.meshtastic.settings;
            (s.tx_enabled, s.region().duty, s.override_duty_cycle)
        };
        if self.mode == Mode::Meshtastic {
            if !tx_enabled {
                self.mt_tx_blocked += 1;
                return false;
            }
            if duty < 100.0 && !override_duty && self.mt_air.air_util_tx(now) >= duty {
                self.mt_tx_blocked += 1;
                log::warn!("[MT] duty-cycle limit reached, not transmitting");
                return false;
            }
        }
        let airtime = self.airtime_ms(data.len());
        let ok = self.radio_send(data);
        if ok {
            self.mt_air.add_tx(now, airtime);
        }
        ok
    }

    /// Refresh this node's own device metrics.
    fn refresh_mt_metrics(&mut self, now: u32) {
        let cu = self.mt_air.channel_utilization(now);
        let tx = self.mt_air.air_util_tx(now);
        // No cell on the JST connector reads well under a volt: report
        // "powered" (101) the way stock does.
        let has_battery = self.battery.has_cell();
        self.meshtastic.link = meshtastic::LinkStatus {
            ble: self.ble.has_meshtastic_client(),
            serial: self.serial_protocol == Protocol::Meshtastic,
        };
        self.meshtastic.counters = meshtastic::Counters {
            tx: self.stats.tx_packets,
            rx: self.stats.rx_packets,
            rx_bad: self.stats.rx_errors,
            rx_dupe: self.mt_dupes,
            relayed: self.relay_count,
            relay_cancelled: self.relays_cancelled,
            tx_dropped: self.mt_tx_blocked,
            heap_total: unsafe { esp_idf_sys::heap_caps_get_total_size(esp_idf_sys::MALLOC_CAP_8BIT) } as u32,
            heap_free: unsafe { esp_idf_sys::esp_get_free_heap_size() },
            noise_floor: self.rn_noise_floor as i32,
        };
        let m = &mut self.meshtastic.metrics;
        m.channel_utilization = cu;
        m.air_util_tx = tx;
        m.uptime_secs = now / 1000;
        m.battery_level = if has_battery { self.battery.percentage.min(100) } else { 101 };
        m.voltage = if has_battery { self.battery.voltage_mv as f32 / 1000.0 } else { 0.0 };
    }

    #[inline(never)]
    fn mt_save_nodes(&mut self, now: u32) {
        let blob = self.meshtastic.nodedb_blob();
        if nvs::set_bulk_blob(NVS_KEY_MT_NODES, &blob) {
            log::info!("[MT] node list saved ({} nodes, {} bytes)", self.meshtastic.db.len(), blob.len());
        } else {
            log::warn!("[MT] node list save failed ({} bytes)", blob.len());
        }
        self.meshtastic.db.dirty = false;
        self.meshtastic.db.dirty_new = false;
        self.mt_nodes_saved_at = now;
    }

    /// The contact list goes in the big partition: a full one is 24 kB, and
    /// NVS needs room for the old and the new copy at once. Up to v1.6.0 it
    /// was in the 24 kB settings partition, where saving failed from roughly
    /// 50 contacts on. That old copy is removed once the new one is safe.
    fn save_mc_contacts(&mut self) {
        let blob = self.meshcore.contacts_blob();
        if nvs::set_bulk_blob(NVS_KEY_MC_CONTACTS, &blob) {
            nvs::erase_key(NVS_KEY_MC_CONTACTS);
        } else if !nvs::set_blob(NVS_KEY_MC_CONTACTS, &blob) {
            log::warn!("[MeshCore] contact list save failed ({} bytes)", blob.len());
        }
    }

    fn save_mt_ext(&mut self) {
        self.meshtastic.settings.ext_dirty = false;
        self.mt_ext_save_due = None;
        let blob = self.meshtastic.settings.ext_blob();
        if nvs::set_bulk_blob(NVS_KEY_MT_EXT, &blob) || nvs::set_blob(NVS_KEY_MT_EXT, &blob) {
            log::info!("[MT] module settings saved ({} bytes)", blob.len());
        } else {
            log::warn!("[MT] module settings could not be saved ({} bytes)", blob.len());
        }
    }

    /// Settings that act on the board itself rather than on the radio.
    fn apply_board_settings(&mut self) {
        let st = &self.meshtastic.settings;
        self.led.disabled = st.cfg(1, 12) != 0;
        let ratio = f32::from_bits(st.cfg(3, 3));
        self.battery.ratio = (ratio.is_finite() && (2.0..=10.0).contains(&ratio)).then_some(ratio);
    }

    fn mt_backup(&mut self, what: meshtastic::Backup) {
        use meshtastic::pb;
        match what {
            meshtastic::Backup::Save => {
                let mut w = pb::W::new();
                w.bytes(1, &self.meshtastic.settings.to_blob())
                    .bytes(2, &self.meshtastic.settings.ext_blob())
                    .bytes(3, &self.meshtastic.owner_blob());
                let ok = nvs::set_bulk_blob(NVS_KEY_MT_BACKUP, &w.0);
                log::info!("[MT] settings backup {}", if ok { "saved" } else { "FAILED" });
            }
            meshtastic::Backup::Restore => {
                let Some(b) = nvs::get_bulk_blob(NVS_KEY_MT_BACKUP) else {
                    log::warn!("[MT] no settings backup on this board");
                    return;
                };
                self.meshtastic.load_settings(pb::find_bytes(&b, 1).unwrap_or(&[]));
                self.meshtastic.settings.load_ext(pb::find_bytes(&b, 2).unwrap_or(&[]));
                self.meshtastic.settings.lna_fixed = FEM_TYPE.load(Ordering::Relaxed) != 2;
                self.meshtastic.load_owner(pb::find_bytes(&b, 3).unwrap_or(&[]));
                self.meshtastic.settings.dirty = true;
                self.meshtastic.settings.ext_dirty = true;
                self.meshtastic.owner_dirty = true;
                self.meshtastic.radio_dirty = true;
                log::info!("[MT] settings backup restored");
            }
            meshtastic::Backup::Remove => {
                nvs::set_bulk_blob(NVS_KEY_MT_BACKUP, &[]);
            }
        }
    }

    /// Write everything that is normally saved lazily.
    fn save_all(&mut self, now: u32) {
        nvs::set_blob(NVS_KEY_MT_CFG, &self.meshtastic.settings.to_blob());
        if self.meshtastic.settings.ext_dirty || self.mt_ext_save_due.is_some() {
            self.save_mt_ext();
        }
        if self.meshtastic.owner_dirty {
            nvs::set_blob(NVS_KEY_MT_OWNER, &self.meshtastic.owner_blob());
        }
        if self.meshtastic.db.dirty || self.meshtastic.db.dirty_new {
            self.mt_save_nodes(now);
        }
        nvs::set_blob(NVS_KEY_MC_PREFS, &self.meshcore.prefs_blob());
        if self.meshcore.channels_dirty {
            nvs::set_blob(NVS_KEY_MC_CHANNELS, &self.meshcore.channels_blob());
        }
        if self.meshcore.contacts_unsaved() {
            self.save_mc_contacts();
        }
        if self.meshcore.advert_blobs_dirty_at.is_some() {
            nvs::set_bulk_blob(NVS_KEY_MC_ADVERTS, &self.meshcore.advert_blobs_blob());
        }
    }

    fn mt_app_attached(&self) -> bool {
        self.serial_protocol == Protocol::Meshtastic || self.ble.has_meshtastic_client()
    }

    /// Meshtastic housekeeping: settings and node-list persistence, the
    /// paced config download, periodic node info / telemetry / position,
    /// retransmissions, and sending queued frames when the channel is clear.
    #[inline(never)]
    fn service_meshtastic(&mut self, now: u32, uart: &SerialIo) {
        self.meshtastic.tick(now);

        // --- consequences of what the app changed ---
        let retune_ok = self.mt_retune_at.map_or(true, |t| (now.wrapping_sub(t) as i32) >= 0);
        if retune_ok {
            self.mt_retune_at = None;
        }
        if self.meshtastic.radio_dirty && retune_ok {
            self.meshtastic.radio_dirty = false;
            if !self.meshtastic.settings.tx_enabled {
                self.warn_tx_off(now, uart);
            }
            if self.mode == Mode::Meshtastic {
                self.apply_radio_config();
                self.mt_next_nodeinfo = now.wrapping_add(5_000);
                self.mt_ask_replies = true;
            }
        }
        if self.meshtastic.settings.dirty {
            self.meshtastic.settings.dirty = false;
            // Apps send settings in bursts: save once they stop.
            self.mt_cfg_save_due = Some(now.wrapping_add(1_500));
        }
        if self.meshtastic.settings.ext_dirty {
            self.meshtastic.settings.ext_dirty = false;
            self.mt_ext_save_due = Some(now.wrapping_add(1_500));
            self.apply_board_settings();
        }
        if self.mt_ext_save_due.map_or(false, |due| (now.wrapping_sub(due) as i32) >= 0) {
            self.save_mt_ext();
        }
        if let Some(what) = self.meshtastic.backup.take() {
            self.mt_backup(what);
        }
        match self.meshtastic.key_change.take() {
            Some(Some(k)) => {
                nvs::set_blob(NVS_KEY_MT_KEY, &k);
                log::info!("[MT] encryption key imported");
            }
            Some(None) => nvs::erase_key(NVS_KEY_MT_KEY),
            None => {}
        }
        if let Some(due) = self.mt_cfg_save_due {
            if (now.wrapping_sub(due) as i32) >= 0 {
                self.mt_cfg_save_due = None;
                nvs::set_blob(NVS_KEY_MT_CFG, &self.meshtastic.settings.to_blob());
                log::info!("[MT] settings saved");
            }
        }
        if self.meshtastic.owner_dirty {
            self.meshtastic.owner_dirty = false;
            nvs::set_blob(NVS_KEY_MT_OWNER, &self.meshtastic.owner_blob());
            self.meshtastic.announce_user = true;
        }
        if self.meshtastic.announce_user {
            // Let the mesh know the new name / role.
            self.meshtastic.announce_user = false;
            self.mt_next_nodeinfo = now.wrapping_add(3_000);
        }
        if self.meshtastic.announce_position {
            self.meshtastic.announce_position = false;
            self.mt_next_position = now.wrapping_add(4_000);
        }
        if let Some(secs) = self.meshtastic.reboot_in_secs.take() {
            self.mt_reboot_at = Some(now.wrapping_add(secs.saturating_mul(1000)));
        }
        if let Some(secs) = self.meshtastic.shutdown_in_secs.take() {
            self.mt_shutdown_at = Some(now.wrapping_add(secs.saturating_mul(1000)));
        }
        if self.mt_shutdown_at.map_or(false, |at| (now.wrapping_sub(at) as i32) >= 0) {
            self.mt_shutdown_at = None;
            log::info!("[MT] switched off by the app");
            self.power_off = Some(0);
        }
        // "Shut down after so long without external power". A plain charger
        // cannot be told from none except by the cell's voltage.
        let limit = self.meshtastic.settings.cfg(3, 2);
        if limit > 0 && self.battery.has_cell() && !self.battery.is_charging && !usb_host_present() {
            let since = *self.on_battery_since.get_or_insert(now);
            if now.wrapping_sub(since) / 1000 >= limit {
                self.on_battery_since = None;
                log::info!("[MT] {} s without external power: switching off", limit);
                self.power_off = Some(0);
            }
        } else {
            self.on_battery_since = None;
        }
        if let Some(at) = self.mt_reboot_at {
            if (now.wrapping_sub(at) as i32) >= 0 {
                log::info!("[MT] reboot requested by the app");
                nvs::set_blob(NVS_KEY_MT_CFG, &self.meshtastic.settings.to_blob());
                self.save_mt_ext();
                self.mt_save_nodes(now);
                FreeRtos::delay_ms(200);
                unsafe { esp_idf_sys::esp_restart() };
            }
        }

        // --- node list to flash: soon after something new, hourly otherwise ---
        let since_save = now.wrapping_sub(self.mt_nodes_saved_at);
        if (self.meshtastic.db.dirty_new && since_save > MT_NODES_SAVE_NEW_MS)
            || (self.meshtastic.db.dirty && since_save > MT_NODES_SAVE_ANY_MS)
        {
            if !self.air_is_busy(now) {
                self.mt_save_nodes(now);
            }
        }

        if now.wrapping_sub(self.mt_next_metrics) >= 5_000 {
            self.mt_next_metrics = now;
            self.refresh_mt_metrics(now);
        }

        // --- an app just connected ---
        if self.meshtastic.config_requests != self.mt_seen_config_requests {
            self.mt_seen_config_requests = self.meshtastic.config_requests;
            self.mt_next_app_telemetry = Some(now.wrapping_add(4_000));
            self.tx_off_warned = None;
            // At most every five minutes, ask the neighbourhood to identify
            // itself so the node list fills while the user is looking at it.
            if self.mt_last_ask.map_or(true, |t| now.wrapping_sub(t) > 300_000) {
                self.mt_ask_replies = true;
                self.mt_next_nodeinfo = now.wrapping_add(3_000);
            }
        }
        // The node list part of the config download, a few frames at a
        // time so a Bluetooth link is never overrun.
        for client in self.meshtastic.dump_clients() {
            if client != meshtastic::APP_USB && !self.ble.is_connected(client) {
                self.meshtastic.end_dump(client);
                continue;
            }
            for _ in 0..8 {
                if client == meshtastic::APP_USB {
                    let Some(fr) = self.meshtastic.poll_dump(client) else { break };
                    if let Some(framed) = self.meshtastic.build_serial_frame(&fr) {
                        uart.set_active(self.serial_source);
                        let _ = uart.write(&framed);
                    }
                } else {
                    if !self.ble.phone_has_room(client) {
                        break;
                    }
                    let Some(fr) = self.meshtastic.poll_dump(client) else { break };
                    self.meshtastic.rx_count = self.meshtastic.rx_count.wrapping_add(1);
                    self.ble.send_reply(client, &fr, self.meshtastic.rx_count);
                    if !self.meshtastic.dump_clients().contains(&client) {
                        self.ble.end_setup(client, self.meshtastic.rx_count);
                    }
                }
            }
        }
        self.ble.nudge_phones(now, self.meshtastic.rx_count);
        // Our own battery / channel figures for the app.
        if let Some(due) = self.mt_next_app_telemetry {
            if (now.wrapping_sub(due) as i32) >= 0 {
                if self.mt_app_attached() && !self.meshtastic.dump_pending() {
                    self.refresh_mt_metrics(now);
                    if let Some(fr) = self.meshtastic.own_telemetry_fromradio() {
                        self.deliver_fromradio(&fr, uart);
                    }
                    if let Some(fr) = self.meshtastic.local_stats_fromradio() {
                        self.deliver_fromradio(&fr, uart);
                    }
                    if !self.meshtastic.settings.tx_enabled {
                        self.warn_tx_off(now, uart);
                    }
                    self.mt_next_app_telemetry = Some(now.wrapping_add(MT_APP_TELEMETRY_INTERVAL_MS));
                } else if !self.mt_app_attached() {
                    self.mt_next_app_telemetry = None;
                }
            }
        }

        if self.mode != Mode::Meshtastic {
            return;
        }

        // --- periodic broadcasts ---
        if (now.wrapping_sub(self.mt_next_nodeinfo) as i32) >= 0 {
            let every = self.meshtastic.settings.node_info_secs.clamp(3600, 86_400) * 1000;
            self.mt_next_nodeinfo = now.wrapping_add(every);
            let ask = core::mem::replace(&mut self.mt_ask_replies, false);
            if ask {
                self.mt_last_ask = Some(now);
            }
            if let Some(info) = self.meshtastic.create_node_info_to(0xFFFF_FFFF, 0, ask) {
                self.mt_queue(info, now);
                log::info!("[MT] node info broadcast queued (ask replies: {})", ask);
            }
        }
        // Routine broadcasts wait for a quiet channel (stock: under 25 %).
        let polite = self.mt_air.channel_utilization(now) < 25.0;
        if (now.wrapping_sub(self.mt_next_telemetry) as i32) >= 0 && !polite {
            self.mt_next_telemetry = now.wrapping_add(60_000);
        }
        if (now.wrapping_sub(self.mt_next_telemetry) as i32) >= 0 {
            use meshtastic::settings::module::TELEMETRY;
            let secs = match self.meshtastic.settings.module(TELEMETRY, 1) {
                0 => 3600,
                s => s.clamp(1800, 86_400),
            };
            self.mt_next_telemetry = now.wrapping_add(secs * 1000);
            self.refresh_mt_metrics(now);
            if !self.meshtastic.settings.module_on(TELEMETRY, 14) {
                // "Send device telemetry" is off: the app still gets ours.
            } else if let Some(t) = self.meshtastic.create_telemetry_packet(0xFFFF_FFFF, 0) {
                self.mt_queue(t, now);
                log::info!("[MT] device telemetry broadcast queued");
            }
        }
        if (now.wrapping_sub(self.mt_next_position) as i32) >= 0 {
            let every = self.meshtastic.settings.position_secs.clamp(900, 86_400) * 1000;
            self.mt_next_position = now.wrapping_add(every);
            // Only a fixed position is ours to repeat; a phone's position
            // is broadcast by the app itself.
            if self.meshtastic.settings.fixed_position {
                if let Some(p) = self.meshtastic.create_position_packet() {
                    self.mt_queue(p, now);
                    log::info!("[MT] position broadcast queued");
                }
            }
        }

        let channel_use = self.mt_air.channel_utilization(now);
        let out = self.mt_mods.tick(&mut self.meshtastic, now, channel_use, &mut BoardPins);
        for o in &out {
            if let meshtastic::modules::Out::Air(f, _) = o {
                self.mt_uplink(f, uart);
            }
        }
        self.mt_emit(out, now, uart);

        if self.air_is_busy(now) {
            return;
        }

        // --- retransmit what nobody acknowledged ---
        let wait = meshtastic::airtime::retransmit_ms(self.airtime_ms(60), self.mt_slot_ms());
        match self.mt_reliable.due(now, wait) {
            Some(meshtastic::reliable::Due::Resend(frame)) => {
                log::info!("[MT] no ack yet, sending again ({} bytes)", frame.len());
                if self.mt_transmit(&frame, now) {
                    self.led.blip();
                }
                return;
            }
            Some(meshtastic::reliable::Due::GiveUp(id)) => {
                log::info!("[MT] packet {:08x} was never acknowledged", id);
                // Routing.Error MAX_RETRANSMIT
                if let Some(nak) = self.meshtastic.encode_app_nak(id, 5) {
                    self.deliver_fromradio(&nak, uart);
                }
            }
            None => {}
        }

        if let Some(i) = self
            .mt_out
            .iter()
            .position(|(due, _)| (now.wrapping_sub(*due) as i32) >= 0)
        {
            let (_, pkt) = self.mt_out.swap_remove(i);
            if self.mt_transmit(&pkt, now) {
                self.led.blip();
            }
        }
    }

    /// "Tell the mesh I am here" for whichever network is active.
    /// Returns a short line for the display.
    fn announce(&mut self, now: u32) -> &'static str {
        match self.mode {
            Mode::MeshCore => {
                if self.meshcore.send_self_advert(true, now) {
                    "Advert queued"
                } else {
                    "Queue full"
                }
            }
            Mode::Meshtastic => {
                self.mt_next_nodeinfo = now;
                "Node info queued"
            }
            Mode::Reticulum => "Host announces",
        }
    }

    /// Mode-specific facts for the OLED "Mesh" page.
    #[inline(never)]
    fn mesh_lines(&self) -> [heapless::String<21>; 4] {
        use core::fmt::Write;
        let mut l: [heapless::String<21>; 4] = Default::default();
        match self.mode {
            Mode::MeshCore => {
                let mc = &self.meshcore;
                let _ = write!(l[0], "Contacts {}/{}", mc.num_contacts(), meshcore::node::MAX_CONTACTS);
                let ch = mc.channels.iter().filter(|c| !c.is_empty()).count();
                let _ = write!(l[1], "Channels {}  Queue {}", ch, mc.outbound_len());
                let _ = write!(l[2], "Waiting msgs {}", mc.offline_queue_len());
                let _ = write!(
                    l[3],
                    "Repeat {}  Dups {}",
                    if mc.prefs.client_repeat != 0 { "on" } else { "off" },
                    mc.stats.flood_dups + mc.stats.direct_dups
                );
            }
            Mode::Meshtastic => {
                let st = &self.meshtastic.settings;
                let _ = write!(
                    l[0],
                    "{} {} N{}",
                    st.default_channel_name(),
                    st.region().name,
                    self.meshtastic.db.len()
                );
                let _ = write!(l[1], "Decoded {}", self.meshtastic.rx_count);
                let _ = write!(l[2], "Sent {}", self.meshtastic.tx_count);
                if st.tx_enabled {
                    let _ = write!(
                        l[3],
                        "Relay {}  n={}",
                        if self.mt_may_relay() { "on" } else { "off" },
                        self.relay_count
                    );
                } else {
                    let _ = write!(l[3], "!! TRANSMIT IS OFF !!");
                }
            }
            Mode::Reticulum => {
                let _ = write!(
                    l[0],
                    "Host {}",
                    if self.serial_protocol == Protocol::RNode { "attached" } else { "not attached" }
                );
                let _ = write!(l[1], "Radio {}", if self.rnode.is_online() { "online" } else { "offline" });
                let _ = write!(l[2], "RX {}  TX {}", self.stats.rx_packets, self.stats.tx_packets);
                if self.ble.bond_count() > 0 {
                    let _ = write!(l[3], "{} paired", self.rnode_ble_name());
                } else {
                    let _ = write!(l[3], "{}", self.rnode_ble_name());
                }
            }
        }
        l
    }

    fn send_frame(&self, uart: &SerialIo, frame: &Frame) {
        let encoded = frame.encode();
        let _ = uart.write(&encoded);
    }

    fn encrypt_for_tx(
        &mut self,
        plaintext: &[u8],
        recipient_public: &[u8; 32],
        use_onion: bool,
    ) -> Result<Vec<u8, 237>, CryptoError> {
        let session = match self.session_manager.get_session(recipient_public) {
            Some(s) => s,
            None => {
                let shared = crypto::x25519::x25519(&self.identity.private_key, recipient_public);
                let params = SessionParams {
                    shared_secret: shared,
                    our_private: self.identity.private_key,
                    their_public: *recipient_public,
                    is_initiator: true,
                };
                self.session_manager.create_session(params);
                self.session_manager.get_session(recipient_public)
                    .ok_or(CryptoError::SessionError)?
            }
        };
        let (header, ciphertext) = session.encrypt(plaintext)
            .map_err(|_| CryptoError::EncryptionFailed)?;
        let mut session_encrypted = Vec::<u8, 256>::new();
        session_encrypted.extend_from_slice(&header.encode())
            .map_err(|_| CryptoError::BufferOverflow)?;
        session_encrypted.extend_from_slice(&ciphertext)
            .map_err(|_| CryptoError::BufferOverflow)?;
        let payload_for_wire = if use_onion && self.route_builder.relay_count() >= 3 {
            let dest_hint = AddressTranslator::from_public_key(recipient_public);
            let dest_hop = RouteHop {
                hint: dest_hint.meshcore_addr,
                public_key: *recipient_public,
            };
            if let Some(route) = self.route_builder.build_route(dest_hop, 3) {
                match self.onion_router.wrap(&session_encrypted, &route) {
                    Ok(onion_packet) => onion_packet.data,
                    Err(_) => session_encrypted,
                }
            } else {
                session_encrypted
            }
        } else {
            session_encrypted
        };
        let dest_address = AddressTranslator::from_public_key(recipient_public);
        let epoch = (millis() / 1000) as u64;
        let session_hint_bytes = session.derive_session_hint(epoch);
        let session_hint_u32 = ((session_hint_bytes[0] as u32) << 24)
            | ((session_hint_bytes[1] as u32) << 16)
            | ((session_hint_bytes[2] as u32) << 8)
            | (session_hint_bytes[3] as u32);
        let mut payload_truncated = Vec::<u8, 214>::new();
        let copy_len = core::cmp::min(payload_for_wire.len(), 214);
        let _ = payload_truncated.extend_from_slice(&payload_for_wire[..copy_len]);
        let wire_packet = WirePacket::new_data(
            dest_address.meshcore_addr,
            session_hint_u32,
            &payload_truncated,
        ).ok_or(CryptoError::BufferOverflow)?;
        let mut output = Vec::<u8, 237>::new();
        output.extend_from_slice(&wire_packet.encode())
            .map_err(|_| CryptoError::BufferOverflow)?;
        Ok(output)
    }

    fn decrypt_from_rx(
        &mut self,
        wire_data: &[u8],
        sender_public: &[u8; 32],
    ) -> Result<DecryptResult, CryptoError> {
        let wire_packet = WirePacket::decode(wire_data)
            .ok_or(CryptoError::InvalidFormat)?;
        let is_for_us = wire_packet.next_hop_hint == self.our_address.meshcore_addr;
        if !is_for_us {
            let mut expanded_payload = heapless::Vec::<u8, 256>::new();
            let _ = expanded_payload.extend_from_slice(&wire_packet.payload);
            let onion_packet = OnionPacket {
                data: expanded_payload,
                num_layers: (wire_data.len() / 18).min(7) as u8,
            };
            match self.onion_router.unwrap(&onion_packet, sender_public) {
                Ok((next_hint, inner_packet)) => {
                    let mut truncated = heapless::Vec::<u8, 214>::new();
                    let copy_len = core::cmp::min(inner_packet.data.len(), 214);
                    let _ = truncated.extend_from_slice(&inner_packet.data[..copy_len]);
                    if let Some(forward_packet) = WirePacket::new_data(
                        next_hint,
                        wire_packet.session_hint,
                        &truncated,
                    ) {
                        let mut encoded = Vec::<u8, 237>::new();
                        let _ = encoded.extend_from_slice(&forward_packet.encode());
                        return Ok(DecryptResult::Forward {
                            next_hop: next_hint,
                            data: encoded,
                        });
                    }
                    return Err(CryptoError::BufferOverflow);
                }
                Err(OnionError::NoMoreLayers) => {
                }
                Err(_) => {
                    return Err(CryptoError::OnionError);
                }
            }
        }
        let mut session_encrypted = heapless::Vec::<u8, 256>::new();
        let _ = session_encrypted.extend_from_slice(&wire_packet.payload);
        if session_encrypted.len() < 48 {
            return Err(CryptoError::InvalidFormat);
        }
        let header = MessageHeader::decode(&session_encrypted[..48])
            .ok_or(CryptoError::InvalidFormat)?;
        let ciphertext = &session_encrypted[48..];
        let session = self.session_manager.get_session(sender_public)
            .ok_or(CryptoError::NoSession)?;
        let plaintext = session.decrypt(&header, ciphertext)
            .map_err(|_| CryptoError::DecryptionFailed)?;
        Ok(DecryptResult::Plaintext(plaintext))
    }

    fn add_relay(&mut self, hint: u16, public_key: [u8; 32]) {
        self.route_builder.add_relay(hint, public_key);
    }

    fn relay_count(&self) -> usize {
        self.route_builder.relay_count()
    }
}

fn timer_tick_isr() {
    SYSTEM_TICKS.fetch_add(1, Ordering::Relaxed);
}

fn millis() -> u32 {
    unsafe { esp_idf_sys::xTaskGetTickCount() as u32 }
}

fn init_watchdog() {
    unsafe {
        let config = esp_idf_sys::esp_task_wdt_config_t {
            timeout_ms: WATCHDOG_TIMEOUT_SEC * 1000,
            idle_core_mask: 0,
            trigger_panic: true,
        };
        // ESP-IDF has started it already, without the restart: a hung
        // board would only have written a message.
        if esp_idf_sys::esp_task_wdt_reconfigure(&config) != 0 {
            esp_idf_sys::esp_task_wdt_init(&config);
        }
        esp_idf_sys::esp_task_wdt_add(core::ptr::null_mut());
    }
}

fn feed_watchdog() {
    unsafe {
        esp_idf_sys::esp_task_wdt_reset();
    }
}

/// A computer is on the USB port. A plain charger cannot be told apart.
fn usb_host_present() -> bool {
    unsafe { esp_idf_sys::usb_serial_jtag_is_connected() }
}

/// Pins held at a fixed level while switched off: display and antenna supply
/// off (36 is active low), amplifier off, battery divider off, LED off, radio
/// not selected (a falling edge there would wake it).
const OFF_PINS: [(i32, u32); 7] = [(36, 1), (7, 0), (2, 0), (46, 0), (37, 0), (35, 0), (8, 1)];

/// Deep sleep. Only RST ends it, or the timer when `wake_s` is not 0.
fn deep_sleep(wake_s: u32) -> ! {
    unsafe {
        for (pin, level) in OFF_PINS {
            esp_idf_sys::gpio_set_level(pin, level);
            esp_idf_sys::gpio_hold_en(pin);
        }
        esp_idf_sys::gpio_deep_sleep_hold_en();
        if wake_s > 0 {
            esp_idf_sys::esp_sleep_enable_timer_wakeup(wake_s as u64 * 1_000_000);
        }
        esp_idf_sys::esp_deep_sleep_start()
    }
}

/// Undo `deep_sleep`'s pin holds; they outlast a timer wake-up.
fn release_held_pins() {
    unsafe {
        esp_idf_sys::gpio_deep_sleep_hold_dis();
        for (pin, _) in OFF_PINS {
            esp_idf_sys::gpio_hold_dis(pin);
        }
    }
}

fn format_battery<'a>(battery: &BatteryState, buf: &'a mut [u8; 32]) -> &'a str {
    let mut idx = 0;
    let prefix = b"Battery: ";
    buf[idx..idx + prefix.len()].copy_from_slice(prefix);
    idx += prefix.len();
    idx += write_u32_to_buf(battery.voltage_mv, &mut buf[idx..]);
    let suffix = b"mV (";
    buf[idx..idx + suffix.len()].copy_from_slice(suffix);
    idx += suffix.len();
    idx += write_u32_to_buf(battery.percentage as u32, &mut buf[idx..]);
    let end = b"%)";
    buf[idx..idx + end.len()].copy_from_slice(end);
    idx += end.len();
    core::str::from_utf8(&buf[..idx]).unwrap_or("Battery: ???")
}

fn write_u32_to_buf(val: u32, buf: &mut [u8]) -> usize {
    if val == 0 {
        buf[0] = b'0';
        return 1;
    }
    let mut v = val;
    let mut digits = [0u8; 10];
    let mut count = 0;
    while v > 0 {
        digits[count] = b'0' + (v % 10) as u8;
        v /= 10;
        count += 1;
    }
    for i in 0..count {
        buf[i] = digits[count - 1 - i];
    }
    count
}

fn write_u32(uart: &SerialIo, val: u32) {
    let mut buf = [0u8; 10];
    let len = write_u32_to_buf(val, &mut buf);
    let _ = uart.write(&buf[..len]);
}

fn write_i16(uart: &SerialIo, val: i16) {
    if val < 0 {
        let _ = uart.write(b"-");
        write_u32(uart, (-val) as u32);
    } else {
        write_u32(uart, val as u32);
    }
}

fn write_hex8(uart: &SerialIo, val: u8) {
    const HEX: &[u8] = b"0123456789ABCDEF";
    let buf = [HEX[(val >> 4) as usize], HEX[(val & 0xF) as usize]];
    let _ = uart.write(&buf);
}

fn write_hex32(uart: &SerialIo, val: u32) {
    const HEX: &[u8] = b"0123456789ABCDEF";
    let mut buf = [0u8; 8];
    for i in 0..8 {
        buf[7 - i] = HEX[((val >> (i * 4)) & 0xF) as usize];
    }
    let _ = uart.write(&buf);
}

fn parse_u32_from_cmd(bytes: &[u8]) -> Option<u32> {
    let mut result: u32 = 0;
    let mut found_digit = false;
    for &b in bytes {
        if b >= b'0' && b <= b'9' {
            result = result.checked_mul(10)?.checked_add((b - b'0') as u32)?;
            found_digit = true;
        } else if found_digit {
            break;
        }
    }
    if found_digit { Some(result) } else { None }
}

fn parse_i8_from_cmd(bytes: &[u8]) -> Option<i8> {
    let mut result: i32 = 0;
    let mut negative = false;
    let mut found_digit = false;
    let mut started = false;
    for &b in bytes {
        if b == b'-' && !started {
            negative = true;
            started = true;
        } else if b >= b'0' && b <= b'9' {
            result = result.checked_mul(10)?.checked_add((b - b'0') as i32)?;
            found_digit = true;
            started = true;
        } else if found_digit {
            break;
        }
    }
    if found_digit {
        let val = if negative { -result } else { result };
        if val >= -128 && val <= 127 {
            Some(val as i8)
        } else {
            None
        }
    } else {
        None
    }
}

unsafe extern "C" fn null_vprintf(
    _fmt: *const core::ffi::c_char,
    _args: esp_idf_sys::va_list,
) -> core::ffi::c_int {
    0
}

fn main() -> ! {
    esp_idf_sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    run_lunarcore();
}

fn run_lunarcore() -> ! {
    release_held_pins();
    let peripherals = Peripherals::take().unwrap();

    // Bring up serial I/O first so init logs are visible on the USB-C monitor.
    // Wraps header UART + native USB-C (USB-Serial-JTAG) + BLE NUS TX buffering.
    let uart_config = esp_idf_hal::uart::config::Config::default()
        .baudrate(Hertz(BAUD_RATE));
    let uart = UartDriver::new(
        peripherals.uart0,
        peripherals.pins.gpio43,
        peripherals.pins.gpio44,
        Option::<Gpio0>::None,
        Option::<Gpio0>::None,
        &uart_config,
    ).unwrap();
    let serial = SerialIo::new(uart);
    // Give the host a moment to enumerate the USB CDC port so early init logs (and
    // any panic during init) land on a monitor. Raise this if you are debugging a
    // crash that happens before the first log line appears; the UART header always
    // has the full log regardless.
    FreeRtos::delay_ms(500);
    log::info!("[INIT] Serial OK (UART0 header + native USB)");
    log::info!("[INIT] {} starting on Heltec V4", FIRMWARE_VERSION);

    // Arm the watchdog before the heavier init steps so a hang reboots
    // with a visible panic instead of freezing silently.
    init_watchdog();

    // Standard NVS bring-up. Only erase when the partition is unusable —
    // erasing every boot would wipe the persistent node identity and settings.
    unsafe {
        let err = esp_idf_sys::nvs_flash_init();
        if err == esp_idf_sys::ESP_ERR_NVS_NO_FREE_PAGES as i32
            || err == esp_idf_sys::ESP_ERR_NVS_NEW_VERSION_FOUND as i32
        {
            log::warn!("[INIT] NVS partition unusable ({}), erasing", err);
            esp_idf_sys::nvs_flash_erase();
            esp_idf_sys::nvs_flash_init();
        }
    }
    log::info!("[INIT] NVS OK");

    let identity = NodeIdentity::from_hardware();
    log::info!("[INIT] Node ID: {:08X}", identity.node_id);

    let mut led_pin = PinDriver::output(peripherals.pins.gpio35).unwrap();
    led_pin.set_low().unwrap();

    // Vext (GPIO36, active LOW) powers the OLED and the antenna boost circuit.
    // Keep the driver alive: dropping it would reset the pin to an input and
    // let the P-MOSFET gate float.
    let mut vext_pin = PinDriver::output(peripherals.pins.gpio36).unwrap();
    vext_pin.set_low().unwrap();
    core::mem::forget(vext_pin);

    // Battery ADC control (GPIO37, active HIGH on the V4) connects the
    // voltage divider to GPIO1.
    let mut adc_ctrl = PinDriver::output(peripherals.pins.gpio37).unwrap();
    adc_ctrl.set_high().unwrap();
    core::mem::forget(adc_ctrl);
    log::info!("[INIT] GPIO OK");

    let mut oled_rst = PinDriver::output(peripherals.pins.gpio21).unwrap();
    oled_rst.set_low().unwrap();
    FreeRtos::delay_ms(10);
    oled_rst.set_high().unwrap();
    FreeRtos::delay_ms(10);

    let i2c_config = I2cConfig::new().baudrate(Hertz(400_000));
    let i2c = I2cDriver::new(peripherals.i2c0, peripherals.pins.gpio17, peripherals.pins.gpio18, &i2c_config).unwrap();
    let mut status_display = StatusDisplay::new(i2c);
    let _ = status_display.init();
    log::info!("[INIT] OLED OK");
    let _ = status_display.boot_animation(&mut |ms| FreeRtos::delay_ms(ms));

    let spi_config = esp_idf_hal::spi::config::Config::new()
        .baudrate(Hertz(8_000_000))
        .data_mode(embedded_hal::spi::MODE_0);
    let spi = SpiDeviceDriver::new_single(
        peripherals.spi2,
        peripherals.pins.gpio9,
        peripherals.pins.gpio10,
        Some(peripherals.pins.gpio11),
        Option::<Gpio0>::None,
        &SpiDriverConfig::default(),
        &spi_config,
    ).unwrap();

    let nss = PinDriver::output(peripherals.pins.gpio8).unwrap();
    let reset = PinDriver::output(peripherals.pins.gpio12).unwrap();
    let busy = PinDriver::input(peripherals.pins.gpio13).unwrap();
    // DIO1 is polled by the main loop (get_irq_status every iteration).
    // There used to be a GPIO interrupt on it too, but esp-idf interrupts
    // are one-shot and it was never re-enabled -- the poll path is the one
    // that always did the real work, so the ISR is gone.
    let mut dio1 = PinDriver::input(peripherals.pins.gpio14).unwrap();
    dio1.set_pull(Pull::Down).unwrap();
    log::info!("[INIT] SPI OK");

    // Heltec V4 RF front end (GC1109 on V4.2 / KCT8103L on V4.3):
    //   GPIO7  = VFEM LDO enable (powers the FEM)
    //   GPIO2  = CSD chip enable (HIGH = on)
    //   GPIO46 = CPS on V4.2 (HIGH = full PA); unused by the V4.3 FEM
    //   GPIO5  = CTX on V4.3 (HIGH = TX PA path, LOW = RX LNA path); unused on V4.2
    // TX/RX path switching on V4.2 is done by SX1262 DIO2 (SetDio2AsRfSwitchCtrl).
    let mut vfem = PinDriver::output(peripherals.pins.gpio7).unwrap();
    vfem.set_high().unwrap();
    FreeRtos::delay_ms(2);
    // Same test stock Meshtastic uses: with the FEM rail up, CSD reads HIGH
    // on the KCT8103L (V4.3) and LOW on the GC1109 (V4.2).
    let csd_in = PinDriver::input(peripherals.pins.gpio2).unwrap();
    FreeRtos::delay_ms(2);
    let is_kct = csd_in.is_high();
    FEM_TYPE.store(if is_kct { 2 } else { 1 }, Ordering::Relaxed);
    log::info!("[INIT] FEM detected: {}", if is_kct { "KCT8103L (V4.3)" } else { "GC1109 (V4.2)" });
    let mut fem_en = csd_in.into_output().unwrap();
    let mut fem_pa = PinDriver::output(peripherals.pins.gpio46).unwrap();
    let fem_ctx = PinDriver::output(peripherals.pins.gpio5).unwrap();
    fem_en.set_high().unwrap();
    vfem.set_high().unwrap();
    fem_pa.set_high().unwrap();
    core::mem::forget(fem_en);
    core::mem::forget(vfem);
    core::mem::forget(fem_pa);
    log::info!("[INIT] Heltec V4 FEM/PA enabled (V4.2 GC1109 / V4.3 KCT8103L)");

    let mut radio = Sx1262::new(spi, nss, reset, busy, dio1).with_fem_ctx(fem_ctx);
    match radio.init() {
        Ok(()) => log::info!("[INIT] SX1262 OK"),
        Err(e) => log::error!("[INIT] SX1262 FAILED: {:?}", e),
    }

    let mut lunarcore = Igigi::new(radio, identity);
    {
        // Random starting point for Meshtastic packet ids (stock behaviour);
        // sequential-from-1 repeats after every reboot and neighbours drop
        // the reused ids as duplicates.
        let mut seed = [0u8; 4];
        rng::fill_random(&mut seed);
        lunarcore.meshtastic.seed_packet_id(u32::from_le_bytes(seed));
        if let Some(b) = nvs::get_blob(NVS_KEY_MT_OWNER) {
            lunarcore.meshtastic.load_owner(&b);
        }
        if let Some(b) = nvs::get_blob(NVS_KEY_MT_CFG) {
            lunarcore.meshtastic.load_settings(&b);
        }
        if let Some(b) = nvs::get_bulk_blob(NVS_KEY_MT_EXT).or_else(|| nvs::get_blob(NVS_KEY_MT_EXT)) {
            lunarcore.meshtastic.settings.load_ext(&b);
        }
        lunarcore.meshtastic.settings.lna_fixed = FEM_TYPE.load(Ordering::Relaxed) != 2;
        lunarcore.meshtastic.rng = Some(rng::fill_random);
        lunarcore.apply_board_settings();
        if !nvs::bulk_available() {
            log::warn!("[INIT] no 'mtnodes' partition: the node list will not survive reboots (flash with --partition-table partitions.csv)");
        }
        if let Some(b) = nvs::get_bulk_blob(NVS_KEY_MT_NODES) {
            lunarcore.meshtastic.load_nodedb(&b);
            log::info!("[INIT] Meshtastic node list restored: {} nodes", lunarcore.meshtastic.db.len());
        }
        // Curve25519 key pair for public-key direct messages.
        let private = nvs::get_blob(NVS_KEY_MT_KEY)
            .and_then(|b| <[u8; 32]>::try_from(b.as_slice()).ok())
            .unwrap_or(lunarcore.identity.private_key);
        lunarcore.meshtastic.set_private_key(private);
        let t = millis();
        lunarcore.mt_next_nodeinfo = t.wrapping_add(25_000);
        // First telemetry / position a few minutes in, then on schedule.
        lunarcore.mt_next_telemetry = t.wrapping_add(5 * 60 * 1000 + (rng::random_u32() % 60_000));
        lunarcore.mt_next_position = t.wrapping_add(2 * 60 * 1000 + (rng::random_u32() % 60_000));
        lunarcore.mt_nodes_saved_at = t;
    }
    // RNode identity for Reticulum tools: serial from the node id, and the
    // radio parameters a host saved with CONF_SAVE, if any.
    {
        let mut serial_no = [0u8; 16];
        serial_no[..4].copy_from_slice(&lunarcore.identity.node_id.to_be_bytes());
        lunarcore.rnode.set_serial(&serial_no);
        lunarcore.rnode.set_random_seed(rng::random_u32());
        if let Some(b) = nvs::get_blob(NVS_KEY_RN_CFG) {
            if lunarcore.rnode.load_conf_blob(&b) {
                log::info!("[RNode] saved radio configuration restored");
                if lunarcore.mode == Mode::Reticulum {
                    lunarcore.apply_radio_config();
                }
            }
        }
    }
    lunarcore.repeater_enabled = load_repeater_setting();
    log::info!("[INIT] Igigi OK (repeater: {})", if lunarcore.repeater_enabled { "ON" } else { "OFF" });

    log::info!("[INIT] Starting BLE stack");
    serialio::quiet_nimble();
    match lunarcore.ble.init("Igigi") {
        Ok(()) => {
            log::info!("[INIT] BLE OK (NUS + Meshtastic services)");
            // Advertising starts from the main loop once the host has synced.
        }
        Err(e) => {
            log::error!("[INIT] BLE FAILED: {:?}", e);
            if let ble::BleError::StackError(code) = e {
                log::error!("[INIT] Raw NimBLE StackError code: {}", code);
            }
        }
    }

    let adc1 = AdcDriver::new(peripherals.adc1).unwrap();
    let adc_config = AdcChannelConfig {
        attenuation: DB_2_5,
        calibration: Calibration::Curve,
        ..Default::default()
    };
    let mut battery_channel = AdcChannelDriver::new(&adc1, peripherals.pins.gpio1, &adc_config).unwrap();
    log::info!("[INIT] ADC OK");

    // PRG button (GPIO0, active low): pages and the mode switcher.
    let mut prg = PinDriver::input(peripherals.pins.gpio0).unwrap();
    let _ = prg.set_pull(Pull::Up);
    let mut button = ui::Button::new();
    let mut ui_state = Ui::new();

    // Come up in the mode that was last used, already listening on its
    // channel, so the board is useful before (and without) any app.
    lunarcore.apply_radio_config();
    if lunarcore.mode == Mode::MeshCore {
        lunarcore.meshcore.schedule_local_advert(millis());
    }
    lunarcore.mode_changed = true;
    log::info!("========================================");
    log::info!(" Mode: {} (last used)", lunarcore.mode.title());
    log::info!(" Apps: Meshtastic, MeshCore, Reticulum");
    log::info!(" MeshCore node: {}", lunarcore.meshcore.prefs.name_str());
    log::info!("========================================");

    // Average of 16: the divider has a high source resistance.
    let mut read_battery = || -> Option<u32> {
        let (mut sum, mut n) = (0u32, 0u32);
        for _ in 0..16 {
            if let Ok(mv) = adc1.read(&mut battery_channel) {
                sum += mv as u32;
                n += 1;
            }
        }
        if n > 0 { Some(sum / n) } else { None }
    };
    if let Some(mv) = read_battery() {
        lunarcore.update_battery(mv);
    }

    let mut battery_check_interval = 0u32;
    let mut last_minute = 0u32;
    let mut last_render = 0u32;
    let mut splash_hold_until = 0u32;
    let mut shown_msg_count = 0u32;
    let mut radio_ok = true;
    let mut last_radio_check = 0u32;
    let mut last_agc_check = 0u32;
    let mut last_agc_reset = 0u32;
    let mut last_good_rx: Option<u32> = None;

    // Discard bytes left in the RX paths by the flasher (esptool SLIP frames
    // contain 0xC0, which would otherwise spuriously trigger KISS detection
    // and mute the logs).
    {
        let mut scratch = [0u8; 64];
        while serialio::usb_read(&mut scratch) > 0 {}
        while serial.read_uart(&mut scratch) > 0 {}
    }

    loop {
        let now = millis();
        serialio::maybe_unmute(now);

        feed_watchdog();
        lunarcore.service_pending_relay(now);

        // Header UART (GPIO43/44)
        let mut byte = [0u8; 1];
        while serial.read_uart(&mut byte) > 0 {
            serial.set_active(SerialSource::Uart);
            lunarcore.process_serial_byte(byte[0], &serial);
            LAST_ACTIVITY.store(now, Ordering::Relaxed);
        }

        // Native USB-C (USB-Serial-JTAG) -- the port apps use on the Heltec V4
        while serial.read_usb(&mut byte) > 0 {
            serial.set_active(SerialSource::UsbJtag);
            lunarcore.process_serial_byte(byte[0], &serial);
            LAST_ACTIVITY.store(now, Ordering::Relaxed);
        }

        // BLE inbound data. The Meshtastic service carries raw ToRadio
        // protobufs. The Nordic UART service is shared: the MeshCore app
        // sends one companion frame per write (first DEVICE_QUERY, then
        // APP_START); anything else (Reticulum KISS, AT) is a byte stream.
        while let Some(packet) = lunarcore.ble.read_with_service() {
            match packet.service {
                ServiceType::Meshtastic => {
                    lunarcore.handle_meshtastic_ble(packet.conn_handle, &packet.data, &serial);
                }
                ServiceType::Nus => {
                    let this_link = McLink::Ble(packet.conn_handle);
                    let nus_stream_session = lunarcore.serial_protocol != Protocol::Unknown
                        && lunarcore.serial_source == SerialSource::BleNus
                        && lunarcore.nus_session == packet.conn_handle;
                    let is_companion = lunarcore.mc_link == this_link
                        || (!nus_stream_session
                            && meshcore::MeshCore::looks_like_app_hello(&packet.data));
                    if is_companion {
                        if lunarcore.mc_link != this_link {
                            if let McLink::Serial(_) = lunarcore.mc_link {
                                lunarcore.reset_protocol();
                            }
                            lunarcore.meshcore.on_disconnect();
                            lunarcore.mc_link = this_link;
                            lunarcore.mc_ble_wait_since = None;
                            log::info!("[MeshCore] app connected over BLE");
                        }
                        lunarcore.handle_companion_cmd(&packet.data);
                    } else {
                        serial.set_active(SerialSource::BleNus);
                        lunarcore.nus_conn = packet.conn_handle;
                        for &b in packet.data.iter() {
                            lunarcore.process_serial_byte(b, &serial);
                        }
                        if let Some(ble_out) = serial.take_ble_tx() {
                            let _ = lunarcore.ble.nus_send_stream(packet.conn_handle, &ble_out);
                        }
                    }
                }
                ServiceType::Unknown => {}
            }
            LAST_ACTIVITY.store(now, Ordering::Relaxed);
        }

        // Flush responses generated for BLE NUS stream clients
        if let Some(ble_out) = serial.take_ble_tx() {
            let _ = lunarcore.ble.nus_send_stream(lunarcore.nus_session, &ble_out);
        }

        // Bluetooth identity follows the mode: an RNode in Reticulum mode
        // (that is what Reticulum apps look for), Igigi otherwise.
        if lunarcore.ble_profile_stale && lunarcore.ble.is_synced() {
            lunarcore.ble_profile_stale = false;
            lunarcore.ble.set_names(&lunarcore.ble_name("Igigi"), &lunarcore.ble_name("RNode"));
            lunarcore.ble.set_profile(lunarcore.mode == Mode::Reticulum);
        }
        lunarcore.ble.service_advertising(now);
        lunarcore.apply_pin_policy();
        lunarcore.ble.service_security(now);
        while let Some(ev) = lunarcore.ble.poll_control_event() {
            if let ble::BleEvent::PasskeyDisplay { pin, rnode, .. } = ev {
                lunarcore.show_pin(pin, rnode);
                if lunarcore.serial_protocol == Protocol::RNode
                    && lunarcore.serial_source != SerialSource::BleNus
                {
                    lunarcore.rnode.indicate_bt_pin(pin);
                }
            } else if let ble::BleEvent::EncryptionChanged { encrypted: true, .. } = ev {
                if core::mem::take(&mut lunarcore.bt_pin_shown) {
                    lunarcore.ui_note = Some((
                        "Bluetooth".try_into().unwrap_or_default(),
                        "Paired. Apps on that device can connect now.".try_into().unwrap_or_default(),
                        4_000,
                    ));
                }
            }
        }

        // Keep advertising whenever the host is up and we have free slots
        if lunarcore.ble.is_synced()
            && !lunarcore.ble.is_advertising()
            && (lunarcore.ble.connection_count() as usize) < ble::MAX_CONNECTIONS
        {
            if let Err(e) = lunarcore.ble.start_advertising() {
                log::warn!("[BLE] Advertising start failed: {:?}", e);
            }
        }

        if let Ok(irq) = lunarcore.radio.get_irq_status() {
            if irq != 0 {
                lunarcore.note_air_activity(irq, now);
                if irq & 0x40 != 0 {
                    // RF energy arrived but failed CRC -- almost always a modem
                    // parameter mismatch (SF/BW/CR/LDRO/sync) against the sender.
                    lunarcore.stats.rx_errors += 1;
                    // The signal says whether it was a weak frame or a
                    // collision (strong, yet broken).
                    let (rssi, snr_q4) = lunarcore.radio.packet_signal().unwrap_or((0, 0));
                    log::warn!(
                        "[RADIO] CRC error (irq=0x{:04X}) RSSI {} dBm, SNR {:.1}",
                        irq, rssi, snr_q4 as f32 / 4.0
                    );
                }
                if (irq & 0x02 != 0) && (irq & 0x40 == 0) {
                    match lunarcore.radio.read_packet() {
                        Ok((data, rssi, snr)) => {
                            last_good_rx = Some(now);
                            lunarcore.stats.record_rx(data.len(), rssi, snr);
                            log::info!(
                                "[RADIO] RX {} bytes, RSSI {} dBm, SNR {}",
                                data.len(), rssi, snr
                            );
                            if lunarcore.route_rx_packet(&data, rssi, snr, &serial) {
                                // Rebroadcast (if eligible) is queued here and
                                // sent after a random delay.
                                let _ = lunarcore.maybe_relay_packet(&data, now);
                            }
                            lunarcore.led.blip();
                        }
                        Err(_) => {
                            lunarcore.stats.rx_errors += 1;
                        }
                    }
                }
                let _ = lunarcore.radio.clear_irq(irq);
                if (irq & 0x01 != 0) || (irq & 0x02 != 0) || (irq & 0x200 != 0) {
                    let _ = lunarcore.radio.start_rx(0);
                    lunarcore.rx_active = true;
                }
            }
        }

        lunarcore.service_meshcore(now, &serial);
        lunarcore.service_meshtastic(now, &serial);
        lunarcore.sample_noise(now);
        lunarcore.service_rnode(now, &serial);

        if lunarcore.led.update(now) {
            if lunarcore.led.is_on {
                let _ = led_pin.set_high();
            } else {
                let _ = led_pin.set_low();
            }
        }

        if now.wrapping_sub(battery_check_interval) >= 10_000 {
            battery_check_interval = now;
            if let Some(mv) = read_battery() {
                lunarcore.update_battery(mv);
            }
        }

        // Receiver gain can latch wrong after strong interference (stock
        // Meshtastic does the same): once a minute, if nothing has been
        // decoded for a minute -- or a day has passed regardless -- reset it.
        // It takes the radio off the air for ~100 ms, so never mid-frame or
        // with something waiting to send.
        if now.wrapping_sub(last_agc_check) >= 60_000 {
            last_agc_check = now;
            let hearing = last_good_rx.map_or(false, |t| now.wrapping_sub(t) < 60_000);
            let forced = now.wrapping_sub(last_agc_reset) >= 24 * 60 * 60 * 1000;
            if lunarcore.rx_active
                && (!hearing || forced)
                && !lunarcore.air_is_busy(now)
                && lunarcore.mt_out.is_empty()
                && lunarcore.radio.state() == RadioState::Rx
            {
                match lunarcore.radio.reset_agc() {
                    Ok(()) => last_agc_reset = now,
                    Err(e) => {
                        log::warn!("[RADIO] AGC reset failed: {:?}", e);
                        let _ = lunarcore.radio.init();
                        lunarcore.rx_active = lunarcore.radio.start_rx(0).is_ok();
                    }
                }
            }
        }

        // Radio health: it must always be listening. If the chip dropped
        // out of RX (brown-out, a failed command) put it back.
        if now.wrapping_sub(last_radio_check) >= 5_000 {
            last_radio_check = now;
            match lunarcore.radio.get_status() {
                Ok((chip_mode, _)) => {
                    radio_ok = chip_mode != 0 && chip_mode != 7;
                    // 5 = RX, 6 = TX. Anything else while idle means deaf.
                    if chip_mode != 5 && chip_mode != 6 {
                        log::warn!("[RADIO] not in RX (mode {}), re-arming", chip_mode);
                        if lunarcore.radio.start_rx(0).is_ok() {
                            lunarcore.rx_active = true;
                        }
                    }
                }
                Err(_) => radio_ok = false,
            }
        }

        // Session housekeeping. App sessions are sticky: they end when a
        // different app says hello, not on a timer. Only the AT console
        // lapses, so logs come back after you stop typing.
        {
            if lunarcore.serial_protocol == Protocol::AtCommand
                && (now.wrapping_sub(lunarcore.last_serial_rx) as i32) > 30_000
            {
                lunarcore.reset_protocol();
            }
            if lunarcore.serial_protocol != Protocol::Unknown
                && lunarcore.serial_source == SerialSource::BleNus
                && !lunarcore.ble.is_connected(lunarcore.nus_session)
            {
                log::info!("BLE stream client gone");
                lunarcore.reset_protocol();
            }
        }

        if let Some(wake_s) = lunarcore.power_off.take() {
            log::info!("[PWR] switching off");
            lunarcore.save_all(now);
            let _ = status_display.display().power_on();
            let _ = status_display.show_message("Switching off", "RST turns it on");
            FreeRtos::delay_ms(2_500);
            let _ = status_display.power_off();
            let _ = led_pin.set_low();
            let _ = lunarcore.radio.sleep();
            deep_sleep(wake_s);
        }

        // ---- On-device UI ----
        if let Some(ev) = button.poll(prg.is_low(), now) {
            if (now.wrapping_sub(splash_hold_until) as i32) < 0 {
                splash_hold_until = now;
            }
            lunarcore.mt_mods.silence(&lunarcore.meshtastic, &mut BoardPins);
            match ui_state.on_button(ev, lunarcore.mode, now) {
                ui::UiAction::QuickMessages => {
                    if lunarcore.mode == Mode::Meshtastic {
                        ui_state.open_messages(&lunarcore.meshtastic.settings.canned_list(), now);
                    } else {
                        ui_state.toast("Quick message", "Only in Meshtastic mode", now);
                    }
                }
                ui::UiAction::SendMessage(i) => {
                    let text = lunarcore.meshtastic.settings.canned_list().get(i).map(|t| t.to_string());
                    if let Some(t) = text {
                        let title = lunarcore.send_canned(&t, now, &serial);
                        ui_state.toast(title, &t, now);
                    }
                }
                ui::UiAction::SwitchMode(m) => {
                    log::info!("[UI] mode selected on device: {}", m.title());
                    lunarcore.set_mode(m);
                }
                ui::UiAction::Announce => {
                    let line = lunarcore.announce(now);
                    ui_state.toast(lunarcore.mode.title(), line, now);
                }
                ui::UiAction::PairBluetooth => {
                    lunarcore.bt_pair();
                }
                ui::UiAction::PowerOff => lunarcore.power_off = Some(0),
                ui::UiAction::None => {}
            }
        }
        if let Some((title, text, ms)) = lunarcore.ui_note.take() {
            ui_state.toast_for(&title, &text, now, ms);
        }

        if lunarcore.mode_changed {
            lunarcore.mode_changed = false;
            use core::fmt::Write;
            let (freq_khz, sf, bw_hz, _, _) = lunarcore.radio_summary();
            let mut sub: heapless::String<21> = heapless::String::new();
            let _ = write!(sub, "{}.{:03} SF{} BW{}", freq_khz / 1000, freq_khz % 1000, sf, bw_hz / 1000);
            ui_state.wake(now);
            let _ = status_display.display().power_on();
            let _ = status_display.show_protocol_splash(lunarcore.mode.screen(), &sub);
            splash_hold_until = now.wrapping_add(1600);
            log::info!("[OLED] {} screen active", lunarcore.mode.title());
        }

        if lunarcore.last_msg.count != shown_msg_count {
            shown_msg_count = lunarcore.last_msg.count;
            ui_state.toast(&lunarcore.last_msg.from, &lunarcore.last_msg.text, now);
        }

        let splash_showing = (now.wrapping_sub(splash_hold_until) as i32) < 0;
        if core::mem::take(&mut lunarcore.rn_fb_dirty) {
            ui_state.dirty = true;
        }
        {
            let st = &lunarcore.meshtastic.settings;
            ui_state.sleep_ms = match st.cfg(4, 1) {
                0 => ui::SCREEN_SLEEP_MS,
                s => s.clamp(5, 86_400) * 1000,
            };
            ui_state.carousel_ms = st.cfg(4, 3).min(3_600) * 1000;
            let (flip, inverted) = (st.cfg(4, 5) != 0, st.cfg(4, 8) == 2);
            let _ = status_display.display().set_orientation(flip, inverted);
        }
        let ui_dirty = ui_state.tick(lunarcore.last_msg.count, now);
        if !splash_showing
            && (ui_dirty || (ui_state.is_awake() && now.wrapping_sub(last_render) >= 500))
        {
            last_render = now;
            lunarcore.stats.uptime_seconds = now / 1000;
            let (freq_khz, sf, bw_hz, cr, tx_dbm) = lunarcore.radio_summary();
            let mv = lunarcore.battery.voltage_mv;
            let rn = if lunarcore.mode == Mode::Reticulum {
                let (air_s, air_l, load_s, load_l) = lunarcore.rnode.ext.air.figures(now);
                Some(ui::RnView {
                    online: lunarcore.rnode.is_online(),
                    bitrate: lunarcore.rnode.bitrate_bps(),
                    airtime: (air_s, air_l),
                    load: (load_s, load_l),
                    waterfall: &lunarcore.rn_wf,
                    waterfall_at: lunarcore.rn_wf_at,
                })
            } else {
                None
            };
            let data = ui::UiData {
                rn,
                mode: lunarcore.mode,
                link: lunarcore.link(),
                node_name: match lunarcore.mode {
                    Mode::MeshCore => lunarcore.meshcore.prefs.name_str(),
                    Mode::Meshtastic => lunarcore.meshtastic.long_name.as_str(),
                    Mode::Reticulum => "RNode interface",
                },
                node_id: lunarcore.identity.node_id,
                ext_fb: if lunarcore.mode == Mode::Reticulum {
                    lunarcore.rnode.external_framebuffer()
                } else {
                    None
                },
                battery_pct: lunarcore.battery.percentage,
                battery_mv: mv,
                no_battery: !lunarcore.battery.has_cell(),
                plugged: usb_host_present(),
                freq_khz,
                sf,
                bw_hz,
                cr,
                tx_dbm,
                rx_count: lunarcore.stats.rx_packets,
                tx_count: lunarcore.stats.tx_packets,
                rx_errors: lunarcore.stats.rx_errors,
                rssi: lunarcore.stats.last_rssi,
                snr_q4: lunarcore.radio.last_snr_q4,
                radio_ok,
                mesh_lines: lunarcore.mesh_lines(),
                msg_from: &lunarcore.last_msg.from,
                msg_text: &lunarcore.last_msg.text,
                msg_count: lunarcore.last_msg.count,
                unread: if lunarcore.mode == Mode::MeshCore {
                    lunarcore.meshcore.offline_queue_len() as u32
                } else {
                    0
                },
                uptime_s: now / 1000,
                heap_free_kb: unsafe { esp_idf_sys::esp_get_free_heap_size() } / 1024,
                ble_clients: lunarcore.ble.connection_count(),
                version: FIRMWARE_VERSION,
            };
            ui_state.render(status_display.display(), &data, now);
        }

        let minute = now / 60_000;
        if minute != last_minute {
            last_minute = minute;
            log::info!(
                "Uptime: {}s, mode {}, RX: {}, TX: {}",
                now / 1000,
                lunarcore.mode.title(),
                lunarcore.stats.rx_packets,
                lunarcore.stats.tx_packets
            );
        }
        FreeRtos::delay_ms(1);
    }
}
