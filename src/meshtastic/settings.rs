//! Meshtastic settings an app can change and that this firmware honours:
//! LoRa (region, modem preset, frequency slot, hop limit, power), the eight
//! channels, device role and the node's own position. Stored as one blob.

extern crate alloc;
use alloc::vec::Vec;

use super::pb::{self, Val, R, W};

/// `Config.LoRaConfig.RegionCode` values this board's 863-928 MHz radio can
/// serve. Limits are stock firmware's region table.
pub struct Region {
    pub code: u8,
    pub name: &'static str,
    pub start_hz: u32,
    pub end_hz: u32,
    /// Legal limit at the antenna, dBm.
    pub power_dbm: i8,
    /// Allowed transmit duty cycle, percent per hour.
    pub duty: f32,
    pub plan: Plan,
}

/// Which presets a region permits and how its slots are laid out (stock
/// `RegionProfile`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Plan {
    Std,
    Eu868,
    Lite,
    Narrow,
}

const PRESETS_STD: &[u8] = &[0, 1, 3, 4, 5, 6, 7, 8, 9, 16];
const PRESETS_EU868: &[u8] = &[0, 1, 3, 4, 5, 6, 7];
const PRESETS_LITE: &[u8] = &[10, 11];
const PRESETS_NARROW: &[u8] = &[12, 13];

impl Plan {
    pub fn presets(self) -> &'static [u8] {
        match self {
            Plan::Std => PRESETS_STD,
            Plan::Eu868 => PRESETS_EU868,
            Plan::Lite => PRESETS_LITE,
            Plan::Narrow => PRESETS_NARROW,
        }
    }

    pub fn default_preset(self) -> u8 {
        match self {
            Plan::Std | Plan::Eu868 => 0,
            Plan::Lite => 10,
            Plan::Narrow => 13,
        }
    }

    /// Gap between slots and margin on each side of a slot, Hz.
    fn spacing_padding(self) -> (u32, u32) {
        match self {
            Plan::Std | Plan::Eu868 => (0, 0),
            Plan::Lite => (400_000, 37_500),
            Plan::Narrow => (0, 10_400),
        }
    }
}

const fn reg(code: u8, name: &'static str, start_khz: u32, end_khz: u32, power_dbm: i8, duty: f32, plan: Plan) -> Region {
    Region { code, name, start_hz: start_khz * 1000, end_hz: end_khz * 1000, power_dbm, duty, plan }
}

pub const REGIONS: &[Region] = &[
    reg(1, "US", 902_000, 928_000, 30, 100.0, Plan::Std),
    reg(3, "EU_868", 869_400, 869_650, 27, 10.0, Plan::Eu868),
    reg(5, "JP", 920_500, 923_500, 13, 100.0, Plan::Std),
    reg(6, "ANZ", 915_000, 928_000, 30, 100.0, Plan::Std),
    reg(7, "KR", 920_000, 923_000, 23, 100.0, Plan::Std),
    reg(8, "TW", 920_000, 925_000, 27, 100.0, Plan::Std),
    reg(9, "RU", 868_700, 869_200, 20, 100.0, Plan::Std),
    reg(10, "IN", 865_000, 867_000, 30, 100.0, Plan::Std),
    reg(11, "NZ_865", 864_000, 868_000, 36, 100.0, Plan::Std),
    reg(12, "TH", 920_000, 925_000, 27, 10.0, Plan::Std),
    // Not in stock 2.8.4's table any more; kept for boards already set to it.
    reg(15, "UA_868", 868_000, 868_600, 14, 1.0, Plan::Std),
    reg(17, "MY_919", 919_000, 924_000, 27, 100.0, Plan::Std),
    reg(18, "SG_923", 917_000, 925_000, 20, 100.0, Plan::Std),
    reg(20, "PH_868", 868_000, 869_400, 14, 100.0, Plan::Std),
    reg(21, "PH_915", 915_000, 918_000, 24, 100.0, Plan::Std),
    reg(24, "KZ_863", 863_000, 868_000, 30, 100.0, Plan::Std),
    reg(25, "NP_865", 865_000, 868_000, 30, 100.0, Plan::Std),
    reg(26, "BR_902", 902_000, 907_500, 30, 100.0, Plan::Std),
    reg(29, "EU_866", 865_600, 867_600, 27, 2.5, Plan::Lite),
    reg(32, "EU_N_868", 869_400, 869_650, 27, 10.0, Plan::Narrow),
];

pub fn region(code: u8) -> Option<&'static Region> {
    REGIONS.iter().find(|r| r.code == code)
}

/// (bandwidth Hz, spreading factor, coding rate denominator, display name)
/// per `ModemPreset`, as stock `modemPresetToParams`.
pub fn preset_params(preset: u8) -> (u32, u8, u8, &'static str) {
    match preset {
        1 => (125_000, 12, 8, "LongSlow"),
        3 => (250_000, 10, 5, "MediumSlow"),
        4 => (250_000, 9, 5, "MediumFast"),
        5 => (250_000, 8, 5, "ShortSlow"),
        6 => (250_000, 7, 5, "ShortFast"),
        7 => (125_000, 11, 8, "LongMod"),
        8 => (500_000, 7, 5, "ShortTurbo"),
        9 => (500_000, 11, 8, "LongTurbo"),
        10 => (125_000, 9, 5, "LiteFast"),
        11 => (125_000, 10, 5, "LiteSlow"),
        12 => (62_500, 7, 6, "NarrowFast"),
        13 => (62_500, 8, 6, "NarrowSlow"),
        16 => (500_000, 9, 5, "MediumTurbo"),
        _ => (250_000, 11, 5, "LongFast"),
    }
}

/// `LoRaRegionPresetMap`: which presets an app may offer for each region.
pub fn region_preset_map() -> W {
    let mut m = W::new();
    let plans = [Plan::Std, Plan::Eu868, Plan::Lite, Plan::Narrow];
    for p in plans {
        let mut g = W::new();
        // Choosing a sibling's preset moves an EU 86x node to that sibling,
        // so all three offer the whole set.
        let list: Vec<u8> = if p == Plan::Std {
            PRESETS_STD.to_vec()
        } else {
            [PRESETS_EU868, PRESETS_LITE, PRESETS_NARROW].concat()
        };
        g.bytes(1, &list).varint_nz(2, p.default_preset() as u64);
        m.msg(1, &g);
    }
    for r in REGIONS {
        let mut e = W::new();
        e.varint(1, r.code as u64)
            .varint_nz(2, plans.iter().position(|p| *p == r.plan).unwrap_or(0) as u64);
        m.msg(2, &e);
    }
    m
}

/// djb2, as stock firmware uses to pick the frequency slot from the name.
pub fn djb2(s: &str) -> u32 {
    let mut h: u32 = 5381;
    for &c in s.as_bytes() {
        h = (h << 5).wrapping_add(h).wrapping_add(c as u32);
    }
    h
}

const DEFAULT_PSK: [u8; 16] = [
    0xd4, 0xf1, 0xbb, 0x3a, 0x20, 0x29, 0x07, 0x59, 0xf0, 0xbc, 0xff, 0xab, 0xcf, 0x4e, 0x69, 0x01,
];

pub const ROLE_DISABLED: u8 = 0;
pub const ROLE_PRIMARY: u8 = 1;
pub const ROLE_SECONDARY: u8 = 2;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChannelCfg {
    pub role: u8,
    /// `ChannelSettings` protobuf exactly as the app wrote it.
    pub settings: Vec<u8>,
}

impl ChannelCfg {
    pub fn name(&self) -> &str {
        pb::find_bytes(&self.settings, 3)
            .and_then(|b| core::str::from_utf8(b).ok())
            .unwrap_or("")
    }

    pub fn psk(&self) -> &[u8] {
        pb::find_bytes(&self.settings, 2).unwrap_or(&[])
    }
}

/// Radio tuning derived from the settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadioParams {
    pub freq_hz: u32,
    pub sf: u8,
    pub bw_hz: u32,
    /// Coding rate denominator, 5..=8.
    pub cr: u8,
    /// Power wanted at the antenna, dBm (already within the region limit).
    pub power_dbm: i8,
    /// Zero-based frequency slot, or u32::MAX with an override frequency.
    pub slot: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub region: u8,
    pub use_preset: bool,
    pub preset: u8,
    /// `LoRaConfig.bandwidth` code (kHz; 31 = 31.25, 62 = 62.5, ...).
    pub bandwidth: u32,
    pub spread_factor: u8,
    pub coding_rate: u8,
    pub hop_limit: u8,
    pub tx_enabled: bool,
    /// 0 = the most the region allows.
    pub tx_power: i8,
    /// 1-based frequency slot, 0 = derive from the primary channel name.
    pub channel_num: u16,
    pub override_frequency_hz: u32,
    pub override_duty_cycle: bool,
    pub role: u8,
    pub rebroadcast_mode: u8,
    pub node_info_secs: u32,
    pub position_secs: u32,
    pub fixed_position: bool,
    /// Our own `Position` protobuf (fixed, or last given by the phone).
    pub position: Vec<u8>,
    pub channels: [ChannelCfg; 8],
    pub dirty: bool,
    /// Every other field of each `Config` section (index = section number),
    /// exactly as the app wrote it.
    pub config: [Vec<u8>; CONFIG_SECTIONS + 1],
    /// Each `ModuleConfig` section, exactly as the app wrote it.
    pub modules: [Vec<u8>; MODULE_SECTIONS + 1],
    /// Canned messages, separated by '|'.
    pub canned: Vec<u8>,
    pub ringtone: Vec<u8>,
    /// `DeviceUIConfig`, kept for the app.
    pub ui_config: Vec<u8>,
    pub ext_dirty: bool,
    /// This front end's receive amplifier cannot be switched off (V4.2).
    pub lna_fixed: bool,
}

/// `Config`: device ... security, session key, device UI.
pub const CONFIG_SECTIONS: usize = 10;
/// `ModuleConfig`: mqtt ... mesh beacon.
pub const MODULE_SECTIONS: usize = 17;
const MAX_SECTION: usize = 440;

pub mod module {
    pub const MQTT: usize = 1;
    pub const EXT_NOTIFICATION: usize = 3;
    pub const STORE_FORWARD: usize = 4;
    pub const RANGE_TEST: usize = 5;
    pub const TELEMETRY: usize = 6;
    pub const CANNED: usize = 7;
    pub const REMOTE_HARDWARE: usize = 9;
    pub const NEIGHBOR_INFO: usize = 10;
    pub const DETECTION_SENSOR: usize = 12;
    pub const STATUS_MESSAGE: usize = 14;
    pub const TRAFFIC: usize = 15;
    pub const MESH_BEACON: usize = 17;
}

/// Fields of a section that live in typed members of `Settings` (or are
/// decided by the hardware) rather than in the stored copy.
fn typed_fields(section: usize) -> &'static [u32] {
    match section {
        1 => &[1, 6, 7],
        2 => &[1, 3, 13],
        6 => &[1, 2, 3, 4, 5, 7, 8, 9, 10, 11, 12, 14, 106],
        7 => &[1],
        // The private key is written to the board, never read back.
        8 => &[1, 2],
        _ => &[],
    }
}

fn default_modules() -> [Vec<u8>; MODULE_SECTIONS + 1] {
    let mut m: [Vec<u8>; MODULE_SECTIONS + 1] = Default::default();
    let mut w = W::new();
    w.bytes(2, b"mqtt.meshtastic.org").bytes(3, b"meshdev").bytes(4, b"large4cats").boolean(5, true).bytes(8, b"msh");
    m[module::MQTT] = w.0;
    let mut w = W::new();
    // Igigi has always sent its battery level to the mesh once an hour.
    w.boolean(14, true);
    m[module::TELEMETRY] = w.0;
    let mut w = W::new();
    w.varint(2, 45).varint(7, 1);
    m[module::DETECTION_SENSOR] = w.0;
    let mut w = W::new();
    w.varint(4, 6 * 60 * 60);
    m[module::TRAFFIC] = w.0;
    let mut w = W::new();
    w.varint(1, 5);
    m[module::MESH_BEACON] = w.0;
    m
}

fn default_config() -> [Vec<u8>; CONFIG_SECTIONS + 1] {
    let mut c: [Vec<u8>; CONFIG_SECTIONS + 1] = Default::default();
    let mut w = W::new();
    w.varint(7, 811);
    c[2] = w.0;
    let mut w = W::new();
    w.boolean(13, true);
    c[6] = w.0;
    let mut w = W::new();
    w.boolean(5, true);
    c[8] = w.0;
    c
}

pub const DEFAULT_CANNED: &[u8] = b"Hi|Bye|Yes|No|Ok";

impl Default for Settings {
    fn default() -> Self {
        let mut channels: [ChannelCfg; 8] = Default::default();
        let mut s = W::new();
        s.bytes(2, &[1]);
        channels[0] = ChannelCfg { role: ROLE_PRIMARY, settings: s.0 };
        Self {
            region: 1,
            use_preset: true,
            preset: 0,
            bandwidth: 0,
            spread_factor: 0,
            coding_rate: 0,
            hop_limit: 3,
            tx_enabled: true,
            tx_power: 0,
            channel_num: 0,
            override_frequency_hz: 0,
            override_duty_cycle: false,
            role: 0,
            rebroadcast_mode: 0,
            node_info_secs: 3 * 60 * 60,
            position_secs: 60 * 60,
            fixed_position: false,
            position: Vec::new(),
            channels,
            dirty: false,
            config: default_config(),
            modules: default_modules(),
            canned: DEFAULT_CANNED.to_vec(),
            ringtone: Vec::new(),
            ui_config: Vec::new(),
            ext_dirty: false,
            lna_fixed: true,
        }
    }
}

/// What a settings change touched.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Applied {
    pub radio: bool,
    pub channels: bool,
}

fn bandwidth_hz(code: u32) -> Option<u32> {
    Some(match code {
        7 | 8 => 7_810,
        10 => 10_420,
        15 | 16 => 15_630,
        20 | 21 => 20_830,
        31 => 31_250,
        41 | 42 => 41_670,
        62 | 63 => 62_500,
        125 => 125_000,
        250 => 250_000,
        500 => 500_000,
        _ => return None,
    })
}

impl Settings {
    pub fn region(&self) -> &'static Region {
        region(self.region).unwrap_or(&REGIONS[0])
    }

    /// Modulation: (bandwidth Hz, SF, CR denominator).
    pub fn modulation(&self) -> (u32, u8, u8) {
        if !self.use_preset {
            if let Some(bw) = bandwidth_hz(self.bandwidth) {
                if (5..=12).contains(&self.spread_factor) {
                    let cr = if (5..=8).contains(&self.coding_rate) { self.coding_rate } else { 5 };
                    return (bw, self.spread_factor, cr);
                }
            }
        }
        let (bw, sf, cr, _) = preset_params(self.preset);
        (bw, sf, cr)
    }

    // ---- stored sections ----

    /// (PIN or 0 for random, no PIN needed) from the Bluetooth section.
    pub fn bluetooth_pin(&self) -> (u32, bool) {
        match self.cfg(7, 2) {
            2 => (0, true),
            1 => {
                let pin = self.cfg(7, 3);
                (if (100_000..=999_999).contains(&pin) { pin } else { 0 }, false)
            }
            _ => (0, false),
        }
    }

    pub fn cfg(&self, section: usize, field: u32) -> u32 {
        pb::find_num(&self.config[section], field).unwrap_or(0) as u32
    }

    pub fn module(&self, section: usize, field: u32) -> u32 {
        pb::find_num(&self.modules[section], field).unwrap_or(0) as u32
    }

    pub fn module_on(&self, section: usize, field: u32) -> bool {
        self.module(section, field) != 0
    }

    pub fn module_bytes(&self, section: usize, field: u32) -> &[u8] {
        pb::find_bytes(&self.modules[section], field).unwrap_or(&[])
    }

    /// Unattended node that repeats for others (stock's router roles).
    pub fn is_router(&self) -> bool {
        matches!(self.role, 2 | 3 | 4)
    }

    /// Managed: only remote administrators may change settings. Without an
    /// administrator key that would lock everyone out, so it does not count.
    pub fn is_managed(&self) -> bool {
        self.cfg(8, 4) != 0 && self.admin_keys().next().is_some()
    }

    pub fn admin_keys(&self) -> impl Iterator<Item = &[u8]> {
        R::new(&self.config[8]).filter_map(|(f, v)| match v {
            Val::Bytes(b) if f == 3 && b.len() == 32 && b.iter().any(|&x| x != 0) => Some(b),
            _ => None,
        })
    }

    pub fn ignores(&self, node: u32) -> bool {
        R::new(&self.config[6]).any(|(f, v)| {
            f == 103
                && match v {
                    // proto3 packs repeated integers; accept both forms.
                    Val::Bytes(b) => pb::packed_varints(b).any(|n| n as u32 == node),
                    v => v.as_u32() == node,
                }
        })
    }

    pub fn ignores_mqtt(&self) -> bool {
        self.cfg(6, 104) != 0
    }

    /// `Data.bitfield` for our own packets: OK-to-MQTT, wants-response.
    pub fn bitfield(&self, want_response: bool) -> u32 {
        (self.cfg(6, 105) != 0) as u32 | (want_response as u32) << 1
    }

    pub fn frequency_offset_hz(&self) -> i32 {
        let mhz = f32::from_bits(self.cfg(6, 6));
        if mhz.is_finite() && mhz.abs() <= 0.2 { (mhz * 1_000_000.0) as i32 } else { 0 }
    }

    /// Receive amplifier wanted on (default) or off.
    pub fn lna_on(&self) -> bool {
        self.lna_fixed || pb::find_num(&self.config[6], 106) != Some(0)
    }

    /// Bits of our position to share on a channel: 0 = none, 32 = exact.
    /// Never better than about 700 m on a channel anyone can read.
    pub fn position_precision(&self, channel: usize) -> u32 {
        let Some(ch) = self.channels.get(channel).filter(|c| c.role != ROLE_DISABLED) else { return 0 };
        let bits = pb::find_bytes(&ch.settings, 7).and_then(|m| pb::find_num(m, 1)).unwrap_or(0).min(32) as u32;
        if bits > 15 && self.has_public_key(channel) { 15 } else { bits }
    }

    /// The channel is open or uses one of the well-known one-byte keys.
    pub fn has_public_key(&self, channel: usize) -> bool {
        match self.channel_key(channel) {
            Some(k) => k.is_empty() || (k.len() == 16 && k[..15] == DEFAULT_PSK[..15]),
            None => false,
        }
    }

    /// Default key under the preset's own name: the public channel.
    pub fn is_default_channel(&self, channel: usize) -> bool {
        self.channels.get(channel).map_or(false, |c| c.psk() == [1])
            && self.channel_name(channel) == self.default_channel_name()
    }

    pub fn channel_flag(&self, channel: usize, field: u32) -> bool {
        self.channels
            .get(channel)
            .map_or(false, |c| c.role != ROLE_DISABLED && pb::find_num(&c.settings, field).unwrap_or(0) != 0)
    }

    pub fn canned_list(&self) -> Vec<&str> {
        core::str::from_utf8(&self.canned)
            .unwrap_or("")
            .split('|')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .collect()
    }

    pub fn encode_module(&self, section: usize) -> W {
        let mut m = W::new();
        m.bytes(section as u32, self.modules.get(section).map_or(&[][..], |b| b));
        m
    }

    /// AdminMessage.set_module_config: a `ModuleConfig` with one section.
    pub fn apply_set_module(&mut self, config: &[u8]) -> bool {
        let mut any = false;
        for (section, v) in R::new(config) {
            let (i, body) = (section as usize, v.as_bytes());
            if i == 0 || i > MODULE_SECTIONS || body.len() > MAX_SECTION {
                continue;
            }
            any = true;
            if self.modules[i] != body {
                self.modules[i] = body.to_vec();
                self.ext_dirty = true;
            }
        }
        any
    }

    pub fn ext_blob(&self) -> Vec<u8> {
        let mut w = W::new();
        for (field, list) in [(1, &self.config[..]), (2, &self.modules[..])] {
            for (i, body) in list.iter().enumerate().skip(1) {
                let mut e = W::new();
                e.varint(1, i as u64).bytes(2, body);
                w.msg(field, &e);
            }
        }
        w.bytes(3, &self.canned).bytes(4, &self.ringtone).bytes(5, &self.ui_config);
        w.0
    }

    pub fn load_ext(&mut self, blob: &[u8]) {
        for (f, v) in R::new(blob) {
            let b = v.as_bytes();
            let i = pb::find_num(b, 1).unwrap_or(0) as usize;
            let body = || pb::find_bytes(b, 2).unwrap_or(&[]).to_vec();
            match f {
                1 if (1..=CONFIG_SECTIONS).contains(&i) => self.config[i] = body(),
                2 if (1..=MODULE_SECTIONS).contains(&i) => self.modules[i] = body(),
                3 => self.canned = b.to_vec(),
                4 => self.ringtone = b.to_vec(),
                5 => self.ui_config = b.to_vec(),
                _ => {}
            }
        }
    }

    /// The name an unnamed channel goes by on the air: the preset's.
    pub fn default_channel_name(&self) -> &'static str {
        if self.use_preset {
            preset_params(self.preset).3
        } else {
            "Custom"
        }
    }

    pub fn channel_name(&self, index: usize) -> &str {
        match self.channels.get(index).map(|c| c.name()) {
            Some(n) if !n.is_empty() => n,
            _ => self.default_channel_name(),
        }
    }

    /// AES key for a channel after stock's PSK expansion: empty on a
    /// secondary means "the primary's key", one byte selects a well-known
    /// key (0 = none), short keys are zero-padded. `None` = channel off.
    pub fn channel_key(&self, index: usize) -> Option<Vec<u8>> {
        let ch = self.channels.get(index)?;
        if ch.role == ROLE_DISABLED {
            return None;
        }
        let psk = ch.psk();
        Some(match psk.len() {
            0 => {
                if ch.role == ROLE_SECONDARY {
                    let primary = self.channels.iter().position(|c| c.role == ROLE_PRIMARY)?;
                    if primary == index {
                        return Some(Vec::new());
                    }
                    return self.channel_key(primary);
                }
                Vec::new()
            }
            1 => {
                if psk[0] == 0 {
                    Vec::new()
                } else {
                    let mut k = DEFAULT_PSK.to_vec();
                    k[15] = k[15].wrapping_add(psk[0] - 1);
                    k
                }
            }
            n if n <= 16 => {
                let mut k = psk.to_vec();
                k.resize(16, 0);
                k
            }
            _ => {
                let mut k = psk[..psk.len().min(32)].to_vec();
                k.resize(32, 0);
                k
            }
        })
    }

    pub fn radio(&self) -> RadioParams {
        let r = self.region();
        let (bw_hz, sf, cr) = self.modulation();
        let (spacing, padding) = r.plan.spacing_padding();
        let width = spacing + 2 * padding + bw_hz;
        // Rounded, as stock counts them.
        let slots = ((r.end_hz - r.start_hz + spacing + width / 2) / width).max(1);
        let slot = if self.channel_num != 0 {
            (self.channel_num as u32 - 1) % slots
        } else if r.plan == Plan::Narrow {
            0
        } else {
            djb2(self.channel_name(0)) % slots
        };
        let (freq_hz, slot) = if self.override_frequency_hz != 0 {
            (self.override_frequency_hz, u32::MAX)
        } else {
            (r.start_hz + bw_hz / 2 + padding + slot * width, slot)
        };
        let power_dbm = if self.tx_power > 0 { self.tx_power.min(r.power_dbm) } else { r.power_dbm };
        let freq_hz = freq_hz.saturating_add_signed(self.frequency_offset_hz());
        RadioParams { freq_hz, sf, bw_hz, cr, power_dbm, slot }
    }

    /// `Config` with one populated section (1 = device ... 8 = security).
    pub fn encode_config(&self, section: u8, public_key: Option<&[u8; 32]>) -> W {
        let mut b = W::new();
        match section {
            1 => {
                b.varint_nz(1, self.role as u64)
                    .varint_nz(6, self.rebroadcast_mode as u64)
                    .varint_nz(7, self.node_info_secs as u64);
            }
            2 => {
                b.varint_nz(1, self.position_secs as u64)
                    .boolean(3, self.fixed_position)
                    .varint(13, 2); // gps_mode = NOT_PRESENT
            }
            6 => {
                b.boolean(1, self.use_preset)
                    .varint_nz(2, self.preset as u64)
                    .varint_nz(3, self.bandwidth as u64)
                    .varint_nz(4, self.spread_factor as u64)
                    .varint_nz(5, self.coding_rate as u64)
                    .varint_nz(7, self.region as u64)
                    .varint_nz(8, self.hop_limit as u64)
                    .boolean(9, self.tx_enabled)
                    .int32(10, self.tx_power as i32)
                    .varint_nz(11, self.channel_num as u64)
                    .boolean(12, self.override_duty_cycle)
                    .float(14, self.override_frequency_hz as f32 / 1_000_000.0);
                if self.lna_fixed {
                    b.varint(106, 2);
                } else if pb::find_num(&self.config[6], 106).is_none() {
                    b.varint(106, 1);
                }
            }
            7 => {
                b.varint(1, 1); // always on; mode and PIN as stored
            }
            8 => {
                if let Some(k) = public_key {
                    b.bytes(1, k);
                }
            }
            10 => b.0 = self.ui_config.clone(),
            _ => {}
        }
        if let Some(rest) = self.config.get(section as usize) {
            b.0.extend_from_slice(rest);
        }
        let mut c = W::new();
        c.msg(section as u32, &b);
        c
    }

    /// `Channel` message for index 0..8.
    pub fn encode_channel(&self, index: usize) -> W {
        let mut c = W::new();
        if let Some(ch) = self.channels.get(index) {
            c.varint_nz(1, index as u64);
            if ch.role != ROLE_DISABLED {
                c.bytes(2, &ch.settings);
            }
            c.varint_nz(3, ch.role as u64);
        }
        c
    }

    /// AdminMessage.set_config: a `Config` with one section.
    pub fn apply_set_config(&mut self, config: &[u8]) -> Applied {
        let mut applied = Applied::default();
        for (section, v) in R::new(config) {
            let body = v.as_bytes();
            let i = section as usize;
            if i == 0 || i > CONFIG_SECTIONS || body.len() > MAX_SECTION {
                continue;
            }
            let mut rest = W::new();
            for (f, v) in R::new(body) {
                if !typed_fields(i).contains(&f) || (i == 6 && f == 106 && !self.lna_fixed) {
                    rest.val(f, v);
                }
            }
            // proto3 leaves "off" out; keep it apart from "never set".
            if i == 6 && !self.lna_fixed && pb::find_num(body, 106).is_none() {
                rest.varint(106, 0);
            }
            if i == 10 {
                self.ext_dirty |= self.ui_config != body;
                self.ui_config = body.to_vec();
            } else if self.config[i] != rest.0 {
                self.config[i] = rest.0;
                self.ext_dirty = true;
                applied.radio |= i == 6;
            }
            match section {
                1 => {
                    let before = (self.role, self.rebroadcast_mode, self.node_info_secs);
                    self.role = 0;
                    self.rebroadcast_mode = 0;
                    self.node_info_secs = 3 * 60 * 60;
                    for (f, v) in R::new(body) {
                        match f {
                            1 => self.role = v.as_u32().min(12) as u8,
                            6 => self.rebroadcast_mode = v.as_u32().min(5) as u8,
                            // Never more often than stock's floor of one hour.
                            7 if v.as_u32() != 0 => self.node_info_secs = v.as_u32().max(3600),
                            _ => {}
                        }
                    }
                    self.dirty |= before != (self.role, self.rebroadcast_mode, self.node_info_secs);
                }
                2 => {
                    let before = (self.position_secs, self.fixed_position);
                    self.position_secs = 60 * 60;
                    self.fixed_position = false;
                    for (f, v) in R::new(body) {
                        match f {
                            1 if v.as_u32() != 0 => self.position_secs = v.as_u32().max(900),
                            3 => self.fixed_position = v.as_u32() != 0,
                            _ => {}
                        }
                    }
                    self.dirty |= before != (self.position_secs, self.fixed_position);
                }
                6 => {
                    let before = self.clone();
                    // proto3: absent fields are their defaults.
                    self.use_preset = false;
                    self.preset = 0;
                    self.bandwidth = 0;
                    self.spread_factor = 0;
                    self.coding_rate = 0;
                    self.hop_limit = 0;
                    self.tx_enabled = false;
                    self.tx_power = 0;
                    self.channel_num = 0;
                    self.override_frequency_hz = 0;
                    self.override_duty_cycle = false;
                    let mut new_region = 0u8;
                    for (f, v) in R::new(body) {
                        match (f, v) {
                            (1, v) => self.use_preset = v.as_u32() != 0,
                            (2, v) => self.preset = v.as_u32().min(255) as u8,
                            (3, v) => self.bandwidth = v.as_u32(),
                            (4, v) => self.spread_factor = v.as_u32().min(255) as u8,
                            (5, v) => self.coding_rate = v.as_u32().min(255) as u8,
                            (7, v) => new_region = v.as_u32().min(255) as u8,
                            (8, v) => self.hop_limit = v.as_u32().min(7) as u8,
                            (9, v) => self.tx_enabled = v.as_u32() != 0,
                            (10, v) => self.tx_power = (v.as_u64() as i32).clamp(0, 36) as i8,
                            (11, v) => self.channel_num = v.as_u32().min(u16::MAX as u32) as u16,
                            (12, v) => self.override_duty_cycle = v.as_u32() != 0,
                            (14, Val::Fixed32(bits)) => {
                                let mhz = f32::from_bits(bits);
                                if mhz > 0.0 {
                                    self.override_frequency_hz = (mhz as f64 * 1_000_000.0) as u32;
                                }
                            }
                            _ => {}
                        }
                    }
                    // A region this radio cannot serve (or "unset") keeps
                    // the current one rather than transmitting out of band.
                    if region(new_region).is_some() {
                        self.region = new_region;
                    }
                    if self.use_preset {
                        self.fit_preset();
                    }
                    // An override outside the board's band is ignored.
                    if self.override_frequency_hz != 0
                        && !(863_000_000..=928_000_000).contains(&self.override_frequency_hz)
                    {
                        self.override_frequency_hz = 0;
                    }
                    self.dirty = false;
                    let mut b = before.clone();
                    b.dirty = false;
                    let changed = *self != b;
                    applied.radio |= changed;
                    self.dirty = before.dirty || changed;
                }
                _ => {}
            }
        }
        applied
    }

    /// A preset the region does not permit: the EU 86x regions hand over to
    /// the sibling that has it, any other region falls back to its default.
    fn fit_preset(&mut self) {
        let r = self.region();
        if r.plan.presets().contains(&self.preset) {
            return;
        }
        if matches!(r.code, 3 | 29 | 32) {
            if let Some(sib) = REGIONS
                .iter()
                .find(|s| matches!(s.code, 3 | 29 | 32) && s.plan.presets().contains(&self.preset))
            {
                self.region = sib.code;
                return;
            }
        }
        self.preset = r.plan.default_preset();
    }

    /// AdminMessage.set_channel: a `Channel`.
    pub fn apply_set_channel(&mut self, channel: &[u8]) -> Applied {
        let mut index = 0usize;
        let mut role = ROLE_DISABLED;
        let mut settings: &[u8] = &[];
        for (f, v) in R::new(channel) {
            match f {
                1 => index = v.as_u32() as usize,
                2 => settings = v.as_bytes(),
                3 => role = v.as_u32().min(2) as u8,
                _ => {}
            }
        }
        if index >= self.channels.len() || settings.len() > 120 {
            return Applied::default();
        }
        // The primary lives at index 0 (as every app keeps it); any other
        // slot is secondary or off.
        let role = if index == 0 {
            ROLE_PRIMARY
        } else if role == ROLE_PRIMARY {
            ROLE_SECONDARY
        } else {
            role
        };
        let new = ChannelCfg {
            role,
            settings: if role == ROLE_DISABLED { Vec::new() } else { settings.to_vec() },
        };
        if self.channels[index] == new {
            return Applied::default();
        }
        self.channels[index] = new;
        self.dirty = true;
        // The primary's name picks the frequency slot.
        Applied { radio: true, channels: true }
    }

    pub fn set_fixed_position(&mut self, position: &[u8]) {
        if position.len() <= 96 {
            self.position = position.to_vec();
            self.fixed_position = true;
            self.dirty = true;
        }
    }

    pub fn remove_fixed_position(&mut self) {
        self.fixed_position = false;
        self.position.clear();
        self.dirty = true;
    }

    pub fn to_blob(&self) -> Vec<u8> {
        let mut w = W::new();
        w.varint(1, self.region as u64)
            .varint(2, self.use_preset as u64)
            .varint(3, self.preset as u64)
            .varint(4, self.bandwidth as u64)
            .varint(5, self.spread_factor as u64)
            .varint(6, self.coding_rate as u64)
            .varint(7, self.hop_limit as u64)
            .varint(8, self.tx_enabled as u64)
            .varint(9, self.tx_power as u64)
            .varint(10, self.channel_num as u64)
            .varint(11, self.override_frequency_hz as u64)
            .varint(12, self.override_duty_cycle as u64)
            .varint(13, self.role as u64)
            .varint(14, self.rebroadcast_mode as u64)
            .varint(15, self.node_info_secs as u64)
            .varint(16, self.position_secs as u64)
            .varint(17, self.fixed_position as u64)
            .bytes(18, &self.position);
        for (i, c) in self.channels.iter().enumerate() {
            let mut ch = W::new();
            ch.varint(1, i as u64).bytes(2, &c.settings).varint(3, c.role as u64);
            w.msg(20, &ch);
        }
        w.0
    }

    pub fn from_blob(blob: &[u8]) -> Self {
        let mut s = Self::default();
        let mut any_channel = false;
        for (f, v) in R::new(blob) {
            let n = v.as_u32();
            match f {
                1 => {
                    if region(n as u8).is_some() {
                        s.region = n as u8
                    }
                }
                2 => s.use_preset = n != 0,
                3 => s.preset = n as u8,
                4 => s.bandwidth = n,
                5 => s.spread_factor = n as u8,
                6 => s.coding_rate = n as u8,
                7 => s.hop_limit = n.min(7) as u8,
                8 => s.tx_enabled = n != 0,
                9 => s.tx_power = (n as i8).clamp(0, 36),
                10 => s.channel_num = n as u16,
                11 => s.override_frequency_hz = n,
                12 => s.override_duty_cycle = n != 0,
                13 => s.role = n as u8,
                14 => s.rebroadcast_mode = n as u8,
                15 => s.node_info_secs = n.max(3600),
                16 => s.position_secs = n.max(900),
                17 => s.fixed_position = n != 0,
                18 => s.position = v.as_bytes().to_vec(),
                20 => {
                    let b = v.as_bytes();
                    let i = pb::find_num(b, 1).unwrap_or(0) as usize;
                    if i < 8 {
                        if !any_channel {
                            s.channels = Default::default();
                            any_channel = true;
                        }
                        s.channels[i] = ChannelCfg {
                            role: pb::find_num(b, 3).unwrap_or(0).min(2) as u8,
                            settings: pb::find_bytes(b, 2).unwrap_or(&[]).to_vec(),
                        };
                    }
                }
                _ => {}
            }
        }
        if !s.channels.iter().any(|c| c.role == ROLE_PRIMARY) {
            s.channels = Settings::default().channels;
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_us_longfast_slot_20() {
        let s = Settings::default();
        let r = s.radio();
        // Stock logs "channel_num: 20", "frequency: 906.875" for US LongFast.
        assert_eq!(r.slot + 1, 20);
        assert_eq!(r.freq_hz, 906_875_000);
        assert_eq!((r.bw_hz, r.sf, r.cr), (250_000, 11, 5));
        assert_eq!(r.power_dbm, 30);
        assert_eq!(s.channel_key(0).unwrap(), DEFAULT_PSK);
        assert_eq!(s.channel_name(0), "LongFast");
    }

    #[test]
    fn well_known_frequencies_for_other_presets_and_regions() {
        let mut s = Settings::default();
        s.preset = 4; // MediumFast, US: slot 45 -> 913.125 MHz
        assert_eq!(s.radio().freq_hz, 913_125_000);
        s.preset = 6; // ShortFast, US: slot 68 -> 918.875 MHz
        assert_eq!(s.radio().freq_hz, 918_875_000);
        s.preset = 0;
        s.region = 3; // EU_868 has a single 250 kHz slot at 869.525
        let r = s.radio();
        assert_eq!(r.freq_hz, 869_525_000);
        assert_eq!(r.power_dbm, 27);
        s.region = 1;
        s.channel_num = 1;
        assert_eq!(s.radio().freq_hz, 902_125_000);
        s.override_frequency_hz = 915_000_000;
        assert_eq!(s.radio().freq_hz, 915_000_000);
    }

    #[test]
    fn psk_expansion_matches_stock() {
        let mut s = Settings::default();
        let mut set = |i: usize, role: u8, psk: &[u8], name: &str| {
            let mut cs = W::new();
            cs.bytes_nz(2, psk).bytes_nz(3, name.as_bytes());
            let mut ch = W::new();
            ch.varint_nz(1, i as u64).msg(2, &cs).varint_nz(3, role as u64);
            ch.0
        };
        let c1 = set(1, ROLE_SECONDARY, &[2], "two");
        let c2 = set(2, ROLE_SECONDARY, &[], "inherit");
        let c3 = set(3, ROLE_SECONDARY, &[0], "open");
        let c4 = set(4, ROLE_SECONDARY, &[9; 32], "big");
        for c in [c1, c2, c3, c4] {
            assert!(s.apply_set_channel(&c).channels);
        }
        let mut k = DEFAULT_PSK;
        k[15] += 1;
        assert_eq!(s.channel_key(1).unwrap(), k);
        assert_eq!(s.channel_key(2).unwrap(), DEFAULT_PSK);
        assert!(s.channel_key(3).unwrap().is_empty());
        assert_eq!(s.channel_key(4).unwrap(), [9u8; 32]);
        assert!(s.channel_key(5).is_none());
        assert_eq!(s.channel_name(1), "two");
        assert!(s.dirty);
    }

    #[test]
    fn set_config_lora_applies_and_reports_radio_change() {
        let mut s = Settings::default();
        let mut lora = W::new();
        lora.boolean(1, true).varint(2, 4).varint(7, 1).varint(8, 5).boolean(9, true).int32(10, 20);
        let mut cfg = W::new();
        cfg.msg(6, &lora);
        let a = s.apply_set_config(&cfg.0);
        assert!(a.radio);
        assert_eq!(s.preset, 4);
        assert_eq!(s.hop_limit, 5);
        assert_eq!(s.radio().power_dbm, 20);
        assert_eq!(s.channel_name(0), "MediumFast");
        // Same config again: nothing to do.
        assert!(!s.apply_set_config(&cfg.0).radio);
        // Unsupported region (EU_433 = 2) is refused, the rest applies.
        let mut lora = W::new();
        lora.boolean(1, true).varint(7, 2).varint(8, 3).boolean(9, true);
        let mut cfg = W::new();
        cfg.msg(6, &lora);
        s.apply_set_config(&cfg.0);
        assert_eq!(s.region, 1);
        assert_eq!(s.preset, 0);
    }

    #[test]
    fn blob_round_trip() {
        let mut s = Settings::default();
        s.preset = 6;
        s.hop_limit = 0;
        s.tx_power = 17;
        s.role = 1;
        s.set_fixed_position(&[0x0D, 1, 2, 3, 4]);
        let mut cs = W::new();
        cs.bytes(2, &[7; 16]).bytes(3, b"priv");
        let mut ch = W::new();
        ch.varint(1, 3).msg(2, &cs).varint(3, 2);
        s.apply_set_channel(&ch.0);
        let mut back = Settings::from_blob(&s.to_blob());
        back.dirty = s.dirty;
        assert_eq!(back, s);
        // Garbage falls back to defaults.
        let mut d = Settings::from_blob(&[0xFF, 0xFF, 0xFF]);
        d.dirty = false;
        assert_eq!(d, Settings::default());
    }

    #[test]
    fn config_sections_decode_with_expected_fields() {
        let s = Settings::default();
        let lora = s.encode_config(6, None);
        let body = pb::find_bytes(&lora.0, 6).unwrap();
        assert_eq!(pb::find_num(body, 1), Some(1));
        assert_eq!(pb::find_num(body, 7), Some(1));
        assert_eq!(pb::find_num(body, 8), Some(3));
        assert_eq!(pb::find_num(body, 9), Some(1));
        let key = [5u8; 32];
        let sec = s.encode_config(8, Some(&key));
        assert_eq!(pb::find_bytes(pb::find_bytes(&sec.0, 8).unwrap(), 1), Some(&key[..]));
        let ch = s.encode_channel(0);
        assert_eq!(pb::find_num(&ch.0, 3), Some(1));
        let ch = s.encode_channel(4);
        assert_eq!(pb::find_num(&ch.0, 1), Some(4));
        assert_eq!(pb::find_num(&ch.0, 3), None);
    }

    fn lora(preset: u64, region: u64) -> W {
        let mut l = W::new();
        l.boolean(1, true).varint(2, preset).varint(7, region).varint(8, 3).boolean(9, true);
        l
    }

    fn set(s: &mut Settings, section: u32, body: &W) -> Applied {
        let mut c = W::new();
        c.msg(section, body);
        s.apply_set_config(&c.0)
    }

    #[test]
    fn newer_presets_and_european_regions() {
        let mut s = Settings::default();
        set(&mut s, 6, &lora(16, 1));
        assert_eq!((s.radio().bw_hz, s.radio().sf, s.channel_name(0)), (500_000, 9, "MediumTurbo"));
        // EU_868 has no turbo: back to the region's default.
        set(&mut s, 6, &lora(8, 3));
        assert_eq!((s.region, s.preset), (3, 0));
        assert_eq!(s.radio().freq_hz, 869_525_000);
        // A Lite preset belongs to EU_866: 865.7 / 866.3 / 866.9 / 867.5 MHz.
        let mut l = lora(10, 3);
        l.varint(11, 2);
        set(&mut s, 6, &l);
        assert_eq!((s.region, s.region().duty), (29, 2.5));
        assert_eq!(s.radio().freq_hz, 866_300_000);
        // Narrow: three slots from 869.4417 MHz, the first unless chosen.
        set(&mut s, 6, &lora(13, 29));
        assert_eq!((s.region, s.radio().slot, s.radio().freq_hz), (32, 0, 869_441_650));
        // The offset moves the carrier.
        let mut l = lora(0, 1);
        l.float(6, 0.001);
        assert!(set(&mut s, 6, &l).radio);
        assert!((s.radio().freq_hz as i64 - 906_876_000).abs() <= 1);
        // Every region/preset pair stays inside its band.
        for r in REGIONS {
            for &p in r.plan.presets() {
                let mut s = Settings { region: r.code, preset: p, ..Default::default() };
                for n in 0..120 {
                    s.channel_num = n;
                    let x = s.radio();
                    assert!(x.freq_hz - x.bw_hz / 2 >= r.start_hz, "{} {p} {n}", r.name);
                    // Stock rounds the slot count up, so a last slot may poke out.
                    let over = (x.freq_hz + x.bw_hz / 2).saturating_sub(r.end_hz);
                    assert!(over <= x.bw_hz / 2, "{} {p} {n}: {over}", r.name);
                }
            }
        }
    }

    #[test]
    fn every_section_comes_back_as_written_and_survives_a_reboot() {
        let mut s = Settings::default();
        for i in 1..=CONFIG_SECTIONS as u32 {
            let mut b = W::new();
            b.varint(200, 7 + i as u64).bytes(201, b"later field");
            set(&mut s, i, &b);
        }
        for i in 1..=MODULE_SECTIONS as u32 {
            let mut b = W::new();
            b.varint(1, 1).varint(2, 100 + i as u64);
            let mut m = W::new();
            m.msg(i, &b);
            assert!(s.apply_set_module(&m.0));
        }
        s.canned = b"One|Two".to_vec();
        let mut back = Settings::from_blob(&s.to_blob());
        back.load_ext(&s.ext_blob());
        for i in 1..=CONFIG_SECTIONS as u8 {
            let c = back.encode_config(i, None);
            let b = pb::find_bytes(&c.0, i as u32).unwrap();
            assert_eq!(pb::find_num(b, 200), Some(7 + i as u64), "config {i}");
        }
        for i in 1..=MODULE_SECTIONS {
            assert_eq!(back.module(i, 2), 100 + i as u32);
        }
        assert_eq!(back.canned_list(), ["One", "Two"]);
    }

    #[test]
    fn private_key_is_never_stored_with_the_settings_or_shown() {
        let mut s = Settings::default();
        let mut b = W::new();
        b.bytes(1, &[1; 32]).bytes(2, &[0x5A; 32]).bytes(3, &[9; 32]).boolean(4, true);
        set(&mut s, 8, &b);
        let needle = [0x5Au8; 32];
        assert!(!s.ext_blob().windows(32).any(|w| w == needle));
        assert!(!s.encode_config(8, None).0.windows(32).any(|w| w == needle));
        assert!(s.is_managed());
        assert_eq!(s.admin_keys().next(), Some(&[9u8; 32][..]));
        // Managed with nobody to manage it does not lock the owner out.
        let mut b = W::new();
        b.boolean(4, true);
        set(&mut s, 8, &b);
        assert!(!s.is_managed());
    }

    #[test]
    fn bluetooth_asks_for_a_pin_unless_told_not_to() {
        let mut s = Settings::default();
        assert_eq!(s.bluetooth_pin(), (0, false));
        for (mode, pin, want) in [
            (0, 0, (0, false)),
            (1, 482_913, (482_913, false)),
            (1, 12, (0, false)),
            (2, 0, (0, true)),
        ] {
            let mut b = W::new();
            b.boolean(1, true).varint_nz(2, mode).varint_nz(3, pin);
            set(&mut s, 7, &b);
            assert_eq!(s.bluetooth_pin(), want);
        }
    }

    #[test]
    fn position_is_private_until_shared() {
        let mut s = Settings::default();
        assert_eq!(s.position_precision(0), 0);
        let share = |psk: &[u8], bits: u64| {
            let mut m = W::new();
            m.varint(1, bits);
            let mut cs = W::new();
            cs.bytes(2, psk).msg(7, &m);
            let mut ch = W::new();
            ch.msg(2, &cs).varint(3, 1);
            ch.0
        };
        s.apply_set_channel(&share(&[1], 32));
        assert_eq!(s.position_precision(0), 15, "public key: coarse at best");
        s.apply_set_channel(&share(&[7; 32], 32));
        assert_eq!(s.position_precision(0), 32);
    }

    #[test]
    fn ignore_list_accepts_packed_and_plain() {
        let mut s = Settings::default();
        let mut l = lora(0, 1);
        l.varint(103, 0xdb84_5651).bytes(103, &[0x05, 0x96, 0x01]);
        set(&mut s, 6, &l);
        assert!(s.ignores(0xdb84_5651) && s.ignores(5) && s.ignores(150) && !s.ignores(6));
    }
}
