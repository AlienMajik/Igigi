mod crypto;
mod rng;
mod sx1262;
mod protocol;
mod protocol_router;
mod meshtastic;
mod rnode;
mod ble;
mod display;
mod transport;
mod session;
mod onion;
mod serialio;
mod meshcore_companion;

use esp_idf_hal::delay::FreeRtos;
use esp_idf_sys as _;
use esp_idf_hal::prelude::*;
use esp_idf_hal::gpio::*;
use esp_idf_hal::spi::{SpiDeviceDriver, SpiDriverConfig};
use esp_idf_hal::i2c::{I2cConfig, I2cDriver};
use esp_idf_hal::uart::UartDriver;
use esp_idf_hal::adc::attenuation::DB_2_5;
use esp_idf_hal::adc::oneshot::config::AdcChannelConfig;
use esp_idf_hal::adc::oneshot::{AdcDriver, AdcChannelDriver};

use display::StatusDisplay;
use core::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};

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
use meshcore_companion::MeshCoreCompanion;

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

const FIRMWARE_VERSION: &str = "LunarCore v1.2.5";
const BAUD_RATE: u32 = 115200;
const RX_BUFFER_SIZE: usize = 512;
const DEFAULT_FREQUENCY: u32 = 915_000_000;
// Heltec V4: high-resistance divider behind ADC_CTRL (GPIO37, active HIGH),
// read at 2.5dB attenuation (~1250mV full scale). Effective multiplier from
// the Meshtastic heltec_v4 variant: 4.9 * 1.045.
const BATTERY_DIVIDER_RATIO: f32 = 4.9 * 1.045;
const ADC_VREF_MV: u32 = 1250;
const ADC_MAX_VALUE: u32 = 4095;
const BATTERY_LOW_MV: u32 = 3400;
const BATTERY_CRITICAL_MV: u32 = 3200;
const WATCHDOG_TIMEOUT_SEC: u32 = 30;
const LED_BLINK_IDLE: u32 = 2000;
const LED_BLINK_ACTIVE: u32 = 500;
const LED_BLINK_ERROR: u32 = 100;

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

static DIO1_TRIGGERED: AtomicBool = AtomicBool::new(false);
static DIO1_COUNT: AtomicU32 = AtomicU32::new(0);
static DIO1_IRQ_SEEN: AtomicU16 = AtomicU16::new(0);
static PACKET_PENDING: AtomicBool = AtomicBool::new(false);
static TX_COMPLETE: AtomicBool = AtomicBool::new(false);
static SYSTEM_TICKS: AtomicU32 = AtomicU32::new(0);
static LAST_ACTIVITY: AtomicU32 = AtomicU32::new(0);
static ERROR_COUNT: AtomicU32 = AtomicU32::new(0);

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
            esp_idf_sys::esp_fill_random(random_bytes.as_mut_ptr() as *mut _, 32);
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
        unsafe {
            let efuse_base: *const u32 = 0x6001A044 as *const u32;
            let word0 = core::ptr::read_volatile(efuse_base);
            let word1 = core::ptr::read_volatile(efuse_base.add(1));
            serial[0..4].copy_from_slice(&word0.to_le_bytes());
            serial[4..8].copy_from_slice(&word1.to_le_bytes());
        }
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
}

impl BatteryState {
    fn new() -> Self {
        Self {
            voltage_mv: 0,
            percentage: 0,
            is_charging: false,
            is_low: false,
            is_critical: false,
        }
    }

    fn update(&mut self, adc_value: u32) {
        let vadc_mv = (adc_value * ADC_VREF_MV) / ADC_MAX_VALUE;
        self.voltage_mv = ((vadc_mv as f32) * BATTERY_DIVIDER_RATIO) as u32;
        self.percentage = Self::voltage_to_percentage(self.voltage_mv);
        self.is_low = self.voltage_mv < BATTERY_LOW_MV;
        self.is_critical = self.voltage_mv < BATTERY_CRITICAL_MV;
        self.is_charging = self.voltage_mv > 4200;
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
    last_toggle: u32,
    interval_ms: u32,
    blink_count: u8,
    remaining: u8,
}

impl LedController {
    fn new() -> Self {
        Self {
            is_on: false,
            last_toggle: 0,
            interval_ms: LED_BLINK_IDLE,
            blink_count: 0,
            remaining: 0,
        }
    }

    fn set_idle(&mut self) {
        self.interval_ms = LED_BLINK_IDLE;
        self.blink_count = 0;
    }

    fn set_active(&mut self) {
        self.interval_ms = LED_BLINK_ACTIVE;
        self.blink_count = 0;
    }

    fn set_error(&mut self) {
        self.interval_ms = LED_BLINK_ERROR;
        self.blink_count = 0;
    }

    fn flash(&mut self, count: u8) {
        self.blink_count = count;
        self.remaining = count * 2;
        self.interval_ms = 100;
    }

    fn update(&mut self, current_time: u32) -> bool {
        if current_time.wrapping_sub(self.last_toggle) >= self.interval_ms {
            self.last_toggle = current_time;
            if self.blink_count > 0 {
                if self.remaining > 0 {
                    self.remaining -= 1;
                    self.is_on = !self.is_on;
                    return true;
                } else {
                    self.set_idle();
                }
            } else {
                self.is_on = !self.is_on;
                return true;
            }
        }
        false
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

struct LunarCore<SPI, NSS, RESET, BUSY, DIO1, CTX = sx1262::NoFemCtx> {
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
    prev_ble_connections: u16,
    repeater_enabled: bool,
    dedup: DeduplicatorRing,
    relay_count: u32,
    session_manager: SessionManager,
    onion_router: OnionRouter,
    route_builder: RouteBuilder,
    our_address: UniversalAddress,
    mesh_from_ble: bool,
    meshcore_companion: MeshCoreCompanion,
}

impl<SPI, NSS, RESET, BUSY, DIO1, CTX, E> LunarCore<SPI, NSS, RESET, BUSY, DIO1, CTX>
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
        let identity_public_key = identity.public_key;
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
            prev_ble_connections: 0,
            repeater_enabled: true,
            dedup: DeduplicatorRing::new(),
            relay_count: 0,
            session_manager: SessionManager::new(),
            onion_router,
            route_builder: RouteBuilder::new(),
            our_address,
            mesh_from_ble: false,
            meshcore_companion: MeshCoreCompanion::new(identity_public_key),
        }
    }

    fn identity(&self) -> &NodeIdentity {
        &self.identity
    }

    fn update_battery(&mut self, adc_value: u32) {
        self.battery.update(adc_value);
        if self.battery.is_critical {
            self.led.set_error();
            log::warn!("Battery critical: {}mV", self.battery.voltage_mv);
        } else if self.battery.is_low {
            log::info!("Battery low: {}mV ({}%)", self.battery.voltage_mv, self.battery.percentage);
        }
    }

    fn app_connected(&self) -> bool {
        self.serial_protocol != Protocol::Unknown || self.ble.connection_count() > 0
    }

    fn repeater_active(&self) -> bool {
        self.repeater_enabled && !self.app_connected()
    }

    fn reset_protocol(&mut self) {
        let prev = self.serial_protocol;
        if prev == Protocol::Unknown {
            return;
        }
        self.serial_protocol = Protocol::Unknown;
        self.router.transport(TransportType::UsbSerial).detector.reset();
        self.meshcore_parser.reset();
        self.meshtastic.reset_parser();
        self.rnode.reset_parser();
        self.at_buffer.clear();
        self.dedup.clear();
        self.meshcore_companion.active = false;
        self.stats.protocol_switches += 1;
        log::info!("Protocol reset: {} -> Detecting", prev.name());
    }

    fn maybe_relay_packet(&mut self, data: &[u8], now: u32) -> bool {
        if !self.repeater_active() {
            return false;
        }
        if data.len() >= 4 && &data[..4] == b"TEST" {
            return false;
        }
        if data.len() < 4 {
            return false;
        }
        if !self.dedup.check_and_insert(data) {
            return false;
        }
        let jitter = 20 + ((self.identity.node_id ^ now) % 81);
        let mut waited = 0u32;
        while waited < jitter {
            FreeRtos::delay_ms(1);
            waited += 1;
        }
        self.rx_active = false;
        if self.radio.transmit(data).is_ok() {
            self.relay_count += 1;
            self.stats.tx_packets += 1;
            self.rx_active = true;
            log::info!("Relayed packet ({} bytes), total relays: {}", data.len(), self.relay_count);
            true
        } else {
            let _ = self.radio.start_rx(0);
            self.rx_active = true;
            false
        }
    }

    fn handle_dio1_interrupt(&mut self) {
        DIO1_TRIGGERED.store(false, Ordering::Relaxed);
        DIO1_COUNT.fetch_add(1, Ordering::Relaxed);
        if let Ok(irq_status) = self.radio.get_irq_status() {
            DIO1_IRQ_SEEN.store(irq_status, Ordering::Relaxed);
            if irq_status & 0x01 != 0 {
                TX_COMPLETE.store(true, Ordering::Release);
                LAST_ACTIVITY.store(SYSTEM_TICKS.load(Ordering::Relaxed), Ordering::Relaxed);
            }
            if irq_status & 0x02 != 0 {
                PACKET_PENDING.store(true, Ordering::Release);
                LAST_ACTIVITY.store(SYSTEM_TICKS.load(Ordering::Relaxed), Ordering::Relaxed);
            }
            if irq_status & 0x04 != 0 {
            }
            if irq_status & 0x40 != 0 {
                self.stats.rx_errors += 1;
                ERROR_COUNT.fetch_add(1, Ordering::Relaxed);
            }
            let _ = self.radio.clear_irq(irq_status);
        }
    }

    fn process_radio_events(&mut self, uart: &SerialIo) {
        if TX_COMPLETE.swap(false, Ordering::Acquire) {
            if self.radio.start_rx(0).is_ok() {
                self.rx_active = true;
            }
            self.led.flash(1);
        }
        if PACKET_PENDING.swap(false, Ordering::Acquire) {
            match self.radio.read_packet() {
                Ok((data, rssi, snr)) => {
                    self.stats.rx_packets += 1;
                    self.stats.last_rssi = rssi;
                    self.route_rx_packet(&data, rssi, snr, uart);
                    let now = millis();
                    if self.maybe_relay_packet(&data, now) {
                        self.led.flash(3);
                    } else {
                        self.led.flash(2);
                    }
                }
                Err(_) => {
                    self.stats.rx_errors += 1;
                }
            }
            let _ = self.radio.start_rx(0);
        }
    }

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
                    log::info!("Setting TX power to {} dBm", power);
                    let mut config = self.radio.config.clone();
                    config.tx_power = power;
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
        } else if cmd.starts_with(b"AT+SWITCH") {
            self.reset_protocol();
            let _ = uart.write(b"Protocol reset: Detecting...\r\n");
            let _ = uart.write(b"OK\r\n");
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
            let _ = uart.write(b" AT+RESET - Reset radio\r\n");
            let _ = uart.write(b" AT+SWITCH - Reset protocol detection\r\n");
            let _ = uart.write(b" AT+REPEATER - Repeater status\r\n");
            let _ = uart.write(b" AT+REPEATER=n - Enable(1)/disable(0)\r\n");
            let _ = uart.write(b"OK\r\n");
        } else {
            let _ = uart.write(b"ERROR: Unknown command\r\n");
        }
    }

    fn process_serial_byte(&mut self, byte: u8, uart: &SerialIo) {
        self.last_serial_rx = millis();
        if self.serial_protocol == Protocol::Unknown {
            if let Some(protocol) = self.router.transport(TransportType::UsbSerial)
                .detector.feed(byte)
            {
                self.serial_protocol = protocol;
                self.stats.protocol_switches += 1;
                log::info!("Protocol detected: {}", protocol.name());
                self.configure_radio_for_protocol(protocol);
                match protocol {
                    Protocol::MeshCore => {
                        self.meshcore_parser.feed(0xAA);
                    }
                    Protocol::Meshtastic => {
                        self.meshtastic.feed_serial(0x94);
                    }
                    Protocol::RNode => {
                    }
                    Protocol::AtCommand => {
                        let _ = self.at_buffer.push(b'A');
                    }
                    Protocol::Unknown => {}
                }
            }
        }
        match self.serial_protocol {
            Protocol::MeshCore => {
                if let Some(frame) = self.meshcore_parser.feed(byte) {
                    self.handle_meshcore_frame(&frame, uart);
                    self.router.transport(TransportType::UsbSerial)
                        .detector.confirm_frame();
                }
            }
            Protocol::Meshtastic => {
                if let Some(frame) = self.meshtastic.feed_serial(byte) {
                    self.handle_meshtastic_frame(&frame, uart);
                    self.router.transport(TransportType::UsbSerial)
                        .detector.confirm_frame();
                }
            }
            Protocol::RNode => {
                if let Some(frame) = self.rnode.feed_serial(byte) {
                    self.handle_rnode_frame(&frame, uart);
                    self.router.transport(TransportType::UsbSerial)
                        .detector.confirm_frame();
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
            Protocol::Unknown => {
            }
        }
    }

    /// Which protocol "skin" the OLED should show right now. A MeshCore
    /// companion session or a BLE Meshtastic client claims the screen even
    /// though `serial_protocol` stays Unknown for them.
    fn display_screen(&self) -> display::ProtocolScreen {
        if self.meshcore_companion.active {
            return display::ProtocolScreen::MeshCore;
        }
        match self.serial_protocol {
            Protocol::MeshCore => display::ProtocolScreen::MeshCore,
            Protocol::Meshtastic => display::ProtocolScreen::Meshtastic,
            Protocol::RNode => display::ProtocolScreen::RNode,
            Protocol::AtCommand => display::ProtocolScreen::AtConsole,
            Protocol::Unknown => {
                if self.ble.has_meshtastic_client() {
                    display::ProtocolScreen::Meshtastic
                } else {
                    display::ProtocolScreen::LunarCore
                }
            }
        }
    }

    /// Current radio tuning for the status screen: (freq kHz, SF, BW kHz).
    /// Mirrors what configure_radio_for_protocol() / the companion path set.
    fn display_radio_params(&self) -> (u32, u8, u16) {
        if self.meshcore_companion.active {
            return (
                self.meshcore_companion.freq_hz / 1000,
                self.meshcore_companion.spreading_factor,
                (self.meshcore_companion.bandwidth_hz / 1000) as u16,
            );
        }
        match self.router.lora_protocol() {
            Protocol::MeshCore => (910_525, 11, 250),
            Protocol::RNode => {
                let cfg = self.rnode.config();
                (
                    cfg.frequency / 1000,
                    cfg.spreading_factor,
                    (cfg.bandwidth / 1000) as u16,
                )
            }
            // Boot default and the Meshtastic path are both LongFast.
            _ => (906_875, 11, 250),
        }
    }

    fn configure_radio_for_protocol(&mut self, protocol: Protocol) {
        let config = match protocol {
            // MeshCore US default: 910.525 MHz, SF11, 250 kHz, CR 4/5.
            Protocol::MeshCore => RadioConfig {
                frequency: 910_525_000,
                spreading_factor: 11,
                bandwidth: 0x05, // 250 kHz
                coding_rate: 1,  // 4/5
                tx_power: 14,
                sync_word: 0x12,
                preamble_length: 16,
                crc_enabled: true,
                implicit_header: false,
                ldro: false,
            },
            // Meshtastic US LongFast: 906.875 MHz, SF11, 250 kHz, CR 4/5, sync 0x2B.
            // LDRO must MATCH the sender or nothing decodes. RadioLib enables it only
            // when symbol time >= 16 ms; SF11 @ 250 kHz is 2048/250 = 8.2 ms, so real
            // Meshtastic runs with LDRO OFF. configure() still auto-enables it if the
            // symbol time ever does cross the threshold.
            Protocol::Meshtastic => RadioConfig {
                frequency: 906_875_000,
                spreading_factor: 11,
                bandwidth: 0x05, // 250 kHz (LongFast)
                coding_rate: 1,  // 4/5
                tx_power: 17,
                sync_word: 0x2B,
                preamble_length: 16,
                crc_enabled: true,
                implicit_header: false,
                ldro: false,
            },
            Protocol::RNode => {
                let cfg = self.rnode.config();
                RadioConfig {
                    frequency: cfg.frequency,
                    spreading_factor: cfg.spreading_factor,
                    bandwidth: match cfg.bandwidth {
                        125_000 => 0x04,
                        250_000 => 0x05,
                        500_000 => 0x06,
                        62_500 => 0x03,
                        _ => 0x04,
                    },
                    coding_rate: cfg.coding_rate.saturating_sub(4).clamp(1, 4),
                    tx_power: cfg.tx_power,
                    sync_word: cfg.sync_word,
                    preamble_length: cfg.preamble_length,
                    crc_enabled: cfg.crc_enabled,
                    implicit_header: cfg.implicit_header,
                    // Tracks the host-commanded value; the SF setter also
                    // recomputes it via should_enable_ldro() (symbol time
                    // >= 16 ms), matching RNode firmware.
                    ldro: cfg.ldro,
                }
            }
            _ => return,
        };
        if let Err(e) = self.radio.configure(&config) {
            log::error!("Failed to configure radio: {:?}", e);
        }
        self.router.set_lora_protocol(protocol);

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

    fn handle_meshtastic_frame(&mut self, frame: &MeshtasticFrame, uart: &SerialIo) {
        match self.meshtastic.process_toradio(frame) {
            Some(meshtastic::ToRadioResponse::LoRaPacket(tx_data)) => {
                self.rx_active = false;
                match self.radio.transmit(&tx_data) {
                    Ok(()) => {
                        self.stats.tx_packets += 1;
                        let _ = self.radio.start_rx(0);
                        self.rx_active = true;
                    }
                    Err(_) => {
                        self.stats.tx_errors += 1;
                        if self.radio.start_rx(0).is_ok() {
                            self.rx_active = true;
                        }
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
        if self.ble.has_meshtastic_client() {
            let _ = self.ble.queue_from_radio(response);
            self.meshtastic.rx_count = self.meshtastic.rx_count.wrapping_add(1);
            let _ = self.ble.notify_from_num(self.meshtastic.rx_count);
        }
    }

    /// Handle a MeshCore companion protocol frame from a BLE NUS client and
    /// send the response frame(s) back to that same connection.
    fn handle_meshcore_companion(&mut self, frame: &[u8], conn_handle: u16) {
        let now = millis();
        let responses = self.meshcore_companion.handle_frame(frame, now);
        for resp in &responses {
            let _ = self.ble.nus_send(conn_handle, resp);
        }
        if self.meshcore_companion.radio_dirty {
            self.meshcore_companion.radio_dirty = false;
            let bw = match self.meshcore_companion.bandwidth_hz {
                62_500 => 0x03,
                125_000 => 0x04,
                250_000 => 0x05,
                500_000 => 0x06,
                _ => 0x05,
            };
            let config = RadioConfig {
                frequency: self.meshcore_companion.freq_hz,
                spreading_factor: self.meshcore_companion.spreading_factor.clamp(7, 12),
                bandwidth: bw,
                coding_rate: self.meshcore_companion.coding_rate.saturating_sub(4).clamp(1, 4),
                tx_power: 22,
                sync_word: 0x12,
                preamble_length: 16,
                crc_enabled: true,
                implicit_header: false,
                ldro: self.meshcore_companion.spreading_factor >= 11,
            };
            if self.radio.configure(&config).is_ok() {
                let _ = self.radio.start_rx(0);
                self.rx_active = true;
                log::info!("[MeshCore] Radio reconfigured from companion params");
            }
        }
    }

    /// Handle a raw Meshtastic ToRadio payload written to the BLE toRadio
    /// characteristic (BLE Meshtastic traffic is unframed protobuf, unlike the
    /// 0x94C3 serial framing).
    fn handle_meshtastic_ble(&mut self, data: &[u8], uart: &SerialIo) {
        if self.router.lora_protocol() != Protocol::Meshtastic {
            self.configure_radio_for_protocol(Protocol::Meshtastic);
        }
        let mut frame = MeshtasticFrame::new();
        if frame.payload.extend_from_slice(data).is_err() {
            return;
        }
        self.mesh_from_ble = true;
        self.handle_meshtastic_frame(&frame, uart);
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

    fn handle_rnode_frame(&mut self, frame: &KissFrame, uart: &SerialIo) {
        let chip_mode = self.radio.get_status().map(|(m, _)| m).unwrap_or(0xFF);
        self.rnode.set_debug_counters(
            self.stats.rx_packets,
            self.stats.rx_errors,
            DIO1_COUNT.load(Ordering::Relaxed),
            chip_mode,
        );
        if let Some(response) = self.rnode.process_frame(frame) {
            let encoded = response.encode();
            let _ = uart.write(&encoded);
        }
        // RNS sends freq/bw/sf/cr, then RADIO_STATE(1). Storing them in
        // rnode.config alone leaves the SX1262 on stale parameters while
        // every getter echoes the new ones -- validateRadioState() passes
        // and the radio is on the wrong frequency (deaf, and TXing where
        // nobody listens). Push the config into the radio once online;
        // parameter changes while online reconfigure immediately.
        if self.rnode.take_config_dirty() && self.rnode.is_online() {
            self.configure_radio_for_protocol(Protocol::RNode);
        }
        if frame.command == KissCommand::DataFrame as u8 {
            if self.rnode.get_tx_data(frame).is_some() {
                // Real RNode prepends a 1-byte OTA header (sequence + split
                // flag) to every LoRa payload and splits at 254 bytes; without
                // it a real RNode strips the first payload byte as "header".
                let fragments = self.rnode.make_ota_fragments(&frame.data);
                self.rx_active = false;
                let mut ok = true;
                for frag in &fragments {
                    if self.radio.transmit(frag).is_err() {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    self.stats.tx_packets += 1;
                } else {
                    self.stats.tx_errors += 1;
                }
                if self.radio.start_rx(0).is_ok() {
                    self.rx_active = true;
                }
            }
        }
        if self.rnode.is_online() && !self.rx_active {
            if self.radio.start_rx(0).is_ok() {
                self.rx_active = true;
            }
        }
    }

    fn check_rx(&mut self, uart: &SerialIo) {
        if !self.rx_active {
            return;
        }
        match self.radio.check_rx() {
            Ok(Some((data, rssi, snr))) => {
                self.stats.rx_packets += 1;
                self.route_rx_packet(&data, rssi, snr, uart);
                let _ = self.radio.start_rx(0);
            }
            Ok(None) => {
            }
            Err(RadioError::RxTimeout) => {
                let _ = self.radio.start_rx(0);
            }
            Err(RadioError::CrcError) => {
                self.stats.rx_errors += 1;
                let _ = self.radio.start_rx(0);
            }
            Err(_) => {
                self.stats.rx_errors += 1;
                let _ = self.radio.start_rx(0);
            }
        }
    }

    fn route_rx_packet(&mut self, data: &[u8], rssi: i16, snr: i8, uart: &SerialIo) {
        // Serial/USB/NUS clients drive `serial_protocol`; a BLE Meshtastic
        // client only claims the LoRa protocol, so fall back to that.
        let protocol = if self.serial_protocol != Protocol::Unknown {
            self.serial_protocol
        } else {
            self.router.lora_protocol()
        };
        match protocol {
            Protocol::MeshCore => {
                if let Some(frame) = protocol::build_receive(rssi, snr, data) {
                    self.send_frame(uart, &frame);
                }
            }
            Protocol::Meshtastic => {
                match self.meshtastic.process_lora_packet(data, rssi as i32, snr as f32) {
                    Some(packet) => match meshtastic::encode_fromradio_packet(&packet) {
                        Some(from_radio) => {
                            if self.serial_protocol == Protocol::Meshtastic {
                                if let Some(serial_frame) = self.meshtastic.build_serial_frame(&from_radio) {
                                    let _ = uart.write(&serial_frame);
                                }
                            }
                            if self.ble.has_meshtastic_client() {
                                let _ = self.ble.queue_from_radio(&from_radio);
                                self.meshtastic.rx_count = self.meshtastic.rx_count.wrapping_add(1);
                                let _ = self.ble.notify_from_num(self.meshtastic.rx_count);
                                log::info!("[MT] decoded -> app ({} bytes)", from_radio.len());
                            } else {
                                log::info!("[MT] decoded, no app connected");
                            }
                        }
                        None => log::warn!("[MT] decoded but FromRadio encode failed"),
                    },
                    None => log::warn!("[MT] LoRa packet dropped (parse/decrypt failed)"),
                }
            }
            Protocol::RNode => {
                // Packet first as CMD_DATA, then RSSI/SNR as their own stat frames --
                // that is how RNode firmware reports them and what RNS parses.
                // process_lora_packet strips the RNode OTA header and returns
                // None while a split packet is still being reassembled.
                if let Some(frame) = self.rnode.process_lora_packet(data, rssi, snr) {
                    let _ = uart.write(&frame.encode());
                    if let Some(f) = self.rnode.rssi_frame() {
                        let _ = uart.write(&f.encode());
                    }
                    if let Some(f) = self.rnode.snr_frame() {
                        let _ = uart.write(&f.encode());
                    }
                }
            }
            _ => {
                // No app connected / no protocol active: nothing to deliver.
            }
        }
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

fn dio1_isr() {
    DIO1_COUNT.fetch_add(1, Ordering::Relaxed);
    DIO1_TRIGGERED.store(true, Ordering::Release);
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
        esp_idf_sys::esp_task_wdt_init(&config);
        esp_idf_sys::esp_task_wdt_add(core::ptr::null_mut());
    }
}

fn feed_watchdog() {
    unsafe {
        esp_idf_sys::esp_task_wdt_reset();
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
    let mut dio1 = PinDriver::input(peripherals.pins.gpio14).unwrap();
    dio1.set_pull(Pull::Down).unwrap();
    dio1.set_interrupt_type(esp_idf_hal::gpio::InterruptType::PosEdge).unwrap();
    log::info!("[INIT] SPI OK");

    // Heltec V4 RF front end (GC1109 on V4.2 / KCT8103L on V4.3):
    //   GPIO7  = VFEM LDO enable (powers the FEM)
    //   GPIO2  = CSD chip enable (HIGH = on)
    //   GPIO46 = CPS on V4.2 (HIGH = full PA); unused by the V4.3 FEM
    //   GPIO5  = CTX on V4.3 (HIGH = TX PA path, LOW = RX LNA path); unused on V4.2
    // TX/RX path switching on V4.2 is done by SX1262 DIO2 (SetDio2AsRfSwitchCtrl).
    let mut fem_en = PinDriver::output(peripherals.pins.gpio2).unwrap();
    let mut vfem = PinDriver::output(peripherals.pins.gpio7).unwrap();
    let mut fem_pa = PinDriver::output(peripherals.pins.gpio46).unwrap();
    let fem_ctx = PinDriver::output(peripherals.pins.gpio5).unwrap();
    fem_en.set_high().unwrap();
    vfem.set_high().unwrap();
    fem_pa.set_high().unwrap();
    core::mem::forget(fem_en);
    core::mem::forget(vfem);
    core::mem::forget(fem_pa);
    log::info!("[INIT] Heltec V4 FEM/PA enabled (V4.2 GC1109 / V4.3 KCT8103L)");

    unsafe {
        dio1.subscribe(dio1_isr).unwrap();
    }
    dio1.enable_interrupt().unwrap();

    let mut radio = Sx1262::new(spi, nss, reset, busy, dio1).with_fem_ctx(fem_ctx);
    match radio.init() {
        Ok(()) => log::info!("[INIT] SX1262 OK"),
        Err(e) => log::error!("[INIT] SX1262 FAILED: {:?}", e),
    }

    let mut lunarcore = LunarCore::new(radio, identity);
    lunarcore.repeater_enabled = load_repeater_setting();
    log::info!("[INIT] LunarCore OK (repeater: {})", if lunarcore.repeater_enabled { "ON" } else { "OFF" });

    log::info!("[INIT] Starting BLE stack");
    match lunarcore.ble.init("LunarCore") {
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
        ..Default::default()
    };
    let mut battery_channel = AdcChannelDriver::new(&adc1, peripherals.pins.gpio1, &adc_config).unwrap();
    log::info!("[INIT] ADC OK");

    log::info!("========================================");
    log::info!(" Protocols: MeshCore, Meshtastic, KISS");
    log::info!(" Waiting for protocol detection...");
    log::info!("========================================");

    // Listen on Meshtastic LongFast by default so the node hears real traffic before
    // any app connects. An app selecting a different protocol re-configures and
    // re-arms RX via configure_radio_for_protocol().
    lunarcore.configure_radio_for_protocol(Protocol::Meshtastic);
    log::info!("[INIT] Radio configured for Meshtastic LongFast (906.875MHz, SF11, 250kHz, sync 0x2B)");

    let mut last_second = 0u32;
    let mut battery_check_interval = 0u32;

    // Per-protocol display theming: show a branded splash when the active
    // protocol changes, and hold it briefly before status updates resume.
    let mut shown_screen = display::ProtocolScreen::LunarCore;
    let mut splash_hold_until = 0u32;

    let mut current_irq: u16 = 0;
    let mut last_nonzero_irq: u16 = 0;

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
        lunarcore.process_radio_events(&serial);

        // Header UART (GPIO43/44)
        let mut byte = [0u8; 1];
        while serial.read_uart(&mut byte) > 0 {
            serial.set_active(SerialSource::Uart);
            lunarcore.process_serial_byte(byte[0], &serial);
            LAST_ACTIVITY.store(now, Ordering::Relaxed);
        }

        // Native USB-C (USB-Serial-JTAG) — the port apps use on the Heltec V4
        while serial.read_usb(&mut byte) > 0 {
            serial.set_active(SerialSource::UsbJtag);
            lunarcore.process_serial_byte(byte[0], &serial);
            LAST_ACTIVITY.store(now, Ordering::Relaxed);
        }

        // BLE inbound data: Meshtastic service carries raw ToRadio protobufs;
        // NUS carries a byte stream that goes through protocol detection just
        // like serial (MeshCore framing, KISS, or AT).
        while let Some(packet) = lunarcore.ble.read_with_service() {
            match packet.service {
                ServiceType::Meshtastic => {
                    lunarcore.handle_meshtastic_ble(&packet.data, &serial);
                }
                ServiceType::Nus => {
                    log::info!(
                        "[BLE] NUS RX: {} bytes {:02x?}",
                        packet.data.len(),
                        &packet.data[..packet.data.len().min(16)]
                    );
                    // The MeshCore app speaks its companion protocol (one
                    // command frame per BLE write) over NUS. Its first frame is
                    // DEVICE_QUERY (0x16), followed by APP_START (0x01); once
                    // either is seen this link is MeshCore and each frame gets a
                    // response frame. Other NUS clients (RNode/KISS, AT) go
                    // through byte-wise protocol detection as before.
                    let first = packet.data.first().copied().unwrap_or(0);
                    if lunarcore.meshcore_companion.active
                        || first == 0x16
                        || first == 0x01
                    {
                        lunarcore.handle_meshcore_companion(&packet.data, packet.conn_handle);
                    } else {
                        serial.set_active(SerialSource::BleNus);
                        for &b in packet.data.iter() {
                            lunarcore.process_serial_byte(b, &serial);
                        }
                        if let Some(ble_out) = serial.take_ble_tx() {
                            let _ = lunarcore.ble.nus_send(packet.conn_handle, &ble_out);
                        }
                    }
                }
                ServiceType::Unknown => {}
            }
            LAST_ACTIVITY.store(now, Ordering::Relaxed);
        }

        // Flush responses generated for BLE NUS clients
        if let Some(ble_out) = serial.take_ble_tx() {
            lunarcore.ble.nus_broadcast(&ble_out);
        }

        // Keep advertising whenever the host is up and we have free slots
        if lunarcore.ble.is_synced()
            && !lunarcore.ble.is_advertising()
            && (lunarcore.ble.connection_count() as usize) < ble::MAX_CONNECTIONS
        {
            if let Err(e) = lunarcore.ble.start_advertising() {
                log::warn!("[BLE] Advertising start failed: {:?}", e);
            } else {
                log::info!("[BLE] Advertising as 'LunarCore' (NUS + Meshtastic)");
            }
        }

        if let Ok(irq) = lunarcore.radio.get_irq_status() {
            current_irq = irq;
            if irq != 0 {
                last_nonzero_irq = irq;
            }
            if irq != 0 {
                if irq & 0x40 != 0 {
                    // RF energy arrived but failed CRC -- almost always a modem
                    // parameter mismatch (SF/BW/CR/LDRO/sync) against the sender.
                    lunarcore.stats.rx_errors += 1;
                    log::warn!("[RADIO] CRC error (irq=0x{:04X})", irq);
                }
                if (irq & 0x02 != 0) && (irq & 0x40 == 0) {
                    match lunarcore.radio.read_packet() {
                        Ok((data, rssi, snr)) => {
                            lunarcore.stats.rx_packets += 1;
                            lunarcore.stats.last_rssi = rssi;
                            log::info!(
                                "[RADIO] RX {} bytes, RSSI {} dBm, SNR {}",
                                data.len(), rssi, snr
                            );
                            lunarcore.route_rx_packet(&data, rssi, snr, &serial);
                            if lunarcore.maybe_relay_packet(&data, now) {
                                lunarcore.led.flash(3);
                            } else {
                                lunarcore.led.flash(2);
                            }
                        }
                        Err(_) => {
                            lunarcore.stats.rx_errors += 1;
                        }
                    }
                }
                let _ = lunarcore.radio.clear_irq(irq);
                if (irq & 0x01 != 0) || (irq & 0x02 != 0) {
                    let _ = lunarcore.radio.start_rx(0);
                    lunarcore.rx_active = true;
                }
            }
        }

        if lunarcore.led.update(now) {
            if lunarcore.led.is_on {
                let _ = led_pin.set_high();
            } else {
                let _ = led_pin.set_low();
            }
        }

        if now.wrapping_sub(battery_check_interval) >= 10_000 {
            battery_check_interval = now;
            if let Ok(adc_value) = adc1.read(&mut battery_channel) {
                lunarcore.update_battery(adc_value as u32);
            }
        }

        {
            let ble_now = lunarcore.ble.connection_count();
            // Signed comparison: bytes processed this iteration set
            // last_serial_rx to a millis() taken AFTER `now` was captured, so
            // the unsigned difference underflowed to ~4 billion and this
            // "reset after 30s idle" fired on nearly every frame received --
            // each reset re-detected the protocol and reconfigured the radio
            // (~40 ms in standby), aborting any LoRa reception in progress.
            if lunarcore.serial_protocol != Protocol::Unknown
                && ble_now == 0
                && lunarcore.last_serial_rx > 0
                && (now.wrapping_sub(lunarcore.last_serial_rx) as i32) > 30_000
            {
                log::info!("Serial idle 30s, resetting protocol");
                lunarcore.reset_protocol();
            }
            if lunarcore.prev_ble_connections > 0 && ble_now == 0 {
                // Drop any queued Meshtastic fromRadio data so a future client
                // doesn't read another session's leftovers.
                lunarcore.ble.clear_from_radio_queue();
                // End any MeshCore companion session so the next NUS client
                // gets fresh protocol detection.
                lunarcore.meshcore_companion.active = false;
                if lunarcore.last_serial_rx == 0
                    || (now.wrapping_sub(lunarcore.last_serial_rx) as i32) > 5_000
                {
                    log::info!("BLE disconnected, resetting protocol");
                    lunarcore.reset_protocol();
                }
            }
            lunarcore.prev_ble_connections = ble_now;
        }

        // Protocol changed -> branded splash for the newly active protocol.
        {
            let screen = lunarcore.display_screen();
            if screen != shown_screen {
                shown_screen = screen;
                if screen != display::ProtocolScreen::LunarCore {
                    let _ = status_display.show_protocol_splash(screen, "");
                    splash_hold_until = now.wrapping_add(1800);
                    log::info!("[OLED] {} screen active", screen.title());
                }
            }
        }

        let current_second = now / 1000;
        if current_second > last_second {
            last_second = current_second;
            lunarcore.stats.uptime_seconds = current_second;
            let splash_showing = (now.wrapping_sub(splash_hold_until) as i32) < 0;
            if current_second % 2 == 0 && !splash_showing {
                let (freq_khz, sf, bw_khz) = lunarcore.display_radio_params();
                let (chip_mode, _cmd_status) = lunarcore.radio.get_status().unwrap_or((0, 0));
                let device_errors = lunarcore.radio.get_errors().unwrap_or(0);
                let status = display::StatusContent {
                    screen: shown_screen,
                    freq_khz,
                    sf,
                    bw_khz,
                    node_id: lunarcore.identity.node_id,
                    battery_pct: lunarcore.battery.percentage,
                    rx_count: lunarcore.stats.rx_packets,
                    tx_count: lunarcore.stats.tx_packets,
                    rssi: lunarcore.stats.last_rssi,
                    connected: lunarcore.serial_protocol != Protocol::Unknown
                        || lunarcore.meshcore_companion.active
                        || lunarcore.ble.has_meshtastic_client(),
                    irq_status: current_irq,
                    last_irq: last_nonzero_irq,
                    dio1_count: DIO1_COUNT.load(Ordering::Relaxed),
                    chip_mode,
                    device_errors,
                    repeater_active: lunarcore.repeater_active(),
                    relay_count: lunarcore.relay_count,
                };
                let _ = status_display.show_status(&status);
            }
            if current_second % 60 == 0 {
                log::info!("Uptime: {}s, RX: {}, TX: {}",
                    current_second,
                    lunarcore.stats.rx_packets,
                    lunarcore.stats.tx_packets);
            }
        }
        FreeRtos::delay_ms(1);
    }
}
