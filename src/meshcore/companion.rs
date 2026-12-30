//! MeshCore companion-radio protocol: the command/response frames the
//! official MeshCore apps speak over BLE (Nordic UART, one frame per
//! write/notify) and USB serial (`'<' len16 frame` in, `'>' len16 frame` out).
//!
//! A port of `handleCmdFrame()` from upstream
//! `examples/companion_radio/MyMesh.cpp` (firmware v1.19.0, protocol 14).

extern crate alloc;
use alloc::vec::Vec;

use super::node::*;
use super::packet::*;

pub const FIRMWARE_VER_CODE: u8 = 14;

pub const CMD_APP_START: u8 = 1;
pub const CMD_SEND_TXT_MSG: u8 = 2;
pub const CMD_SEND_CHANNEL_TXT_MSG: u8 = 3;
pub const CMD_GET_CONTACTS: u8 = 4;
pub const CMD_GET_DEVICE_TIME: u8 = 5;
pub const CMD_SET_DEVICE_TIME: u8 = 6;
pub const CMD_SEND_SELF_ADVERT: u8 = 7;
pub const CMD_SET_ADVERT_NAME: u8 = 8;
pub const CMD_ADD_UPDATE_CONTACT: u8 = 9;
pub const CMD_SYNC_NEXT_MESSAGE: u8 = 10;
pub const CMD_SET_RADIO_PARAMS: u8 = 11;
pub const CMD_SET_RADIO_TX_POWER: u8 = 12;
pub const CMD_RESET_PATH: u8 = 13;
pub const CMD_SET_ADVERT_LATLON: u8 = 14;
pub const CMD_REMOVE_CONTACT: u8 = 15;
pub const CMD_SHARE_CONTACT: u8 = 16;
pub const CMD_EXPORT_CONTACT: u8 = 17;
pub const CMD_IMPORT_CONTACT: u8 = 18;
pub const CMD_REBOOT: u8 = 19;
pub const CMD_GET_BATT_AND_STORAGE: u8 = 20;
pub const CMD_SET_TUNING_PARAMS: u8 = 21;
pub const CMD_DEVICE_QUERY: u8 = 22;
pub const CMD_EXPORT_PRIVATE_KEY: u8 = 23;
pub const CMD_IMPORT_PRIVATE_KEY: u8 = 24;
pub const CMD_SEND_RAW_DATA: u8 = 25;
pub const CMD_SEND_LOGIN: u8 = 26;
pub const CMD_SEND_STATUS_REQ: u8 = 27;
pub const CMD_HAS_CONNECTION: u8 = 28;
pub const CMD_LOGOUT: u8 = 29;
pub const CMD_GET_CONTACT_BY_KEY: u8 = 30;
pub const CMD_GET_CHANNEL: u8 = 31;
pub const CMD_SET_CHANNEL: u8 = 32;
pub const CMD_SIGN_START: u8 = 33;
pub const CMD_SIGN_DATA: u8 = 34;
pub const CMD_SIGN_FINISH: u8 = 35;
pub const CMD_SEND_TRACE_PATH: u8 = 36;
pub const CMD_SET_DEVICE_PIN: u8 = 37;
pub const CMD_SET_OTHER_PARAMS: u8 = 38;
pub const CMD_SEND_TELEMETRY_REQ: u8 = 39;
pub const CMD_GET_CUSTOM_VARS: u8 = 40;
pub const CMD_SET_CUSTOM_VAR: u8 = 41;
pub const CMD_GET_ADVERT_PATH: u8 = 42;
pub const CMD_GET_TUNING_PARAMS: u8 = 43;
pub const CMD_SEND_BINARY_REQ: u8 = 50;
pub const CMD_FACTORY_RESET: u8 = 51;
pub const CMD_SEND_PATH_DISCOVERY_REQ: u8 = 52;
pub const CMD_SET_FLOOD_SCOPE_KEY: u8 = 54;
pub const CMD_SEND_CONTROL_DATA: u8 = 55;
pub const CMD_GET_STATS: u8 = 56;
pub const CMD_SEND_ANON_REQ: u8 = 57;
pub const CMD_SET_AUTOADD_CONFIG: u8 = 58;
pub const CMD_GET_AUTOADD_CONFIG: u8 = 59;
pub const CMD_GET_ALLOWED_REPEAT_FREQ: u8 = 60;
pub const CMD_SET_PATH_HASH_MODE: u8 = 61;
pub const CMD_SEND_CHANNEL_DATA: u8 = 62;
pub const CMD_SET_DEFAULT_FLOOD_SCOPE: u8 = 63;
pub const CMD_GET_DEFAULT_FLOOD_SCOPE: u8 = 64;
pub const CMD_SEND_RAW_PACKET: u8 = 65;
pub const CMD_RUN_CLI_COMMAND: u8 = 66;

pub const RESP_CODE_OK: u8 = 0;
pub const RESP_CODE_ERR: u8 = 1;
pub const RESP_CODE_CONTACTS_START: u8 = 2;
pub const RESP_CODE_CONTACT: u8 = 3;
pub const RESP_CODE_END_OF_CONTACTS: u8 = 4;
pub const RESP_CODE_SELF_INFO: u8 = 5;
pub const RESP_CODE_SENT: u8 = 6;
pub const RESP_CODE_CURR_TIME: u8 = 9;
pub const RESP_CODE_NO_MORE_MESSAGES: u8 = 10;
pub const RESP_CODE_EXPORT_CONTACT: u8 = 11;
pub const RESP_CODE_BATT_AND_STORAGE: u8 = 12;
pub const RESP_CODE_DEVICE_INFO: u8 = 13;
pub const RESP_CODE_PRIVATE_KEY: u8 = 14;
pub const RESP_CODE_DISABLED: u8 = 15;
pub const RESP_CODE_CHANNEL_INFO: u8 = 18;
pub const RESP_CODE_SIGN_START: u8 = 19;
pub const RESP_CODE_SIGNATURE: u8 = 20;
pub const RESP_CODE_CUSTOM_VARS: u8 = 21;
pub const RESP_CODE_ADVERT_PATH: u8 = 22;
pub const RESP_CODE_TUNING_PARAMS: u8 = 23;
pub const RESP_CODE_STATS: u8 = 24;
pub const RESP_CODE_AUTOADD_CONFIG: u8 = 25;
pub const RESP_ALLOWED_REPEAT_FREQ: u8 = 26;
pub const RESP_CODE_DEFAULT_FLOOD_SCOPE: u8 = 28;
pub const RESP_CODE_CLI_REPLY: u8 = 29;

pub const ERR_CODE_UNSUPPORTED_CMD: u8 = 1;
pub const ERR_CODE_NOT_FOUND: u8 = 2;
pub const ERR_CODE_TABLE_FULL: u8 = 3;
pub const ERR_CODE_BAD_STATE: u8 = 4;
pub const ERR_CODE_FILE_IO_ERROR: u8 = 5;
pub const ERR_CODE_ILLEGAL_ARG: u8 = 6;

const MAX_SIGN_DATA_LEN: usize = 8 * 1024;
/// Power the app may request, in dBm at the antenna (the main loop
/// subtracts the front-end module's gain before programming the SX1262).
pub const MAX_LORA_TX_POWER: i8 = 22;

/// Frequencies (kHz) on which a companion is allowed to act as a repeater.
const REPEAT_FREQ_RANGES: [(u32, u32); 3] =
    [(433_000, 433_000), (869_495, 869_495), (918_000, 918_000)];

pub const BUILD_DATE: &str = "29 Dec 2026";
pub const MANUFACTURER: &str = "Heltec V4 (Igigi)";

fn put_str(f: &mut Vec<u8>, s: &str, width: usize) {
    let b = s.as_bytes();
    let n = b.len().min(width - 1);
    f.extend_from_slice(&b[..n]);
    f.resize(f.len() + (width - n), 0);
}

impl MeshCore {
    fn ok(&mut self) {
        self.write_frame(&[RESP_CODE_OK]);
    }

    fn err(&mut self, code: u8) {
        self.write_frame(&[RESP_CODE_ERR, code]);
    }

    fn sent(&mut self, result: u8, tag: u32, est_timeout: u32) {
        let mut f = Vec::with_capacity(10);
        f.push(RESP_CODE_SENT);
        f.push(if result == MSG_SEND_SENT_FLOOD { 1 } else { 0 });
        f.extend_from_slice(&tag.to_le_bytes());
        f.extend_from_slice(&est_timeout.to_le_bytes());
        self.write_frame(&f);
    }

    fn clear_pending_reqs(&mut self) {
        self.pending_login = 0;
        self.pending_status = 0;
        self.pending_telemetry = 0;
        self.pending_discovery = 0;
        self.pending_req = 0;
    }

    fn lookup(&self, frame: &[u8], at: usize, n: usize) -> Option<usize> {
        if frame.len() < at + n {
            return None;
        }
        let key = &frame[at..at + n];
        if key.iter().all(|&b| b == 0) {
            return None;
        }
        self.find_contact(key)
    }

    /// Is this buffer the start of a companion session? Used by the mode
    /// manager to recognise the MeshCore app on a shared transport.
    pub fn looks_like_app_hello(frame: &[u8]) -> bool {
        matches!(frame.first().copied(), Some(CMD_DEVICE_QUERY) | Some(CMD_APP_START))
            && frame.len() >= 2
            && frame.len() <= 64
    }

    /// Emit the next contact of a running `CMD_GET_CONTACTS` listing. Call
    /// whenever the transport has room; keeps the output queue shallow.
    pub fn pump(&mut self, now_ms: u32) {
        self.now_ms = now_ms;
        let Some((mut idx, since, mut most_recent)) = self.contact_iter else {
            return;
        };
        if self.out_frames.len() >= 4 {
            return;
        }
        while idx < self.contacts.len() {
            let c = &self.contacts[idx];
            idx += 1;
            if c.typ == ADV_TYPE_NONE && c.pub_key.iter().all(|&b| b == 0) {
                continue;
            }
            if c.lastmod > since {
                if c.lastmod > most_recent {
                    most_recent = c.lastmod;
                }
                let f = Self::contact_frame(RESP_CODE_CONTACT, c);
                self.write_frame(&f);
                self.contact_iter = Some((idx, since, most_recent));
                return;
            }
        }
        let mut f = Vec::with_capacity(5);
        f.push(RESP_CODE_END_OF_CONTACTS);
        f.extend_from_slice(&most_recent.to_le_bytes());
        self.write_frame(&f);
        self.contact_iter = None;
    }

    fn update_contact_from_frame(c: &mut Contact, last_mod: &mut u32, frame: &[u8]) {
        let mut i = 1;
        c.pub_key.copy_from_slice(&frame[i..i + 32]);
        i += 32;
        c.typ = frame[i];
        c.flags = frame[i + 1];
        c.out_path_len = frame[i + 2];
        i += 3;
        if c.out_path_len != OUT_PATH_UNKNOWN && !is_valid_path_len(c.out_path_len) {
            c.out_path_len = OUT_PATH_UNKNOWN;
        }
        c.out_path.copy_from_slice(&frame[i..i + MAX_PATH_SIZE]);
        i += MAX_PATH_SIZE;
        c.name.copy_from_slice(&frame[i..i + 32]);
        c.name[31] = 0;
        i += 32;
        c.last_advert_timestamp = rd_u32(frame, i);
        i += 4;
        if frame.len() >= i + 8 {
            c.gps_lat = rd_u32(frame, i) as i32;
            c.gps_lon = rd_u32(frame, i + 4) as i32;
            i += 8;
            if frame.len() >= i + 4 {
                *last_mod = rd_u32(frame, i);
            }
        }
    }

    fn cli_command(&mut self, text: &str) -> alloc::string::String {
        use alloc::format;
        use alloc::string::ToString;
        let t = text.trim();
        if t == "ver" {
            format!("{} (Build: {})", crate::meshcore::FIRMWARE_VERSION, BUILD_DATE)
        } else if t == "clock" {
            format!("{}", self.rtc_now())
        } else if t == "get name" {
            format!("> {}", self.prefs.name_str())
        } else if t == "get freq" {
            format!("> {}.{:03}", self.prefs.freq_khz / 1000, self.prefs.freq_khz % 1000)
        } else if t == "get tx" {
            format!("> {}", self.prefs.tx_power_dbm)
        } else if t == "get radio" {
            format!(
                "> {}.{:03},{}.{},{},{}",
                self.prefs.freq_khz / 1000,
                self.prefs.freq_khz % 1000,
                self.prefs.bw_hz / 1000,
                (self.prefs.bw_hz % 1000) / 100,
                self.prefs.sf,
                self.prefs.cr
            )
        } else if t == "advert" {
            let now = self.now_ms;
            self.send_self_advert(true, now);
            "OK - Advert sent".to_string()
        } else if t == "reboot" {
            self.reboot_requested = true;
            "OK".to_string()
        } else {
            "Unknown command".to_string()
        }
    }

    /// Handle one command frame from the app. Responses are queued and
    /// fetched with `pop_out_frame()`.
    pub fn handle_cmd(&mut self, cmd: &[u8], now_ms: u32) {
        self.now_ms = now_ms;
        if cmd.is_empty() || cmd.len() > MAX_FRAME_SIZE {
            return;
        }
        self.connected = true;
        let len = cmd.len();
        let code = cmd[0];

        match code {
            CMD_DEVICE_QUERY if len >= 2 => {
                self.app_target_ver = cmd[1];
                let mut f = Vec::with_capacity(82);
                f.push(RESP_CODE_DEVICE_INFO);
                f.push(FIRMWARE_VER_CODE);
                f.push((MAX_CONTACTS / 2) as u8);
                f.push(MAX_GROUP_CHANNELS as u8);
                f.extend_from_slice(&self.prefs.ble_pin.to_le_bytes());
                put_str(&mut f, BUILD_DATE, 12);
                put_str(&mut f, MANUFACTURER, 40);
                put_str(&mut f, crate::meshcore::FIRMWARE_VERSION, 20);
                f.push(if self.prefs.client_repeat != 0 { 1 } else { 0 });
                f.push(self.prefs.path_hash_mode);
                self.write_frame(&f);
            }
            CMD_APP_START if len >= 8 => {
                self.contact_iter = None;
                let mut f = Vec::with_capacity(90);
                f.push(RESP_CODE_SELF_INFO);
                f.push(ADV_TYPE_CHAT);
                f.push(self.prefs.tx_power_dbm as u8);
                f.push(MAX_LORA_TX_POWER as u8);
                f.extend_from_slice(&self.ident.pub_key);
                f.extend_from_slice(&self.prefs.node_lat.to_le_bytes());
                f.extend_from_slice(&self.prefs.node_lon.to_le_bytes());
                f.push(self.prefs.multi_acks);
                f.push(self.prefs.advert_loc_policy);
                f.push(self.prefs.telemetry_modes);
                f.push(self.prefs.manual_add_contacts);
                f.extend_from_slice(&self.prefs.freq_khz.to_le_bytes());
                f.extend_from_slice(&self.prefs.bw_hz.to_le_bytes());
                f.push(self.prefs.sf);
                f.push(self.prefs.cr);
                f.extend_from_slice(self.prefs.name_str().as_bytes());
                self.write_frame(&f);
            }
            CMD_RUN_CLI_COMMAND if len >= 3 => {
                let text = core::str::from_utf8(&cmd[1..]).unwrap_or("");
                let text = text.trim_end_matches('\0');
                let reply = self.cli_command(text);
                let mut f = Vec::with_capacity(1 + reply.len());
                f.push(RESP_CODE_CLI_REPLY);
                f.extend_from_slice(&reply.as_bytes()[..reply.len().min(MAX_FRAME_SIZE - 1)]);
                self.write_frame(&f);
            }
            CMD_SEND_TXT_MSG if len >= 14 => {
                let txt_type = cmd[1];
                let attempt = cmd[2];
                let ts = rd_u32(cmd, 3);
                let recipient = self.lookup(cmd, 7, 6);
                let supported = matches!(
                    txt_type,
                    TXT_TYPE_PLAIN | TXT_TYPE_CLI_DATA | TXT_TYPE_CLI_COMMAND
                );
                match recipient {
                    Some(idx) if supported => {
                        let text = &cmd[13..];
                        let (result, ack, timeout) = if txt_type == TXT_TYPE_PLAIN {
                            self.send_message(idx, ts, attempt, text)
                        } else {
                            // Node clock, so replay protection is not tripped.
                            let t = self.rtc_unique();
                            let (r, to) = self.send_command_data(idx, t, attempt, txt_type, text);
                            (r, 0, to)
                        };
                        if result == MSG_SEND_FAILED {
                            self.err(ERR_CODE_TABLE_FULL);
                        } else {
                            self.sent(result, ack, timeout);
                        }
                    }
                    None => self.err(ERR_CODE_NOT_FOUND),
                    Some(_) => self.err(ERR_CODE_UNSUPPORTED_CMD),
                }
            }
            CMD_SEND_CHANNEL_TXT_MSG if len >= 7 => {
                let txt_type = cmd[1];
                let channel_idx = cmd[2] as usize;
                let ts = rd_u32(cmd, 3);
                if txt_type != TXT_TYPE_PLAIN {
                    self.err(ERR_CODE_UNSUPPORTED_CMD);
                } else if self.send_group_message(channel_idx, ts, &cmd[7..]) {
                    self.ok();
                } else {
                    self.err(ERR_CODE_NOT_FOUND);
                }
            }
            CMD_SEND_CHANNEL_DATA => {
                if len < 4 {
                    self.err(ERR_CODE_ILLEGAL_ARG);
                    return;
                }
                let channel_idx = cmd[1] as usize;
                let path_len = cmd[2];
                let mut i = 3;
                if !is_valid_path_len(path_len) && path_len != OUT_PATH_UNKNOWN {
                    self.err(ERR_CODE_ILLEGAL_ARG);
                    return;
                }
                let mut path = [0u8; MAX_PATH_SIZE];
                if path_len != OUT_PATH_UNKNOWN {
                    let pl = path_byte_len(path_len);
                    if len < i + pl {
                        self.err(ERR_CODE_ILLEGAL_ARG);
                        return;
                    }
                    path[..pl].copy_from_slice(&cmd[i..i + pl]);
                    i += pl;
                }
                if len < i + 2 {
                    self.err(ERR_CODE_ILLEGAL_ARG);
                    return;
                }
                let data_type = u16::from_le_bytes([cmd[i], cmd[i + 1]]);
                i += 2;
                let payload = &cmd[i..];
                if channel_idx >= self.channels.len() || self.channels[channel_idx].is_empty() {
                    self.err(ERR_CODE_NOT_FOUND);
                } else if data_type == 0 || payload.len() > MAX_PACKET_PAYLOAD - 16 - 3 {
                    self.err(ERR_CODE_ILLEGAL_ARG);
                } else if self.send_group_data(channel_idx, &path, path_len, data_type, payload) {
                    self.ok();
                } else {
                    self.err(ERR_CODE_TABLE_FULL);
                }
            }
            CMD_GET_CONTACTS => {
                if self.contact_iter.is_some() {
                    self.err(ERR_CODE_BAD_STATE);
                } else {
                    let since = if len >= 5 { rd_u32(cmd, 1) } else { 0 };
                    let mut f = Vec::with_capacity(5);
                    f.push(RESP_CODE_CONTACTS_START);
                    f.extend_from_slice(&(self.num_contacts() as u32).to_le_bytes());
                    self.write_frame(&f);
                    self.contact_iter = Some((0, since, 0));
                }
            }
            CMD_SET_ADVERT_NAME if len >= 2 => {
                self.prefs.set_name(&cmd[1..]);
                self.prefs_dirty = true;
                self.ok();
            }
            CMD_SET_ADVERT_LATLON if len >= 9 => {
                let lat = rd_u32(cmd, 1) as i32;
                let lon = rd_u32(cmd, 5) as i32;
                if (-90_000_000..=90_000_000).contains(&lat)
                    && (-180_000_000..=180_000_000).contains(&lon)
                {
                    self.prefs.node_lat = lat;
                    self.prefs.node_lon = lon;
                    self.prefs_dirty = true;
                    self.ok();
                } else {
                    self.err(ERR_CODE_ILLEGAL_ARG);
                }
            }
            CMD_GET_DEVICE_TIME => {
                let mut f = Vec::with_capacity(5);
                f.push(RESP_CODE_CURR_TIME);
                f.extend_from_slice(&self.rtc_now().to_le_bytes());
                self.write_frame(&f);
            }
            CMD_SET_DEVICE_TIME if len >= 5 => {
                let secs = rd_u32(cmd, 1);
                if secs >= self.rtc_now() {
                    self.rtc_set(secs);
                    self.clock_set_by_app = true;
                    self.ok();
                } else {
                    self.err(ERR_CODE_ILLEGAL_ARG);
                }
            }
            CMD_SEND_SELF_ADVERT => {
                let flood = len >= 2 && cmd[1] == 1;
                let pkt = self.create_self_advert();
                let sent = if flood {
                    // Adverts use the default scope, not a per-send override.
                    let (scope, unscoped) = (self.send_scope, self.send_unscoped);
                    self.send_scope = [0; 16];
                    self.send_unscoped = false;
                    let r = self.send_flood(pkt, 0);
                    self.send_scope = scope;
                    self.send_unscoped = unscoped;
                    r
                } else {
                    self.send_zero_hop(pkt, 0)
                };
                if sent {
                    self.ok();
                } else {
                    self.err(ERR_CODE_TABLE_FULL);
                }
            }
            CMD_RESET_PATH if len >= 33 => match self.lookup(cmd, 1, 32) {
                Some(idx) => {
                    self.contacts[idx].out_path_len = OUT_PATH_UNKNOWN;
                    self.mark_contacts_dirty();
                    self.ok();
                }
                None => self.err(ERR_CODE_NOT_FOUND),
            },
            CMD_ADD_UPDATE_CONTACT if len >= 1 + 32 + 3 + MAX_PATH_SIZE + 32 + 4 => {
                let mut last_mod = self.rtc_now();
                match self.lookup(cmd, 1, 32) {
                    Some(idx) => {
                        let mut c = self.contacts[idx].clone();
                        Self::update_contact_from_frame(&mut c, &mut last_mod, cmd);
                        c.lastmod = last_mod;
                        self.contacts[idx] = c;
                        self.mark_contacts_dirty();
                        self.ok();
                    }
                    None => {
                        let mut c = Contact::empty();
                        Self::update_contact_from_frame(&mut c, &mut last_mod, cmd);
                        c.lastmod = last_mod;
                        c.sync_since = 0;
                        if c.typ == ADV_TYPE_NONE || c.pub_key.iter().all(|&b| b == 0) || c.pub_key == self.ident.pub_key {
                            self.err(ERR_CODE_ILLEGAL_ARG);
                        } else if let Some(slot) = self.allocate_contact_slot(false) {
                            self.contacts[slot] = c;
                            self.mark_contacts_dirty();
                            self.ok();
                        } else {
                            self.err(ERR_CODE_TABLE_FULL);
                        }
                    }
                }
            }
            CMD_REMOVE_CONTACT => match self.lookup(cmd, 1, 32) {
                Some(idx) => {
                    let key = self.contacts[idx].pub_key;
                    self.contacts.remove(idx);
                    self.contact_iter = None;
                    self.forget_advert_blob(&key);
                    self.mark_contacts_dirty();
                    self.ok();
                }
                None => self.err(ERR_CODE_NOT_FOUND),
            },
            CMD_SHARE_CONTACT => match self.lookup(cmd, 1, 32) {
                Some(idx) => {
                    let key = self.contacts[idx].pub_key;
                    let pkt = self.advert_blob(&key).and_then(|raw| Packet::parse(&raw));
                    match pkt {
                        Some(p) => {
                            if self.send_zero_hop_codes(p, [0, 0], 0) {
                                self.ok();
                            } else {
                                self.err(ERR_CODE_TABLE_FULL);
                            }
                        }
                        None => self.err(ERR_CODE_TABLE_FULL),
                    }
                }
                None => self.err(ERR_CODE_NOT_FOUND),
            },
            CMD_GET_CONTACT_BY_KEY => match self.lookup(cmd, 1, 32) {
                Some(idx) => {
                    let f = Self::contact_frame(RESP_CODE_CONTACT, &self.contacts[idx]);
                    self.write_frame(&f);
                }
                None => self.err(ERR_CODE_NOT_FOUND),
            },
            CMD_EXPORT_CONTACT => {
                if len < 33 {
                    let mut pkt = self.create_self_advert();
                    pkt.set_route_type(ROUTE_FLOOD);
                    let mut raw = [0u8; MAX_TRANS_UNIT];
                    let n = pkt.write_to(&mut raw);
                    let mut f = Vec::with_capacity(n + 1);
                    f.push(RESP_CODE_EXPORT_CONTACT);
                    f.extend_from_slice(&raw[..n]);
                    self.write_frame(&f);
                } else {
                    let blob = self
                        .lookup(cmd, 1, 32)
                        .map(|idx| self.contacts[idx].pub_key)
                        .and_then(|key| self.advert_blob(&key));
                    match blob {
                        Some(raw) if raw.len() < MAX_FRAME_SIZE => {
                            let mut f = Vec::with_capacity(raw.len() + 1);
                            f.push(RESP_CODE_EXPORT_CONTACT);
                            f.extend_from_slice(&raw);
                            self.write_frame(&f);
                        }
                        _ => self.err(ERR_CODE_NOT_FOUND),
                    }
                }
            }
            CMD_IMPORT_CONTACT if len > 2 + 32 + 64 => {
                if self.import_contact(&cmd[1..]) {
                    self.ok();
                } else {
                    self.err(ERR_CODE_ILLEGAL_ARG);
                }
            }
            CMD_SYNC_NEXT_MESSAGE => match self.offline_queue.pop_front() {
                Some(f) => self.write_frame(&f),
                None => self.write_frame(&[RESP_CODE_NO_MORE_MESSAGES]),
            },
            CMD_SET_RADIO_PARAMS if len >= 11 => {
                let freq = rd_u32(cmd, 1);
                let bw = rd_u32(cmd, 5);
                let sf = cmd[9];
                let cr = cmd[10];
                let repeat = if len > 11 { cmd[11] } else { 0 };
                let repeat_ok = REPEAT_FREQ_RANGES.iter().any(|&(lo, hi)| freq >= lo && freq <= hi);
                if repeat != 0 && !repeat_ok {
                    self.err(ERR_CODE_ILLEGAL_ARG);
                } else if (150_000..=2_500_000).contains(&freq)
                    && (5..=12).contains(&sf)
                    && (5..=8).contains(&cr)
                    && (7_000..=500_000).contains(&bw)
                {
                    self.prefs.freq_khz = freq;
                    self.prefs.bw_hz = bw;
                    self.prefs.sf = sf;
                    self.prefs.cr = cr;
                    self.prefs.client_repeat = (repeat != 0) as u8;
                    self.prefs_dirty = true;
                    self.radio_dirty = true;
                    self.ok();
                } else {
                    self.err(ERR_CODE_ILLEGAL_ARG);
                }
            }
            CMD_SET_RADIO_TX_POWER if len >= 2 => {
                let p = cmd[1] as i8;
                if !(-9..=MAX_LORA_TX_POWER).contains(&p) {
                    self.err(ERR_CODE_ILLEGAL_ARG);
                } else {
                    self.prefs.tx_power_dbm = p;
                    self.prefs_dirty = true;
                    self.radio_dirty = true;
                    self.ok();
                }
            }
            CMD_SET_TUNING_PARAMS if len >= 9 => {
                self.prefs.rx_delay_base_milli = rd_u32(cmd, 1);
                self.prefs.airtime_factor_milli = rd_u32(cmd, 5);
                self.prefs_dirty = true;
                self.ok();
            }
            CMD_GET_TUNING_PARAMS => {
                let mut f = Vec::with_capacity(9);
                f.push(RESP_CODE_TUNING_PARAMS);
                f.extend_from_slice(&self.prefs.rx_delay_base_milli.to_le_bytes());
                f.extend_from_slice(&self.prefs.airtime_factor_milli.to_le_bytes());
                self.write_frame(&f);
            }
            CMD_SET_OTHER_PARAMS if len >= 2 => {
                self.prefs.manual_add_contacts = cmd[1];
                if len >= 3 {
                    self.prefs.telemetry_modes = cmd[2] & 0x3F;
                    if len >= 4 {
                        self.prefs.advert_loc_policy = cmd[3];
                        if len >= 5 {
                            self.prefs.multi_acks = cmd[4];
                        }
                    }
                }
                self.prefs_dirty = true;
                self.ok();
            }
            CMD_SET_PATH_HASH_MODE if len >= 3 && cmd[1] == 0 => {
                if cmd[2] >= 3 {
                    self.err(ERR_CODE_ILLEGAL_ARG);
                } else {
                    self.prefs.path_hash_mode = cmd[2];
                    self.prefs_dirty = true;
                    self.ok();
                }
            }
            CMD_REBOOT if len >= 7 && &cmd[1..7] == b"reboot" => {
                self.reboot_requested = true;
            }
            CMD_GET_BATT_AND_STORAGE => {
                let mut f = Vec::with_capacity(11);
                f.push(RESP_CODE_BATT_AND_STORAGE);
                f.extend_from_slice(&self.stats.battery_mv.to_le_bytes());
                let used_kb =
                    ((self.num_contacts() * CONTACT_RECORD_SIZE + 2048) / 1024) as u32;
                f.extend_from_slice(&used_kb.to_le_bytes());
                f.extend_from_slice(&64u32.to_le_bytes());
                self.write_frame(&f);
            }
            CMD_EXPORT_PRIVATE_KEY => {
                let mut f = Vec::with_capacity(65);
                f.push(RESP_CODE_PRIVATE_KEY);
                f.extend_from_slice(&self.ident.prv_key);
                self.write_frame(&f);
            }
            CMD_IMPORT_PRIVATE_KEY if len >= 65 => {
                let mut prv = [0u8; 64];
                prv.copy_from_slice(&cmd[1..65]);
                match LocalIdentity::from_expanded(&prv) {
                    Some(id) => {
                        self.ident = id;
                        self.identity_dirty = true;
                        self.invalidate_secrets();
                        self.ok();
                    }
                    None => self.err(ERR_CODE_ILLEGAL_ARG),
                }
            }
            CMD_SEND_RAW_DATA if len >= 6 => {
                let path_len = cmd[1];
                if is_valid_path_len(path_len) {
                    let pl = path_byte_len(path_len);
                    let i = 2 + pl;
                    if i + 4 > len {
                        self.err(ERR_CODE_ILLEGAL_ARG);
                    } else {
                        let mut pkt = Packet::new(TYPE_RAW_CUSTOM);
                        if pkt.set_payload(&cmd[i..]) && self.send_direct(pkt, &cmd[2..i], path_len, 0) {
                            self.ok();
                        } else {
                            self.err(ERR_CODE_TABLE_FULL);
                        }
                    }
                } else {
                    self.err(ERR_CODE_UNSUPPORTED_CMD);
                }
            }
            CMD_SEND_LOGIN if len >= 33 => match self.lookup(cmd, 1, 32) {
                Some(idx) => {
                    let (result, timeout) = self.send_login(idx, &cmd[33..]);
                    if result == MSG_SEND_FAILED {
                        self.err(ERR_CODE_TABLE_FULL);
                    } else {
                        self.clear_pending_reqs();
                        self.pending_login = rd_u32(&self.contacts[idx].pub_key, 0);
                        let tag = self.pending_login;
                        self.sent(result, tag, timeout);
                    }
                }
                None => self.err(ERR_CODE_NOT_FOUND),
            },
            CMD_SEND_ANON_REQ if len > 33 => {
                let mut recipient = self.lookup(cmd, 1, 32);
                if recipient.is_none() && cmd[1..33].iter().any(|&b| b != 0) {
                    if let Some(slot) = self.allocate_contact_slot(true) {
                        let mut c = Contact::empty();
                        c.pub_key.copy_from_slice(&cmd[1..33]);
                        c.out_path_len = 0;
                        c.typ = ADV_TYPE_NONE;
                        c.lastmod = self.rtc_now();
                        self.contacts[slot] = c;
                        recipient = Some(slot);
                    }
                }
                match recipient {
                    Some(idx) => {
                        let (result, tag, timeout) = self.send_anon_req(idx, &cmd[33..]);
                        if result == MSG_SEND_FAILED {
                            self.err(ERR_CODE_TABLE_FULL);
                        } else {
                            self.clear_pending_reqs();
                            self.pending_req = tag;
                            self.sent(result, tag, timeout);
                        }
                    }
                    None => self.err(ERR_CODE_TABLE_FULL),
                }
            }
            CMD_SEND_STATUS_REQ if len >= 33 => match self.lookup(cmd, 1, 32) {
                Some(idx) => {
                    let (result, tag, timeout) = self.send_request_type(idx, REQ_TYPE_GET_STATUS);
                    if result == MSG_SEND_FAILED {
                        self.err(ERR_CODE_TABLE_FULL);
                    } else {
                        self.clear_pending_reqs();
                        self.pending_status = rd_u32(&self.contacts[idx].pub_key, 0);
                        self.sent(result, tag, timeout);
                    }
                }
                None => self.err(ERR_CODE_NOT_FOUND),
            },
            CMD_SEND_PATH_DISCOVERY_REQ if len >= 34 && cmd[1] == 0 => match self.lookup(cmd, 2, 32) {
                Some(idx) => {
                    // A flood telemetry request asking for base data only.
                    let mut req = [0u8; 9];
                    req[0] = REQ_TYPE_GET_TELEMETRY_DATA;
                    req[1] = !0x01;
                    let r = self.rand_u32();
                    req[5..9].copy_from_slice(&r.to_le_bytes());
                    let save = self.contacts[idx].out_path_len;
                    self.contacts[idx].out_path_len = OUT_PATH_UNKNOWN;
                    let (result, tag, timeout) = self.send_request(idx, &req);
                    self.contacts[idx].out_path_len = save;
                    if result == MSG_SEND_FAILED {
                        self.err(ERR_CODE_TABLE_FULL);
                    } else {
                        self.clear_pending_reqs();
                        self.pending_discovery = tag;
                        self.sent(result, tag, timeout);
                    }
                }
                None => self.err(ERR_CODE_NOT_FOUND),
            },
            CMD_SEND_TELEMETRY_REQ if len >= 36 => match self.lookup(cmd, 4, 32) {
                Some(idx) => {
                    let (result, tag, timeout) =
                        self.send_request_type(idx, REQ_TYPE_GET_TELEMETRY_DATA);
                    if result == MSG_SEND_FAILED {
                        self.err(ERR_CODE_TABLE_FULL);
                    } else {
                        self.clear_pending_reqs();
                        self.pending_telemetry = tag;
                        self.sent(result, tag, timeout);
                    }
                }
                None => self.err(ERR_CODE_NOT_FOUND),
            },
            CMD_SEND_TELEMETRY_REQ if len == 4 => {
                // Our own telemetry: battery voltage as Cayenne LPP.
                let cv = self.stats.battery_mv / 10;
                let mut f = Vec::with_capacity(12);
                f.push(PUSH_CODE_TELEMETRY_RESPONSE);
                f.push(0);
                f.extend_from_slice(&self.ident.pub_key[..6]);
                f.extend_from_slice(&[1, 116, (cv >> 8) as u8, cv as u8]);
                self.write_frame(&f);
            }
            CMD_SEND_BINARY_REQ if len >= 34 => match self.lookup(cmd, 1, 32) {
                Some(idx) => {
                    let (result, tag, timeout) = self.send_request(idx, &cmd[33..]);
                    if result == MSG_SEND_FAILED {
                        self.err(ERR_CODE_TABLE_FULL);
                    } else {
                        self.clear_pending_reqs();
                        self.pending_req = tag;
                        self.sent(result, tag, timeout);
                    }
                }
                None => self.err(ERR_CODE_NOT_FOUND),
            },
            // The legacy keep-alive "connections" feature is not offered.
            CMD_HAS_CONNECTION if len >= 33 => self.err(ERR_CODE_NOT_FOUND),
            CMD_LOGOUT if len >= 33 => self.ok(),
            CMD_GET_CHANNEL if len >= 2 => {
                let idx = cmd[1] as usize;
                if idx < self.channels.len() {
                    let mut f = Vec::with_capacity(50);
                    f.push(RESP_CODE_CHANNEL_INFO);
                    f.push(idx as u8);
                    f.extend_from_slice(&self.channels[idx].name);
                    f.extend_from_slice(&self.channels[idx].secret[..16]);
                    self.write_frame(&f);
                } else {
                    self.err(ERR_CODE_NOT_FOUND);
                }
            }
            CMD_SET_CHANNEL if len >= 2 + 32 + 32 => self.err(ERR_CODE_UNSUPPORTED_CMD),
            CMD_SET_CHANNEL if len >= 2 + 32 + 16 => {
                let idx = cmd[1] as usize;
                if idx < self.channels.len() {
                    if cmd[2] == 0 {
                        self.channels[idx] = Channel::empty();
                    } else {
                        self.channels[idx].set(&cmd[2..34], &cmd[34..50]);
                    }
                    self.channels_dirty = true;
                    self.ok();
                } else {
                    self.err(ERR_CODE_NOT_FOUND);
                }
            }
            CMD_SIGN_START => {
                let mut f = Vec::with_capacity(6);
                f.push(RESP_CODE_SIGN_START);
                f.push(0);
                f.extend_from_slice(&(MAX_SIGN_DATA_LEN as u32).to_le_bytes());
                self.write_frame(&f);
                self.sign_data = Some(Vec::new());
            }
            CMD_SIGN_DATA if len > 1 => match self.sign_data.as_mut() {
                None => self.err(ERR_CODE_BAD_STATE),
                Some(d) if d.len() + len - 1 > MAX_SIGN_DATA_LEN => self.err(ERR_CODE_TABLE_FULL),
                Some(d) => {
                    d.extend_from_slice(&cmd[1..]);
                    self.ok();
                }
            },
            CMD_SIGN_FINISH => match self.sign_data.take() {
                Some(d) => {
                    let sig = self.ident.sign(&d);
                    let mut f = Vec::with_capacity(65);
                    f.push(RESP_CODE_SIGNATURE);
                    f.extend_from_slice(&sig);
                    self.write_frame(&f);
                }
                None => self.err(ERR_CODE_BAD_STATE),
            },
            CMD_SEND_TRACE_PATH if len > 10 && len - 10 < MAX_PACKET_PAYLOAD - 5 => {
                let path_len = len - 10;
                let flags = cmd[9];
                let path_sz = (flags & 0x03) as usize;
                if (path_len >> path_sz) > MAX_PATH_SIZE || path_len % (1 << path_sz) != 0 {
                    self.err(ERR_CODE_ILLEGAL_ARG);
                } else {
                    let tag = rd_u32(cmd, 1);
                    let auth = rd_u32(cmd, 5);
                    let pkt = Self::create_trace(tag, auth, flags);
                    let air = self.est_airtime(pkt.payload_len + path_len + 2);
                    if self.send_direct(pkt, &cmd[10..], path_len as u8, 0) {
                        let timeout = self.direct_timeout(air, (path_len >> path_sz) as u8);
                        self.sent(MSG_SEND_SENT_DIRECT, tag, timeout);
                    } else {
                        self.err(ERR_CODE_TABLE_FULL);
                    }
                }
            }
            CMD_SET_DEVICE_PIN if len >= 5 => {
                let pin = rd_u32(cmd, 1);
                if pin == 0 || (100_000..=999_999).contains(&pin) {
                    self.prefs.ble_pin = pin;
                    self.prefs_dirty = true;
                    self.ok();
                } else {
                    self.err(ERR_CODE_ILLEGAL_ARG);
                }
            }
            CMD_GET_CUSTOM_VARS => self.write_frame(&[RESP_CODE_CUSTOM_VARS]),
            CMD_SET_CUSTOM_VAR if len >= 4 => self.err(ERR_CODE_ILLEGAL_ARG),
            CMD_GET_ADVERT_PATH if len >= 34 => match self.advert_path_for(&cmd[2..34]) {
                Some((ts, path_len, path)) => {
                    let mut f = Vec::with_capacity(6 + MAX_PATH_SIZE);
                    f.push(RESP_CODE_ADVERT_PATH);
                    f.extend_from_slice(&ts.to_le_bytes());
                    f.push(path_len);
                    f.extend_from_slice(&path[..path_byte_len(path_len)]);
                    self.write_frame(&f);
                }
                None => self.err(ERR_CODE_NOT_FOUND),
            },
            CMD_GET_STATS if len >= 2 => {
                let mut f = Vec::with_capacity(32);
                f.push(RESP_CODE_STATS);
                f.push(cmd[1]);
                match cmd[1] {
                    0 => {
                        f.extend_from_slice(&self.stats.battery_mv.to_le_bytes());
                        f.extend_from_slice(&(now_ms / 1000).to_le_bytes());
                        f.extend_from_slice(&0u16.to_le_bytes());
                        f.push(self.outbound_len() as u8);
                        self.write_frame(&f);
                    }
                    1 => {
                        f.extend_from_slice(&self.stats.noise_floor.to_le_bytes());
                        f.push(self.stats.last_rssi.clamp(-128, 127) as i8 as u8);
                        f.push(self.stats.last_snr_q4 as u8);
                        f.extend_from_slice(&(self.stats.tx_air_ms / 1000).to_le_bytes());
                        f.extend_from_slice(&(self.stats.rx_air_ms / 1000).to_le_bytes());
                        self.write_frame(&f);
                    }
                    2 => {
                        for v in [
                            self.stats.n_recv,
                            self.stats.n_sent,
                            self.stats.n_sent_flood,
                            self.stats.n_sent_direct,
                            self.stats.n_recv_flood,
                            self.stats.n_recv_direct,
                            self.stats.n_recv_errors,
                        ] {
                            f.extend_from_slice(&v.to_le_bytes());
                        }
                        self.write_frame(&f);
                    }
                    _ => self.err(ERR_CODE_ILLEGAL_ARG),
                }
            }
            CMD_FACTORY_RESET if len >= 6 && &cmd[1..6] == b"reset" => {
                self.factory_reset_requested = true;
                self.ok();
            }
            CMD_SET_FLOOD_SCOPE_KEY if len >= 2 && cmd[1] == 0 => {
                if len >= 18 {
                    self.send_scope.copy_from_slice(&cmd[2..18]);
                } else {
                    self.send_scope = [0; 16];
                }
                self.send_unscoped = false;
                self.ok();
            }
            CMD_SET_FLOOD_SCOPE_KEY if len >= 2 && cmd[1] == 1 => {
                self.send_unscoped = true;
                self.ok();
            }
            CMD_SET_DEFAULT_FLOOD_SCOPE => {
                if len >= 1 + 31 + 16 {
                    let n = cmd[1..32].iter().position(|&b| b == 0).unwrap_or(31);
                    if n > 0 && n < 31 {
                        self.prefs.default_scope_name = [0; 31];
                        self.prefs.default_scope_name[..n].copy_from_slice(&cmd[1..1 + n]);
                        self.prefs.default_scope_key.copy_from_slice(&cmd[32..48]);
                        self.prefs_dirty = true;
                        self.ok();
                    } else {
                        self.err(ERR_CODE_ILLEGAL_ARG);
                    }
                } else {
                    self.prefs.default_scope_name = [0; 31];
                    self.prefs.default_scope_key = [0; 16];
                    self.prefs_dirty = true;
                    self.ok();
                }
            }
            CMD_GET_DEFAULT_FLOOD_SCOPE => {
                let mut f = Vec::with_capacity(48);
                f.push(RESP_CODE_DEFAULT_FLOOD_SCOPE);
                if self.prefs.default_scope_name[0] != 0 {
                    f.extend_from_slice(&self.prefs.default_scope_name);
                    f.extend_from_slice(&self.prefs.default_scope_key);
                }
                self.write_frame(&f);
            }
            CMD_SEND_CONTROL_DATA if len >= 2 && cmd[1] & 0x80 != 0 => {
                let mut pkt = Packet::new(TYPE_CONTROL);
                if pkt.set_payload(&cmd[1..]) && self.send_zero_hop(pkt, 0) {
                    self.ok();
                } else {
                    self.err(ERR_CODE_TABLE_FULL);
                }
            }
            CMD_SET_AUTOADD_CONFIG if len >= 2 => {
                self.prefs.autoadd_config = cmd[1];
                if len >= 3 {
                    self.prefs.autoadd_max_hops = cmd[2].min(64);
                }
                self.prefs_dirty = true;
                self.ok();
            }
            CMD_GET_AUTOADD_CONFIG => {
                let f = [RESP_CODE_AUTOADD_CONFIG, self.prefs.autoadd_config, self.prefs.autoadd_max_hops];
                self.write_frame(&f);
            }
            CMD_GET_ALLOWED_REPEAT_FREQ => {
                let mut f = Vec::with_capacity(25);
                f.push(RESP_ALLOWED_REPEAT_FREQ);
                for (lo, hi) in REPEAT_FREQ_RANGES {
                    f.extend_from_slice(&lo.to_le_bytes());
                    f.extend_from_slice(&hi.to_le_bytes());
                }
                self.write_frame(&f);
            }
            CMD_SEND_RAW_PACKET if len >= 4 => match Packet::parse(&cmd[2..]) {
                Some(pkt) => {
                    if self.send_raw_packet(pkt, cmd[1]) {
                        self.ok();
                    } else {
                        self.err(ERR_CODE_TABLE_FULL);
                    }
                }
                None => self.err(ERR_CODE_ILLEGAL_ARG),
            },
            _ => self.err(ERR_CODE_UNSUPPORTED_CMD),
        }
    }
}

/// USB serial framing for the companion protocol.
/// App → radio: `'<' len_lo len_hi frame`; radio → app: `'>' len_lo len_hi frame`.
pub struct UsbFramer {
    state: u8,
    len: usize,
    buf: Vec<u8>,
}

impl UsbFramer {
    pub const fn new() -> Self {
        Self { state: 0, len: 0, buf: Vec::new() }
    }

    pub fn reset(&mut self) {
        self.state = 0;
        self.len = 0;
        self.buf.clear();
    }

    /// True while a frame is partially received.
    pub fn in_frame(&self) -> bool {
        self.state != 0
    }

    /// Feed one byte; returns a complete frame when one finishes.
    pub fn push(&mut self, b: u8) -> Option<Vec<u8>> {
        match self.state {
            0 => {
                if b == b'<' {
                    self.state = 1;
                }
                None
            }
            1 => {
                self.len = b as usize;
                self.state = 2;
                None
            }
            2 => {
                self.len |= (b as usize) << 8;
                if self.len == 0 || self.len > MAX_FRAME_SIZE {
                    self.reset();
                } else {
                    self.buf.clear();
                    self.state = 3;
                }
                None
            }
            _ => {
                self.buf.push(b);
                if self.buf.len() >= self.len {
                    let f = core::mem::take(&mut self.buf);
                    self.reset();
                    Some(f)
                } else {
                    None
                }
            }
        }
    }

    pub fn encode(frame: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(frame.len() + 3);
        out.push(b'>');
        out.push(frame.len() as u8);
        out.push((frame.len() >> 8) as u8);
        out.extend_from_slice(frame);
        out
    }
}
