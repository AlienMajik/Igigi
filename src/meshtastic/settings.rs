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
    pub duty: u8,
}

pub const REGIONS: &[Region] = &[
    Region { code: 1, name: "US", start_hz: 902_000_000, end_hz: 928_000_000, power_dbm: 30, duty: 100 },
    Region { code: 3, name: "EU_868", start_hz: 869_400_000, end_hz: 869_650_000, power_dbm: 27, duty: 10 },
    Region { code: 5, name: "JP", start_hz: 920_500_000, end_hz: 923_500_000, power_dbm: 13, duty: 100 },
    Region { code: 6, name: "ANZ", start_hz: 915_000_000, end_hz: 928_000_000, power_dbm: 30, duty: 100 },
    Region { code: 7, name: "KR", start_hz: 920_000_000, end_hz: 923_000_000, power_dbm: 23, duty: 100 },
    Region { code: 8, name: "TW", start_hz: 920_000_000, end_hz: 925_000_000, power_dbm: 27, duty: 100 },
    Region { code: 9, name: "RU", start_hz: 868_700_000, end_hz: 869_200_000, power_dbm: 20, duty: 100 },
    Region { code: 10, name: "IN", start_hz: 865_000_000, end_hz: 867_000_000, power_dbm: 30, duty: 100 },
    Region { code: 11, name: "NZ_865", start_hz: 864_000_000, end_hz: 868_000_000, power_dbm: 36, duty: 100 },
    Region { code: 12, name: "TH", start_hz: 920_000_000, end_hz: 925_000_000, power_dbm: 27, duty: 10 },
    Region { code: 15, name: "UA_868", start_hz: 868_000_000, end_hz: 868_600_000, power_dbm: 14, duty: 1 },
    Region { code: 17, name: "MY_919", start_hz: 919_000_000, end_hz: 924_000_000, power_dbm: 27, duty: 100 },
    Region { code: 18, name: "SG_923", start_hz: 917_000_000, end_hz: 925_000_000, power_dbm: 20, duty: 100 },
    Region { code: 20, name: "PH_868", start_hz: 868_000_000, end_hz: 869_400_000, power_dbm: 14, duty: 100 },
    Region { code: 21, name: "PH_915", start_hz: 915_000_000, end_hz: 918_000_000, power_dbm: 24, duty: 100 },
    Region { code: 24, name: "KZ_863", start_hz: 863_000_000, end_hz: 868_000_000, power_dbm: 30, duty: 100 },
    Region { code: 25, name: "NP_865", start_hz: 865_000_000, end_hz: 868_000_000, power_dbm: 30, duty: 100 },
    Region { code: 26, name: "BR_902", start_hz: 902_000_000, end_hz: 907_500_000, power_dbm: 30, duty: 100 },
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
        _ => (250_000, 11, 5, "LongFast"),
    }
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
}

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
        let slots = ((r.end_hz - r.start_hz) / bw_hz).max(1);
        let slot = if self.channel_num != 0 {
            (self.channel_num as u32 - 1) % slots
        } else {
            djb2(self.channel_name(0)) % slots
        };
        let (freq_hz, slot) = if self.override_frequency_hz != 0 {
            (self.override_frequency_hz, u32::MAX)
        } else {
            (r.start_hz + bw_hz / 2 + slot * bw_hz, slot)
        };
        let power_dbm = if self.tx_power > 0 { self.tx_power.min(r.power_dbm) } else { r.power_dbm };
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
                    .boolean(13, true)
                    .float(14, self.override_frequency_hz as f32 / 1_000_000.0);
            }
            7 => {
                b.varint(1, 1).varint(2, 2); // enabled, NO_PIN
            }
            8 => {
                if let Some(k) = public_key {
                    b.bytes(1, k);
                }
                b.boolean(5, true);
            }
            _ => {}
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
                    applied.radio = changed;
                    self.dirty = before.dirty || changed;
                }
                _ => {}
            }
        }
        applied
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
}
