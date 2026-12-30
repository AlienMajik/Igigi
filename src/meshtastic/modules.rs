//! The Meshtastic modules this board can run: range test, neighbour info,
//! store & forward, status message, mesh beacon, detection sensor, remote
//! hardware, external notification and traffic management. Settings come
//! from `settings::Settings::modules`; rules and defaults follow stock
//! firmware 2.8.

extern crate alloc;
use alloc::vec::Vec as AVec;
use heapless::Vec;

use super::pb::{self, Val, R, W};
use super::settings::module;
use super::{encode_fromradio_packet, hops_away, ms_since, DataPayload, MeshPacket, MeshtasticHandler, PacketPayload, PortNum};

const BROADCAST: u32 = 0xFFFF_FFFF;
const HOUR: u32 = 60 * 60 * 1000;
/// Channel use (percent) above which routine traffic holds off.
const POLITE: f32 = 25.0;

pub const PORT_DETECTION_SENSOR: u32 = 10;
pub const PORT_REMOTE_HARDWARE: u32 = 2;
const PORT_NODE_STATUS: u32 = 36;
const PORT_MESH_BEACON: u32 = 37;
const PORT_STORE_FORWARD: u32 = 65;
const PORT_RANGE_TEST: u32 = 66;
const PORT_NEIGHBOR_INFO: u32 = 71;

/// Header pins with nothing of the board's own on them. Modules may only
/// touch these: anything else is the radio, screen, flash, USB or battery.
pub const FREE_PINS: [u8; 13] = [4, 6, 15, 16, 33, 34, 38, 39, 40, 41, 42, 47, 48];

pub fn pin_free(pin: u32) -> bool {
    FREE_PINS.iter().any(|&p| p as u32 == pin)
}

pub trait Gpio {
    fn input(&mut self, pin: u8, pullup: bool);
    fn output(&mut self, pin: u8, high: bool);
    fn read(&mut self, pin: u8) -> bool;
}

/// Something a module wants sent.
pub enum Out {
    /// A LoRa frame, after this many milliseconds.
    Air(Vec<u8, 256>, u32),
    /// A FromRadio message for the attached app only.
    App(Vec<u8, { super::MAX_MESSAGE_SIZE }>),
}

fn reached(now: u32, at: u32) -> bool {
    (now.wrapping_sub(at) as i32) >= 0
}

struct Neighbor {
    id: u32,
    snr: f32,
    at: u32,
}

struct Stored {
    time: u32,
    from: u32,
    to: u32,
    id: u32,
    channel: u8,
    reply_id: u32,
    emoji: u32,
    text: AVec<u8>,
}

struct Replay {
    to: u32,
    channel: u8,
    after: u32,
    /// Next stored message to look at, by running number.
    next: u32,
    left: u32,
}

#[derive(Default)]
struct Pulse {
    until: Option<u32>,
    toggle_at: u32,
    level: bool,
    pins: [u32; 3],
}

#[derive(Default)]
struct Sender {
    node: u32,
    window_at: u32,
    count: u32,
    unknown_at: u32,
    unknown: u32,
    position: (i32, i32),
    position_at: Option<u32>,
}

#[derive(Default)]
pub struct Modules {
    started: bool,
    /// When the running range test began.
    range_since: Option<u32>,
    range_over: bool,
    range_next: u32,
    range_seq: u32,
    neighbors: AVec<Neighbor>,
    neighbor_next: u32,
    neighbor_reply: Option<u32>,
    status_next: u32,
    beacon_next: u32,
    /// Oldest first; `first` is the running number of `stored[0]`.
    stored: alloc::collections::VecDeque<Stored>,
    first: u32,
    /// Where each requester left off.
    last_request: AVec<(u32, u32)>,
    replay: Option<Replay>,
    replay_next: u32,
    heartbeat_next: u32,
    requests: u32,
    requests_history: u32,
    sensor_pin: Option<u8>,
    sensor_was: bool,
    sensor_sent: Option<u32>,
    sensor_next: u32,
    watch: u64,
    watched: Option<u64>,
    watch_next: u32,
    pulse: Pulse,
    senders: AVec<Sender>,
}

const DEFAULT_RECORDS: u32 = 500;
const MAX_RECORDS: u32 = 3000;
const RETURN_MAX: u32 = 25;
const RETURN_WINDOW_MIN: u32 = 240;
/// Spacing of replayed messages.
const REPLAY_MS: u32 = 5_000;

fn or(v: u32, default: u32) -> u32 {
    if v == 0 { default } else { v }
}

impl Modules {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn stored_messages(&self) -> usize {
        self.stored.len()
    }

    fn data(port: u32, payload: &[u8], request_id: u32, bitfield: u32) -> W {
        let mut d = W::new();
        d.varint(1, port as u64).bytes(2, payload).fixed32(6, request_id).varint(9, bitfield as u64);
        d
    }

    fn air(mt: &mut MeshtasticHandler, to: u32, port: u32, payload: &[u8], request_id: u32, ch: u8, hops: Option<u8>, delay: u32) -> Option<Out> {
        let bf = mt.settings.bitfield(false);
        let d = Self::data(port, payload, request_id, bf);
        let hops = hops.unwrap_or(mt.settings.hop_limit);
        mt.create_packet_raw(to, 0, ch, hops, false, &d.0).map(|f| Out::Air(f, delay))
    }

    fn app(mt: &mut MeshtasticHandler, port: u32, payload: &[u8]) -> Option<Out> {
        let pkt = MeshPacket {
            from: mt.node_id,
            to: BROADCAST,
            id: mt.next_packet_id(),
            hop_limit: 0,
            rx_time: mt.epoch_now(),
            payload: PacketPayload::Decoded(DataPayload {
                port: PortNum::from(port),
                port_num: port,
                payload: Vec::from_slice(payload).ok()?,
                ..Default::default()
            }),
            ..Default::default()
        };
        encode_fromradio_packet(&pkt).map(Out::App)
    }

    // ------------------------------------------------------------------
    // Received packets
    // ------------------------------------------------------------------

    /// A decoded packet from another node.
    pub fn on_packet(&mut self, mt: &mut MeshtasticHandler, pkt: &MeshPacket, now: u32, gpio: &mut dyn Gpio) -> AVec<Out> {
        let mut out = AVec::new();
        let PacketPayload::Decoded(ref d) = pkt.payload else { return out };
        if pkt.from == mt.node_id || pkt.from == 0 {
            return out;
        }
        if hops_away(pkt) == Some(0) && !pkt.via_mqtt {
            self.note_neighbor(pkt.from, pkt.rx_snr, now);
        }
        let to_us = pkt.to == mt.node_id;
        match d.port_num {
            1 => {
                self.alert(mt, pkt, d, now, gpio);
                if mt.settings.module_on(module::STORE_FORWARD, 1) && self.sf_server(mt) {
                    if to_us && d.payload.starts_with(b"SF") && d.payload.get(2).map_or(true, |&b| b == 0) {
                        out.extend(self.sf_history(mt, pkt, 0, now));
                    } else {
                        self.sf_store(mt, pkt, d);
                    }
                }
            }
            PORT_NEIGHBOR_INFO
                if to_us
                    && d.want_response
                    && mt.settings.module_on(module::NEIGHBOR_INFO, 1)
                    && self.neighbor_reply.map_or(true, |t| ms_since(now, t) > 180_000) =>
            {
                self.neighbor_reply = Some(now);
                let body = self.neighbor_body(mt, now);
                out.extend(Self::air(mt, pkt.from, PORT_NEIGHBOR_INFO, &body.0, pkt.id, pkt.channel, None, 500));
            }
            PORT_STORE_FORWARD if to_us => out.extend(self.sf_request(mt, pkt, &d.payload, now)),
            PORT_REMOTE_HARDWARE => out.extend(self.remote_hardware(mt, pkt, &d.payload, now, gpio)),
            _ => {}
        }
        out
    }

    fn note_neighbor(&mut self, id: u32, snr: f32, now: u32) {
        if let Some(n) = self.neighbors.iter_mut().find(|n| n.id == id) {
            n.snr = snr;
            n.at = now;
            return;
        }
        // Stock reports at most ten; keep the most recently heard.
        if self.neighbors.len() >= 10 {
            if let Some(i) = (0..self.neighbors.len()).max_by_key(|&i| ms_since(now, self.neighbors[i].at)) {
                self.neighbors.remove(i);
            }
        }
        self.neighbors.push(Neighbor { id, snr, at: now });
    }

    fn neighbor_interval(mt: &MeshtasticHandler) -> u32 {
        or(mt.settings.module(module::NEIGHBOR_INFO, 2), 6 * 3600).clamp(4 * 3600, 24 * 3600)
    }

    fn neighbor_body(&mut self, mt: &MeshtasticHandler, now: u32) -> W {
        let every = Self::neighbor_interval(mt);
        self.neighbors.retain(|n| ms_since(now, n.at) / 1000 <= every * 2);
        let mut b = W::new();
        b.varint(1, mt.node_id as u64).varint(3, every as u64);
        for n in &self.neighbors {
            let mut e = W::new();
            e.varint(1, n.id as u64).float(2, n.snr);
            b.msg(4, &e);
        }
        b
    }

    // ------------------------------------------------------------------
    // Store & forward server
    // ------------------------------------------------------------------

    fn sf_server(&self, mt: &MeshtasticHandler) -> bool {
        mt.settings.module_on(module::STORE_FORWARD, 6) || mt.settings.is_router()
    }

    fn sf_records(mt: &MeshtasticHandler) -> u32 {
        or(mt.settings.module(module::STORE_FORWARD, 3), DEFAULT_RECORDS).min(MAX_RECORDS)
    }

    fn sf_store(&mut self, mt: &MeshtasticHandler, pkt: &MeshPacket, d: &DataPayload) {
        while self.stored.len() as u32 >= Self::sf_records(mt) {
            self.stored.pop_front();
            self.first = self.first.wrapping_add(1);
        }
        self.stored.push_back(Stored {
            time: mt.epoch_now(),
            from: pkt.from,
            to: pkt.to,
            id: pkt.id,
            channel: pkt.channel,
            reply_id: d.reply_id,
            emoji: d.emoji,
            text: d.payload.to_vec(),
        });
    }

    fn sf_wanted(m: &Stored, to: u32, channel: u8, after: u32) -> bool {
        m.from != to && m.time >= after && (m.to == to || (m.to == BROADCAST && m.channel == channel))
    }

    fn sf_text(mt: &mut MeshtasticHandler, to: u32, ch: u8, text: &str) -> Option<Out> {
        Self::air(mt, to, 1, text.as_bytes(), 0, ch, None, 500)
    }

    fn sf_history(&mut self, mt: &mut MeshtasticHandler, pkt: &MeshPacket, minutes: u32, now: u32) -> Option<Out> {
        self.requests_history += 1;
        if mt.settings.is_default_channel(pkt.channel as usize) && !pkt.pki_encrypted {
            return Self::sf_text(mt, pkt.from, pkt.channel, "S&F not permitted on the public channel.");
        }
        if self.replay.is_some() {
            return Self::sf_text(mt, pkt.from, pkt.channel, "S&F - Busy. Try again shortly.");
        }
        let limit = or(mt.settings.module(module::STORE_FORWARD, 4), RETURN_MAX);
        let window = or(minutes, or(mt.settings.module(module::STORE_FORWARD, 5), RETURN_WINDOW_MIN));
        let after = mt.epoch_now().saturating_sub(window.saturating_mul(60));
        // A public-key request proves no channel: replay what the node was
        // last heard on, unless that is the public one.
        let channel = if pkt.pki_encrypted {
            match mt.db.get(pkt.from) {
                Some(n) if n.has_user() && !mt.settings.is_default_channel(n.channel as usize) => n.channel,
                _ => 0xFF,
            }
        } else {
            pkt.channel
        };
        let from_no = self.last_request.iter().find(|r| r.0 == pkt.from).map_or(self.first, |r| r.1);
        let from_no = if (from_no.wrapping_sub(self.first) as i32) < 0 { self.first } else { from_no };
        let skip = from_no.wrapping_sub(self.first) as usize;
        let count = self
            .stored
            .iter()
            .skip(skip)
            .filter(|m| Self::sf_wanted(m, pkt.from, channel, after))
            .count() as u32;
        let count = count.min(limit);
        if count > 0 {
            self.replay = Some(Replay { to: pkt.from, channel, after, next: from_no, left: count });
            self.replay_next = now.wrapping_add(REPLAY_MS);
        }
        let mut h = W::new();
        h.varint_nz(1, count as u64)
            .varint(2, window as u64 * 60_000)
            .varint_nz(3, from_no.wrapping_sub(self.first) as u64);
        let mut sf = W::new();
        sf.varint(1, 6).msg(3, &h);
        Self::air(mt, pkt.from, PORT_STORE_FORWARD, &sf.0, 0, pkt.channel, None, 500)
    }

    fn sf_request(&mut self, mt: &mut MeshtasticHandler, pkt: &MeshPacket, body: &[u8], now: u32) -> Option<Out> {
        if !mt.settings.module_on(module::STORE_FORWARD, 1) || !self.sf_server(mt) {
            return None;
        }
        self.requests += 1;
        let mut sf = W::new();
        match pb::find_num(body, 1).unwrap_or(0) {
            // CLIENT_ERROR, CLIENT_ABORT
            64 | 106 => {
                if self.replay.as_ref().map_or(false, |r| r.to == pkt.from) {
                    self.replay = None;
                }
                return None;
            }
            65 => {
                let minutes = pb::find_bytes(body, 3).and_then(|h| pb::find_num(h, 2)).unwrap_or(0) as u32;
                return self.sf_history(mt, pkt, minutes, now);
            }
            66 if self.replay.is_some() => {
                sf.varint(1, 5); // busy
            }
            66 => {
                let mut s = W::new();
                s.varint(1, Self::sf_records(mt) as u64)
                    .varint_nz(2, self.stored.len() as u64)
                    .varint(3, Self::sf_records(mt) as u64)
                    .varint(4, now as u64 / 1000)
                    .varint(5, self.requests as u64)
                    .varint_nz(6, self.requests_history as u64)
                    .boolean(7, mt.settings.module_on(module::STORE_FORWARD, 2))
                    .varint(8, or(mt.settings.module(module::STORE_FORWARD, 4), RETURN_MAX) as u64)
                    .varint(9, or(mt.settings.module(module::STORE_FORWARD, 5), RETURN_WINDOW_MIN) as u64);
                sf.varint(1, 7).msg(2, &s);
            }
            67 => {
                sf.varint(1, 4); // pong
            }
            _ => return None,
        }
        Self::air(mt, pkt.from, PORT_STORE_FORWARD, &sf.0, 0, pkt.channel, None, 500)
    }

    /// One stored message per call, carrying its original sender.
    fn sf_replay(&mut self, mt: &mut MeshtasticHandler) -> Option<Out> {
        let r = self.replay.as_mut()?;
        while r.left > 0 {
            let i = r.next.wrapping_sub(self.first);
            let Some(m) = self.stored.get(i as usize) else { break };
            r.next = r.next.wrapping_add(1);
            if !Self::sf_wanted(m, r.to, r.channel, r.after) {
                continue;
            }
            r.left -= 1;
            let mut sf = W::new();
            sf.varint(1, if m.to == BROADCAST { 9 } else { 8 }).bytes(5, &m.text).varint(6, m.id as u64);
            let mut d = W::new();
            d.varint(1, PORT_STORE_FORWARD as u64)
                .bytes(2, &sf.0)
                .fixed32(7, m.reply_id)
                .fixed32(8, m.emoji)
                .varint(9, 0);
            let (from, to, channel) = (m.from, r.to, m.channel);
            let hops = mt.settings.hop_limit;
            return mt.create_packet_as(from, to, channel, hops, &d.0).map(|f| Out::Air(f, 0));
        }
        let (to, next) = (r.to, r.next);
        self.last_request.retain(|x| x.0 != to);
        if self.last_request.len() >= 64 {
            self.last_request.remove(0);
        }
        self.last_request.push((to, next));
        self.replay = None;
        None
    }

    // ------------------------------------------------------------------
    // Pins
    // ------------------------------------------------------------------

    fn alert(&mut self, mt: &MeshtasticHandler, pkt: &MeshPacket, d: &DataPayload, now: u32, gpio: &mut dyn Gpio) {
        const M: usize = module::EXT_NOTIFICATION;
        let s = &mt.settings;
        if !s.module_on(M, 1) {
            return;
        }
        let bell = d.payload.contains(&7);
        let dm = pkt.to == mt.node_id;
        let muted = mt.db.get(pkt.from).map_or(false, |n| n.muted)
            || (!dm
                && s.channels
                    .get(pkt.channel as usize)
                    .and_then(|c| pb::find_bytes(&c.settings, 7))
                    .map_or(false, |m| pb::find_num(m, 2).unwrap_or(0) != 0));
        // (pin, on message, on bell)
        let mut pins = [0u32; 3];
        for (i, (pin, msg, bel)) in [(3, 5, 6), (8, 10, 12), (9, 11, 13)].into_iter().enumerate() {
            let quiet = i == 2 && match s.cfg(1, 13) {
                1 | 3 => true,          // buzzer off / system sounds only
                4 => !dm && !bell,      // direct messages only
                _ => false,
            };
            if !quiet && ((s.module_on(M, msg) && !muted) || (s.module_on(M, bel) && bell)) && pin_free(s.module(M, pin)) {
                pins[i] = s.module(M, pin);
            }
        }
        if pins == [0; 3] {
            return;
        }
        let on_ms = or(s.module(M, 2), 1000).clamp(20, 60_000);
        let nag = s.module(M, 14).min(3600) * 1000;
        self.release(mt, gpio);
        self.pulse = Pulse {
            until: Some(now.wrapping_add(nag.max(on_ms))),
            toggle_at: now.wrapping_add(on_ms),
            level: true,
            pins,
        };
        self.drive(mt, gpio, true);
    }

    fn drive(&self, mt: &MeshtasticHandler, gpio: &mut dyn Gpio, on: bool) {
        // Only the first output has a polarity setting.
        let active_high = mt.settings.module_on(module::EXT_NOTIFICATION, 4);
        for (i, &p) in self.pulse.pins.iter().enumerate() {
            if p != 0 {
                gpio.output(p as u8, if i == 0 { on == active_high } else { on });
            }
        }
    }

    fn release(&mut self, mt: &MeshtasticHandler, gpio: &mut dyn Gpio) {
        if self.pulse.until.take().is_some() {
            self.drive(mt, gpio, false);
        }
    }

    /// The user pressed the button: stop nagging.
    pub fn silence(&mut self, mt: &MeshtasticHandler, gpio: &mut dyn Gpio) {
        self.release(mt, gpio);
    }

    fn pin_allowed(mt: &MeshtasticHandler, pin: u8) -> bool {
        if !pin_free(pin as u32) {
            return false;
        }
        const M: usize = module::REMOTE_HARDWARE;
        mt.settings.module_on(M, 2)
            || R::new(&mt.settings.modules[M])
                .any(|(f, v)| f == 3 && pb::find_num(v.as_bytes(), 1).unwrap_or(0) == pin as u64)
    }

    fn read_pins(mt: &MeshtasticHandler, mask: u64, gpio: &mut dyn Gpio) -> u64 {
        let mut v = 0;
        for &p in FREE_PINS.iter() {
            if mask >> p & 1 != 0 && Self::pin_allowed(mt, p) && gpio.read(p) {
                v |= 1 << p;
            }
        }
        v
    }

    fn hw_message(kind: u64, mask: u64, value: u64) -> W {
        let mut h = W::new();
        h.varint(1, kind).varint(2, mask).varint(3, value);
        h
    }

    /// Pin commands are only taken on a private channel named "gpio".
    fn remote_hardware(&mut self, mt: &mut MeshtasticHandler, pkt: &MeshPacket, body: &[u8], now: u32, gpio: &mut dyn Gpio) -> Option<Out> {
        let ch = pkt.channel as usize;
        if !mt.settings.module_on(module::REMOTE_HARDWARE, 1)
            || pkt.pki_encrypted
            || !(pkt.to == mt.node_id || pkt.to == BROADCAST)
            || !mt.settings.channel_name(ch).eq_ignore_ascii_case("gpio")
            || mt.settings.has_public_key(ch)
        {
            return None;
        }
        let mask = pb::find_num(body, 2).unwrap_or(0);
        let value = pb::find_num(body, 3).unwrap_or(0);
        let allowed: AVec<u8> =
            FREE_PINS.iter().copied().filter(|&p| mask >> p & 1 != 0 && Self::pin_allowed(mt, p)).collect();
        match pb::find_num(body, 1).unwrap_or(0) {
            1 => {
                for p in allowed {
                    gpio.output(p, value >> p & 1 != 0);
                }
                None
            }
            2 => {
                for &p in &allowed {
                    gpio.input(p, false);
                }
                self.watch = mask;
                self.watched = None;
                self.watch_next = now;
                None
            }
            4 => {
                for &p in &allowed {
                    gpio.input(p, false);
                }
                let v = Self::read_pins(mt, mask, gpio);
                let h = Self::hw_message(5, mask, v);
                Self::air(mt, pkt.from, PORT_REMOTE_HARDWARE, &h.0, pkt.id, pkt.channel, None, 300)
            }
            _ => None,
        }
    }

    fn sensor(&mut self, mt: &mut MeshtasticHandler, now: u32, gpio: &mut dyn Gpio) -> Option<Out> {
        const M: usize = module::DETECTION_SENSOR;
        let pin = mt.settings.module(M, 6);
        if !mt.settings.module_on(M, 1) || !pin_free(pin) {
            self.sensor_pin = None;
            return None;
        }
        let trigger = mt.settings.module(M, 7);
        let active_high = trigger & 1 != 0;
        if self.sensor_pin != Some(pin as u8) {
            self.sensor_pin = Some(pin as u8);
            gpio.input(pin as u8, mt.settings.module_on(M, 8));
            self.sensor_was = false;
            self.sensor_next = now.wrapping_add(1_000);
            return None;
        }
        if !reached(now, self.sensor_next) {
            return None;
        }
        self.sensor_next = now.wrapping_add(100);
        let since = self.sensor_sent.map(|t| ms_since(now, t) / 1000);
        let state_secs = mt.settings.module(M, 3);
        let detected = gpio.read(pin as u8) == active_high;
        let was = self.sensor_was;
        let mut say: Option<bool> = None; // Some(true) = event, Some(false) = state
        if since.map_or(true, |s| s >= mt.settings.module(M, 2)) {
            say = match trigger {
                // level: every time it is seen active
                0 | 1 => detected.then_some(true),
                // one edge
                2 | 3 => (detected && !was).then_some(true),
                // both edges: the return to rest is a state report
                _ if detected && !was => Some(true),
                _ if !detected && was => Some(false),
                _ => None,
            };
            self.sensor_was = detected;
        }
        if say.is_none() && state_secs > 0 && since.map_or(true, |s| s >= state_secs) {
            say = Some(false);
        }
        let event = say?;
        self.sensor_sent = Some(now);
        let name = core::str::from_utf8(mt.settings.module_bytes(M, 5)).unwrap_or("Sensor");
        let mut text = if event {
            alloc::format!("{} detected", name)
        } else {
            alloc::format!("{} state: {}", name, detected as u8)
        };
        if event && mt.settings.module_on(M, 4) {
            text.push('\x07');
        }
        Self::air(mt, BROADCAST, PORT_DETECTION_SENSOR, text.as_bytes(), 0, 0, None, 0)
    }

    // ------------------------------------------------------------------
    // Periodic work
    // ------------------------------------------------------------------

    pub fn tick(&mut self, mt: &mut MeshtasticHandler, now: u32, channel_use: f32, gpio: &mut dyn Gpio) -> AVec<Out> {
        let mut out = AVec::new();
        if !self.started {
            self.started = true;
            self.neighbor_next = now.wrapping_add(35_000);
            self.status_next = now.wrapping_add(60_000);
            self.beacon_next = now.wrapping_add(90_000);
            self.heartbeat_next = now.wrapping_add(60_000);
        }
        let polite = channel_use < POLITE;

        // --- pins ---
        if let Some(until) = self.pulse.until {
            if reached(now, until) {
                self.release(mt, gpio);
            } else if reached(now, self.pulse.toggle_at) {
                let on_ms = or(mt.settings.module(module::EXT_NOTIFICATION, 2), 1000).clamp(20, 60_000);
                self.pulse.toggle_at = now.wrapping_add(on_ms);
                self.pulse.level = !self.pulse.level;
                self.drive(mt, gpio, self.pulse.level);
            }
        }
        out.extend(self.sensor(mt, now, gpio));
        if self.watch != 0 && reached(now, self.watch_next) && mt.settings.module_on(module::REMOTE_HARDWARE, 1) {
            self.watch_next = now.wrapping_add(2_000);
            let v = Self::read_pins(mt, self.watch, gpio);
            if self.watched != Some(v) {
                self.watched = Some(v);
                let h = Self::hw_message(3, self.watch, v);
                let ch = (0..8).find(|&i| mt.settings.channels[i].role != 0 && mt.settings.channel_name(i).eq_ignore_ascii_case("gpio"));
                if let Some(ch) = ch {
                    out.extend(Self::air(mt, BROADCAST, PORT_REMOTE_HARDWARE, &h.0, 0, ch as u8, None, 0));
                }
            }
        }

        // --- store & forward ---
        if self.replay.is_some() && polite && reached(now, self.replay_next) {
            self.replay_next = now.wrapping_add(REPLAY_MS);
            out.extend(self.sf_replay(mt));
        }
        if reached(now, self.heartbeat_next) && polite {
            self.heartbeat_next = now.wrapping_add(900_000);
            if mt.settings.module_on(module::STORE_FORWARD, 1)
                && mt.settings.module_on(module::STORE_FORWARD, 2)
                && self.sf_server(mt)
            {
                let mut h = W::new();
                h.varint(1, 900);
                let mut sf = W::new();
                sf.varint(1, 2).msg(4, &h);
                out.extend(Self::air(mt, BROADCAST, PORT_STORE_FORWARD, &sf.0, 0, 0, None, 0));
            }
        }

        // --- range test: heard directly only, and off after eight hours ---
        let every = mt.settings.module(module::RANGE_TEST, 2);
        if !mt.settings.module_on(module::RANGE_TEST, 1) || every == 0 {
            self.range_since = None;
            self.range_over = false;
        } else if !self.range_over {
            let since = *self.range_since.get_or_insert_with(|| {
                self.range_next = now.wrapping_add(5_000);
                now
            });
            self.range_over = ms_since(now, since) >= 8 * HOUR;
            if reached(now, self.range_next) {
                self.range_next = now.wrapping_add(every.clamp(10, 86_400) * 1000);
                if polite {
                    self.range_seq += 1;
                    let text = alloc::format!("seq {}", self.range_seq);
                    out.extend(Self::air(mt, BROADCAST, PORT_RANGE_TEST, text.as_bytes(), 0, 0, Some(0), 0));
                }
            }
        }

        // --- neighbour info ---
        if reached(now, self.neighbor_next) {
            if mt.settings.module_on(module::NEIGHBOR_INFO, 1) {
                self.neighbor_next = now.wrapping_add(Self::neighbor_interval(mt) * 1000);
                let body = self.neighbor_body(mt, now);
                if !self.neighbors.is_empty() {
                    // Kept off the air on the public channel, as stock does.
                    let quiet_channel = !mt.settings.is_default_channel(0) || mt.settings.channel_num != 0;
                    if mt.settings.module_on(module::NEIGHBOR_INFO, 3) && quiet_channel && polite {
                        out.extend(Self::air(mt, BROADCAST, PORT_NEIGHBOR_INFO, &body.0, 0, 0, None, 0));
                    }
                    out.extend(Self::app(mt, PORT_NEIGHBOR_INFO, &body.0));
                }
            } else {
                self.neighbor_next = now.wrapping_add(35_000);
            }
        }

        // --- status message, twice a day ---
        if reached(now, self.status_next) {
            let text = mt.settings.module_bytes(module::STATUS_MESSAGE, 1).to_vec();
            if text.is_empty() {
                self.status_next = now.wrapping_add(30_000);
            } else if polite {
                self.status_next = now.wrapping_add(12 * HOUR);
                let mut s = W::new();
                s.bytes(1, &text[..text.len().min(79)]);
                out.extend(Self::air(mt, BROADCAST, PORT_NODE_STATUS, &s.0, 0, 0, None, 0));
            }
        }

        // --- mesh beacon, hourly at most, direct neighbours only ---
        if reached(now, self.beacon_next) && polite {
            self.beacon_next = now.wrapping_add(60_000);
            if mt.settings.module(module::MESH_BEACON, 1) & 2 != 0 {
                let secs = or(mt.settings.module(module::MESH_BEACON, 11), 3600).clamp(3600, 86_400);
                self.beacon_next = now.wrapping_add(secs * 1000);
                out.extend(self.beacon(mt));
            }
        }
        out
    }

    fn beacon(&mut self, mt: &mut MeshtasticHandler) -> AVec<Out> {
        let cfg = mt.settings.modules[module::MESH_BEACON].clone();
        let text = pb::find_bytes(&cfg, 4).unwrap_or(&[]);
        let mut offer = W::new();
        for (f, v) in R::new(&cfg) {
            match f {
                5 => offer.val(2, v),
                6 => offer.val(3, v),
                7 => offer.val(4, v),
                2 => offer.val(5, v),
                _ => continue,
            };
        }
        let split = mt.settings.module(module::MESH_BEACON, 1) & 4 != 0;
        let mut out = AVec::new();
        if !offer.is_empty() {
            let mut b = W::new();
            if !split {
                b.bytes_nz(1, text);
            }
            b.0.extend_from_slice(&offer.0);
            out.extend(Self::air(mt, BROADCAST, PORT_MESH_BEACON, &b.0, 0, 0, Some(0), 0));
        }
        if !text.is_empty() && (split || offer.is_empty()) {
            // Older firmware shows plain text.
            out.extend(Self::air(mt, BROADCAST, 1, text, 0, 0, Some(0), 3_000));
        }
        out
    }

    // ------------------------------------------------------------------
    // Traffic management
    // ------------------------------------------------------------------

    /// Is this packet worth other people's airtime? Repeated positions,
    /// flooding nodes and, if asked for, undecodable noise are not repeated.
    /// (They still reach the app.)
    pub fn worth_relaying(&mut self, mt: &MeshtasticHandler, pkt: &MeshPacket, now: u32) -> bool {
        const M: usize = module::TRAFFIC;
        let s = &mt.settings;
        let (pos_secs, window, max, unknown_max) = (s.module(M, 4), s.module(M, 8), s.module(M, 9), s.module(M, 11));
        if pkt.from == mt.node_id || pkt.to == mt.node_id || (pos_secs == 0 && (window == 0 || max == 0) && unknown_max == 0) {
            return true;
        }
        let i = match self.senders.iter().position(|e| e.node == pkt.from) {
            Some(i) => i,
            None => {
                if self.senders.len() >= 128 {
                    self.senders.remove(0);
                }
                self.senders.push(Sender { node: pkt.from, window_at: now, unknown_at: now, ..Default::default() });
                self.senders.len() - 1
            }
        };
        let e = &mut self.senders[i];
        let d = match pkt.payload {
            PacketPayload::Decoded(ref d) => d,
            _ => {
                if unknown_max == 0 {
                    return true;
                }
                if ms_since(now, e.unknown_at) > 300_000 {
                    e.unknown_at = now;
                    e.unknown = 0;
                }
                e.unknown += 1;
                return e.unknown <= unknown_max;
            }
        };
        if pos_secs != 0 && d.port == PortNum::Position && s.is_default_channel(pkt.channel as usize) {
            if let (Some(lat), Some(lon)) = (pb::find_num(&d.payload, 1), pb::find_num(&d.payload, 2)) {
                let bits = match s.position_precision(pkt.channel as usize) {
                    0 => 19,
                    b => b,
                };
                let at = (truncate(lat as u32 as i32, bits), truncate(lon as u32 as i32, bits));
                let role = mt.db.get(pkt.from).and_then(|n| pb::find_num(&n.user, 7)).unwrap_or(0);
                let secs = match role {
                    9 => pos_secs.min(15 * 60),
                    5 | 10 => pos_secs.min(60 * 60),
                    _ => pos_secs,
                };
                if e.position == at && e.position_at.map_or(false, |t| ms_since(now, t) / 1000 < secs) {
                    return false;
                }
                e.position = at;
                e.position_at = Some(now);
            }
        }
        if window != 0 && max != 0 && !matches!(d.port, PortNum::Routing | PortNum::Admin) {
            if ms_since(now, e.window_at) / 1000 >= window {
                e.window_at = now;
                e.count = 0;
            }
            e.count += 1;
            if e.count > max {
                return false;
            }
        }
        true
    }
}

/// Coordinate reduced to its top `bits` bits, moved to the middle of the
/// square it then describes.
pub fn truncate(coordinate: i32, bits: u32) -> i32 {
    if bits == 0 || bits >= 32 {
        return coordinate;
    }
    (((coordinate as u32) & (u32::MAX << (32 - bits))).wrapping_add(1 << (31 - bits))) as i32
}

/// A `Position` as it may be shared with `bits` of precision; `None` when
/// the channel does not share positions.
pub fn blur_position(position: &[u8], bits: u32) -> Option<AVec<u8>> {
    if bits == 0 {
        return None;
    }
    let mut w = W::new();
    for (f, v) in R::new(position) {
        match (f, v) {
            (1 | 2, Val::Fixed32(c)) => {
                w.val(f, Val::Fixed32(truncate(c as i32, bits) as u32));
            }
            (23, _) => {}
            _ => {
                w.val(f, v);
            }
        }
    }
    w.varint(23, bits.min(32) as u64);
    Some(w.0)
}
