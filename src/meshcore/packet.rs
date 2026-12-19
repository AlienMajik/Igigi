//! MeshCore on-air packet format (v1).
//!
//! ```text
//! [header][transport_codes (4, optional)][path_len][path][payload]
//! ```
//! Reference: MeshCore `docs/packet_format.md`, `src/Packet.cpp`,
//! `src/Dispatcher.cpp::tryParsePacket`.

use crate::crypto::sha256::Sha256;

pub const MAX_PATH_SIZE: usize = 64;
pub const MAX_PACKET_PAYLOAD: usize = 184;
pub const MAX_TRANS_UNIT: usize = 255;
pub const MAX_HASH_SIZE: usize = 8;

pub const PH_ROUTE_MASK: u8 = 0x03;
pub const PH_TYPE_SHIFT: u8 = 2;
pub const PH_TYPE_MASK: u8 = 0x0F;
pub const PH_VER_SHIFT: u8 = 6;

pub const ROUTE_TRANSPORT_FLOOD: u8 = 0x00;
pub const ROUTE_FLOOD: u8 = 0x01;
pub const ROUTE_DIRECT: u8 = 0x02;
pub const ROUTE_TRANSPORT_DIRECT: u8 = 0x03;

pub const TYPE_REQ: u8 = 0x00;
pub const TYPE_RESPONSE: u8 = 0x01;
pub const TYPE_TXT_MSG: u8 = 0x02;
pub const TYPE_ACK: u8 = 0x03;
pub const TYPE_ADVERT: u8 = 0x04;
pub const TYPE_GRP_TXT: u8 = 0x05;
pub const TYPE_GRP_DATA: u8 = 0x06;
pub const TYPE_ANON_REQ: u8 = 0x07;
pub const TYPE_PATH: u8 = 0x08;
pub const TYPE_TRACE: u8 = 0x09;
pub const TYPE_MULTIPART: u8 = 0x0A;
pub const TYPE_CONTROL: u8 = 0x0B;
pub const TYPE_RAW_CUSTOM: u8 = 0x0F;

/// `path_len` value meaning "no known direct path" in contact records.
pub const OUT_PATH_UNKNOWN: u8 = 0xFF;

#[derive(Clone)]
pub struct Packet {
    pub header: u8,
    pub transport_codes: [u16; 2],
    /// Encoded: bits 0-5 hop count, bits 6-7 hash size minus one.
    pub path_len: u8,
    pub path: [u8; MAX_PATH_SIZE],
    pub payload: [u8; MAX_PACKET_PAYLOAD],
    pub payload_len: usize,
    /// SNR of reception in quarter-dB (0 for locally created packets).
    pub snr_q4: i8,
    /// Set when the packet was addressed to this node (never forward it).
    pub do_not_retransmit: bool,
}

impl Packet {
    pub fn new(payload_type: u8) -> Self {
        Self {
            header: (payload_type & PH_TYPE_MASK) << PH_TYPE_SHIFT,
            transport_codes: [0; 2],
            path_len: 0,
            path: [0; MAX_PATH_SIZE],
            payload: [0; MAX_PACKET_PAYLOAD],
            payload_len: 0,
            snr_q4: 0,
            do_not_retransmit: false,
        }
    }

    pub fn route_type(&self) -> u8 {
        self.header & PH_ROUTE_MASK
    }
    pub fn set_route_type(&mut self, route: u8) {
        self.header = (self.header & !PH_ROUTE_MASK) | (route & PH_ROUTE_MASK);
    }
    pub fn is_route_flood(&self) -> bool {
        matches!(self.route_type(), ROUTE_FLOOD | ROUTE_TRANSPORT_FLOOD)
    }
    pub fn is_route_direct(&self) -> bool {
        matches!(self.route_type(), ROUTE_DIRECT | ROUTE_TRANSPORT_DIRECT)
    }
    pub fn has_transport_codes(&self) -> bool {
        matches!(self.route_type(), ROUTE_TRANSPORT_FLOOD | ROUTE_TRANSPORT_DIRECT)
    }
    pub fn payload_type(&self) -> u8 {
        (self.header >> PH_TYPE_SHIFT) & PH_TYPE_MASK
    }
    pub fn payload_ver(&self) -> u8 {
        self.header >> PH_VER_SHIFT
    }
    pub fn path_hash_size(&self) -> usize {
        ((self.path_len >> 6) as usize) + 1
    }
    pub fn path_hash_count(&self) -> usize {
        (self.path_len & 63) as usize
    }
    pub fn path_byte_len(&self) -> usize {
        self.path_hash_count() * self.path_hash_size()
    }
    pub fn set_path_hash_count(&mut self, n: usize) {
        self.path_len = (self.path_len & !63) | ((n as u8) & 63);
    }
    pub fn set_path_hash_size_and_count(&mut self, size: usize, n: usize) {
        self.path_len = (((size as u8).wrapping_sub(1) & 3) << 6) | ((n as u8) & 63);
    }
    pub fn payload(&self) -> &[u8] {
        &self.payload[..self.payload_len]
    }
    pub fn path(&self) -> &[u8] {
        &self.path[..self.path_byte_len()]
    }

    pub fn set_payload(&mut self, data: &[u8]) -> bool {
        if data.len() > MAX_PACKET_PAYLOAD {
            return false;
        }
        self.payload[..data.len()].copy_from_slice(data);
        self.payload_len = data.len();
        true
    }

    /// Copy an encoded path (as stored in contact records). Returns false on
    /// an invalid encoding.
    pub fn set_path(&mut self, path: &[u8], path_len: u8) -> bool {
        if !is_valid_path_len(path_len) {
            return false;
        }
        let n = path_byte_len(path_len);
        if path.len() < n {
            return false;
        }
        self.path[..n].copy_from_slice(&path[..n]);
        self.path_len = path_len;
        true
    }

    pub fn raw_len(&self) -> usize {
        2 + self.path_byte_len() + self.payload_len + if self.has_transport_codes() { 4 } else { 0 }
    }

    /// Hash of payload type + payload (and path_len for TRACE): the packet's
    /// identity for duplicate suppression. Independent of route and path.
    pub fn packet_hash(&self) -> [u8; MAX_HASH_SIZE] {
        let mut sha = Sha256::new();
        let t = self.payload_type();
        sha.update(&[t]);
        if t == TYPE_TRACE {
            // Upstream hashes its uint16_t path_len field here.
            sha.update(&(self.path_len as u16).to_le_bytes());
        }
        sha.update(self.payload());
        let digest = sha.finalize();
        let mut out = [0u8; MAX_HASH_SIZE];
        out.copy_from_slice(&digest[..MAX_HASH_SIZE]);
        out
    }

    /// Serialise to wire format. Returns the number of bytes written, or 0
    /// if it does not fit one LoRa frame.
    pub fn write_to(&self, dest: &mut [u8]) -> usize {
        let total = self.raw_len();
        if total > MAX_TRANS_UNIT || dest.len() < total {
            return 0;
        }
        let mut i = 0;
        dest[i] = self.header;
        i += 1;
        if self.has_transport_codes() {
            dest[i..i + 2].copy_from_slice(&self.transport_codes[0].to_le_bytes());
            dest[i + 2..i + 4].copy_from_slice(&self.transport_codes[1].to_le_bytes());
            i += 4;
        }
        dest[i] = self.path_len;
        i += 1;
        let pl = self.path_byte_len();
        dest[i..i + pl].copy_from_slice(&self.path[..pl]);
        i += pl;
        dest[i..i + self.payload_len].copy_from_slice(self.payload());
        i + self.payload_len
    }

    /// Parse a received LoRa frame.
    pub fn parse(raw: &[u8]) -> Option<Self> {
        if raw.len() < 2 {
            return None;
        }
        let mut pkt = Packet::new(0);
        let mut i = 0;
        pkt.header = raw[i];
        i += 1;
        if pkt.payload_ver() > 0 {
            return None;
        }
        if pkt.has_transport_codes() {
            if raw.len() < i + 5 {
                return None;
            }
            pkt.transport_codes[0] = u16::from_le_bytes([raw[i], raw[i + 1]]);
            pkt.transport_codes[1] = u16::from_le_bytes([raw[i + 2], raw[i + 3]]);
            i += 4;
        }
        pkt.path_len = raw[i];
        i += 1;
        if (pkt.path_len >> 6) == 3 {
            return None;
        }
        let pl = pkt.path_byte_len();
        if pl > MAX_PATH_SIZE || i + pl > raw.len() {
            return None;
        }
        pkt.path[..pl].copy_from_slice(&raw[i..i + pl]);
        i += pl;
        let payload_len = raw.len() - i;
        if payload_len > MAX_PACKET_PAYLOAD {
            return None;
        }
        pkt.payload[..payload_len].copy_from_slice(&raw[i..]);
        pkt.payload_len = payload_len;
        Some(pkt)
    }
}

pub fn path_byte_len(path_len: u8) -> usize {
    ((path_len & 63) as usize) * (((path_len >> 6) as usize) + 1)
}

pub fn is_valid_path_len(path_len: u8) -> bool {
    (path_len >> 6) != 3 && path_byte_len(path_len) <= MAX_PATH_SIZE
}

/// LoRa time-on-air in milliseconds (Semtech AN1200.13 formula, explicit
/// header, CRC on) for the given modem settings.
pub fn airtime_ms(len: usize, sf: u8, bw_hz: u32, cr: u8, preamble: u16) -> u32 {
    if bw_hz == 0 || !(5..=12).contains(&sf) {
        return 0;
    }
    let sf_i = sf as i64;
    // Symbol time in microseconds.
    let t_sym_us = ((1u64 << sf) * 1_000_000) / bw_hz as u64;
    let de = if t_sym_us >= 16_000 { 1 } else { 0 };
    let cr_n = (cr.clamp(5, 8) - 4) as i64;
    let num = 8 * len as i64 - 4 * sf_i + 28 + 16;
    let den = 4 * (sf_i - 2 * de);
    let n_payload = 8 + if num > 0 { ((num + den - 1) / den) * (cr_n + 4) } else { 0 };
    // (preamble + 4.25 + payload symbols) * t_sym
    let total_us = (preamble as u64 * 4 + 17) * t_sym_us / 4 + n_payload as u64 * t_sym_us;
    (total_us / 1000) as u32
}
