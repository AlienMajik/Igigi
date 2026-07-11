//! MeshCore companion radio protocol (BLE/serial).
//!
//! The MeshCore phone app talks to a device over the Nordic UART Service using
//! a command/response frame protocol — one frame per BLE write/notification.
//! This is unrelated to the on-air MeshCore LoRa format; it is the local
//! "companion" link. Reference:
//! https://github.com/meshcore-dev/MeshCore/blob/main/docs/companion_protocol.md
//!
//! We implement enough of it for the app to connect, fetch device info, and set
//! parameters. Contact/message sync return empty results for now.

use heapless::Vec;

pub const MAX_FRAME: usize = 256;

// Commands the app sends (first byte of an inbound frame).
mod cmd {
    pub const APP_START: u8 = 1;
    pub const SEND_TXT_MSG: u8 = 2;
    pub const SEND_CHANNEL_TXT_MSG: u8 = 3;
    pub const GET_CONTACTS: u8 = 4;
    pub const GET_DEVICE_TIME: u8 = 5;
    pub const SET_DEVICE_TIME: u8 = 6;
    pub const SEND_SELF_ADVERT: u8 = 7;
    pub const SET_ADVERT_NAME: u8 = 8;
    pub const ADD_UPDATE_CONTACT: u8 = 9;
    pub const SYNC_NEXT_MESSAGE: u8 = 10;
    pub const SET_RADIO_PARAMS: u8 = 11;
    pub const SET_RADIO_TX_POWER: u8 = 12;
    pub const RESET_PATH: u8 = 13;
    pub const SET_ADVERT_LATLON: u8 = 14;
    pub const DEVICE_QUERY: u8 = 22;
    pub const GET_BATT_AND_STORAGE: u8 = 20;
}

// Response/push codes the device sends (first byte of an outbound frame).
mod resp {
    pub const OK: u8 = 0;
    #[allow(dead_code)]
    pub const ERROR: u8 = 1;
    pub const CONTACT_START: u8 = 2;
    pub const CONTACT_END: u8 = 4;
    pub const SELF_INFO: u8 = 5;
    pub const CURRENT_TIME: u8 = 9;
    pub const NO_MORE_MSGS: u8 = 10;
    pub const DEVICE_INFO: u8 = 13;
    pub const BATTERY: u8 = 12;
}

/// One outbound companion frame.
pub type Frame = Vec<u8, MAX_FRAME>;

pub struct MeshCoreCompanion {
    /// True once the app has sent APP_START on this link.
    pub active: bool,
    public_key: [u8; 32],
    name: Vec<u8, 32>,
    // Radio params reported in SELF_INFO (kHz * 1000 / Hz etc — see encode).
    pub freq_hz: u32,
    pub bandwidth_hz: u32,
    pub spreading_factor: u8,
    pub coding_rate: u8,
    tx_power: u8,
    // Device epoch time: `base_epoch` was the time at tick `base_tick_ms`.
    base_epoch: u32,
    base_tick_ms: u32,
    app_target_ver: u8,
    /// Set when the app changed radio params; the caller should reconfigure.
    pub radio_dirty: bool,
}

impl MeshCoreCompanion {
    pub fn new(public_key: [u8; 32]) -> Self {
        let mut name: Vec<u8, 32> = Vec::new();
        let _ = name.extend_from_slice(b"LunarCore");
        Self {
            active: false,
            public_key,
            name,
            // MeshCore US defaults.
            freq_hz: 910_525_000,
            bandwidth_hz: 250_000,
            spreading_factor: 11,
            coding_rate: 5,
            tx_power: 22,
            base_epoch: 0,
            base_tick_ms: 0,
            app_target_ver: 1,
            radio_dirty: false,
        }
    }

    fn now_epoch(&self, now_ms: u32) -> u32 {
        if self.base_epoch == 0 {
            return 0;
        }
        let elapsed = now_ms.wrapping_sub(self.base_tick_ms) / 1000;
        self.base_epoch.wrapping_add(elapsed)
    }

    /// Handle one inbound companion frame; returns response frames to send back.
    pub fn handle_frame(&mut self, frame: &[u8], now_ms: u32) -> Vec<Frame, 4> {
        let mut out: Vec<Frame, 4> = Vec::new();
        if frame.is_empty() {
            return out;
        }
        match frame[0] {
            cmd::APP_START => {
                self.active = true;
                if let Some(f) = self.build_self_info() {
                    let _ = out.push(f);
                }
            }
            cmd::DEVICE_QUERY => {
                // First frame the app sends when it establishes a connection.
                self.active = true;
                if frame.len() >= 2 {
                    self.app_target_ver = frame[1];
                }
                if let Some(f) = self.build_device_info() {
                    let _ = out.push(f);
                }
            }
            cmd::GET_DEVICE_TIME => {
                let _ = out.push(self.build_current_time(now_ms));
            }
            cmd::SET_DEVICE_TIME => {
                if frame.len() >= 5 {
                    self.base_epoch =
                        u32::from_le_bytes([frame[1], frame[2], frame[3], frame[4]]);
                    self.base_tick_ms = now_ms;
                }
                let _ = out.push(ok_frame());
            }
            cmd::GET_CONTACTS => {
                // No stored contacts: start(count=0) then end.
                let mut start: Frame = Vec::new();
                let _ = start.push(resp::CONTACT_START);
                let _ = start.extend_from_slice(&0u32.to_le_bytes());
                let _ = out.push(start);
                let mut end: Frame = Vec::new();
                let _ = end.push(resp::CONTACT_END);
                let _ = out.push(end);
            }
            cmd::SYNC_NEXT_MESSAGE => {
                let mut f: Frame = Vec::new();
                let _ = f.push(resp::NO_MORE_MSGS);
                let _ = out.push(f);
            }
            cmd::GET_BATT_AND_STORAGE => {
                let mut f: Frame = Vec::new();
                let _ = f.push(resp::BATTERY);
                // battery mV (0 = unknown) + storage used/total (kb)
                let _ = f.extend_from_slice(&0u16.to_le_bytes());
                let _ = f.extend_from_slice(&0u32.to_le_bytes());
                let _ = f.extend_from_slice(&0u32.to_le_bytes());
                let _ = out.push(f);
            }
            cmd::SET_ADVERT_NAME => {
                if frame.len() > 1 {
                    self.name.clear();
                    let n = (frame.len() - 1).min(32);
                    let _ = self.name.extend_from_slice(&frame[1..1 + n]);
                }
                let _ = out.push(ok_frame());
            }
            cmd::SET_RADIO_PARAMS => {
                // freq(4, kHz) bw(4, kHz) sf(1) cr(1)
                if frame.len() >= 10 {
                    let freq_khz = u32::from_le_bytes([frame[1], frame[2], frame[3], frame[4]]);
                    let bw_khz = u32::from_le_bytes([frame[5], frame[6], frame[7], frame[8]]);
                    self.freq_hz = freq_khz.saturating_mul(1000);
                    self.bandwidth_hz = bw_khz.saturating_mul(1000);
                    self.spreading_factor = frame[9];
                    if frame.len() >= 11 {
                        self.coding_rate = frame[10];
                    }
                    self.radio_dirty = true;
                }
                let _ = out.push(ok_frame());
            }
            cmd::SET_RADIO_TX_POWER => {
                if frame.len() >= 2 {
                    self.tx_power = frame[1];
                    self.radio_dirty = true;
                }
                let _ = out.push(ok_frame());
            }
            // Commands we accept but don't act on yet — acknowledge so the app
            // doesn't stall waiting for a reply.
            cmd::SEND_TXT_MSG
            | cmd::SEND_CHANNEL_TXT_MSG
            | cmd::SEND_SELF_ADVERT
            | cmd::ADD_UPDATE_CONTACT
            | cmd::RESET_PATH
            | cmd::SET_ADVERT_LATLON => {
                let _ = out.push(ok_frame());
            }
            _ => {
                let _ = out.push(ok_frame());
            }
        }
        out
    }

    fn build_self_info(&self) -> Option<Frame> {
        let mut f: Frame = Vec::new();
        f.push(resp::SELF_INFO).ok()?;
        f.push(1).ok()?; // advertisement type: 1 = chat node
        f.push(self.tx_power).ok()?; // tx power
        f.push(30).ok()?; // max tx power
        f.extend_from_slice(&self.public_key).ok()?; // 32
        f.extend_from_slice(&0i32.to_le_bytes()).ok()?; // adv lat
        f.extend_from_slice(&0i32.to_le_bytes()).ok()?; // adv lon
        f.push(0).ok()?; // multi acks
        f.push(0).ok()?; // adv location policy
        f.push(0).ok()?; // telemetry mode
        f.push(0).ok()?; // manual add contacts
        // radio freq/bw are reported as value/1000 by the app
        f.extend_from_slice(&(self.freq_hz / 1000).to_le_bytes()).ok()?;
        f.extend_from_slice(&self.bandwidth_hz.to_le_bytes()).ok()?;
        f.push(self.spreading_factor).ok()?;
        f.push(self.coding_rate).ok()?;
        f.extend_from_slice(&self.name).ok()?;
        Some(f)
    }

    /// Reply to DEVICE_QUERY. Layout (MeshCore v10+ companion firmware):
    ///   [0]      RESP_CODE_DEVICE_INFO (13)
    ///   [1]      firmware version code
    ///   [2]      max_contacts / 2
    ///   [3]      max_group_channels
    ///   [4..8]   ble_pin (0 = no PIN / no pairing required)
    ///   [8..20]  firmware build date (12, zero-padded)
    ///   [20..60] manufacturer name (40, zero-padded)
    ///   [60..80] firmware version string (20, zero-padded)
    ///   [80]     client_repeat
    ///   [81]     path_hash_mode
    fn build_device_info(&self) -> Option<Frame> {
        let mut f: Frame = Vec::new();
        f.push(resp::DEVICE_INFO).ok()?;
        f.push(13).ok()?; // FIRMWARE_VER_CODE
        f.push(50).ok()?; // MAX_CONTACTS / 2
        f.push(8).ok()?; // MAX_GROUP_CHANNELS
        f.extend_from_slice(&0u32.to_le_bytes()).ok()?; // ble_pin = 0 (no PIN)

        let mut fixed = |s: &[u8], n: usize, f: &mut Frame| -> Option<()> {
            let mut buf: Vec<u8, 40> = Vec::new();
            for i in 0..n {
                buf.push(if i < s.len() { s[i] } else { 0 }).ok()?;
            }
            f.extend_from_slice(&buf).ok()
        };
        fixed(b"11 Jul 2026", 12, &mut f)?;
        fixed(b"Heltec V4", 40, &mut f)?;
        fixed(b"v1.16.0-lunar", 20, &mut f)?;

        f.push(0).ok()?; // client_repeat
        f.push(0).ok()?; // path_hash_mode
        Some(f)
    }

    fn build_current_time(&self, now_ms: u32) -> Frame {
        let mut f: Frame = Vec::new();
        let _ = f.push(resp::CURRENT_TIME);
        let _ = f.extend_from_slice(&self.now_epoch(now_ms).to_le_bytes());
        f
    }
}

fn ok_frame() -> Frame {
    let mut f: Frame = Vec::new();
    let _ = f.push(resp::OK);
    f
}
