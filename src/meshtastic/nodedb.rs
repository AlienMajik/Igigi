//! Node database: every node this radio has decoded a packet from, with
//! what it last told us about itself. Mirrors what stock firmware keeps in
//! `NodeDB` so an app gets a full node list (names, hops, signal, position,
//! battery, last heard) the moment it connects, and so the list survives a
//! reboot.

extern crate alloc;
use alloc::vec::Vec;

use super::pb::{self, W};

/// As stock firmware keeps on boards with extra memory.
pub const MAX_NODES: usize = 250;
pub const HOPS_UNKNOWN: u8 = 0xFF;
const MAX_USER: usize = 160;
const MAX_POSITION: usize = 96;
const MAX_METRICS: usize = 64;
const BLOB_MAGIC: [u8; 3] = [b'N', b'D', 2];

#[derive(Clone, Debug, Default)]
pub struct Node {
    pub num: u32,
    /// Unix time the node was last heard, 0 when not known.
    pub last_heard: u32,
    /// Uptime (ms) when heard since this boot; lets `last_heard` be filled
    /// in once the clock is set.
    pub heard_ms: Option<u32>,
    pub snr: f32,
    pub rssi: i16,
    pub hops_away: u8,
    pub channel: u8,
    pub via_mqtt: bool,
    pub favorite: bool,
    pub ignored: bool,
    pub muted: bool,
    /// The user compared this node's key in person.
    pub verified: bool,
    /// `User` protobuf exactly as the node announced it.
    pub user: Vec<u8>,
    /// `Position` protobuf as last received.
    pub position: Vec<u8>,
    /// `DeviceMetrics` protobuf as last received.
    pub metrics: Vec<u8>,
    seq: u32,
}

impl Node {
    pub fn has_user(&self) -> bool {
        !self.user.is_empty()
    }

    pub fn long_name(&self) -> &str {
        pb::find_bytes(&self.user, 2)
            .and_then(|b| core::str::from_utf8(b).ok())
            .unwrap_or("")
    }

    pub fn short_name(&self) -> &str {
        pb::find_bytes(&self.user, 3)
            .and_then(|b| core::str::from_utf8(b).ok())
            .unwrap_or("")
    }

    /// Curve25519 public key from the node's User record, if it has one.
    pub fn public_key(&self) -> Option<[u8; 32]> {
        let k = pb::find_bytes(&self.user, 8)?;
        if k.len() != 32 || k.iter().all(|&b| b == 0) {
            return None;
        }
        let mut out = [0u8; 32];
        out.copy_from_slice(k);
        Some(out)
    }
}

#[derive(Default)]
pub struct NodeDb {
    pub nodes: Vec<Node>,
    seq: u32,
    /// Something changed since the last save.
    pub dirty: bool,
    /// A node or a name was added since the last save (worth saving soon).
    pub dirty_new: bool,
}

impl NodeDb {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn get(&self, num: u32) -> Option<&Node> {
        self.nodes.iter().find(|n| n.num == num)
    }

    pub fn get_mut(&mut self, num: u32) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|n| n.num == num)
    }

    fn next_seq(&mut self) -> u32 {
        self.seq = self.seq.wrapping_add(1);
        self.seq
    }

    /// Find or create the entry for `num`, evicting the least valuable
    /// entry when full (nameless before named, stalest first, never a
    /// favourite, an ignored or a verified node).
    pub fn entry(&mut self, num: u32) -> &mut Node {
        if let Some(i) = self.nodes.iter().position(|n| n.num == num) {
            return &mut self.nodes[i];
        }
        let seq = self.next_seq();
        let fresh = Node { num, hops_away: HOPS_UNKNOWN, seq, ..Default::default() };
        self.dirty = true;
        self.dirty_new = true;
        if self.nodes.len() >= MAX_NODES {
            let victim = self
                .nodes
                .iter()
                .enumerate()
                .filter(|(_, n)| !n.favorite && !n.ignored && !n.verified)
                .min_by_key(|(_, n)| (n.has_user(), n.seq))
                .map(|(i, _)| i)
                .unwrap_or(0);
            self.nodes[victim] = fresh;
            return &mut self.nodes[victim];
        }
        self.nodes.push(fresh);
        self.nodes.last_mut().unwrap()
    }

    /// Record that a packet from `num` was just decoded.
    #[allow(clippy::too_many_arguments)]
    pub fn heard(
        &mut self,
        num: u32,
        now_ms: u32,
        epoch: u32,
        snr: f32,
        rssi: i16,
        hops: Option<u8>,
        channel: u8,
        via_mqtt: bool,
    ) {
        let seq = self.next_seq();
        let n = self.entry(num);
        n.seq = seq;
        n.heard_ms = Some(now_ms);
        if epoch != 0 {
            n.last_heard = epoch;
        }
        if snr != 0.0 {
            n.snr = snr;
        }
        n.rssi = rssi;
        if let Some(h) = hops {
            n.hops_away = h;
        }
        n.channel = channel;
        n.via_mqtt = via_mqtt;
        self.dirty = true;
    }

    pub fn set_user(&mut self, num: u32, user: &[u8]) {
        if user.is_empty() || user.len() > MAX_USER {
            return;
        }
        let n = self.entry(num);
        if n.user != user {
            n.user = user.to_vec();
            self.dirty = true;
            self.dirty_new = true;
        }
    }

    /// A node telling us about itself over the air, where anyone can use
    /// its number. Once its key is known, only a record with the same key
    /// is believed (as stock does); otherwise a stranger could put their
    /// own key in its place and read the messages meant for it. Removing
    /// the node in the app makes room for a new key.
    pub fn learn_user(&mut self, num: u32, user: &[u8]) -> bool {
        if let Some(known) = self.get(num).and_then(|n| n.public_key()) {
            if pb::find_bytes(user, 8) != Some(&known[..]) {
                return false;
            }
        }
        self.set_user(num, user);
        true
    }

    pub fn set_position(&mut self, num: u32, position: &[u8]) {
        if position.len() > MAX_POSITION {
            return;
        }
        // A reply with no coordinates must not wipe a known position.
        if pb::find_num(position, 1).is_none() && pb::find_num(position, 2).is_none() {
            return;
        }
        let n = self.entry(num);
        n.position = position.to_vec();
        self.dirty = true;
    }

    pub fn set_metrics(&mut self, num: u32, metrics: &[u8]) {
        if metrics.is_empty() || metrics.len() > MAX_METRICS {
            return;
        }
        let n = self.entry(num);
        n.metrics = metrics.to_vec();
        self.dirty = true;
    }

    pub fn remove(&mut self, num: u32) {
        let before = self.nodes.len();
        self.nodes.retain(|n| n.num != num);
        if self.nodes.len() != before {
            self.dirty = true;
            self.dirty_new = true;
        }
    }

    pub fn clear(&mut self) {
        self.nodes.clear();
        self.dirty = true;
        self.dirty_new = true;
    }

    /// `NodeInfo` protobuf for the app's node list.
    pub fn encode_node_info(node: &Node, last_heard: u32) -> W {
        let mut w = W::new();
        w.varint(1, node.num as u64);
        if node.has_user() {
            w.bytes(2, &node.user);
        }
        if !node.position.is_empty() {
            w.bytes(3, &node.position);
        }
        w.float(4, node.snr);
        w.fixed32(5, last_heard);
        if !node.metrics.is_empty() {
            w.bytes(6, &node.metrics);
        }
        w.varint_nz(7, node.channel as u64);
        w.boolean(8, node.via_mqtt);
        if node.hops_away != HOPS_UNKNOWN {
            // Explicit presence: zero hops (a direct neighbour) is meaningful.
            w.varint(9, node.hops_away as u64);
        }
        w.boolean(10, node.favorite);
        w.boolean(11, node.ignored).boolean(12, node.verified).boolean(13, node.muted);
        w
    }

    /// Compact form for flash. `last_heard` resolves each node's time (the
    /// caller knows the clock).
    pub fn to_blob(&self, last_heard: impl Fn(&Node) -> u32) -> Vec<u8> {
        let mut out = Vec::with_capacity(3 + self.nodes.len() * 120);
        out.extend_from_slice(&BLOB_MAGIC);
        // Oldest first, so load order reproduces the eviction order.
        let mut order: Vec<&Node> = self.nodes.iter().collect();
        order.sort_by_key(|n| n.seq);
        for n in order {
            out.extend_from_slice(&n.num.to_le_bytes());
            out.extend_from_slice(&last_heard(n).to_le_bytes());
            let snr_q4 = (n.snr * 4.0).clamp(-128.0, 127.0) as i8;
            out.push(snr_q4 as u8);
            out.extend_from_slice(&n.rssi.to_le_bytes());
            out.push(n.hops_away);
            out.push(n.channel);
            out.push(n.via_mqtt as u8 | (n.favorite as u8) << 1 | (n.ignored as u8) << 2 | (n.muted as u8) << 3 | (n.verified as u8) << 4);
            out.push(n.user.len() as u8);
            out.push(n.position.len() as u8);
            out.push(n.metrics.len() as u8);
            out.extend_from_slice(&n.user);
            out.extend_from_slice(&n.position);
            out.extend_from_slice(&n.metrics);
        }
        out
    }

    pub fn from_blob(blob: &[u8]) -> Self {
        let mut db = Self::new();
        if blob.len() < 3 || blob[..3] != BLOB_MAGIC {
            return db;
        }
        let mut p = 3;
        while p + 17 <= blob.len() && db.nodes.len() < MAX_NODES {
            let h = &blob[p..p + 17];
            let (ul, pl, ml) = (h[14] as usize, h[15] as usize, h[16] as usize);
            let end = p + 17 + ul + pl + ml;
            if end > blob.len() {
                break;
            }
            let body = &blob[p + 17..end];
            let seq = db.next_seq();
            db.nodes.push(Node {
                num: u32::from_le_bytes([h[0], h[1], h[2], h[3]]),
                last_heard: u32::from_le_bytes([h[4], h[5], h[6], h[7]]),
                heard_ms: None,
                snr: (h[8] as i8) as f32 / 4.0,
                rssi: i16::from_le_bytes([h[9], h[10]]),
                hops_away: h[11],
                channel: h[12],
                via_mqtt: h[13] & 1 != 0,
                favorite: h[13] & 2 != 0,
                ignored: h[13] & 4 != 0,
                muted: h[13] & 8 != 0,
                verified: h[13] & 16 != 0,
                user: body[..ul].to_vec(),
                position: body[ul..ul + pl].to_vec(),
                metrics: body[ul + pl..].to_vec(),
                seq,
            });
            p = end;
        }
        db
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(name: &str) -> Vec<u8> {
        let mut w = W::new();
        w.bytes(1, b"!00000001").bytes(2, name.as_bytes()).bytes(3, b"AB");
        w.0
    }

    #[test]
    fn every_heard_node_is_listed_even_without_a_name() {
        let mut db = NodeDb::new();
        db.heard(7, 1000, 0, -3.5, -90, Some(2), 0, false);
        assert_eq!(db.len(), 1);
        let n = db.get(7).unwrap();
        assert!(!n.has_user());
        assert_eq!(n.hops_away, 2);
        assert_eq!(n.heard_ms, Some(1000));
        // Unknown hop count on a later packet keeps the known value.
        db.heard(7, 2000, 1_800_000_000, -1.0, -80, None, 0, false);
        let n = db.get(7).unwrap();
        assert_eq!(n.hops_away, 2);
        assert_eq!(n.last_heard, 1_800_000_000);
    }

    #[test]
    fn blob_round_trip_keeps_everything() {
        let mut db = NodeDb::new();
        db.heard(1, 10, 1_800_000_000, 5.25, -70, Some(0), 1, true);
        db.set_user(1, &user("Alpha"));
        db.set_position(1, &[0x0D, 1, 2, 3, 4, 0x15, 5, 6, 7, 8]);
        db.set_metrics(1, &[0x08, 0x64]);
        db.heard(2, 20, 0, -12.0, -120, None, 0, false);
        db.get_mut(2).unwrap().favorite = true;
        let blob = db.to_blob(|n| n.last_heard);
        let back = NodeDb::from_blob(&blob);
        assert_eq!(back.len(), 2);
        let a = back.get(1).unwrap();
        assert_eq!(a.long_name(), "Alpha");
        assert_eq!(a.short_name(), "AB");
        assert_eq!(a.snr, 5.25);
        assert_eq!(a.rssi, -70);
        assert_eq!(a.hops_away, 0);
        assert_eq!(a.channel, 1);
        assert!(a.via_mqtt);
        assert_eq!(a.position.len(), 10);
        assert_eq!(a.metrics, [0x08, 0x64]);
        assert_eq!(a.last_heard, 1_800_000_000);
        assert_eq!(a.heard_ms, None);
        let b = back.get(2).unwrap();
        assert_eq!(b.hops_away, HOPS_UNKNOWN);
        assert!(b.favorite);
        // Garbage and truncation never panic.
        assert_eq!(NodeDb::from_blob(&[1, 2, 3, 4]).len(), 0);
        for cut in 0..blob.len() {
            let _ = NodeDb::from_blob(&blob[..cut]);
        }
    }

    #[test]
    fn full_database_evicts_nameless_then_stalest_never_favourites() {
        let mut db = NodeDb::new();
        for n in 1..=MAX_NODES as u32 {
            db.heard(n, n, 0, 1.0, -90, None, 0, false);
            if n != 5 {
                db.set_user(n, &user("x"));
            }
        }
        db.get_mut(1).unwrap().favorite = true;
        db.heard(1000, 0, 0, 1.0, -90, None, 0, false);
        assert_eq!(db.len(), MAX_NODES);
        assert!(db.get(5).is_none(), "the nameless node goes first");
        db.set_user(1000, &user("new"));
        db.heard(1001, 0, 0, 1.0, -90, None, 0, false);
        assert!(db.get(1).is_some(), "favourite is kept");
        assert!(db.get(2).is_none(), "then the stalest named node");
    }

    #[test]
    fn node_info_encoding_matches_mesh_proto_fields() {
        let mut db = NodeDb::new();
        db.heard(0x1234, 5, 0, 6.0, -80, Some(0), 0, false);
        db.set_user(0x1234, &user("Zero"));
        let w = NodeDb::encode_node_info(db.get(0x1234).unwrap(), 1_800_000_123);
        assert_eq!(pb::find_num(&w.0, 1), Some(0x1234));
        assert_eq!(pb::find_num(&w.0, 5), Some(1_800_000_123));
        assert_eq!(pb::find_num(&w.0, 9), Some(0), "zero hops is sent explicitly");
        assert_eq!(pb::find_bytes(&w.0, 2).map(|u| u.len()), Some(user("Zero").len()));
        assert_eq!(pb::find_num(&w.0, 4), Some(6.0f32.to_bits() as u64));
    }
}
