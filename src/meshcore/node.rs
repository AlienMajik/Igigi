//! MeshCore mesh node: identity, contacts, group channels, routing and the
//! chat layer. A port of upstream `Mesh.cpp` + `BaseChatMesh.cpp` +
//! the mesh half of `examples/companion_radio/MyMesh.cpp`.
//!
//! The node is driven by the main loop:
//!   * `on_radio_rx()` for every LoRa frame received in MeshCore mode,
//!   * `poll_tx()` to fetch the next frame that is due for transmission,
//!   * `handle_cmd()` (companion.rs) for app command frames,
//!   * `pop_out_frame()` for response/push frames to deliver to the app.
//!
//! It has no hardware dependencies so the host test crate can run it.

extern crate alloc;
use alloc::collections::VecDeque;
use alloc::vec::Vec;

use crate::crypto::ed25519::{Ed25519, Signature};
use crate::crypto::sha256::Sha256;

use super::cipher::{self, CIPHER_BLOCK_SIZE};
use super::packet::*;

pub const PUB_KEY_SIZE: usize = 32;
pub const SIGNATURE_SIZE: usize = 64;
pub const MAX_ADVERT_DATA_SIZE: usize = 32;
pub const MAX_TEXT_LEN: usize = 160;
pub const MAX_FRAME_SIZE: usize = 176;

/// As MeshCore's own companion firmware for this board.
pub const MAX_CONTACTS: usize = 350;
pub const MAX_ANON_CONTACTS: usize = 8;
pub const MAX_GROUP_CHANNELS: usize = 16;
/// As MeshCore's own firmware for this board. A sender gets an ACK even
/// when this is full, so it should not fill up while the phone is away.
pub const OFFLINE_QUEUE_SIZE: usize = 256;
pub const MAX_OUTBOUND: usize = 16;
const MAX_PACKET_HASHES: usize = 160;
const EXPECTED_ACK_TABLE_SIZE: usize = 8;
const ADVERT_PATH_TABLE_SIZE: usize = 16;
const MAX_OUT_FRAMES: usize = 400;
const ADVERT_BLOB_CACHE: usize = 24;

/// Shortest time between two unprompted adverts.
const AUTO_ADVERT_MIN_GAP_MS: u32 = 10_000;

pub const ADV_TYPE_NONE: u8 = 0;
pub const ADV_TYPE_CHAT: u8 = 1;
pub const ADV_TYPE_REPEATER: u8 = 2;
pub const ADV_TYPE_ROOM: u8 = 3;
pub const ADV_TYPE_SENSOR: u8 = 4;
pub const ADV_LATLON_MASK: u8 = 0x10;
pub const ADV_FEAT1_MASK: u8 = 0x20;
pub const ADV_FEAT2_MASK: u8 = 0x40;
pub const ADV_NAME_MASK: u8 = 0x80;

pub const TXT_TYPE_PLAIN: u8 = 0;
pub const TXT_TYPE_CLI_DATA: u8 = 1;
pub const TXT_TYPE_SIGNED_PLAIN: u8 = 2;
pub const TXT_TYPE_CLI_COMMAND: u8 = 3;

pub const REQ_TYPE_GET_STATUS: u8 = 0x01;
pub const REQ_TYPE_GET_TELEMETRY_DATA: u8 = 0x03;
const TELEM_PERM_BASE: u8 = 0x01;
const RESP_SERVER_LOGIN_OK: u8 = 0;

const TXT_ACK_DELAY: u32 = 200;
const SERVER_RESPONSE_DELAY: u32 = 300;
const SEND_TIMEOUT_BASE_MILLIS: u32 = 500;
const FLOOD_SEND_TIMEOUT_FACTOR: u32 = 16;
const DIRECT_SEND_PERHOP_FACTOR: u32 = 6;
const DIRECT_SEND_PERHOP_EXTRA_MILLIS: u32 = 250;
pub const LAZY_CONTACTS_WRITE_DELAY: u32 = 5000;
/// A known contact advertising again changes little more than a time stamp.
/// Writing the whole list for each would wear out the flash.
pub const STALE_CONTACTS_WRITE_DELAY: u32 = 15 * 60 * 1000;

pub const PUBLIC_GROUP_PSK: &str = "izOH6cXN6mrJ5e26oRXNcg==";

pub const AUTO_ADD_OVERWRITE_OLDEST: u8 = 1 << 0;
pub const AUTO_ADD_CHAT: u8 = 1 << 1;
pub const AUTO_ADD_REPEATER: u8 = 1 << 2;
pub const AUTO_ADD_ROOM_SERVER: u8 = 1 << 3;
pub const AUTO_ADD_SENSOR: u8 = 1 << 4;

// Response / push codes shared with companion.rs.
pub const RESP_CODE_CONTACT_MSG_RECV: u8 = 7;
pub const RESP_CODE_CHANNEL_MSG_RECV: u8 = 8;
pub const RESP_CODE_CONTACT_MSG_RECV_V3: u8 = 16;
pub const RESP_CODE_CHANNEL_MSG_RECV_V3: u8 = 17;
pub const RESP_CODE_CHANNEL_DATA_RECV: u8 = 27;
pub const PUSH_CODE_ADVERT: u8 = 0x80;
pub const PUSH_CODE_PATH_UPDATED: u8 = 0x81;
pub const PUSH_CODE_SEND_CONFIRMED: u8 = 0x82;
pub const PUSH_CODE_MSG_WAITING: u8 = 0x83;
pub const PUSH_CODE_RAW_DATA: u8 = 0x84;
pub const PUSH_CODE_LOGIN_SUCCESS: u8 = 0x85;
pub const PUSH_CODE_LOGIN_FAIL: u8 = 0x86;
pub const PUSH_CODE_STATUS_RESPONSE: u8 = 0x87;
pub const PUSH_CODE_LOG_RX_DATA: u8 = 0x88;
pub const PUSH_CODE_TRACE_DATA: u8 = 0x89;
pub const PUSH_CODE_NEW_ADVERT: u8 = 0x8A;
pub const PUSH_CODE_TELEMETRY_RESPONSE: u8 = 0x8B;
pub const PUSH_CODE_BINARY_RESPONSE: u8 = 0x8C;
pub const PUSH_CODE_PATH_DISCOVERY_RESPONSE: u8 = 0x8D;
pub const PUSH_CODE_CONTROL_DATA: u8 = 0x8E;
pub const PUSH_CODE_CONTACT_DELETED: u8 = 0x8F;
pub const PUSH_CODE_CONTACTS_FULL: u8 = 0x90;

pub const MSG_SEND_FAILED: u8 = 0;
pub const MSG_SEND_SENT_FLOOD: u8 = 1;
pub const MSG_SEND_SENT_DIRECT: u8 = 2;

pub type Frame = Vec<u8>;

/// Local Ed25519 identity in MeshCore's (orlp) 64-byte private key format.
#[derive(Clone)]
pub struct LocalIdentity {
    pub pub_key: [u8; 32],
    pub prv_key: [u8; 64],
}

impl LocalIdentity {
    /// Derive from a 32-byte seed. MeshCore reserves public keys starting
    /// with 0x00 / 0xFF (they collide with special path hashes), so the seed
    /// is re-hashed until the key is usable.
    pub fn from_seed(seed: &[u8; 32]) -> Self {
        let mut s = *seed;
        loop {
            let prv_key = Ed25519::expand_seed(&s);
            let pub_key = Ed25519::public_key_expanded(&prv_key);
            if pub_key[0] != 0x00 && pub_key[0] != 0xFF {
                return Self { pub_key, prv_key };
            }
            s = Sha256::hash(&s);
        }
    }

    /// Load an imported 64-byte private key.
    pub fn from_expanded(prv: &[u8; 64]) -> Option<Self> {
        let pub_key = Ed25519::public_key_expanded(prv);
        if pub_key[0] == 0x00 || pub_key[0] == 0xFF {
            return None;
        }
        // A damaged key would sign adverts that nobody accepts.
        let id = Self { pub_key, prv_key: *prv };
        if !Ed25519::verify(&pub_key, b"igigi", &crate::crypto::ed25519::Signature(id.sign(b"igigi"))) {
            return None;
        }
        Some(id)
    }

    pub fn sign(&self, message: &[u8]) -> [u8; 64] {
        Ed25519::sign_expanded(&self.prv_key, &self.pub_key, message).0
    }

    pub fn shared_secret(&self, other_pub: &[u8; 32]) -> [u8; 32] {
        Ed25519::key_exchange(&self.prv_key, other_pub)
    }
}

#[derive(Clone)]
pub struct Contact {
    pub pub_key: [u8; 32],
    pub name: [u8; 32],
    pub typ: u8,
    pub flags: u8,
    pub out_path_len: u8,
    pub out_path: [u8; MAX_PATH_SIZE],
    pub last_advert_timestamp: u32,
    pub lastmod: u32,
    pub gps_lat: i32,
    pub gps_lon: i32,
    pub sync_since: u32,
    secret: Option<[u8; 32]>,
}

pub const CONTACT_RECORD_SIZE: usize = 32 + 32 + 3 + MAX_PATH_SIZE + 20;

impl Contact {
    pub fn empty() -> Self {
        Self {
            pub_key: [0; 32],
            name: [0; 32],
            typ: ADV_TYPE_NONE,
            flags: 0,
            out_path_len: OUT_PATH_UNKNOWN,
            out_path: [0; MAX_PATH_SIZE],
            last_advert_timestamp: 0,
            lastmod: 0,
            gps_lat: 0,
            gps_lon: 0,
            sync_since: 0,
            secret: None,
        }
    }

    pub fn name_str(&self) -> &str {
        let n = self.name.iter().position(|&b| b == 0).unwrap_or(self.name.len());
        core::str::from_utf8(&self.name[..n]).unwrap_or("?")
    }

    pub fn set_name(&mut self, name: &[u8]) {
        self.name = [0; 32];
        let n = name.iter().position(|&b| b == 0).unwrap_or(name.len()).min(31);
        self.name[..n].copy_from_slice(&name[..n]);
    }

    pub fn is_fav(&self) -> bool {
        self.flags & 0x01 != 0
    }

    fn write_record(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.pub_key);
        out.extend_from_slice(&self.name);
        out.push(self.typ);
        out.push(self.flags);
        out.push(self.out_path_len);
        out.extend_from_slice(&self.out_path);
        out.extend_from_slice(&self.last_advert_timestamp.to_le_bytes());
        out.extend_from_slice(&self.lastmod.to_le_bytes());
        out.extend_from_slice(&self.gps_lat.to_le_bytes());
        out.extend_from_slice(&self.gps_lon.to_le_bytes());
        out.extend_from_slice(&self.sync_since.to_le_bytes());
    }

    fn read_record(r: &[u8]) -> Option<Self> {
        if r.len() < CONTACT_RECORD_SIZE {
            return None;
        }
        let mut c = Contact::empty();
        c.pub_key.copy_from_slice(&r[0..32]);
        c.name.copy_from_slice(&r[32..64]);
        c.name[31] = 0;
        c.typ = r[64];
        c.flags = r[65];
        c.out_path_len = r[66];
        c.out_path.copy_from_slice(&r[67..67 + MAX_PATH_SIZE]);
        let o = 67 + MAX_PATH_SIZE;
        c.last_advert_timestamp = rd_u32(r, o);
        c.lastmod = rd_u32(r, o + 4);
        c.gps_lat = rd_u32(r, o + 8) as i32;
        c.gps_lon = rd_u32(r, o + 12) as i32;
        c.sync_since = rd_u32(r, o + 16);
        if c.out_path_len != OUT_PATH_UNKNOWN && !is_valid_path_len(c.out_path_len) {
            c.out_path_len = OUT_PATH_UNKNOWN;
        }
        if c.pub_key.iter().all(|&b| b == 0) {
            return None;
        }
        Some(c)
    }
}

#[derive(Clone)]
pub struct Channel {
    pub name: [u8; 32],
    pub secret: [u8; 32],
    pub hash: u8,
}

impl Channel {
    pub const fn empty() -> Self {
        Self { name: [0; 32], secret: [0; 32], hash: 0 }
    }
    pub fn is_empty(&self) -> bool {
        self.name[0] == 0
    }
    pub fn name_str(&self) -> &str {
        let n = self.name.iter().position(|&b| b == 0).unwrap_or(self.name.len());
        core::str::from_utf8(&self.name[..n]).unwrap_or("?")
    }
    pub fn set(&mut self, name: &[u8], secret16: &[u8]) {
        self.name = [0; 32];
        let n = name.iter().position(|&b| b == 0).unwrap_or(name.len()).min(31);
        self.name[..n].copy_from_slice(&name[..n]);
        self.secret = [0; 32];
        let k = secret16.len().min(32);
        self.secret[..k].copy_from_slice(&secret16[..k]);
        // 128-bit keys hash over 16 bytes, 256-bit keys over all 32.
        let hl = if self.secret[16..].iter().all(|&b| b == 0) { 16 } else { 32 };
        self.hash = Sha256::hash(&self.secret[..hl])[0];
    }
}

#[derive(Clone)]
pub struct Prefs {
    pub node_name: [u8; 32],
    pub freq_khz: u32,
    pub bw_hz: u32,
    pub sf: u8,
    pub cr: u8,
    pub tx_power_dbm: i8,
    pub node_lat: i32,
    pub node_lon: i32,
    pub manual_add_contacts: u8,
    pub telemetry_modes: u8,
    pub advert_loc_policy: u8,
    pub multi_acks: u8,
    pub client_repeat: u8,
    pub path_hash_mode: u8,
    pub autoadd_config: u8,
    pub autoadd_max_hops: u8,
    pub ble_pin: u32,
    pub rx_delay_base_milli: u32,
    pub airtime_factor_milli: u32,
    pub default_scope_name: [u8; 31],
    pub default_scope_key: [u8; 16],
}

pub const PREFS_BLOB_SIZE: usize = 1 + 32 + 4 + 4 + 2 + 1 + 8 + 8 + 4 + 8 + 31 + 16 + 4;
/// 0xC3: TX power is the SX1262 level (0xC2 stored dBm at the antenna).
pub const PREFS_MAGIC: u8 = 0xC3;
pub const PREFS_MAGIC_V1: u8 = 0xC2;

impl Prefs {
    pub fn defaults() -> Self {
        Self {
            node_name: [0; 32],
            // MeshCore "USA/Canada (Recommended)" preset.
            freq_khz: 910_525,
            bw_hz: 62_500,
            sf: 7,
            cr: 5,
            // MeshCore's own default for this board: 10 into the
            // amplifier is about 22 dBm at the antenna.
            tx_power_dbm: 10,
            node_lat: 0,
            node_lon: 0,
            manual_add_contacts: 0,
            telemetry_modes: 0,
            advert_loc_policy: 0,
            multi_acks: 0,
            client_repeat: 0,
            path_hash_mode: 0,
            // Like MeshCore: a full list stays as it is. Overwriting would let
            // anyone in range push out real contacts with made-up ones.
            autoadd_config: 0,
            autoadd_max_hops: 0,
            ble_pin: 0,
            rx_delay_base_milli: 0,
            airtime_factor_milli: 1000,
            default_scope_name: [0; 31],
            default_scope_key: [0; 16],
        }
    }

    pub fn name_str(&self) -> &str {
        let n = self.node_name.iter().position(|&b| b == 0).unwrap_or(self.node_name.len());
        core::str::from_utf8(&self.node_name[..n]).unwrap_or("Igigi")
    }

    pub fn set_name(&mut self, name: &[u8]) {
        self.node_name = [0; 32];
        let n = name.iter().position(|&b| b == 0).unwrap_or(name.len()).min(31);
        self.node_name[..n].copy_from_slice(&name[..n]);
    }

    pub fn to_blob(&self, rtc_epoch: u32) -> Vec<u8> {
        let mut b = Vec::with_capacity(PREFS_BLOB_SIZE);
        b.push(PREFS_MAGIC);
        b.extend_from_slice(&self.node_name);
        b.extend_from_slice(&self.freq_khz.to_le_bytes());
        b.extend_from_slice(&self.bw_hz.to_le_bytes());
        b.push(self.sf);
        b.push(self.cr);
        b.push(self.tx_power_dbm as u8);
        b.extend_from_slice(&self.node_lat.to_le_bytes());
        b.extend_from_slice(&self.node_lon.to_le_bytes());
        b.push(self.manual_add_contacts);
        b.push(self.telemetry_modes);
        b.push(self.advert_loc_policy);
        b.push(self.multi_acks);
        b.push(self.client_repeat);
        b.push(self.path_hash_mode);
        b.push(self.autoadd_config);
        b.push(self.autoadd_max_hops);
        b.extend_from_slice(&self.ble_pin.to_le_bytes());
        b.extend_from_slice(&self.rx_delay_base_milli.to_le_bytes());
        b.extend_from_slice(&self.airtime_factor_milli.to_le_bytes());
        b.extend_from_slice(&self.default_scope_name);
        b.extend_from_slice(&self.default_scope_key);
        b.extend_from_slice(&rtc_epoch.to_le_bytes());
        b
    }

    /// Returns the prefs and the RTC value saved alongside them.
    pub fn from_blob(b: &[u8]) -> Option<(Self, u32)> {
        if b.len() < PREFS_BLOB_SIZE || b[0] != PREFS_MAGIC {
            return None;
        }
        let mut p = Prefs::defaults();
        let mut i = 1;
        p.node_name.copy_from_slice(&b[i..i + 32]);
        p.node_name[31] = 0;
        i += 32;
        p.freq_khz = rd_u32(b, i);
        p.bw_hz = rd_u32(b, i + 4);
        i += 8;
        p.sf = b[i];
        p.cr = b[i + 1];
        p.tx_power_dbm = b[i + 2] as i8;
        i += 3;
        p.node_lat = rd_u32(b, i) as i32;
        p.node_lon = rd_u32(b, i + 4) as i32;
        i += 8;
        p.manual_add_contacts = b[i];
        p.telemetry_modes = b[i + 1];
        p.advert_loc_policy = b[i + 2];
        p.multi_acks = b[i + 3];
        p.client_repeat = b[i + 4];
        p.path_hash_mode = b[i + 5].min(2);
        p.autoadd_config = b[i + 6];
        p.autoadd_max_hops = b[i + 7];
        i += 8;
        p.ble_pin = rd_u32(b, i);
        p.rx_delay_base_milli = rd_u32(b, i + 4);
        p.airtime_factor_milli = rd_u32(b, i + 8);
        i += 12;
        p.default_scope_name.copy_from_slice(&b[i..i + 31]);
        i += 31;
        p.default_scope_key.copy_from_slice(&b[i..i + 16]);
        i += 16;
        let rtc = rd_u32(b, i);
        // Sanitise.
        if !(150_000..=2_500_000).contains(&p.freq_khz) {
            p.freq_khz = 910_525;
        }
        if !(7_000..=500_000).contains(&p.bw_hz) {
            p.bw_hz = 62_500;
        }
        p.sf = p.sf.clamp(5, 12);
        p.cr = p.cr.clamp(5, 8);
        p.tx_power_dbm = p.tx_power_dbm.clamp(-9, 22);
        Some((p, rtc))
    }
}

struct Outbound {
    due: u32,
    pri: u8,
    pkt: Packet,
}

#[derive(Clone, Copy, Default)]
struct ExpectedAck {
    ack: u32,
    msg_sent: u32,
    contact_key: [u8; 6],
}

/// The flooded copy of a routed message, held until its acknowledgement
/// arrives or is overdue.
struct FloodFallback {
    ack: u32,
    due: u32,
    contact_key: [u8; 6],
    timestamp: u32,
    pkt: Packet,
}
const MAX_FALLBACKS: usize = 4;

#[derive(Clone, Copy)]
struct AdvertPath {
    pubkey_prefix: [u8; 7],
    recv_timestamp: u32,
    path_len: u8,
    path: [u8; MAX_PATH_SIZE],
}

/// Counters the companion `CMD_GET_STATS` reports and the OLED shows.
#[derive(Default, Clone)]
pub struct McStats {
    pub battery_mv: u16,
    pub noise_floor: i16,
    pub last_rssi: i16,
    pub last_snr_q4: i8,
    pub n_recv: u32,
    pub n_sent: u32,
    pub n_sent_flood: u32,
    pub n_sent_direct: u32,
    pub n_recv_flood: u32,
    pub n_recv_direct: u32,
    pub n_recv_errors: u32,
    pub tx_air_ms: u32,
    pub rx_air_ms: u32,
    pub flood_dups: u32,
    pub direct_dups: u32,
    /// Routed messages sent again as a flood for want of an answer.
    pub route_fallbacks: u32,
}

/// Most recent chat message, kept for the on-device display.
#[derive(Clone, Default)]
pub struct LastMessage {
    pub from: heapless::String<24>,
    pub text: heapless::String<96>,
    pub is_channel: bool,
    pub seq: u32,
}

pub struct MeshCore {
    pub ident: LocalIdentity,
    pub prefs: Prefs,
    pub contacts: Vec<Contact>,
    pub channels: Vec<Channel>,
    pub stats: McStats,
    pub last_message: LastMessage,

    // --- companion link state ---
    pub connected: bool,
    pub app_target_ver: u8,
    pub(super) out_frames: VecDeque<Frame>,
    pub(super) offline_queue: VecDeque<Frame>,
    pub(super) pending_login: u32,
    pub(super) pending_status: u32,
    pub(super) pending_telemetry: u32,
    pub(super) pending_discovery: u32,
    pub(super) pending_req: u32,
    pub(super) send_scope: [u8; 16],
    pub(super) send_unscoped: bool,
    pub(super) sign_data: Option<Vec<u8>>,
    /// Running CMD_GET_CONTACTS listing: (next index, since, most recent lastmod).
    pub(super) contact_iter: Option<(usize, u32, u32)>,
    /// The app has given us wall-clock time this boot.
    pub clock_set_by_app: bool,
    /// When to send the next unprompted zero-hop advert, if one is due.
    auto_advert_due: Option<u32>,
    auto_advert_last: Option<u32>,
    /// Last raw advert per contact, for share/export ("business cards").
    advert_blobs: Vec<([u8; 32], Vec<u8>)>,
    /// When the advert cache last changed and has not been written to
    /// flash yet (for sharing contacts after a reboot).
    pub advert_blobs_dirty_at: Option<u32>,

    // --- side effects for the main loop ---
    pub radio_dirty: bool,
    pub prefs_dirty: bool,
    pub channels_dirty: bool,
    contacts_dirty_at: Option<u32>,
    contacts_stale_at: Option<u32>,
    pub reboot_requested: bool,
    pub factory_reset_requested: bool,
    pub identity_dirty: bool,

    // --- mesh state ---
    seen: Vec<[u8; MAX_HASH_SIZE]>,
    seen_next: usize,
    outbound: Vec<Outbound>,
    expected_acks: [ExpectedAck; EXPECTED_ACK_TABLE_SIZE],
    fallbacks: Vec<FloodFallback>,
    next_ack_idx: usize,
    advert_paths: Vec<AdvertPath>,
    rng: fn(&mut [u8]),
    rtc_base_epoch: u32,
    rtc_base_ms: u32,
    rtc_last_unique: u32,
    pub(super) now_ms: u32,
    last_rx_rssi: i16,
}

pub(super) fn rd_u32(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

fn cstr_len(b: &[u8]) -> usize {
    b.iter().position(|&c| c == 0).unwrap_or(b.len())
}

/// Text plus zero padding must be valid: no control characters, nothing but
/// zeroes after the terminator (except the "extended attempt" byte).
fn is_valid_text_and_padding(data: &[u8]) -> bool {
    let end = cstr_len(data);
    if core::str::from_utf8(&data[..end]).is_err() {
        return false;
    }
    if data[..end].iter().any(|&c| c < 0x20 && c != b'\t' && c != b'\n' && c != b'\r') {
        return false;
    }
    for (k, &c) in data[end..].iter().enumerate() {
        if c != 0 && !(k == 1 && c >= 4 && c != 0xFF) {
            return false;
        }
    }
    true
}

impl MeshCore {
    pub fn new(ident: LocalIdentity, rng: fn(&mut [u8])) -> Self {
        let mut prefs = Prefs::defaults();
        // Default node name: hex of the first four public-key bytes, like
        // upstream, prefixed so it is recognisable in a contact list.
        let mut name = heapless::String::<32>::new();
        let _ = name.push_str("Igigi-");
        for b in &ident.pub_key[..2] {
            let _ = name.push(b"0123456789ABCDEF"[(b >> 4) as usize] as char);
            let _ = name.push(b"0123456789ABCDEF"[(b & 15) as usize] as char);
        }
        prefs.set_name(name.as_bytes());

        let mut channels = Vec::with_capacity(MAX_GROUP_CHANNELS);
        channels.resize(MAX_GROUP_CHANNELS, Channel::empty());
        let mut psk = [0u8; 32];
        let n = cipher::base64_decode(PUBLIC_GROUP_PSK, &mut psk);
        channels[0].set(b"Public", &psk[..n]);

        Self {
            ident,
            prefs,
            contacts: Vec::new(),
            channels,
            stats: McStats::default(),
            last_message: LastMessage::default(),
            connected: false,
            app_target_ver: 0,
            out_frames: VecDeque::new(),
            offline_queue: VecDeque::new(),
            pending_login: 0,
            pending_status: 0,
            pending_telemetry: 0,
            pending_discovery: 0,
            pending_req: 0,
            send_scope: [0; 16],
            send_unscoped: false,
            sign_data: None,
            contact_iter: None,
            clock_set_by_app: false,
            auto_advert_due: None,
            auto_advert_last: None,
            advert_blobs: Vec::new(),
            advert_blobs_dirty_at: None,
            radio_dirty: false,
            prefs_dirty: false,
            channels_dirty: false,
            contacts_dirty_at: None,
            contacts_stale_at: None,
            reboot_requested: false,
            factory_reset_requested: false,
            identity_dirty: false,
            seen: Vec::new(),
            seen_next: 0,
            outbound: Vec::new(),
            expected_acks: [ExpectedAck::default(); EXPECTED_ACK_TABLE_SIZE],
            fallbacks: Vec::new(),
            next_ack_idx: 0,
            advert_paths: Vec::new(),
            rng,
            rtc_base_epoch: 0,
            rtc_base_ms: 0,
            rtc_last_unique: 0,
            now_ms: 0,
            last_rx_rssi: 0,
        }
    }

    // ------------------------------------------------------------------
    // Clock
    // ------------------------------------------------------------------

    pub fn rtc_now(&self) -> u32 {
        self.rtc_base_epoch
            .wrapping_add(self.now_ms.wrapping_sub(self.rtc_base_ms) / 1000)
    }

    pub fn rtc_set(&mut self, epoch: u32) {
        self.rtc_base_epoch = epoch;
        self.rtc_base_ms = self.now_ms;
    }

    /// Feed a wall-clock time learnt elsewhere (e.g. from another protocol's
    /// app); only ever moves the clock forward.
    pub fn rtc_hint(&mut self, epoch: u32, now_ms: u32) {
        self.now_ms = now_ms;
        if epoch > self.rtc_now() {
            self.rtc_set(epoch);
        }
    }

    pub(super) fn rtc_unique(&mut self) -> u32 {
        let t = self.rtc_now();
        if t <= self.rtc_last_unique {
            self.rtc_last_unique += 1;
        } else {
            self.rtc_last_unique = t;
        }
        self.rtc_last_unique
    }

    pub(super) fn rand_u32(&mut self) -> u32 {
        let mut b = [0u8; 4];
        (self.rng)(&mut b);
        u32::from_le_bytes(b)
    }

    /// Uniform-ish integer in [min, max).
    fn rand_range(&mut self, min: u32, max: u32) -> u32 {
        if max <= min {
            return min;
        }
        min + self.rand_u32() % (max - min)
    }

    // ------------------------------------------------------------------
    // Persistence
    // ------------------------------------------------------------------

    pub fn prefs_blob(&self) -> Vec<u8> {
        self.prefs.to_blob(self.rtc_now())
    }

    pub fn load_prefs(&mut self, blob: &[u8]) -> bool {
        match Prefs::from_blob(blob) {
            Some((p, rtc)) => {
                self.prefs = p;
                // Default name from before the firmware was renamed.
                if let Some(id) = self.prefs.name_str().strip_prefix("Lunar-").filter(|r| r.len() == 4) {
                    let name = [b"Igigi-", id.as_bytes()].concat();
                    self.prefs.set_name(&name);
                }
                if rtc > self.rtc_now() {
                    self.rtc_set(rtc);
                }
                true
            }
            None => false,
        }
    }

    pub fn channels_blob(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(MAX_GROUP_CHANNELS * 64);
        for c in &self.channels {
            b.extend_from_slice(&c.name);
            b.extend_from_slice(&c.secret);
        }
        b
    }

    pub fn load_channels(&mut self, blob: &[u8]) {
        for (i, rec) in blob.chunks_exact(64).enumerate().take(MAX_GROUP_CHANNELS) {
            if rec[0] == 0 {
                self.channels[i] = Channel::empty();
            } else {
                self.channels[i].set(&rec[..32], &rec[32..64]);
            }
        }
        if self.channels[0].is_empty() {
            let mut psk = [0u8; 32];
            let n = cipher::base64_decode(PUBLIC_GROUP_PSK, &mut psk);
            self.channels[0].set(b"Public", &psk[..n]);
        }
    }

    /// Persistent contacts serialised as fixed-size records (transient
    /// anonymous entries are skipped).
    pub fn contacts_blob(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(self.contacts.len() * CONTACT_RECORD_SIZE);
        for c in self.contacts.iter().filter(|c| c.typ != ADV_TYPE_NONE) {
            c.write_record(&mut b);
        }
        b
    }

    pub fn load_contacts(&mut self, blob: &[u8]) {
        for rec in blob.chunks_exact(CONTACT_RECORD_SIZE) {
            if self.contacts.len() >= MAX_CONTACTS {
                break;
            }
            if let Some(c) = Contact::read_record(rec) {
                if self.find_contact(&c.pub_key).is_none() {
                    self.contacts.push(c);
                }
            }
        }
        // Without an app the clock restarts at zero after a reboot; start it
        // just past the newest thing we know about so adverts are not
        // rejected by neighbours as replays.
        let latest = self.contacts.iter().map(|c| c.lastmod).max().unwrap_or(0);
        if latest >= self.rtc_now() {
            self.rtc_set(latest + 1);
        }
    }

    pub(super) fn mark_contacts_dirty(&mut self) {
        // The first change counts, so a steady stream cannot postpone saving.
        self.contacts_dirty_at.get_or_insert(self.now_ms);
    }

    /// Is it time to write the contact list to flash?
    pub fn contacts_save_due(&self, now: u32) -> bool {
        let due = |at: Option<u32>, wait: u32| at.is_some_and(|t| now.wrapping_sub(t) > wait);
        due(self.contacts_dirty_at, LAZY_CONTACTS_WRITE_DELAY)
            || due(self.contacts_stale_at, STALE_CONTACTS_WRITE_DELAY)
    }

    pub fn contacts_unsaved(&self) -> bool {
        self.contacts_dirty_at.is_some() || self.contacts_stale_at.is_some()
    }

    pub fn contacts_saved(&mut self) {
        self.contacts_dirty_at = None;
        self.contacts_stale_at = None;
    }

    // ------------------------------------------------------------------
    // Queues towards the app
    // ------------------------------------------------------------------

    /// Response to a command: always delivered.
    pub(super) fn write_frame(&mut self, frame: &[u8]) {
        if frame.is_empty() || frame.len() > MAX_FRAME_SIZE {
            return;
        }
        if self.out_frames.len() >= MAX_OUT_FRAMES {
            self.out_frames.pop_front();
        }
        self.out_frames.push_back(frame.to_vec());
    }

    /// Unsolicited push: dropped when no app is connected.
    pub(super) fn push_frame(&mut self, frame: &[u8]) {
        if self.connected {
            self.write_frame(frame);
        }
    }

    pub fn pop_out_frame(&mut self) -> Option<Frame> {
        self.out_frames.pop_front()
    }

    pub fn peek_out_frame(&self) -> Option<&Frame> {
        self.out_frames.front()
    }

    pub fn has_out_frames(&self) -> bool {
        !self.out_frames.is_empty()
    }

    pub fn offline_queue_len(&self) -> usize {
        self.offline_queue.len()
    }

    /// Called when the companion link goes away.
    pub fn on_disconnect(&mut self) {
        self.connected = false;
        self.out_frames.clear();
        self.sign_data = None;
        self.contact_iter = None;
    }

    pub(super) fn advert_blob(&self, key: &[u8; 32]) -> Option<Vec<u8>> {
        self.advert_blobs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
    }

    pub(super) fn forget_advert_blob(&mut self, key: &[u8; 32]) {
        self.advert_blobs.retain(|(k, _)| k != key);
    }

    fn store_advert_blob(&mut self, key: &[u8; 32], pkt: &Packet) {
        let mut raw = [0u8; MAX_TRANS_UNIT];
        // Stored without the route it happened to arrive by.
        let mut p = pkt.clone();
        p.set_route_type(ROUTE_FLOOD);
        p.path_len &= 0xC0;
        let n = p.write_to(&mut raw);
        if n == 0 {
            return;
        }
        self.forget_advert_blob(key);
        if self.advert_blobs.len() >= ADVERT_BLOB_CACHE {
            self.advert_blobs.remove(0);
        }
        self.advert_blobs.push((*key, raw[..n].to_vec()));
        if self.advert_blobs_dirty_at.is_none() {
            self.advert_blobs_dirty_at = Some(self.now_ms);
        }
    }

    /// The advert cache for flash: [key 32][len 1][advert] per entry.
    /// These are what "share contact" sends, so keeping them lets a
    /// contact be shared after a reboot without hearing it again first.
    pub fn advert_blobs_blob(&self) -> Vec<u8> {
        let mut b = Vec::new();
        for (key, raw) in &self.advert_blobs {
            if raw.is_empty() || raw.len() > 255 {
                continue;
            }
            b.extend_from_slice(key);
            b.push(raw.len() as u8);
            b.extend_from_slice(raw);
        }
        b
    }

    pub fn load_advert_blobs(&mut self, blob: &[u8]) {
        self.advert_blobs.clear();
        let mut i = 0;
        while i + 33 <= blob.len() && self.advert_blobs.len() < ADVERT_BLOB_CACHE {
            let mut key = [0u8; 32];
            key.copy_from_slice(&blob[i..i + 32]);
            let n = blob[i + 32] as usize;
            i += 33;
            if n == 0 || i + n > blob.len() {
                break;
            }
            // Only for contacts that still exist, and only well-formed.
            if self.contacts.iter().any(|c| c.pub_key == key) && Packet::parse(&blob[i..i + n]).is_some() {
                self.advert_blobs.push((key, blob[i..i + n].to_vec()));
            }
            i += n;
        }
    }

    /// Drop cached ECDH secrets (after the local identity changed).
    pub(super) fn invalidate_secrets(&mut self) {
        for c in self.contacts.iter_mut() {
            c.secret = None;
        }
    }

    fn add_to_offline_queue(&mut self, frame: Frame) {
        if self.offline_queue.len() >= OFFLINE_QUEUE_SIZE {
            // Prefer to drop the oldest channel message, like upstream.
            let pos = self.offline_queue.iter().position(|f| {
                matches!(
                    f.first().copied(),
                    Some(RESP_CODE_CHANNEL_MSG_RECV)
                        | Some(RESP_CODE_CHANNEL_MSG_RECV_V3)
                        | Some(RESP_CODE_CHANNEL_DATA_RECV)
                )
            });
            match pos {
                Some(p) => {
                    self.offline_queue.remove(p);
                }
                None => return,
            }
        }
        self.offline_queue.push_back(frame);
        self.push_frame(&[PUSH_CODE_MSG_WAITING]);
    }

    // ------------------------------------------------------------------
    // Contacts / channels
    // ------------------------------------------------------------------

    pub fn find_contact(&self, pub_key_prefix: &[u8]) -> Option<usize> {
        if pub_key_prefix.is_empty() || pub_key_prefix.len() > 32 {
            return None;
        }
        self.contacts
            .iter()
            .position(|c| c.pub_key[..pub_key_prefix.len()] == *pub_key_prefix)
    }

    pub fn num_contacts(&self) -> usize {
        self.contacts.iter().filter(|c| c.typ != ADV_TYPE_NONE).count()
    }

    pub(super) fn contact_secret(&mut self, idx: usize) -> [u8; 32] {
        if let Some(s) = self.contacts[idx].secret {
            return s;
        }
        let s = self.ident.shared_secret(&self.contacts[idx].pub_key);
        self.contacts[idx].secret = Some(s);
        s
    }

    fn should_auto_add(&self, typ: u8) -> bool {
        if self.prefs.manual_add_contacts & 1 == 0 {
            return true;
        }
        let bit = match typ {
            ADV_TYPE_CHAT => AUTO_ADD_CHAT,
            ADV_TYPE_REPEATER => AUTO_ADD_REPEATER,
            ADV_TYPE_ROOM => AUTO_ADD_ROOM_SERVER,
            ADV_TYPE_SENSOR => AUTO_ADD_SENSOR,
            _ => 0,
        };
        self.prefs.autoadd_config & bit != 0
    }

    /// Find room for a new contact. Returns its index.
    pub(super) fn allocate_contact_slot(&mut self, transient: bool) -> Option<usize> {
        if transient {
            let anon: Vec<usize> = self
                .contacts
                .iter()
                .enumerate()
                .filter(|(_, c)| c.typ == ADV_TYPE_NONE)
                .map(|(i, _)| i)
                .collect();
            if anon.len() >= MAX_ANON_CONTACTS {
                let oldest = anon.into_iter().min_by_key(|&i| self.contacts[i].lastmod)?;
                self.contacts[oldest] = Contact::empty();
                return Some(oldest);
            }
            self.contacts.push(Contact::empty());
            return Some(self.contacts.len() - 1);
        }
        if self.num_contacts() < MAX_CONTACTS && self.contacts.len() < MAX_CONTACTS + MAX_ANON_CONTACTS {
            self.contacts.push(Contact::empty());
            return Some(self.contacts.len() - 1);
        }
        if self.prefs.autoadd_config & AUTO_ADD_OVERWRITE_OLDEST != 0 {
            let oldest = self
                .contacts
                .iter()
                .enumerate()
                .filter(|(_, c)| c.typ != ADV_TYPE_NONE && !c.is_fav())
                .min_by_key(|(_, c)| c.lastmod)
                .map(|(i, _)| i)?;
            let mut f = Vec::with_capacity(33);
            f.push(PUSH_CODE_CONTACT_DELETED);
            f.extend_from_slice(&self.contacts[oldest].pub_key);
            self.push_frame(&f);
            self.contacts[oldest] = Contact::empty();
            return Some(oldest);
        }
        None
    }

    pub(super) fn contact_frame(code: u8, c: &Contact) -> Frame {
        let mut f = Vec::with_capacity(148);
        f.push(code);
        f.extend_from_slice(&c.pub_key);
        f.push(c.typ);
        f.push(c.flags);
        f.push(c.out_path_len);
        f.extend_from_slice(&c.out_path);
        f.extend_from_slice(&c.name);
        f.extend_from_slice(&c.last_advert_timestamp.to_le_bytes());
        f.extend_from_slice(&c.gps_lat.to_le_bytes());
        f.extend_from_slice(&c.gps_lon.to_le_bytes());
        f.extend_from_slice(&c.lastmod.to_le_bytes());
        f
    }

    fn find_channel_idx(&self, secret: &[u8; 32]) -> u8 {
        self.channels
            .iter()
            .position(|c| !c.is_empty() && c.secret == *secret)
            .map(|i| i as u8)
            .unwrap_or(0xFF)
    }

    // ------------------------------------------------------------------
    // Seen table
    // ------------------------------------------------------------------

    fn was_seen(&mut self, pkt: &Packet) -> bool {
        let h = pkt.packet_hash();
        if self.seen.iter().any(|s| *s == h) {
            if pkt.is_route_direct() {
                self.stats.direct_dups += 1;
            } else {
                self.stats.flood_dups += 1;
            }
            return true;
        }
        false
    }

    fn mark_seen(&mut self, pkt: &Packet) {
        let h = pkt.packet_hash();
        if self.seen.len() < MAX_PACKET_HASHES {
            self.seen.push(h);
        } else {
            self.seen[self.seen_next] = h;
            self.seen_next = (self.seen_next + 1) % MAX_PACKET_HASHES;
        }
    }

    fn clear_seen(&mut self, pkt: &Packet) {
        let h = pkt.packet_hash();
        if let Some(s) = self.seen.iter_mut().find(|s| **s == h) {
            *s = [0; MAX_HASH_SIZE];
        }
    }

    // ------------------------------------------------------------------
    // Outbound queue
    // ------------------------------------------------------------------

    pub(super) fn est_airtime(&self, len: usize) -> u32 {
        airtime_ms(len, self.prefs.sf, self.prefs.bw_hz, self.prefs.cr, 16)
    }

    fn send_packet(&mut self, pkt: Packet, pri: u8, delay_ms: u32) -> bool {
        if !is_valid_path_len(pkt.path_len) && pkt.payload_type() != TYPE_TRACE {
            return false;
        }
        if pkt.raw_len() > MAX_TRANS_UNIT {
            return false;
        }
        if self.outbound.len() >= MAX_OUTBOUND {
            // Drop the least urgent queued packet to make room.
            if let Some((i, _)) = self
                .outbound
                .iter()
                .enumerate()
                .max_by_key(|(_, o)| o.pri)
            {
                if self.outbound[i].pri <= pri {
                    return false;
                }
                self.outbound.remove(i);
            }
        }
        self.outbound.push(Outbound {
            due: self.now_ms.wrapping_add(delay_ms),
            pri,
            pkt,
        });
        true
    }

    /// Next frame that is due for transmission, highest priority first.
    pub fn poll_tx(&mut self, now_ms: u32) -> Option<Vec<u8>> {
        self.service_auto_advert(now_ms);
        self.now_ms = now_ms;
        self.service_fallbacks();
        let mut best: Option<usize> = None;
        for (i, o) in self.outbound.iter().enumerate() {
            if (now_ms.wrapping_sub(o.due) as i32) < 0 {
                continue;
            }
            best = match best {
                None => Some(i),
                Some(b) => {
                    let ob = &self.outbound[b];
                    if o.pri < ob.pri || (o.pri == ob.pri && (o.due.wrapping_sub(ob.due) as i32) < 0)
                    {
                        Some(i)
                    } else {
                        Some(b)
                    }
                }
            };
        }
        let o = self.outbound.remove(best?);
        let mut raw = [0u8; MAX_TRANS_UNIT];
        let n = o.pkt.write_to(&mut raw);
        if n == 0 {
            return None;
        }
        self.stats.n_sent += 1;
        if o.pkt.is_route_flood() {
            self.stats.n_sent_flood += 1;
        } else {
            self.stats.n_sent_direct += 1;
        }
        self.stats.tx_air_ms = self.stats.tx_air_ms.wrapping_add(self.est_airtime(n));
        Some(raw[..n].to_vec())
    }

    pub fn outbound_len(&self) -> usize {
        self.outbound.len()
    }

    /// Drop everything queued for the air (used when leaving MeshCore mode).
    pub fn clear_outbound(&mut self) {
        self.outbound.clear();
        self.auto_advert_due = None;
    }

    fn flood_priority(pkt: &Packet) -> u8 {
        match pkt.payload_type() {
            TYPE_PATH => 2,
            TYPE_ADVERT => 3,
            _ => 1,
        }
    }

    /// Flood with the configured region scope (plain flood when none).
    pub(super) fn send_flood(&mut self, mut pkt: Packet, delay_ms: u32) -> bool {
        if pkt.payload_type() == TYPE_TRACE {
            return false;
        }
        let scope = if self.send_unscoped {
            [0u8; 16]
        } else if self.send_scope.iter().any(|&b| b != 0) {
            self.send_scope
        } else {
            self.prefs.default_scope_key
        };
        if scope.iter().any(|&b| b != 0) {
            pkt.set_route_type(ROUTE_TRANSPORT_FLOOD);
            pkt.transport_codes[0] = cipher::transport_code(&scope, pkt.payload_type(), pkt.payload());
            pkt.transport_codes[1] = 0;
        } else {
            pkt.set_route_type(ROUTE_FLOOD);
        }
        pkt.set_path_hash_size_and_count(self.prefs.path_hash_mode as usize + 1, 0);
        self.mark_seen(&pkt);
        let pri = Self::flood_priority(&pkt);
        self.send_packet(pkt, pri, delay_ms)
    }

    pub(super) fn send_direct(&mut self, mut pkt: Packet, path: &[u8], path_len: u8, delay_ms: u32) -> bool {
        pkt.set_route_type(ROUTE_DIRECT);
        let pri;
        if pkt.payload_type() == TYPE_TRACE {
            // TRACE carries its route at the end of the payload; the path
            // field collects per-hop SNRs. Here path_len is a raw byte count.
            let n = path_len as usize;
            if pkt.payload_len + n > MAX_PACKET_PAYLOAD || path.len() < n {
                return false;
            }
            pkt.payload[pkt.payload_len..pkt.payload_len + n].copy_from_slice(&path[..n]);
            pkt.payload_len += n;
            pkt.path_len = 0;
            pri = 5;
        } else {
            if !pkt.set_path(path, path_len) {
                return false;
            }
            pri = if pkt.payload_type() == TYPE_PATH { 1 } else { 0 };
        }
        self.mark_seen(&pkt);
        self.send_packet(pkt, pri, delay_ms)
    }

    pub(super) fn send_zero_hop(&mut self, mut pkt: Packet, delay_ms: u32) -> bool {
        pkt.set_route_type(ROUTE_DIRECT);
        pkt.path_len = 0;
        self.mark_seen(&pkt);
        self.send_packet(pkt, 0, delay_ms)
    }

    /// Zero-hop with explicit transport codes ({0,0} = "send this nowhere").
    pub(super) fn send_zero_hop_codes(&mut self, mut pkt: Packet, codes: [u16; 2], delay_ms: u32) -> bool {
        pkt.set_route_type(ROUTE_TRANSPORT_DIRECT);
        pkt.transport_codes = codes;
        pkt.path_len = 0;
        self.mark_seen(&pkt);
        self.send_packet(pkt, 0, delay_ms)
    }

    pub(super) fn send_raw_packet(&mut self, pkt: Packet, pri: u8) -> bool {
        self.send_packet(pkt, pri, 0)
    }

    // ------------------------------------------------------------------
    // Packet builders
    // ------------------------------------------------------------------

    fn build_advert_app_data(&self) -> ([u8; MAX_ADVERT_DATA_SIZE], usize) {
        let mut d = [0u8; MAX_ADVERT_DATA_SIZE];
        d[0] = ADV_TYPE_CHAT;
        let mut i = 1;
        if self.prefs.advert_loc_policy != 0 {
            d[0] |= ADV_LATLON_MASK;
            d[i..i + 4].copy_from_slice(&self.prefs.node_lat.to_le_bytes());
            d[i + 4..i + 8].copy_from_slice(&self.prefs.node_lon.to_le_bytes());
            i += 8;
        }
        let name = self.prefs.name_str().as_bytes();
        // Truncate on a UTF-8 character boundary.
        let mut n = name.len().min(MAX_ADVERT_DATA_SIZE - i);
        while n > 0 && n < name.len() && (name[n] & 0xC0) == 0x80 {
            n -= 1;
        }
        if n > 0 {
            d[0] |= ADV_NAME_MASK;
            d[i..i + n].copy_from_slice(&name[..n]);
            i += n;
        }
        (d, i)
    }

    pub fn create_self_advert(&mut self) -> Packet {
        let (app_data, app_len) = self.build_advert_app_data();
        let ts = self.rtc_unique();
        let mut pkt = Packet::new(TYPE_ADVERT);
        let mut len = 0;
        pkt.payload[len..len + 32].copy_from_slice(&self.ident.pub_key);
        len += 32;
        pkt.payload[len..len + 4].copy_from_slice(&ts.to_le_bytes());
        len += 4;
        let sig_at = len;
        len += SIGNATURE_SIZE;
        pkt.payload[len..len + app_len].copy_from_slice(&app_data[..app_len]);
        len += app_len;
        pkt.payload_len = len;

        let mut msg = [0u8; 32 + 4 + MAX_ADVERT_DATA_SIZE];
        msg[..32].copy_from_slice(&self.ident.pub_key);
        msg[32..36].copy_from_slice(&ts.to_le_bytes());
        msg[36..36 + app_len].copy_from_slice(&app_data[..app_len]);
        let sig = self.ident.sign(&msg[..36 + app_len]);
        pkt.payload[sig_at..sig_at + 64].copy_from_slice(&sig);
        pkt
    }

    /// Broadcast our advert (flood = across the mesh, else neighbours only).
    /// Plan one zero-hop advert a few seconds from now, so boards in direct
    /// range learn about this one without anybody pressing a button. (Not in
    /// upstream.) Repeaters do not pass zero-hop packets on. The delay is
    /// random because two boards are often switched on together.
    pub fn schedule_local_advert(&mut self, now_ms: u32) {
        if self.auto_advert_due.is_some() {
            return;
        }
        let mut due = now_ms.wrapping_add(3_000 + self.rand_u32() % 3_000);
        if let Some(last) = self.auto_advert_last {
            let earliest = last.wrapping_add(AUTO_ADVERT_MIN_GAP_MS);
            if now_ms.wrapping_sub(last) < AUTO_ADVERT_MIN_GAP_MS && (earliest.wrapping_sub(due) as i32) > 0 {
                due = earliest;
            }
        }
        self.auto_advert_due = Some(due);
    }

    fn service_auto_advert(&mut self, now_ms: u32) {
        if let Some(due) = self.auto_advert_due {
            if (now_ms.wrapping_sub(due) as i32) >= 0 {
                self.auto_advert_due = None;
                self.auto_advert_last = Some(now_ms);
                self.send_self_advert(false, now_ms);
            }
        }
    }

    pub fn send_self_advert(&mut self, flood: bool, now_ms: u32) -> bool {
        self.now_ms = now_ms;
        let pkt = self.create_self_advert();
        if flood {
            self.send_flood(pkt, 0)
        } else {
            self.send_zero_hop(pkt, 0)
        }
    }

    fn create_datagram(&self, typ: u8, dest_hash: u8, secret: &[u8; 32], data: &[u8]) -> Option<Packet> {
        if data.len() + cipher::CIPHER_MAC_SIZE + CIPHER_BLOCK_SIZE - 1 > MAX_PACKET_PAYLOAD {
            return None;
        }
        let mut pkt = Packet::new(typ);
        pkt.payload[0] = dest_hash;
        pkt.payload[1] = self.ident.pub_key[0];
        let n = cipher::encrypt_then_mac(secret, &mut pkt.payload[2..], data);
        if n == 0 {
            return None;
        }
        pkt.payload_len = 2 + n;
        Some(pkt)
    }

    fn create_anon_datagram(&self, dest_hash: u8, secret: &[u8; 32], data: &[u8]) -> Option<Packet> {
        if data.len() + 1 + PUB_KEY_SIZE + CIPHER_BLOCK_SIZE - 1 > MAX_PACKET_PAYLOAD {
            return None;
        }
        let mut pkt = Packet::new(TYPE_ANON_REQ);
        pkt.payload[0] = dest_hash;
        pkt.payload[1..33].copy_from_slice(&self.ident.pub_key);
        let n = cipher::encrypt_then_mac(secret, &mut pkt.payload[33..], data);
        if n == 0 {
            return None;
        }
        pkt.payload_len = 33 + n;
        Some(pkt)
    }

    fn create_group_datagram(&self, typ: u8, channel: &Channel, data: &[u8]) -> Option<Packet> {
        if data.len() + 1 + CIPHER_BLOCK_SIZE - 1 > MAX_PACKET_PAYLOAD {
            return None;
        }
        let mut pkt = Packet::new(typ);
        pkt.payload[0] = channel.hash;
        let n = cipher::encrypt_then_mac(&channel.secret, &mut pkt.payload[1..], data);
        if n == 0 {
            return None;
        }
        pkt.payload_len = 1 + n;
        Some(pkt)
    }

    fn create_ack(ack: &[u8]) -> Packet {
        let mut pkt = Packet::new(TYPE_ACK);
        pkt.set_payload(ack);
        pkt
    }

    fn create_multi_ack(ack: &[u8], remaining: u8) -> Packet {
        let mut pkt = Packet::new(TYPE_MULTIPART);
        pkt.payload[0] = (remaining << 4) | TYPE_ACK;
        pkt.payload[1..1 + ack.len()].copy_from_slice(ack);
        pkt.payload_len = 1 + ack.len();
        pkt
    }

    /// PATH payload: tells `dest` the route its packet took to reach us
    /// (so it can switch to direct routing), optionally bundling an ACK or
    /// response.
    fn create_path_return(
        &mut self,
        dest_hash: u8,
        secret: &[u8; 32],
        path: &[u8],
        path_len: u8,
        extra_type: u8,
        extra: &[u8],
    ) -> Option<Packet> {
        let pl = path_byte_len(path_len);
        const MAX_COMBINED_PATH: usize = MAX_PACKET_PAYLOAD - 2 - CIPHER_BLOCK_SIZE;
        if pl + extra.len() + 5 > MAX_COMBINED_PATH || path.len() < pl {
            return None;
        }
        let mut data = [0u8; MAX_PACKET_PAYLOAD];
        let mut n = 0;
        data[n] = path_len;
        n += 1;
        data[n..n + pl].copy_from_slice(&path[..pl]);
        n += pl;
        if !extra.is_empty() {
            data[n] = extra_type;
            n += 1;
            data[n..n + extra.len()].copy_from_slice(extra);
            n += extra.len();
        } else {
            // Random blob keeps the packet hash unique.
            data[n] = 0xFF;
            n += 1;
            let r = self.rand_u32();
            data[n..n + 4].copy_from_slice(&r.to_le_bytes());
            n += 4;
        }
        let mut pkt = Packet::new(TYPE_PATH);
        pkt.payload[0] = dest_hash;
        pkt.payload[1] = self.ident.pub_key[0];
        let m = cipher::encrypt_then_mac(secret, &mut pkt.payload[2..], &data[..n]);
        if m == 0 {
            return None;
        }
        pkt.payload_len = 2 + m;
        Some(pkt)
    }

    pub(super) fn create_trace(tag: u32, auth_code: u32, flags: u8) -> Packet {
        let mut pkt = Packet::new(TYPE_TRACE);
        pkt.payload[0..4].copy_from_slice(&tag.to_le_bytes());
        pkt.payload[4..8].copy_from_slice(&auth_code.to_le_bytes());
        pkt.payload[8] = flags;
        pkt.payload_len = 9;
        pkt
    }

    // ------------------------------------------------------------------
    // Timeouts
    // ------------------------------------------------------------------

    fn flood_timeout(&self, airtime: u32) -> u32 {
        SEND_TIMEOUT_BASE_MILLIS + FLOOD_SEND_TIMEOUT_FACTOR * airtime
    }

    pub(super) fn direct_timeout(&self, airtime: u32, path_len: u8) -> u32 {
        let hops = (path_len & 63) as u32;
        SEND_TIMEOUT_BASE_MILLIS
            + (airtime * DIRECT_SEND_PERHOP_FACTOR + DIRECT_SEND_PERHOP_EXTRA_MILLIS) * (hops + 1)
    }

    /// Send `pkt` to a contact: direct when a path is known, else flood.
    /// Returns (MSG_SEND_*, estimated timeout).
    fn send_to_contact(&mut self, idx: usize, pkt: Packet) -> (u8, u32) {
        let t = self.est_airtime(pkt.raw_len());
        let c = &self.contacts[idx];
        if c.out_path_len == OUT_PATH_UNKNOWN {
            if self.send_flood(pkt, 0) {
                (MSG_SEND_SENT_FLOOD, self.flood_timeout(t))
            } else {
                (MSG_SEND_FAILED, 0)
            }
        } else {
            let (path, pl) = (c.out_path, c.out_path_len);
            if self.send_direct(pkt, &path, pl, 0) {
                (MSG_SEND_SENT_DIRECT, self.direct_timeout(t, pl))
            } else {
                (MSG_SEND_FAILED, 0)
            }
        }
    }

    // ------------------------------------------------------------------
    // Chat-layer sends (used by companion.rs)
    // ------------------------------------------------------------------

    /// Returns (result, expected_ack, est_timeout).
    pub(super) fn send_message(&mut self, idx: usize, timestamp: u32, attempt: u8, text: &[u8]) -> (u8, u32, u32) {
        let text = &text[..cstr_len(text)];
        if text.len() > MAX_TEXT_LEN || (attempt > 3 && text.len() > MAX_TEXT_LEN - 2) {
            return (MSG_SEND_FAILED, 0, 0);
        }
        let mut temp = [0u8; 5 + MAX_TEXT_LEN + 2];
        temp[..4].copy_from_slice(&timestamp.to_le_bytes());
        temp[4] = attempt & 3;
        temp[5..5 + text.len()].copy_from_slice(text);
        let mut len = 5 + text.len();

        let mut sha = Sha256::new();
        sha.update(&temp[..len]);
        sha.update(&self.ident.pub_key);
        let d = sha.finalize();
        let expected_ack = u32::from_le_bytes([d[0], d[1], d[2], d[3]]);

        if attempt > 3 {
            temp[len] = 0;
            temp[len + 1] = attempt;
            len += 2;
        }
        let secret = self.contact_secret(idx);
        let dest_hash = self.contacts[idx].pub_key[0];
        let pkt = match self.create_datagram(TYPE_TXT_MSG, dest_hash, &secret, &temp[..len]) {
            Some(p) => p,
            None => return (MSG_SEND_FAILED, 0, 0),
        };
        let (rc, mut timeout) = self.send_to_contact(idx, pkt);
        if rc != MSG_SEND_FAILED {
            let mut key = [0u8; 6];
            key.copy_from_slice(&self.contacts[idx].pub_key[..6]);
            // A newer attempt replaces whatever was waiting for the last one.
            self.fallbacks.retain(|f| !(f.contact_key == key && f.timestamp == timestamp));
            if rc == MSG_SEND_SENT_DIRECT && text.len() <= MAX_TEXT_LEN - 2 {
                // Same text and acknowledgement, different bytes: a node
                // that did see the first copy does not drop this one.
                let n = 5 + text.len();
                temp[n] = 0;
                temp[n + 1] = if attempt > 3 { attempt ^ 0x80 } else { attempt | 0x80 };
                if let Some(pkt) = self.create_datagram(TYPE_TXT_MSG, dest_hash, &secret, &temp[..n + 2]) {
                    let flood = self.flood_timeout(self.est_airtime(pkt.raw_len()));
                    if self.fallbacks.len() >= MAX_FALLBACKS {
                        self.fallbacks.remove(0);
                    }
                    self.fallbacks.push(FloodFallback {
                        ack: expected_ack,
                        due: self.now_ms.wrapping_add(timeout),
                        contact_key: key,
                        timestamp,
                        pkt,
                    });
                    timeout += flood;
                }
            }
            self.expected_acks[self.next_ack_idx] = ExpectedAck {
                ack: expected_ack,
                msg_sent: self.now_ms,
                contact_key: key,
            };
            self.next_ack_idx = (self.next_ack_idx + 1) % EXPECTED_ACK_TABLE_SIZE;
        }
        (rc, expected_ack, timeout)
    }

    /// A message sent along a stored route that nobody acknowledged goes out
    /// once more as a flood: the route may run through a repeater that is no
    /// longer in range. The answer to the flood brings the new route.
    fn service_fallbacks(&mut self) {
        let now = self.now_ms;
        while let Some(i) = self.fallbacks.iter().position(|f| (now.wrapping_sub(f.due) as i32) >= 0) {
            let f = self.fallbacks.remove(i);
            if self.send_flood(f.pkt, 0) {
                self.stats.route_fallbacks += 1;
            }
        }
    }

    pub(super) fn send_command_data(&mut self, idx: usize, timestamp: u32, attempt: u8, txt_type: u8, text: &[u8]) -> (u8, u32) {
        let text = &text[..cstr_len(text)];
        if text.len() > MAX_TEXT_LEN {
            return (MSG_SEND_FAILED, 0);
        }
        let mut temp = [0u8; 5 + MAX_TEXT_LEN];
        temp[..4].copy_from_slice(&timestamp.to_le_bytes());
        temp[4] = (attempt & 3) | (txt_type << 2);
        temp[5..5 + text.len()].copy_from_slice(text);
        let secret = self.contact_secret(idx);
        let dest_hash = self.contacts[idx].pub_key[0];
        match self.create_datagram(TYPE_TXT_MSG, dest_hash, &secret, &temp[..5 + text.len()]) {
            Some(p) => self.send_to_contact(idx, p),
            None => (MSG_SEND_FAILED, 0),
        }
    }

    pub(super) fn send_group_message(&mut self, channel_idx: usize, timestamp: u32, text: &[u8]) -> bool {
        if channel_idx >= self.channels.len() || self.channels[channel_idx].is_empty() {
            return false;
        }
        let mut temp = [0u8; 5 + MAX_TEXT_LEN + 34];
        temp[..4].copy_from_slice(&timestamp.to_le_bytes());
        temp[4] = 0;
        let name = self.prefs.name_str().as_bytes();
        let mut n = 5;
        temp[n..n + name.len()].copy_from_slice(name);
        n += name.len();
        temp[n..n + 2].copy_from_slice(b": ");
        n += 2;
        let prefix_len = n - 5;
        let mut tl = cstr_len(text);
        if tl + prefix_len > MAX_TEXT_LEN {
            tl = MAX_TEXT_LEN.saturating_sub(prefix_len);
        }
        temp[n..n + tl].copy_from_slice(&text[..tl]);
        n += tl;
        let ch = self.channels[channel_idx].clone();
        match self.create_group_datagram(TYPE_GRP_TXT, &ch, &temp[..n]) {
            Some(p) => self.send_flood(p, 0),
            None => false,
        }
    }

    pub(super) fn send_group_data(&mut self, channel_idx: usize, path: &[u8], path_len: u8, data_type: u16, data: &[u8]) -> bool {
        const MAX_GROUP_DATA_LENGTH: usize = MAX_PACKET_PAYLOAD - CIPHER_BLOCK_SIZE - 3;
        if channel_idx >= self.channels.len()
            || self.channels[channel_idx].is_empty()
            || data.len() > MAX_GROUP_DATA_LENGTH
        {
            return false;
        }
        let mut temp = [0u8; MAX_PACKET_PAYLOAD];
        temp[0] = data_type as u8;
        temp[1] = (data_type >> 8) as u8;
        temp[2] = data.len() as u8;
        temp[3..3 + data.len()].copy_from_slice(data);
        let ch = self.channels[channel_idx].clone();
        let pkt = match self.create_group_datagram(TYPE_GRP_DATA, &ch, &temp[..3 + data.len()]) {
            Some(p) => p,
            None => return false,
        };
        if path_len == OUT_PATH_UNKNOWN {
            self.send_flood(pkt, 0)
        } else {
            self.send_direct(pkt, path, path_len, 0)
        }
    }

    /// Login to a repeater / room server. Returns (result, est_timeout).
    pub(super) fn send_login(&mut self, idx: usize, password: &[u8]) -> (u8, u32) {
        let mut temp = [0u8; 24];
        let now = self.rtc_unique();
        temp[..4].copy_from_slice(&now.to_le_bytes());
        let pw = &password[..cstr_len(password).min(15)];
        let tlen = if self.contacts[idx].typ == ADV_TYPE_ROOM {
            temp[4..8].copy_from_slice(&self.contacts[idx].sync_since.to_le_bytes());
            temp[8..8 + pw.len()].copy_from_slice(pw);
            8 + pw.len()
        } else {
            temp[4..4 + pw.len()].copy_from_slice(pw);
            4 + pw.len()
        };
        let secret = self.contact_secret(idx);
        let dest_hash = self.contacts[idx].pub_key[0];
        match self.create_anon_datagram(dest_hash, &secret, &temp[..tlen]) {
            Some(p) => self.send_to_contact(idx, p),
            None => (MSG_SEND_FAILED, 0),
        }
    }

    /// Returns (result, tag, est_timeout).
    pub(super) fn send_anon_req(&mut self, idx: usize, data: &[u8]) -> (u8, u32, u32) {
        if data.len() + 4 > MAX_PACKET_PAYLOAD - 50 {
            return (MSG_SEND_FAILED, 0, 0);
        }
        let mut temp = [0u8; MAX_PACKET_PAYLOAD];
        let tag = self.rtc_unique();
        temp[..4].copy_from_slice(&tag.to_le_bytes());
        temp[4..4 + data.len()].copy_from_slice(data);
        let secret = self.contact_secret(idx);
        let dest_hash = self.contacts[idx].pub_key[0];
        match self.create_anon_datagram(dest_hash, &secret, &temp[..4 + data.len()]) {
            Some(p) => {
                let (rc, t) = self.send_to_contact(idx, p);
                (rc, tag, t)
            }
            None => (MSG_SEND_FAILED, 0, 0),
        }
    }

    /// Returns (result, tag, est_timeout).
    pub(super) fn send_request(&mut self, idx: usize, req_data: &[u8]) -> (u8, u32, u32) {
        if req_data.len() > MAX_PACKET_PAYLOAD - 16 {
            return (MSG_SEND_FAILED, 0, 0);
        }
        let mut temp = [0u8; MAX_PACKET_PAYLOAD];
        let tag = self.rtc_unique();
        temp[..4].copy_from_slice(&tag.to_le_bytes());
        temp[4..4 + req_data.len()].copy_from_slice(req_data);
        let secret = self.contact_secret(idx);
        let dest_hash = self.contacts[idx].pub_key[0];
        match self.create_datagram(TYPE_REQ, dest_hash, &secret, &temp[..4 + req_data.len()]) {
            Some(p) => {
                let (rc, t) = self.send_to_contact(idx, p);
                (rc, tag, t)
            }
            None => (MSG_SEND_FAILED, 0, 0),
        }
    }

    pub(super) fn send_request_type(&mut self, idx: usize, req_type: u8) -> (u8, u32, u32) {
        let mut d = [0u8; 9];
        d[0] = req_type;
        let r = self.rand_u32();
        d[5..9].copy_from_slice(&r.to_le_bytes());
        self.send_request(idx, &d)
    }

    fn send_ack_to(&mut self, idx: usize, ack: &[u8]) {
        let c = &self.contacts[idx];
        if c.out_path_len == OUT_PATH_UNKNOWN {
            self.send_flood(Self::create_ack(ack), TXT_ACK_DELAY);
        } else {
            let (path, pl) = (c.out_path, c.out_path_len);
            let mut d = TXT_ACK_DELAY;
            if self.prefs.multi_acks > 0 {
                self.send_direct(Self::create_multi_ack(ack, 1), &path, pl, d);
                d += 300;
            }
            self.send_direct(Self::create_ack(ack), &path, pl, d);
        }
    }

    // ------------------------------------------------------------------
    // Receive path
    // ------------------------------------------------------------------

    fn is_self_hash(&self, hash: &[u8]) -> bool {
        !hash.is_empty() && hash.len() <= 32 && self.ident.pub_key[..hash.len()] == *hash
    }

    fn allow_forward(&self) -> bool {
        self.prefs.client_repeat != 0
    }

    fn retransmit_delay(&mut self, pkt: &Packet, direct: bool) -> u32 {
        // tx_delay_factor 0.5 for flood, 0.2 for direct (upstream defaults).
        let air = self.est_airtime(pkt.path_byte_len() + pkt.payload_len + 2);
        let t = if direct { air / 5 } else { air / 2 };
        self.rand_range(0, 5 * t + 1)
    }

    /// Feed one received LoRa frame.
    pub fn on_radio_rx(&mut self, raw: &[u8], snr_q4: i8, rssi: i16, now_ms: u32) {
        self.now_ms = now_ms;
        self.last_rx_rssi = rssi;
        self.stats.last_rssi = rssi;
        self.stats.last_snr_q4 = snr_q4;

        if self.connected && raw.len() + 3 <= MAX_FRAME_SIZE {
            let mut f = Vec::with_capacity(raw.len() + 3);
            f.push(PUSH_CODE_LOG_RX_DATA);
            f.push(snr_q4 as u8);
            f.push(rssi.clamp(-128, 127) as i8 as u8);
            f.extend_from_slice(raw);
            self.push_frame(&f);
        }

        let mut pkt = match Packet::parse(raw) {
            Some(p) => p,
            None => {
                self.stats.n_recv_errors += 1;
                return;
            }
        };
        pkt.snr_q4 = snr_q4;
        self.stats.n_recv += 1;
        self.stats.rx_air_ms = self.stats.rx_air_ms.wrapping_add(self.est_airtime(raw.len()));
        if pkt.is_route_flood() {
            self.stats.n_recv_flood += 1;
        } else {
            self.stats.n_recv_direct += 1;
        }
        self.on_recv_packet(pkt);
    }

    fn remove_self_from_path(pkt: &mut Packet) {
        let sz = pkt.path_hash_size();
        let n = pkt.path_hash_count();
        if n == 0 {
            return;
        }
        pkt.path.copy_within(sz..n * sz, 0);
        pkt.set_path_hash_count(n - 1);
    }

    fn route_direct_recv_acks(&mut self, pkt: &Packet, mut delay_ms: u32) {
        if pkt.do_not_retransmit {
            return;
        }
        // One byte is added; anything that long is no ACK anyway.
        if pkt.payload_len >= MAX_PACKET_PAYLOAD {
            return;
        }
        let mut extra = self.prefs.multi_acks;
        while extra > 0 {
            let mut a1 = Self::create_multi_ack(pkt.payload(), extra);
            a1.path_len = pkt.path_len;
            a1.path = pkt.path;
            a1.set_route_type(ROUTE_DIRECT);
            self.send_packet(a1, 0, delay_ms);
            delay_ms += 300;
            extra -= 1;
        }
        let mut a2 = Self::create_ack(pkt.payload());
        a2.path_len = pkt.path_len;
        a2.path = pkt.path;
        a2.set_route_type(ROUTE_DIRECT);
        self.send_packet(a2, 0, delay_ms);
    }

    fn on_recv_packet(&mut self, mut pkt: Packet) {
        let typ = pkt.payload_type();

        if pkt.is_route_direct() && typ == TYPE_TRACE {
            if (pkt.path_len as usize) < MAX_PATH_SIZE && pkt.payload_len >= 9 {
                let tag = rd_u32(&pkt.payload, 0);
                let auth = rd_u32(&pkt.payload, 4);
                let flags = pkt.payload[8];
                let path_sz = (flags & 0x03) as usize;
                let len = pkt.payload_len - 9;
                let offset = (pkt.path_len as usize) << path_sz;
                if offset >= len {
                    self.on_trace_recv(&pkt, tag, auth, flags, len);
                } else if 9 + offset + (1 << path_sz) <= pkt.payload_len
                    && self.is_self_hash(&pkt.payload[9 + offset..9 + offset + (1 << path_sz)])
                    && self.allow_forward()
                    && !self.was_seen(&pkt)
                {
                    self.mark_seen(&pkt);
                    let n = pkt.path_len as usize;
                    pkt.path[n] = pkt.snr_q4 as u8;
                    pkt.path_len += 1;
                    let d = self.retransmit_delay(&pkt, true);
                    self.send_packet(pkt, 5, d);
                }
            }
            return;
        }

        if pkt.is_route_direct() && typ == TYPE_CONTROL && pkt.payload_len > 0 && pkt.payload[0] & 0x80 != 0 {
            if pkt.path_hash_count() == 0 {
                self.on_control_data(&pkt);
            }
            return;
        }

        if pkt.is_route_direct() && pkt.path_hash_count() > 0 {
            if typ == TYPE_ACK && pkt.payload_len >= 4 {
                let crc = rd_u32(&pkt.payload, 0);
                self.on_ack_recv(&mut pkt, crc);
            }
            let sz = pkt.path_hash_size();
            if self.is_self_hash(&pkt.path[..sz]) && self.allow_forward() {
                let d = self.retransmit_delay(&pkt, true);
                if typ == TYPE_MULTIPART {
                    if pkt.payload_len >= 5 && pkt.payload[0] & 0x0F == TYPE_ACK {
                        let remaining = (pkt.payload[0] >> 4) as u32;
                        let mut tmp = Packet::new(TYPE_ACK);
                        tmp.header = pkt.header;
                        tmp.path_len = pkt.path_len;
                        tmp.path = pkt.path;
                        let pl = pkt.payload_len - 1;
                        tmp.payload[..pl].copy_from_slice(&pkt.payload[1..1 + pl]);
                        tmp.payload_len = pl;
                        if !self.was_seen(&tmp) {
                            self.mark_seen(&tmp);
                            Self::remove_self_from_path(&mut tmp);
                            self.route_direct_recv_acks(&tmp, d + (remaining + 1) * 300);
                        }
                    }
                } else if typ == TYPE_ACK {
                    if !self.was_seen(&pkt) {
                        self.mark_seen(&pkt);
                        Self::remove_self_from_path(&mut pkt);
                        self.route_direct_recv_acks(&pkt, d);
                    }
                } else if !self.was_seen(&pkt) {
                    self.mark_seen(&pkt);
                    Self::remove_self_from_path(&mut pkt);
                    self.send_packet(pkt, 0, d);
                }
            }
            return;
        }

        let mut forward = false;
        match typ {
            TYPE_ACK => {
                if pkt.payload_len >= 4 && !self.was_seen(&pkt) {
                    self.mark_seen(&pkt);
                    let crc = rd_u32(&pkt.payload, 0);
                    self.on_ack_recv(&mut pkt, crc);
                    forward = true;
                }
            }
            TYPE_PATH | TYPE_REQ | TYPE_RESPONSE | TYPE_TXT_MSG => {
                if pkt.payload_len > 2 + cipher::CIPHER_MAC_SIZE && !self.was_seen(&pkt) {
                    self.mark_seen(&pkt);
                    let dest_hash = pkt.payload[0];
                    let src_hash = pkt.payload[1];
                    if dest_hash == self.ident.pub_key[0] {
                        self.on_peer_datagram(&mut pkt, typ, src_hash);
                    }
                    forward = true;
                }
            }
            TYPE_ANON_REQ => {
                // Companion nodes do not serve anonymous requests; just route.
                if pkt.payload_len > 1 + PUB_KEY_SIZE + 2 && !self.was_seen(&pkt) {
                    self.mark_seen(&pkt);
                    if pkt.payload[0] == self.ident.pub_key[0] {
                        let mut sender = [0u8; 32];
                        sender.copy_from_slice(&pkt.payload[1..33]);
                        let secret = self.ident.shared_secret(&sender);
                        let mut data = [0u8; MAX_PACKET_PAYLOAD];
                        if cipher::mac_then_decrypt(&secret, &mut data, &pkt.payload[33..pkt.payload_len]) > 0 {
                            pkt.do_not_retransmit = true;
                        }
                    }
                    forward = true;
                }
            }
            TYPE_GRP_DATA | TYPE_GRP_TXT => {
                if pkt.payload_len > 3 && !self.was_seen(&pkt) {
                    self.mark_seen(&pkt);
                    let ch_hash = pkt.payload[0];
                    let mut matches: Vec<Channel> = Vec::new();
                    for c in self.channels.iter() {
                        if !c.is_empty() && c.hash == ch_hash && matches.len() < 4 {
                            matches.push(c.clone());
                        }
                    }
                    for ch in matches {
                        let mut data = [0u8; MAX_PACKET_PAYLOAD + 1];
                        let len = cipher::mac_then_decrypt(
                            &ch.secret,
                            &mut data[..MAX_PACKET_PAYLOAD],
                            &pkt.payload[1..pkt.payload_len],
                        );
                        if len > 0 {
                            self.on_group_data(&pkt, typ, &ch, &data[..len]);
                            break;
                        }
                    }
                    forward = true;
                }
            }
            TYPE_ADVERT => {
                if pkt.payload_len >= 32 + 4 + 64 {
                    let mut pub_key = [0u8; 32];
                    pub_key.copy_from_slice(&pkt.payload[..32]);
                    if pub_key != self.ident.pub_key && !self.was_seen(&pkt) {
                        self.mark_seen(&pkt);
                        let timestamp = rd_u32(&pkt.payload, 32);
                        let mut sig = [0u8; 64];
                        sig.copy_from_slice(&pkt.payload[36..100]);
                        let app_len = (pkt.payload_len - 100).min(MAX_ADVERT_DATA_SIZE);
                        let mut msg = [0u8; 36 + MAX_ADVERT_DATA_SIZE];
                        msg[..32].copy_from_slice(&pub_key);
                        msg[32..36].copy_from_slice(&timestamp.to_le_bytes());
                        msg[36..36 + app_len].copy_from_slice(&pkt.payload[100..100 + app_len]);
                        if Ed25519::verify(&pub_key, &msg[..36 + app_len], &Signature(sig)) {
                            let app = msg[36..36 + app_len].to_vec();
                            self.on_advert_recv(&pkt, &pub_key, timestamp, &app);
                            forward = true;
                        }
                    }
                }
            }
            TYPE_RAW_CUSTOM => {
                if pkt.is_route_direct() && !self.was_seen(&pkt) {
                    self.mark_seen(&pkt);
                    let mut f = Vec::with_capacity(pkt.payload_len + 4);
                    f.push(PUSH_CODE_RAW_DATA);
                    f.push(pkt.snr_q4 as u8);
                    f.push(self.last_rx_rssi.clamp(-128, 127) as i8 as u8);
                    f.push(0xFF);
                    f.extend_from_slice(pkt.payload());
                    self.push_frame(&f);
                }
            }
            TYPE_MULTIPART => {
                if pkt.payload_len >= 5 && pkt.payload[0] & 0x0F == TYPE_ACK {
                    let mut tmp = Packet::new(TYPE_ACK);
                    tmp.header = pkt.header;
                    tmp.path_len = pkt.path_len;
                    tmp.path = pkt.path;
                    let pl = pkt.payload_len - 1;
                    tmp.payload[..pl].copy_from_slice(&pkt.payload[1..1 + pl]);
                    tmp.payload_len = pl;
                    if !self.was_seen(&tmp) {
                        self.mark_seen(&tmp);
                        let crc = rd_u32(&tmp.payload, 0);
                        self.on_ack_recv(&mut tmp, crc);
                    }
                }
            }
            _ => {}
        }

        if forward {
            self.route_recv_packet(pkt);
        }
    }

    /// Flood forwarding (only when client-repeat is enabled).
    fn route_recv_packet(&mut self, mut pkt: Packet) {
        let n = pkt.path_hash_count();
        let sz = pkt.path_hash_size();
        if pkt.is_route_flood()
            && !pkt.do_not_retransmit
            && (n + 1) * sz <= MAX_PATH_SIZE
            && n < 63
            && self.allow_forward()
        {
            pkt.path[n * sz..(n + 1) * sz].copy_from_slice(&self.ident.pub_key[..sz]);
            pkt.set_path_hash_count(n + 1);
            let d = self.retransmit_delay(&pkt, false);
            let pri = pkt.path_hash_count() as u8;
            self.send_packet(pkt, pri, d);
        }
    }

    fn process_ack(&mut self, ack: u32) -> Option<usize> {
        if ack == 0 {
            return None;
        }
        for i in 0..EXPECTED_ACK_TABLE_SIZE {
            if self.expected_acks[i].ack == ack {
                self.fallbacks.retain(|f| f.ack != ack);
                let trip = self.now_ms.wrapping_sub(self.expected_acks[i].msg_sent);
                let mut f = Vec::with_capacity(9);
                f.push(PUSH_CODE_SEND_CONFIRMED);
                f.extend_from_slice(&ack.to_le_bytes());
                f.extend_from_slice(&trip.to_le_bytes());
                self.push_frame(&f);
                self.expected_acks[i].ack = 0;
                let key = self.expected_acks[i].contact_key;
                return self.find_contact(&key);
            }
        }
        None
    }

    fn on_ack_recv(&mut self, pkt: &mut Packet, ack: u32) {
        if let Some(idx) = self.process_ack(ack) {
            if pkt.is_route_flood() && self.contacts[idx].out_path_len != OUT_PATH_UNKNOWN {
                // Peer is still flooding although we have a direct path: it
                // probably never got our return path. Send it again.
                let path = pkt.path;
                self.handle_return_path_retry(idx, &path, pkt.path_len);
            }
            pkt.do_not_retransmit = true;
        }
    }

    fn handle_return_path_retry(&mut self, idx: usize, path: &[u8], path_len: u8) {
        let secret = self.contact_secret(idx);
        let dest_hash = self.contacts[idx].pub_key[0];
        if let Some(rpath) = self.create_path_return(dest_hash, &secret, path, path_len, 0, &[]) {
            let (op, opl) = (self.contacts[idx].out_path, self.contacts[idx].out_path_len);
            self.send_direct(rpath, &op, opl, 3000);
        }
    }

    fn on_peer_datagram(&mut self, pkt: &mut Packet, typ: u8, src_hash: u8) {
        let candidates: Vec<usize> = self
            .contacts
            .iter()
            .enumerate()
            .filter(|(_, c)| c.pub_key[0] == src_hash && c.pub_key.iter().any(|&b| b != 0))
            .map(|(i, _)| i)
            .collect();
        // All of them: a limit would let strangers with the same first key
        // byte hide a friend. The secrets are cached.
        for idx in candidates {
            let secret = self.contact_secret(idx);
            let mut data = [0u8; MAX_PACKET_PAYLOAD + 1];
            let len = cipher::mac_then_decrypt(
                &secret,
                &mut data[..MAX_PACKET_PAYLOAD],
                &pkt.payload[2..pkt.payload_len],
            );
            if len == 0 {
                continue;
            }
            if typ == TYPE_PATH {
                let path_len = data[0];
                if !is_valid_path_len(path_len) {
                    return;
                }
                let pl = path_byte_len(path_len);
                if 1 + pl + 1 > len {
                    return;
                }
                let mut path = [0u8; MAX_PATH_SIZE];
                path[..pl].copy_from_slice(&data[1..1 + pl]);
                let extra_type = data[1 + pl] & 0x0F;
                let extra = data[2 + pl..len].to_vec();
                if self.on_contact_path_recv(idx, pkt, &path, path_len, extra_type, &extra)
                    && pkt.is_route_flood()
                {
                    // Reciprocal path, sent directly along the new route.
                    let in_path = pkt.path;
                    if let Some(rpath) =
                        self.create_path_return(src_hash, &secret, &in_path, pkt.path_len, 0, &[])
                    {
                        self.send_direct(rpath, &path, path_len, 500);
                    }
                }
            } else {
                self.on_peer_data_recv(pkt, typ, idx, &secret, &mut data, len);
            }
            pkt.do_not_retransmit = true;
            return;
        }
    }

    fn on_contact_path_recv(
        &mut self,
        idx: usize,
        pkt: &Packet,
        out_path: &[u8; MAX_PATH_SIZE],
        out_path_len: u8,
        extra_type: u8,
        extra: &[u8],
    ) -> bool {
        if extra_type == TYPE_RESPONSE && extra.len() > 4 {
            let tag = rd_u32(extra, 0);
            if self.pending_discovery != 0 && tag == self.pending_discovery {
                self.pending_discovery = 0;
                if is_valid_path_len(pkt.path_len) && is_valid_path_len(out_path_len) {
                    let mut f = Vec::new();
                    f.push(PUSH_CODE_PATH_DISCOVERY_RESPONSE);
                    f.push(0);
                    f.extend_from_slice(&self.contacts[idx].pub_key[..6]);
                    f.push(out_path_len);
                    f.extend_from_slice(&out_path[..path_byte_len(out_path_len)]);
                    f.push(pkt.path_len);
                    f.extend_from_slice(pkt.path());
                    self.push_frame(&f);
                }
                return false;
            }
        }
        // Default: adopt whatever path the peer reports.
        {
            let c = &mut self.contacts[idx];
            c.out_path = *out_path;
            c.out_path_len = out_path_len;
        }
        self.contacts[idx].lastmod = self.rtc_now();
        let mut f = Vec::with_capacity(33);
        f.push(PUSH_CODE_PATH_UPDATED);
        f.extend_from_slice(&self.contacts[idx].pub_key);
        self.push_frame(&f);
        self.mark_contacts_dirty();

        if extra_type == TYPE_ACK && extra.len() >= 4 {
            self.process_ack(rd_u32(extra, 0));
        } else if extra_type == TYPE_RESPONSE && !extra.is_empty() {
            self.on_contact_response(idx, extra);
        }
        true
    }

    fn on_peer_data_recv(
        &mut self,
        pkt: &Packet,
        typ: u8,
        idx: usize,
        secret: &[u8; 32],
        data: &mut [u8; MAX_PACKET_PAYLOAD + 1],
        len: usize,
    ) {
        if typ == TYPE_TXT_MSG && len > 5 {
            let sender_timestamp = rd_u32(data, 0);
            let flags = data[4] >> 2;
            data[len] = 0;
            let text_ofs = if flags == TXT_TYPE_SIGNED_PLAIN { 9 } else { 5 };
            if len < text_ofs || !is_valid_text_and_padding(&data[text_ofs..len]) {
                return;
            }
            let from_key = self.contacts[idx].pub_key;
            match flags {
                TXT_TYPE_PLAIN => {
                    self.contacts[idx].lastmod = self.rtc_now();
                    let text_len = cstr_len(&data[5..len]);
                    self.queue_message(idx, TXT_TYPE_PLAIN, pkt, sender_timestamp, &[], &data[5..5 + text_len]);

                    // ACK = truncated hash of timestamp+flags+text+sender key,
                    // plus the extended-attempt byte and one random byte.
                    let mut sha = Sha256::new();
                    sha.update(&data[..5 + text_len]);
                    sha.update(&from_key);
                    let d = sha.finalize();
                    let mut ack = [0u8; 6];
                    ack[..4].copy_from_slice(&d[..4]);
                    ack[4] = if 5 + text_len + 1 < len { data[5 + text_len + 1] } else { 0 };
                    ack[5] = self.rand_u32() as u8;

                    if pkt.is_route_flood() {
                        let in_path = pkt.path;
                        if let Some(path) = self.create_path_return(
                            from_key[0], secret, &in_path, pkt.path_len, TYPE_ACK, &ack,
                        ) {
                            self.send_flood(path, TXT_ACK_DELAY);
                        }
                    } else {
                        self.send_ack_to(idx, &ack);
                    }
                }
                TXT_TYPE_CLI_DATA => {
                    let text_len = cstr_len(&data[5..len]);
                    self.queue_message(idx, TXT_TYPE_CLI_DATA, pkt, sender_timestamp, &[], &data[5..5 + text_len]);
                }
                TXT_TYPE_CLI_COMMAND => {
                    // Remote CLI is not offered; hand the text to the app.
                    let text_len = cstr_len(&data[5..len]);
                    self.queue_message(idx, TXT_TYPE_CLI_COMMAND, pkt, sender_timestamp, &[], &data[5..5 + text_len]);
                }
                TXT_TYPE_SIGNED_PLAIN => {
                    if sender_timestamp > self.contacts[idx].sync_since {
                        self.contacts[idx].sync_since = sender_timestamp;
                    }
                    self.contacts[idx].lastmod = self.rtc_now();
                    self.mark_contacts_dirty();
                    let text_len = cstr_len(&data[9..len]);
                    let prefix = [data[5], data[6], data[7], data[8]];
                    self.queue_message(idx, TXT_TYPE_SIGNED_PLAIN, pkt, sender_timestamp, &prefix, &data[9..9 + text_len]);

                    let mut sha = Sha256::new();
                    sha.update(&data[..9 + text_len]);
                    sha.update(&self.ident.pub_key);
                    let d = sha.finalize();
                    let ack = [d[0], d[1], d[2], d[3]];
                    if pkt.is_route_flood() {
                        let in_path = pkt.path;
                        if let Some(path) = self.create_path_return(
                            from_key[0], secret, &in_path, pkt.path_len, TYPE_ACK, &ack,
                        ) {
                            self.send_flood(path, TXT_ACK_DELAY);
                        }
                    } else {
                        self.send_ack_to(idx, &ack);
                    }
                }
                _ => {}
            }
        } else if typ == TYPE_REQ && len > 4 {
            let sender_timestamp = rd_u32(data, 0);
            let mut reply = [0u8; 16];
            let reply_len = self.on_contact_request(sender_timestamp, &data[4..len], &mut reply);
            if reply_len > 0 {
                let from_key0 = self.contacts[idx].pub_key[0];
                if pkt.is_route_flood() {
                    let in_path = pkt.path;
                    if let Some(path) = self.create_path_return(
                        from_key0, secret, &in_path, pkt.path_len, TYPE_RESPONSE, &reply[..reply_len],
                    ) {
                        self.send_flood(path, SERVER_RESPONSE_DELAY);
                    }
                } else if let Some(resp) =
                    self.create_datagram(TYPE_RESPONSE, from_key0, secret, &reply[..reply_len])
                {
                    let c = &self.contacts[idx];
                    if c.out_path_len != OUT_PATH_UNKNOWN {
                        let (p, pl) = (c.out_path, c.out_path_len);
                        self.send_direct(resp, &p, pl, SERVER_RESPONSE_DELAY);
                    } else {
                        self.send_flood(resp, SERVER_RESPONSE_DELAY);
                    }
                }
            }
        } else if typ == TYPE_RESPONSE && len > 0 {
            let d = data[..len].to_vec();
            self.on_contact_response(idx, &d);
            if pkt.is_route_flood() && self.contacts[idx].out_path_len != OUT_PATH_UNKNOWN {
                let path = pkt.path;
                self.handle_return_path_retry(idx, &path, pkt.path_len);
            }
        }
    }

    /// Answer a peer's telemetry request with battery voltage (Cayenne LPP),
    /// when the user's telemetry policy allows it for everyone.
    fn on_contact_request(&mut self, sender_timestamp: u32, data: &[u8], reply: &mut [u8; 16]) -> usize {
        if data.is_empty() || data[0] != REQ_TYPE_GET_TELEMETRY_DATA {
            return 0;
        }
        const TELEM_MODE_ALLOW_ALL: u8 = 2;
        let base_mode = self.prefs.telemetry_modes & 0x03;
        let mut permissions = if base_mode == TELEM_MODE_ALLOW_ALL { TELEM_PERM_BASE } else { 0 };
        if data.len() > 1 {
            permissions &= !data[1];
        }
        if permissions & TELEM_PERM_BASE == 0 {
            return 0;
        }
        reply[..4].copy_from_slice(&sender_timestamp.to_le_bytes());
        // LPP: channel 1 (self), type 116 (voltage), 0.01 V units big-endian.
        let centivolts = self.stats.battery_mv / 10;
        reply[4] = 1;
        reply[5] = 116;
        reply[6] = (centivolts >> 8) as u8;
        reply[7] = centivolts as u8;
        8
    }

    fn on_contact_response(&mut self, idx: usize, data: &[u8]) {
        if data.len() < 4 {
            return;
        }
        let tag = rd_u32(data, 0);
        let key = self.contacts[idx].pub_key;
        let key4 = rd_u32(&key, 0);
        let mut f: Vec<u8> = Vec::new();
        if self.pending_login != 0 && self.pending_login == key4 {
            self.pending_login = 0;
            if data.len() >= 6 && &data[4..6] == b"OK" {
                f.push(PUSH_CODE_LOGIN_SUCCESS);
                f.push(0);
                f.extend_from_slice(&key[..6]);
            } else if data.len() >= 13 && data[4] == RESP_SERVER_LOGIN_OK {
                f.push(PUSH_CODE_LOGIN_SUCCESS);
                f.push(data[6]);
                f.extend_from_slice(&key[..6]);
                f.extend_from_slice(&tag.to_le_bytes());
                f.push(data[7]);
                f.push(data[12]);
            } else {
                f.push(PUSH_CODE_LOGIN_FAIL);
                f.push(0);
                f.extend_from_slice(&key[..6]);
            }
        } else if data.len() > 4 && self.pending_status != 0 && self.pending_status == key4 {
            self.pending_status = 0;
            f.push(PUSH_CODE_STATUS_RESPONSE);
            f.push(0);
            f.extend_from_slice(&key[..6]);
            f.extend_from_slice(&data[4..]);
        } else if data.len() > 4 && self.pending_telemetry != 0 && tag == self.pending_telemetry {
            self.pending_telemetry = 0;
            f.push(PUSH_CODE_TELEMETRY_RESPONSE);
            f.push(0);
            f.extend_from_slice(&key[..6]);
            f.extend_from_slice(&data[4..]);
        } else if data.len() > 4 && self.pending_req != 0 && tag == self.pending_req {
            self.pending_req = 0;
            f.push(PUSH_CODE_BINARY_RESPONSE);
            f.push(0);
            f.extend_from_slice(&tag.to_le_bytes());
            f.extend_from_slice(&data[4..]);
        } else {
            f.push(PUSH_CODE_BINARY_RESPONSE);
            f.push(0);
            f.extend_from_slice(data);
        }
        f.truncate(MAX_FRAME_SIZE);
        self.push_frame(&f);
    }

    fn remember_message(&mut self, from: &str, text: &[u8], is_channel: bool) {
        let mut lm = LastMessage::default();
        for ch in from.chars().take(24) {
            if lm.from.push(ch).is_err() {
                break;
            }
        }
        if let Ok(s) = core::str::from_utf8(text) {
            for ch in s.chars() {
                if lm.text.push(ch).is_err() {
                    break;
                }
            }
        }
        lm.is_channel = is_channel;
        lm.seq = self.last_message.seq.wrapping_add(1);
        self.last_message = lm;
    }

    fn queue_message(&mut self, idx: usize, txt_type: u8, pkt: &Packet, sender_timestamp: u32, extra: &[u8], text: &[u8]) {
        let mut f = Vec::with_capacity(16 + text.len());
        if self.app_target_ver >= 3 {
            f.push(RESP_CODE_CONTACT_MSG_RECV_V3);
            f.push(pkt.snr_q4 as u8);
            f.push(0);
            f.push(0);
        } else {
            f.push(RESP_CODE_CONTACT_MSG_RECV);
        }
        f.extend_from_slice(&self.contacts[idx].pub_key[..6]);
        f.push(if pkt.is_route_flood() { pkt.path_len } else { 0xFF });
        f.push(txt_type);
        f.extend_from_slice(&sender_timestamp.to_le_bytes());
        f.extend_from_slice(extra);
        let room = MAX_FRAME_SIZE.saturating_sub(f.len());
        f.extend_from_slice(&text[..text.len().min(room)]);
        if txt_type == TXT_TYPE_PLAIN || txt_type == TXT_TYPE_SIGNED_PLAIN {
            let mut name = heapless::String::<24>::new();
            for ch in self.contacts[idx].name_str().chars().take(24) {
                let _ = name.push(ch);
            }
            self.remember_message(&name, text, false);
        }
        self.add_to_offline_queue(f);
    }

    fn on_group_data(&mut self, pkt: &Packet, typ: u8, channel: &Channel, data: &[u8]) {
        let channel_idx = self.find_channel_idx(&channel.secret);
        if typ == TYPE_GRP_TXT {
            if data.len() < 5 || (data[4] >> 2) != 0 {
                return;
            }
            let timestamp = rd_u32(data, 0);
            let text_len = cstr_len(&data[5..]);
            let text = &data[5..5 + text_len];
            let mut f = Vec::with_capacity(12 + text.len());
            if self.app_target_ver >= 3 {
                f.push(RESP_CODE_CHANNEL_MSG_RECV_V3);
                f.push(pkt.snr_q4 as u8);
                f.push(0);
                f.push(0);
            } else {
                f.push(RESP_CODE_CHANNEL_MSG_RECV);
            }
            f.push(channel_idx);
            f.push(if pkt.is_route_flood() { pkt.path_len } else { 0xFF });
            f.push(TXT_TYPE_PLAIN);
            f.extend_from_slice(&timestamp.to_le_bytes());
            let room = MAX_FRAME_SIZE.saturating_sub(f.len());
            f.extend_from_slice(&text[..text.len().min(room)]);
            let mut name = heapless::String::<24>::new();
            let _ = name.push('#');
            for ch in channel.name_str().chars().take(23) {
                let _ = name.push(ch);
            }
            self.remember_message(&name, text, true);
            self.add_to_offline_queue(f);
        } else if typ == TYPE_GRP_DATA {
            if data.len() < 3 {
                return;
            }
            let data_len = data[2] as usize;
            if data_len > data.len() - 3 || data_len > MAX_FRAME_SIZE - 9 {
                return;
            }
            let mut f = Vec::with_capacity(9 + data_len);
            f.push(RESP_CODE_CHANNEL_DATA_RECV);
            f.push(pkt.snr_q4 as u8);
            f.push(0);
            f.push(0);
            f.push(channel_idx);
            f.push(if pkt.is_route_flood() { pkt.path_len } else { 0xFF });
            f.push(data[0]);
            f.push(data[1]);
            f.push(data_len as u8);
            f.extend_from_slice(&data[3..3 + data_len]);
            self.add_to_offline_queue(f);
        }
    }

    fn on_advert_recv(&mut self, pkt: &Packet, pub_key: &[u8; 32], timestamp: u32, app_data: &[u8]) {
        if app_data.is_empty() {
            return;
        }
        let flags = app_data[0];
        let typ = flags & 0x0F;
        if typ == ADV_TYPE_NONE {
            return; // such entries are not counted, so they would pile up
        }
        let mut i = 1;
        let (mut lat, mut lon) = (0i32, 0i32);
        let has_loc = flags & ADV_LATLON_MASK != 0;
        if has_loc {
            if app_data.len() < i + 8 {
                return;
            }
            lat = rd_u32(app_data, i) as i32;
            lon = rd_u32(app_data, i + 4) as i32;
            i += 8;
        }
        if flags & ADV_FEAT1_MASK != 0 {
            i += 2;
        }
        if flags & ADV_FEAT2_MASK != 0 {
            i += 2;
        }
        if app_data.len() < i || flags & ADV_NAME_MASK == 0 || app_data.len() == i {
            return; // name is mandatory
        }
        let name = &app_data[i..];

        let mut existing = self.find_contact(pub_key);
        if let Some(e) = existing {
            if self.contacts[e].typ != ADV_TYPE_NONE && timestamp <= self.contacts[e].last_advert_timestamp {
                return; // replay
            }
            if self.contacts[e].typ == ADV_TYPE_NONE {
                // Was a transient anonymous entry; do the normal add flow.
                self.contacts.remove(e);
                existing = None;
            }
        }

        // A key that gives everybody the same shared secret protects nothing.
        if existing.is_none() && self.ident.shared_secret(pub_key) == [0; 32] {
            return;
        }

        let now = self.rtc_now();
        let populate = |c: &mut Contact| {
            c.pub_key = *pub_key;
            c.set_name(name);
            c.typ = typ;
            if has_loc {
                c.gps_lat = lat;
                c.gps_lon = lon;
            }
            c.last_advert_timestamp = timestamp;
            c.lastmod = now;
        };

        let (idx, is_new) = match existing {
            Some(e) => (e, false),
            None => {
                let max_hops = self.prefs.autoadd_max_hops as usize;
                let auto = self.should_auto_add(typ)
                    && !(max_hops > 0 && pkt.path_hash_count() >= max_hops);
                let slot = if auto { self.allocate_contact_slot(false) } else { None };
                match slot {
                    Some(s) => {
                        self.contacts[s] = Contact::empty();
                        (s, true)
                    }
                    None => {
                        // Not stored: just tell the app about it.
                        let mut ci = Contact::empty();
                        populate(&mut ci);
                        self.on_discovered_contact(&ci, true, pkt);
                        if auto {
                            self.push_frame(&[PUSH_CODE_CONTACTS_FULL]);
                        }
                        return;
                    }
                }
            }
        };

        populate(&mut self.contacts[idx]);
        self.store_advert_blob(pub_key, pkt);
        let c = self.contacts[idx].clone();
        // Upstream reports auto-added contacts with PUSH_CODE_ADVERT (the app
        // then re-syncs its contact list); NEW_ADVERT is for manual-add mode.
        self.on_discovered_contact(&c, false, pkt);
        if is_new {
            self.mark_contacts_dirty();
        } else {
            self.contacts_stale_at.get_or_insert(self.now_ms);
        }
        // A person's board we did not know, in direct range: it may have come
        // up after our own advert. Without us as a contact it cannot read our
        // messages, so introduce ourselves, once per new contact.
        if is_new && typ == ADV_TYPE_CHAT && pkt.path_hash_count() == 0 {
            let now_ms = self.now_ms;
            self.schedule_local_advert(now_ms);
        }
    }

    fn on_discovered_contact(&mut self, c: &Contact, is_new: bool, pkt: &Packet) {
        if is_new {
            let f = Self::contact_frame(PUSH_CODE_NEW_ADVERT, c);
            self.push_frame(&f);
        } else {
            let mut f = Vec::with_capacity(33);
            f.push(PUSH_CODE_ADVERT);
            f.extend_from_slice(&c.pub_key);
            self.push_frame(&f);
        }
        if is_valid_path_len(pkt.path_len) {
            let mut prefix = [0u8; 7];
            prefix.copy_from_slice(&c.pub_key[..7]);
            let entry = AdvertPath {
                pubkey_prefix: prefix,
                recv_timestamp: self.rtc_now(),
                path_len: pkt.path_len,
                path: pkt.path,
            };
            if let Some(p) = self.advert_paths.iter_mut().find(|p| p.pubkey_prefix == prefix) {
                *p = entry;
            } else if self.advert_paths.len() < ADVERT_PATH_TABLE_SIZE {
                self.advert_paths.push(entry);
            } else if let Some(p) = self.advert_paths.iter_mut().min_by_key(|p| p.recv_timestamp) {
                *p = entry;
            }
        }
    }

    pub(super) fn advert_path_for(&self, pub_key: &[u8]) -> Option<(u32, u8, [u8; MAX_PATH_SIZE])> {
        if pub_key.len() < 7 {
            return None;
        }
        self.advert_paths
            .iter()
            .find(|p| p.pubkey_prefix == pub_key[..7])
            .map(|p| (p.recv_timestamp, p.path_len, p.path))
    }

    fn on_control_data(&mut self, pkt: &Packet) {
        let mut f = Vec::with_capacity(pkt.payload_len + 4);
        f.push(PUSH_CODE_CONTROL_DATA);
        f.push(pkt.snr_q4 as u8);
        f.push(self.last_rx_rssi.clamp(-128, 127) as i8 as u8);
        f.push(pkt.path_len);
        f.extend_from_slice(pkt.payload());
        self.push_frame(&f);
    }

    fn on_trace_recv(&mut self, pkt: &Packet, tag: u32, auth: u32, flags: u8, hashes_len: usize) {
        let path_sz = (flags & 0x03) as usize;
        let snr_count = hashes_len >> path_sz;
        if 12 + hashes_len + snr_count + 1 > MAX_FRAME_SIZE || snr_count > MAX_PATH_SIZE {
            return;
        }
        let mut f = Vec::with_capacity(13 + hashes_len + snr_count);
        f.push(PUSH_CODE_TRACE_DATA);
        f.push(0);
        f.push(hashes_len as u8);
        f.push(flags);
        f.extend_from_slice(&tag.to_le_bytes());
        f.extend_from_slice(&auth.to_le_bytes());
        f.extend_from_slice(&pkt.payload[9..9 + hashes_len]);
        f.extend_from_slice(&pkt.path[..snr_count]);
        f.push(pkt.snr_q4 as u8);
        self.push_frame(&f);
    }

    /// Import a contact from a raw advert packet ("business card").
    pub(super) fn import_contact(&mut self, raw: &[u8]) -> bool {
        match Packet::parse(raw) {
            Some(mut pkt) if pkt.payload_type() == TYPE_ADVERT => {
                pkt.set_route_type(ROUTE_FLOOD);
                self.clear_seen(&pkt);
                self.on_recv_packet(pkt);
                true
            }
            _ => false,
        }
    }

    /// One-line summary for the debug log.
    pub fn describe(raw: &[u8]) -> (u8, u8, usize) {
        match Packet::parse(raw) {
            Some(p) => (p.payload_type(), p.route_type(), p.path_hash_count()),
            None => (0xFF, 0xFF, 0),
        }
    }
}
