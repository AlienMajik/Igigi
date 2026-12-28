pub mod protobuf;
pub mod channel;
pub mod packet;
pub mod encryption;
pub mod pb;
pub mod nodedb;
pub mod settings;
pub mod pkc;
pub mod airtime;
pub mod reliable;

pub use protobuf::*;
pub use channel::*;
pub use packet::*;
pub use encryption::*;

use heapless::Vec;
extern crate alloc;


pub const SERIAL_SYNC: [u8; 2] = [0x94, 0xC3];


pub const MAX_MESSAGE_SIZE: usize = 512;


pub const LORA_HEADER_SIZE: usize = 16;


pub const MAX_LORA_PAYLOAD: usize = 237;


pub const MIC_SIZE: usize = 4;


pub const DEFAULT_HOP_LIMIT: u8 = 3;


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum PortNum {
    Unknown = 0,
    TextMessage = 1,
    RemoteHardware = 2,
    Position = 3,
    NodeInfo = 4,
    Routing = 5,
    Admin = 6,
    TextMessageCompressed = 7,
    Waypoint = 8,
    Audio = 9,
    DetectionSensor = 10,
    Reply = 32,
    IpTunnelApp = 33,
    Paxcounter = 34,
    Serial = 64,
    StoreForward = 65,
    RangeTest = 66,
    Telemetry = 67,
    Zps = 68,
    Simulator = 69,
    Traceroute = 70,
    Neighborinfo = 71,
    Atak = 72,
    Map = 73,
    Private = 256,
    AtakForwarder = 257,
    Max = 511,
}

impl From<u32> for PortNum {
    fn from(v: u32) -> Self {
        match v {
            1 => PortNum::TextMessage,
            2 => PortNum::RemoteHardware,
            3 => PortNum::Position,
            4 => PortNum::NodeInfo,
            5 => PortNum::Routing,
            6 => PortNum::Admin,
            7 => PortNum::TextMessageCompressed,
            8 => PortNum::Waypoint,
            32 => PortNum::Reply,
            33 => PortNum::IpTunnelApp,
            64 => PortNum::Serial,
            65 => PortNum::StoreForward,
            66 => PortNum::RangeTest,
            67 => PortNum::Telemetry,
            70 => PortNum::Traceroute,
            71 => PortNum::Neighborinfo,
            _ => PortNum::Unknown,
        }
    }
}


#[derive(Debug, Clone)]
pub struct MeshPacket {

    pub from: u32,

    pub to: u32,

    pub channel: u8,

    pub id: u32,

    pub hop_limit: u8,

    pub want_ack: bool,

    pub priority: Priority,

    pub rx_time: u32,

    pub rx_snr: f32,

    pub rx_rssi: i32,

    /// Hop limit the packet started with (header bits 5-7); 0 = not stated.
    pub hop_start: u8,
    pub via_mqtt: bool,
    /// Last byte of the node that relayed this copy (0 = none/unknown).
    pub relay_node: u8,
    pub next_hop: u8,
    /// Arrived (or must leave) under public-key encryption.
    pub pki_encrypted: bool,

    pub payload: PacketPayload,
}


#[derive(Debug, Clone)]
pub enum PacketPayload {

    Encrypted(Vec<u8, MAX_LORA_PAYLOAD>),

    Decoded(DataPayload),
}


#[derive(Debug, Clone)]
pub struct DataPayload {

    pub port: PortNum,

    pub payload: Vec<u8, MAX_LORA_PAYLOAD>,

    pub want_response: bool,

    pub dest: u32,

    pub source: u32,

    pub request_id: u32,

    pub reply_id: u32,

    pub emoji: u32,

    /// Data.bitfield, when the sender set it (firmware 2.5+ always does).
    pub bitfield: Option<u32>,
    /// Port number exactly as received (ports this firmware has no name
    /// for still reach the app intact).
    pub port_num: u32,
    /// The Data message exactly as decrypted; handed to the app verbatim so
    /// no field is lost in re-encoding.
    pub raw: Vec<u8, MAX_LORA_PAYLOAD>,
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Priority {
    Unset = 0,
    Min = 1,
    Background = 10,
    Default = 64,
    Reliable = 70,
    Ack = 120,
    Max = 127,
}

impl From<u8> for Priority {
    fn from(v: u8) -> Self {
        match v {
            1 => Priority::Min,
            10 => Priority::Background,
            70 => Priority::Reliable,
            120 => Priority::Ack,
            127 => Priority::Max,
            _ => Priority::Default,
        }
    }
}

impl Default for MeshPacket {
    fn default() -> Self {
        Self {
            from: 0,
            to: 0xFFFFFFFF,
            channel: 0,
            id: 0,
            hop_limit: DEFAULT_HOP_LIMIT,
            want_ack: false,
            priority: Priority::Default,
            rx_time: 0,
            rx_snr: 0.0,
            rx_rssi: 0,
            hop_start: 0,
            via_mqtt: false,
            relay_node: 0,
            next_hop: 0,
            pki_encrypted: false,
            payload: PacketPayload::Encrypted(Vec::new()),
        }
    }
}

impl Default for DataPayload {
    fn default() -> Self {
        Self {
            port: PortNum::Unknown,
            payload: Vec::new(),
            want_response: false,
            dest: 0,
            source: 0,
            request_id: 0,
            reply_id: 0,
            emoji: 0,
            bitfield: None,
            port_num: 0,
            raw: Vec::new(),
        }
    }
}


#[derive(Debug, Clone)]
pub struct NodeInfo {

    pub num: u32,

    pub user: Option<User>,

    pub position: Option<Position>,

    pub last_heard: u32,

    pub snr: f32,
}


#[derive(Debug, Clone)]
pub struct User {

    pub id: [u8; 8],

    pub long_name: Vec<u8, 40>,

    pub short_name: Vec<u8, 5>,

    pub hw_model: HardwareModel,

    pub is_licensed: bool,

    pub role: Role,
}


#[derive(Debug, Clone, Default)]
pub struct Position {

    pub latitude_i: i32,

    pub longitude_i: i32,

    pub altitude: i32,

    pub time: u32,

    pub timestamp: u32,

    pub location_source: LocationSource,

    pub altitude_source: LocationSource,

    pub pdop: u32,

    pub hdop: u32,

    pub sats_in_view: u32,

    pub ground_speed: u32,

    pub ground_track: u32,

    pub fix_quality: u32,

    pub fix_type: u32,

    pub seq_number: u32,
}


#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum LocationSource {
    #[default]
    Unset = 0,
    Manual = 1,
    InternalGps = 2,
    ExternalGps = 3,
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum HardwareModel {
    Unset = 0,
    TloraV2 = 1,
    TloraV1 = 2,
    TloraV21_1p6 = 3,
    Tbeam = 4,
    HeltecV2_0 = 5,
    TbeamV0p7 = 6,
    Techo = 7,
    TloraV1_1p3 = 8,
    Rak4631 = 9,
    HeltecV2_1 = 10,
    HeltecV1 = 11,
    LilygoTbeamS3Core = 12,
    Rak11200 = 13,
    NanoG1 = 14,
    TloraV2_1_1p8 = 15,
    TloraT3S3 = 16,
    NanoG1Explorer = 17,
    NanoG2Ultra = 18,
    LoraType = 19,
    WiPhone = 20,
    WioWm1110 = 21,
    Rak2560 = 22,
    HeltecHt62 = 23,
    Ebyte900 = 24,
    EbyteEsp32S3 = 25,
    Esp32S3Pico = 26,
    Chatter2 = 27,
    HeltecWirelessPaperV1_0 = 28,
    HeltecWirelessTrackerV1_0 = 29,
    Unphone = 30,
    Tdeck = 31,
    TWatchS3 = 32,
    PicomputerS3 = 33,
    HeltecWifiLoraV3 = 34,
    PrivateHw = 255,
}

impl Default for HardwareModel {
    fn default() -> Self {
        HardwareModel::Unset
    }
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Role {
    Client = 0,
    ClientMute = 1,
    Router = 2,
    RouterClient = 3,
    Repeater = 4,
    Tracker = 5,
    Sensor = 6,
    Tak = 7,
    ClientHidden = 8,
    LostAndFound = 9,
    TakTracker = 10,
}

impl Default for Role {
    fn default() -> Self {
        Role::Client
    }
}


pub struct MeshtasticHandler {

    pub node_id: u32,

    pub primary_channel: Channel,

    pub secondary_channels: [Option<Channel>; 7],

    pub last_packet_id: u32,

    pub rx_count: u32,

    pub tx_count: u32,

    pub position: Option<Position>,

    pub user: Option<User>,

    /// Owner names shown to other nodes (set from the app, saved by main).
    pub long_name: heapless::String<39>,
    pub short_name: heapless::String<4>,
    /// The app changed the owner names; main persists them and clears this.
    pub owner_dirty: bool,

    /// Every node heard, with what it told us about itself.
    pub db: nodedb::NodeDb,
    /// LoRa, channel, role and position settings (app-configurable, saved).
    pub settings: settings::Settings,
    /// Uptime in ms; the main loop refreshes it before each use.
    pub now_ms: u32,
    /// (unix seconds, uptime ms) pair fixing the wall clock, once known.
    time_base: Option<(u32, u32)>,
    /// The clock came from an app rather than from a packet on the mesh.
    time_trusted: bool,
    /// Curve25519 key pair for public-key direct messages.
    pub private_key: Option<[u8; 32]>,
    pub public_key: Option<[u8; 32]>,
    /// This node's own device metrics (filled in by the main loop).
    pub metrics: OwnMetrics,
    /// Next stored node to hand to the app during its config download.
    dump_cursor: Option<usize>,
    /// config_complete_id to send once the node dump has finished.
    pending_complete: Option<u32>,
    /// Settings changed the radio tuning; main re-tunes and clears this.
    pub radio_dirty: bool,
    /// The app asked for a reboot in this many seconds.
    pub reboot_in_secs: Option<u32>,
    /// Our name, key or position changed: tell the mesh soon.
    pub announce_user: bool,
    pub announce_position: bool,
    nonce_state: u32,
    /// Bumped each time an app asks for its config (i.e. connects).
    pub config_requests: u32,

    parser: MeshtasticParser,


    pending_responses: heapless::Deque<Vec<u8, MAX_MESSAGE_SIZE>, 40>,

    config_request_id: u32,

    config_channel_index: u8,
}

/// This node's own health figures, reported to the app and the mesh.
#[derive(Debug, Clone, Copy, Default)]
pub struct OwnMetrics {
    /// 0-100, or 101 when running from external power.
    pub battery_level: u8,
    pub voltage: f32,
    /// Percent of the last minute the channel was busy (us or others).
    pub channel_utilization: f32,
    /// Percent of the last hour we spent transmitting.
    pub air_util_tx: f32,
    pub uptime_secs: u32,
}

/// Longest route a traceroute records (stock `ROUTE_SIZE`).
const ROUTE_SIZE: usize = 8;

/// Hops a packet has travelled, when that can be told: firmware before
/// 2.3 sent no hop_start, and 2.5+ always sets the Data bitfield.
pub fn hops_away(pkt: &MeshPacket) -> Option<u8> {
    let has_bitfield = matches!(pkt.payload, PacketPayload::Decoded(ref d) if d.bitfield.is_some());
    if pkt.hop_start == 0 && !has_bitfield {
        return None;
    }
    if pkt.hop_start < pkt.hop_limit {
        return None;
    }
    Some(pkt.hop_start - pkt.hop_limit)
}

/// FromRadio wrapper: one populated payload field.
fn from_radio(field: u32, body: &[u8]) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
    let mut w = pb::W::new();
    w.bytes(field, body);
    Vec::from_slice(&w.0).ok()
}

impl MeshtasticHandler {

    /// Install the node's Curve25519 key pair (enables public-key DMs).
    pub fn set_private_key(&mut self, private: [u8; 32]) {
        self.public_key = Some(pkc::public_key(&private));
        self.private_key = Some(private);
    }

    /// Set the wall clock. An app's time always wins; a time heard on the
    /// mesh is only used until an app supplies one.
    pub fn set_time(&mut self, epoch: u32, trusted: bool) {
        if !(1_700_000_000..2_200_000_000).contains(&epoch) {
            return;
        }
        if trusted || !self.time_trusted {
            self.time_base = Some((epoch, self.now_ms));
            self.time_trusted |= trusted;
        }
    }

    pub fn has_time(&self) -> bool {
        self.time_base.is_some()
    }

    /// Unix time now, or 0 while the clock is unknown.
    pub fn epoch_now(&self) -> u32 {
        match self.time_base {
            Some((epoch, at)) => epoch.wrapping_add(self.now_ms.wrapping_sub(at) / 1000),
            None => 0,
        }
    }

    /// Advance the uptime clock. Re-anchors the wall clock well before the
    /// 32-bit millisecond counter can wrap past it.
    pub fn tick(&mut self, now_ms: u32) {
        self.now_ms = now_ms;
        if let Some((epoch, at)) = self.time_base {
            let elapsed = now_ms.wrapping_sub(at);
            if elapsed > 24 * 60 * 60 * 1000 {
                self.time_base = Some((epoch.wrapping_add(elapsed / 1000), now_ms));
            }
        }
    }

    /// When a node was last heard, as unix time (0 = unknown). Nodes heard
    /// before the clock was set are back-dated from their uptime stamp.
    pub fn node_last_heard(&self, n: &nodedb::Node) -> u32 {
        match (n.heard_ms, self.time_base) {
            (Some(h), Some(_)) => self.epoch_now().saturating_sub(self.now_ms.wrapping_sub(h) / 1000),
            _ => n.last_heard,
        }
    }

    /// Do we have this node's name yet?
    pub fn knows_node(&self, num: u32) -> bool {
        num == self.node_id || self.db.get(num).map_or(false, |n| n.has_user())
    }

    pub fn is_ignored(&self, num: u32) -> bool {
        self.db.get(num).map_or(false, |n| n.ignored)
    }

    pub fn nodedb_blob(&self) -> alloc::vec::Vec<u8> {
        self.db.to_blob(|n| self.node_last_heard(n))
    }

    pub fn load_nodedb(&mut self, blob: &[u8]) {
        self.db = nodedb::NodeDb::from_blob(blob);
    }

    pub fn load_settings(&mut self, blob: &[u8]) {
        self.settings = settings::Settings::from_blob(blob);
        self.sync_channels();
    }

    /// Rebuild the channel cipher table from the settings.
    pub fn sync_channels(&mut self) {
        let make = |s: &settings::Settings, i: usize| -> Option<Channel> {
            let key = s.channel_key(i)?;
            let mut ch = Channel::new(i as u8);
            let name = s.channel_name(i).as_bytes();
            let _ = ch.name.extend_from_slice(&name[..name.len().min(channel::MAX_CHANNEL_NAME)]);
            ch.key = channel::ChannelKey::from_bytes(&key);
            Some(ch)
        };
        self.primary_channel = make(&self.settings, 0).unwrap_or_default();
        for i in 1..8 {
            self.secondary_channels[i - 1] = make(&self.settings, i);
        }
    }

    fn channel_by_index(&self, index: u8) -> &Channel {
        match index {
            0 => &self.primary_channel,
            n => self
                .secondary_channels
                .get(n as usize - 1)
                .and_then(|c| c.as_ref())
                .unwrap_or(&self.primary_channel),
        }
    }

    /// Record what a decoded packet tells us about its sender.
    fn learn_from(&mut self, pkt: &MeshPacket) {
        if pkt.from == self.node_id || pkt.from == 0 {
            return;
        }
        let d = match pkt.payload {
            PacketPayload::Decoded(ref d) => d,
            _ => return,
        };
        self.db.heard(
            pkt.from,
            self.now_ms,
            self.epoch_now(),
            pkt.rx_snr,
            pkt.rx_rssi.clamp(-200, 50) as i16,
            hops_away(pkt),
            pkt.channel,
            pkt.via_mqtt,
        );
        match d.port {
            PortNum::NodeInfo => self.db.set_user(pkt.from, &d.payload),
            PortNum::Position => {
                self.db.set_position(pkt.from, &d.payload);
                // A GPS node's clock is good enough until an app sets ours.
                if !self.time_trusted {
                    if let Some(t) = pb::find_num(&d.payload, 4) {
                        self.set_time(t as u32, false);
                    }
                }
            }
            PortNum::Telemetry => {
                if let Some(dm) = pb::find_bytes(&d.payload, 2) {
                    self.db.set_metrics(pkt.from, dm);
                }
            }
            _ => {}
        }
    }

    /// Our own `Position` protobuf, if we have one.
    pub fn own_position(&self) -> Option<&[u8]> {
        if self.settings.position.is_empty() {
            None
        } else {
            Some(&self.settings.position)
        }
    }

    /// `Telemetry { time, device_metrics }` for this node.
    pub fn encode_own_telemetry(&self) -> alloc::vec::Vec<u8> {
        let m = &self.metrics;
        let mut dm = pb::W::new();
        dm.varint_nz(1, m.battery_level as u64)
            .float(2, m.voltage)
            .float(3, m.channel_utilization)
            .float(4, m.air_util_tx)
            .varint_nz(5, m.uptime_secs as u64);
        let mut t = pb::W::new();
        t.fixed32(1, self.epoch_now()).msg(2, &dm);
        t.0
    }

    fn own_device_metrics(&self) -> alloc::vec::Vec<u8> {
        pb::find_bytes(&self.encode_own_telemetry(), 2).unwrap_or(&[]).to_vec()
    }

    /// Our device metrics as a packet for the mesh (`request_id` set when
    /// answering a request).
    pub fn create_telemetry_packet(&mut self, to: u32, request_id: u32) -> Option<Vec<u8, 256>> {
        let t = self.encode_own_telemetry();
        self.create_data_packet(to, PortNum::Telemetry, &t, request_id, false, 0)
    }

    /// Our device metrics as a packet for the attached app.
    pub fn own_telemetry_fromradio(&mut self) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        let t = self.encode_own_telemetry();
        let pkt = MeshPacket {
            from: self.node_id,
            to: 0xFFFF_FFFF,
            id: self.next_packet_id(),
            hop_limit: 0,
            rx_time: self.epoch_now(),
            priority: Priority::Background,
            payload: PacketPayload::Decoded(DataPayload {
                port: PortNum::Telemetry,
                port_num: PortNum::Telemetry as u32,
                payload: Vec::from_slice(&t).ok()?,
                ..Default::default()
            }),
            ..Default::default()
        };
        encode_fromradio_packet(&pkt)
    }

    /// Our position as a packet for the mesh.
    pub fn create_own_position_packet(&mut self, to: u32, request_id: u32) -> Option<Vec<u8, 256>> {
        let mut pos = self.own_position()?.to_vec();
        // Stamp a fixed position with the current time, as stock does.
        if self.settings.fixed_position && self.has_time() {
            let mut w = pb::W::new();
            for (f, v) in pb::R::new(&pos) {
                if f != 4 {
                    w.val(f, v);
                }
            }
            w.fixed32(4, self.epoch_now());
            pos = w.0;
        }
        self.create_data_packet(to, PortNum::Position, &pos, request_id, false, 0)
    }

    /// One of our own packets: Data { port, payload, request_id,
    /// want_response } on `channel_index`, hop limit from the settings.
    pub fn create_data_packet(
        &mut self,
        to: u32,
        port: PortNum,
        payload: &[u8],
        request_id: u32,
        want_response: bool,
        channel_index: u8,
    ) -> Option<Vec<u8, 256>> {
        let data = DataPayload {
            port,
            payload: Vec::from_slice(payload).ok()?,
            request_id,
            want_response,
            bitfield: Some((want_response as u32) << 1),
            ..Default::default()
        };
        let encoded = protobuf::encode_data(&data)?;
        let hops = self.settings.hop_limit;
        self.create_packet_raw(to, 0, channel_index, hops, false, &encoded)
    }

    /// A traceroute passing through (or ending at) this node: fill in hops
    /// that did not record themselves, then add the SNR we heard it at and,
    /// unless we are the destination, our own number. Returns the updated
    /// `RouteDiscovery`. Mirrors stock `TraceRouteModule`.
    #[inline(never)]
    pub fn alter_traceroute(&self, pkt: &MeshPacket) -> Option<alloc::vec::Vec<u8>> {
        let d = match pkt.payload {
            PacketPayload::Decoded(ref d) if d.port == PortNum::Traceroute => d,
            _ => return None,
        };
        let towards = d.request_id == 0;
        let to_us = pkt.to == self.node_id;
        let mut route = pb::repeated_fixed32(&d.payload, 1);
        let mut snr_towards = pb::repeated_int32(&d.payload, 2);
        let mut route_back = pb::repeated_fixed32(&d.payload, 3);
        let mut snr_back = pb::repeated_int32(&d.payload, 4);
        {
            let (r, s) = if towards {
                (&mut route, &mut snr_towards)
            } else {
                (&mut route_back, &mut snr_back)
            };
            if let Some(h) = hops_away(pkt) {
                while r.len() < h as usize && r.len() < ROUTE_SIZE {
                    r.push(0xFFFF_FFFF);
                }
                while s.len() < r.len() && s.len() < ROUTE_SIZE {
                    s.push(i8::MIN as i32);
                }
            }
            if s.len() < ROUTE_SIZE {
                s.push(((pkt.rx_snr * 4.0).clamp(-128.0, 127.0) as i8) as i32);
            }
            if !to_us && r.len() < ROUTE_SIZE {
                r.push(self.node_id);
            }
        }
        let fixed = |v: &[u32]| -> alloc::vec::Vec<u8> { v.iter().flat_map(|x| x.to_le_bytes()).collect() };
        let ints = |v: &[i32]| -> alloc::vec::Vec<u8> {
            let mut w = pb::W::new();
            for &x in v {
                // Packed int32: bare varints, negatives sign-extended.
                let mut u = x as i64 as u64;
                loop {
                    let b = (u & 0x7F) as u8;
                    u >>= 7;
                    if u == 0 {
                        w.0.push(b);
                        break;
                    }
                    w.0.push(b | 0x80);
                }
            }
            w.0
        };
        let mut out = pb::W::new();
        out.bytes_nz(1, &fixed(&route))
            .bytes_nz(2, &ints(&snr_towards))
            .bytes_nz(3, &fixed(&route_back))
            .bytes_nz(4, &ints(&snr_back));
        Some(out.0)
    }

    /// `pkt` with its Data payload replaced (same sender, id and channel).
    pub fn with_payload(&self, pkt: &MeshPacket, payload: &[u8]) -> Option<MeshPacket> {
        let d = match pkt.payload {
            PacketPayload::Decoded(ref d) => d,
            _ => return None,
        };
        let mut w = pb::W::new();
        let mut placed = false;
        for (f, v) in pb::R::new(&d.raw) {
            if f == 2 {
                if !placed {
                    w.bytes(2, payload);
                    placed = true;
                }
            } else {
                if f > 2 && !placed {
                    w.bytes(2, payload);
                    placed = true;
                }
                w.val(f, v);
            }
        }
        if !placed {
            w.bytes(2, payload);
        }
        let mut nd = d.clone();
        nd.payload = Vec::from_slice(payload).ok()?;
        nd.raw = Vec::from_slice(&w.0).ok()?;
        let mut out = pkt.clone();
        out.payload = PacketPayload::Decoded(nd);
        Some(out)
    }

    /// Re-encrypt a (modified) decoded packet for rebroadcast, keeping the
    /// original sender and id and using up one hop.
    pub fn encode_for_relay(&self, pkt: &MeshPacket) -> Option<Vec<u8, 256>> {
        let d = match pkt.payload {
            PacketPayload::Decoded(ref d) => d,
            _ => return None,
        };
        if pkt.pki_encrypted || pkt.hop_limit == 0 {
            return None;
        }
        let ch = self.channel_by_index(pkt.channel);
        let enc = ch.encrypt(pkt.id, pkt.from, &d.raw)?;
        let mut out = packet::build_lora_packet(pkt.from, pkt.to, pkt.id, ch.hash(), pkt.hop_limit - 1, pkt.want_ack, &enc)?;
        out[12] = (out[12] & 0x1F) | (pkt.hop_start << 5);
        if pkt.via_mqtt {
            out[12] |= 0x10;
        }
        out[14] = pkt.next_hop;
        out[15] = self.node_id as u8;
        Some(out)
    }

    /// Answer to a traceroute addressed to this node.
    pub fn create_traceroute_reply(&mut self, pkt: &MeshPacket) -> Option<Vec<u8, 256>> {
        let route = self.alter_traceroute(pkt)?;
        self.create_data_packet(pkt.from, PortNum::Traceroute, &route, pkt.id, false, pkt.channel)
    }

    /// FromRadio routing error for the app: packet `request_id` failed.
    pub fn encode_app_nak(&mut self, request_id: u32, error: u8) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        let nak = MeshPacket {
            from: self.node_id,
            to: self.node_id,
            id: self.next_packet_id(),
            hop_limit: 0,
            priority: Priority::Ack,
            payload: PacketPayload::Decoded(DataPayload {
                port: PortNum::Routing,
                port_num: PortNum::Routing as u32,
                payload: Vec::from_slice(&[0x18, error]).ok()?,
                request_id,
                ..Default::default()
            }),
            ..Default::default()
        };
        encode_fromradio_packet(&nak)
    }

    /// True while the config download still has nodes (or its closing
    /// config_complete) to hand over.
    pub fn dump_pending(&self) -> bool {
        self.dump_cursor.is_some() || self.pending_complete.is_some()
    }

    /// Next lazily generated frame of the config download: one stored node
    /// per call, then config_complete. The main loop paces these so a slow
    /// link (BLE) is never flooded.
    #[inline(never)]
    pub fn poll_dump(&mut self) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        while let Some(i) = self.dump_cursor {
            match self.db.nodes.get(i) {
                Some(n) => {
                    self.dump_cursor = Some(i + 1);
                    if n.num == self.node_id {
                        continue;
                    }
                    let info = nodedb::NodeDb::encode_node_info(n, self.node_last_heard(n));
                    return from_radio(4, &info.0);
                }
                None => self.dump_cursor = None,
            }
        }
        let id = self.pending_complete.take()?;
        self.encode_config_complete(id)
    }

    pub fn new(node_id: u32) -> Self {
        Self {
            node_id,
            primary_channel: Channel::default(),
            secondary_channels: [None, None, None, None, None, None, None],
            last_packet_id: 0,
            rx_count: 0,
            tx_count: 0,
            position: None,
            user: None,
            long_name: {
                use core::fmt::Write;
                let mut n = heapless::String::new();
                let _ = write!(n, "Igigi {:04x}", node_id & 0xFFFF);
                n
            },
            short_name: {
                use core::fmt::Write;
                let mut n = heapless::String::new();
                let _ = write!(n, "{:04x}", node_id & 0xFFFF);
                n
            },
            owner_dirty: false,
            db: nodedb::NodeDb::new(),
            settings: settings::Settings::default(),
            now_ms: 0,
            time_base: None,
            time_trusted: false,
            private_key: None,
            public_key: None,
            metrics: OwnMetrics::default(),
            dump_cursor: None,
            pending_complete: None,
            radio_dirty: false,
            reboot_in_secs: None,
            announce_user: false,
            announce_position: false,
            nonce_state: node_id ^ 0x9E37_79B9,
            config_requests: 0,
            parser: MeshtasticParser::new(),
            pending_responses: heapless::Deque::new(),
            config_request_id: 0,
            config_channel_index: 0,
        }
    }


    pub fn set_channel_key(&mut self, psk: &[u8]) {
        self.primary_channel.set_key(psk);
    }


    pub fn next_packet_id(&mut self) -> u32 {
        self.last_packet_id = self.last_packet_id.wrapping_add(1);
        if self.last_packet_id == 0 {
            self.last_packet_id = 1;
        }
        self.last_packet_id
    }

    /// Start the packet-id sequence at a random point, like stock firmware.
    /// Sequential-from-1 ids repeat on every boot, and neighbours that saw an
    /// id before (even in a packet they failed to decode) silently drop the
    /// "duplicate" -- Igigi's first transmissions after each reboot were
    /// discarded by real nodes exactly this way.
    pub fn seed_packet_id(&mut self, seed: u32) {
        self.last_packet_id = if seed == 0 { 1 } else { seed };
    }


    #[inline(never)]
    pub fn process_lora_packet(&mut self, data: &[u8], rssi: i32, snr: f32) -> Option<MeshPacket> {
        if data.len() <= LORA_HEADER_SIZE {
            return None;
        }
        let mut packet = packet::parse_lora_packet(data)?;
        packet.rx_rssi = rssi;
        packet.rx_snr = snr;
        packet.rx_time = self.epoch_now();

        let decrypted = self.decrypt_packet(&packet)?;

        self.rx_count += 1;
        self.learn_from(&decrypted);

        Some(decrypted)
    }


    #[inline(never)]
    fn decrypt_packet(&self, packet: &MeshPacket) -> Option<MeshPacket> {
        let mut result = packet.clone();
        let encrypted = match packet.payload {
            PacketPayload::Encrypted(ref e) => e,
            _ => return Some(result),
        };

        // Public-key direct message to us (stock tries this first): channel
        // hash byte 0, and we know the sender's key.
        if packet.channel == 0 && packet.to == self.node_id && encrypted.len() > pkc::PKC_OVERHEAD {
            if let (Some(private), Some(key)) = (
                self.private_key.as_ref(),
                self.db.get(packet.from).and_then(|n| n.public_key()),
            ) {
                if let Some(plain) = pkc::decrypt(private, &key, packet.from, packet.id, encrypted) {
                    if let Some(data) = protobuf::decode_data(&plain) {
                        if data.port_num != 0 {
                            result.payload = PacketPayload::Decoded(data);
                            result.channel = 0;
                            result.pki_encrypted = true;
                            return Some(result);
                        }
                    }
                }
            }
        }

        // packet.channel carries the channel hash; try every channel with
        // that hash and accept the one whose key yields a valid Data.
        for index in 0..8u8 {
            let ch = match index {
                0 => &self.primary_channel,
                n => match self.secondary_channels[n as usize - 1].as_ref() {
                    Some(c) => c,
                    None => continue,
                },
            };
            if ch.hash() != packet.channel {
                continue;
            }
            if let Some(plain) = ch.decrypt(packet.id, packet.from, encrypted) {
                if let Some(data) = protobuf::decode_data(&plain) {
                    if data.port_num != 0 {
                        result.payload = PacketPayload::Decoded(data);
                        result.channel = index;
                        return Some(result);
                    }
                }
            }
        }

        // Not ours to read: stays encrypted (still relayed and reported).
        Some(result)
    }


    pub fn create_packet(
        &mut self,
        to: u32,
        port: PortNum,
        payload: &[u8],
        want_ack: bool,
    ) -> Option<Vec<u8, 256>> {
        // Addressing lives in the LoRa header; stock firmware sends the inner
        // Data with dest/source zeroed, so leave them out here too.
        let data = DataPayload {
            port,
            payload: Vec::from_slice(payload).ok()?,
            bitfield: Some(0),
            ..Default::default()
        };
        let encoded = protobuf::encode_data(&data)?;
        let hops = self.settings.hop_limit;
        self.create_packet_raw(to, 0, 0, hops, want_ack, &encoded)
    }


    pub fn create_text_message(&mut self, to: u32, text: &str) -> Option<Vec<u8, 256>> {
        self.create_packet(to, PortNum::TextMessage, text.as_bytes(), true)
    }


    pub fn create_position_packet(&mut self) -> Option<Vec<u8, 256>> {
        self.create_own_position_packet(0xFFFF_FFFF, 0)
    }


    pub fn create_node_info_packet(&mut self) -> Option<Vec<u8, 256>> {
        self.create_node_info_to(0xFFFFFFFF, 0, false)
    }

    /// Our User record for the mesh; `request_id` is set when this answers
    /// another node's request; `want_replies` asks every node in range to
    /// answer with its own NodeInfo (how stock firmware discovers neighbours).
    pub fn create_node_info_to(
        &mut self,
        to: u32,
        request_id: u32,
        want_replies: bool,
    ) -> Option<Vec<u8, 256>> {
        let user = self.encode_user();
        self.create_data_packet(to, PortNum::NodeInfo, &user, request_id, want_replies, 0)
    }

    /// Routing ACK for a packet another node sent us with want_ack:
    /// Data { portnum = ROUTING, payload = Routing { error_reason = NONE },
    /// request_id = the packet being acknowledged }.
    pub fn create_ack(&mut self, to: u32, request_id: u32, channel_index: u8) -> Option<Vec<u8, 256>> {
        self.create_data_packet(to, PortNum::Routing, &[0x18, 0x00], request_id, false, channel_index)
    }

    /// Would a packet with this Data go out under public-key encryption?
    /// Stock rule: a direct message to a node whose key we know, except the
    /// ports that must stay readable by relays.
    fn pkc_key_for(&self, to: u32, data: &[u8]) -> Option<[u8; 32]> {
        if to == 0xFFFF_FFFF || to == 0 || self.private_key.is_none() {
            return None;
        }
        let port = pb::find_num(data, 1).unwrap_or(0) as u32;
        if matches!(port, 3 | 4 | 5 | 70) {
            return None;
        }
        if data.len() + pkc::PKC_OVERHEAD + LORA_HEADER_SIZE > 255 {
            return None;
        }
        self.db.get(to).and_then(|n| n.public_key())
    }

    fn next_nonce(&mut self) -> u32 {
        // xorshift32: unpredictability is not needed (the CCM nonce also
        // carries the packet id and sender), only variation.
        let mut x = self.nonce_state ^ self.now_ms.rotate_left(13) ^ self.last_packet_id;
        if x == 0 {
            x = 0x1234_5678;
        }
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.nonce_state = x;
        x
    }

    /// Encrypt and frame an already-encoded Data message. Used for packets
    /// from the app so its packet id and every Data field (reply id, emoji,
    /// want_response, ...) reach the mesh exactly as the app wrote them --
    /// the id is what delivery acknowledgements are matched on.
    #[inline(never)]
    pub fn create_packet_raw(
        &mut self,
        to: u32,
        id: u32,
        channel_index: u8,
        hop_limit: u8,
        want_ack: bool,
        data: &[u8],
    ) -> Option<Vec<u8, 256>> {
        let id = if id != 0 { id } else { self.next_packet_id() };
        let (encrypted, hash): (Vec<u8, 256>, u8) = match self.pkc_key_for(to, data) {
            Some(key) => {
                let extra = self.next_nonce();
                let private = self.private_key?;
                let enc = pkc::encrypt(&private, &key, self.node_id, id, extra, data)?;
                (Vec::from_slice(&enc).ok()?, 0)
            }
            None => {
                let channel = self.channel_by_index(channel_index);
                (channel.encrypt(id, self.node_id, data)?, channel.hash())
            }
        };
        let lora_packet = packet::build_lora_packet(
            self.node_id,
            to,
            id,
            hash,
            hop_limit.min(7),
            want_ack,
            &encrypted,
        )?;
        self.tx_count += 1;
        Some(lora_packet)
    }

    /// FromRadio routing ACK for the app: "packet `request_id` was heard".
    pub fn encode_app_ack(&mut self, request_id: u32) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        let ack = MeshPacket {
            from: self.node_id,
            to: self.node_id,
            channel: 0,
            id: self.next_packet_id(),
            hop_limit: 0,
            want_ack: false,
            priority: Priority::Ack,
            rx_time: 0,
            rx_snr: 0.0,
            rx_rssi: 0,
            hop_start: 0,
            via_mqtt: false,
            relay_node: 0,
            next_hop: 0,
            pki_encrypted: false,
            payload: PacketPayload::Decoded(DataPayload {
                port: PortNum::Routing,
                port_num: PortNum::Routing as u32,
                // Routing { error_reason: NONE }, written out as stock does:
                // clients look the field up and fail when it is absent.
                payload: Vec::from_slice(&[0x18, 0x00]).ok()?,
                want_response: false,
                dest: 0,
                source: 0,
                request_id,
                reply_id: 0,
                emoji: 0,
                ..Default::default()
            }),
        };
        encode_fromradio_packet(&ack)
    }

    /// Owner names as one blob for persistent storage: long \0 short.
    pub fn owner_blob(&self) -> Vec<u8, 48> {
        let mut b = Vec::new();
        let _ = b.extend_from_slice(self.long_name.as_bytes());
        let _ = b.push(0);
        let _ = b.extend_from_slice(self.short_name.as_bytes());
        b
    }

    pub fn load_owner(&mut self, blob: &[u8]) {
        let mut parts = blob.splitn(2, |&c| c == 0);
        if let (Some(l), Some(s)) = (parts.next(), parts.next()) {
            // Default name from before the firmware was renamed.
            match l.strip_prefix(b"LunarCore ") {
                Some(rest) => self.set_owner_names(&[b"Igigi ", rest].concat(), s),
                None => self.set_owner_names(l, s),
            }
        }
    }

    fn set_owner_names(&mut self, long: &[u8], short: &[u8]) {
        fn fit<const N: usize>(src: &[u8]) -> Option<heapless::String<N>> {
            let t = core::str::from_utf8(src).ok()?;
            let mut out = heapless::String::new();
            for c in t.chars() {
                if out.push(c).is_err() {
                    break;
                }
            }
            if out.is_empty() { None } else { Some(out) }
        }
        if let Some(l) = fit::<39>(long) {
            self.long_name = l;
        }
        if let Some(sh) = fit::<4>(short) {
            self.short_name = sh;
        }
    }

    /// AdminMessage.set_owner: a User message with long_name(2)/short_name(3).
    fn apply_set_owner(&mut self, user: &[u8]) {
        let mut long: &[u8] = &[];
        let mut short: &[u8] = &[];
        let mut i = 0;
        while i < user.len() {
            let tag = user[i];
            i += 1;
            match tag & 0x07 {
                0 => {
                    let (_, c) = decode_varint(&user[i..]);
                    i += c;
                }
                2 => {
                    let (len, c) = decode_varint(&user[i..]);
                    i += c;
                    let end = match i.checked_add(len as usize) {
                        Some(e) if e <= user.len() => e,
                        _ => return,
                    };
                    match tag >> 3 {
                        2 => long = &user[i..end],
                        3 => short = &user[i..end],
                        _ => {}
                    }
                    i = end;
                }
                5 => i += 4,
                1 => i += 8,
                _ => return,
            }
        }
        self.set_owner_names(long, short);
        self.owner_dirty = true;
    }


    pub fn parse_serial_frame(&self, data: &[u8]) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        if data.len() < 4 {
            return None;
        }

        if data[0] != SERIAL_SYNC[0] || data[1] != SERIAL_SYNC[1] {
            return None;
        }

        let len = u16::from_be_bytes([data[2], data[3]]) as usize;
        if data.len() < 4 + len {
            return None;
        }

        let mut payload = Vec::new();
        payload.extend_from_slice(&data[4..4 + len]).ok()?;
        Some(payload)
    }


    pub fn build_serial_frame(&self, payload: &[u8]) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        let mut frame = Vec::new();
        frame.push(SERIAL_SYNC[0]).ok()?;
        frame.push(SERIAL_SYNC[1]).ok()?;
        let len_bytes = (payload.len() as u16).to_be_bytes();
        frame.push(len_bytes[0]).ok()?;
        frame.push(len_bytes[1]).ok()?;
        frame.extend_from_slice(payload).ok()?;
        Some(frame)
    }


    pub fn feed_serial(&mut self, byte: u8) -> Option<MeshtasticFrame> {
        self.parser.feed(byte)
    }


    pub fn build_lora_packet(&mut self, frame: &MeshtasticFrame) -> Option<Vec<u8, 256>> {
        let pkt = parse_toradio_meshpacket(&frame.payload)?;
        self.create_packet(pkt.to, pkt.port, &pkt.payload, pkt.want_ack)
    }

    #[allow(dead_code)]
    fn build_lora_packet_legacy(&mut self, frame: &MeshtasticFrame) -> Option<Vec<u8, 256>> {

        if frame.payload.is_empty() {
            return None;
        }


        let payload = &frame.payload;


        if payload.len() < 2 {
            return None;
        }

        if payload[0] != 0x0A {

            return None;
        }

        let mesh_packet_len = payload[1] as usize;
        if payload.len() < 2 + mesh_packet_len {
            return None;
        }

        let mesh_packet_data = &payload[2..2 + mesh_packet_len];


        let mut to: u32 = 0xFFFFFFFF;
        let mut channel: u8 = 0;
        let mut want_ack = false;
        let mut hop_limit = DEFAULT_HOP_LIMIT;
        let mut inner_payload: Option<Vec<u8, MAX_LORA_PAYLOAD>> = None;
        let mut port = PortNum::Unknown;

        let mut idx = 0;
        while idx < mesh_packet_data.len() {
            let tag = mesh_packet_data[idx];
            idx += 1;
            if idx >= mesh_packet_data.len() {
                break;
            }

            let field_num = tag >> 3;
            let wire_type = tag & 0x07;

            match (field_num, wire_type) {

                (2, 0) => {
                    let (val, consumed) = decode_varint(&mesh_packet_data[idx..]);
                    to = val as u32;
                    idx += consumed;
                }

                (4, 0) => {
                    let (val, consumed) = decode_varint(&mesh_packet_data[idx..]);
                    channel = val as u8;
                    idx += consumed;
                }

                (6, 0) => {
                    let (val, consumed) = decode_varint(&mesh_packet_data[idx..]);
                    hop_limit = val as u8;
                    idx += consumed;
                }

                (7, 0) => {
                    let (val, consumed) = decode_varint(&mesh_packet_data[idx..]);
                    want_ack = val != 0;
                    idx += consumed;
                }

                (8, 2) => {
                    if idx >= mesh_packet_data.len() {
                        break;
                    }
                    let len = mesh_packet_data[idx] as usize;
                    idx += 1;
                    if idx + len > mesh_packet_data.len() {
                        break;
                    }
                    let data_msg = &mesh_packet_data[idx..idx + len];

                    let mut data_idx = 0;
                    while data_idx < data_msg.len() {
                        let dtag = data_msg[data_idx];
                        data_idx += 1;
                        if data_idx >= data_msg.len() {
                            break;
                        }
                        let dfield = dtag >> 3;
                        let dwire = dtag & 0x07;
                        match (dfield, dwire) {

                            (1, 0) => {
                                let (val, consumed) = decode_varint(&data_msg[data_idx..]);
                                port = PortNum::from(val as u32);
                                data_idx += consumed;
                            }

                            (2, 2) => {
                                if data_idx >= data_msg.len() {
                                    break;
                                }
                                let plen = data_msg[data_idx] as usize;
                                data_idx += 1;
                                if data_idx + plen > data_msg.len() {
                                    break;
                                }
                                let mut p = Vec::new();
                                let _ = p.extend_from_slice(&data_msg[data_idx..data_idx + plen]);
                                inner_payload = Some(p);
                                data_idx += plen;
                            }

                            (_, 0) => {
                                let (_, consumed) = decode_varint(&data_msg[data_idx..]);
                                data_idx += consumed;
                            }
                            (_, 2) => {
                                if data_idx >= data_msg.len() {
                                    break;
                                }
                                let skip_len = data_msg[data_idx] as usize;
                                data_idx += 1 + skip_len;
                            }
                            _ => break,
                        }
                    }
                    idx += len;
                }

                (_, 0) => {
                    let (_, consumed) = decode_varint(&mesh_packet_data[idx..]);
                    idx += consumed;
                }
                (_, 2) => {
                    if idx >= mesh_packet_data.len() {
                        break;
                    }
                    let skip_len = mesh_packet_data[idx] as usize;
                    idx += 1 + skip_len;
                }
                _ => break,
            }
        }


        let payload_data = inner_payload?;


        self.create_packet(to, port, &payload_data, want_ack)
    }


    pub fn reset_parser(&mut self) {
        self.parser.reset();
    }


    #[inline(never)]
    pub fn process_toradio(&mut self, frame: &MeshtasticFrame) -> Option<ToRadioResponse> {
        if frame.payload.is_empty() {
            return None;
        }

        let payload = &frame.payload;
        if payload.len() < 2 {
            return None;
        }

        let field_tag = payload[0];
        let field_num = field_tag >> 3;
        let wire_type = field_tag & 0x07;

        match (field_num, wire_type) {

            (1, 2) => {
                let pkt = parse_toradio_meshpacket(payload)?;
                if pkt.port == PortNum::Position {
                    self.note_app_position(&pkt.payload);
                }
                if pkt.to == self.node_id {
                    // Addressed to this node: answer locally instead of
                    // transmitting to ourselves over LoRa.
                    self.handle_local_packet(&pkt)
                } else {
                    // The app's send-queue logic waits for a QueueStatus after
                    // every enqueued packet; without it, sends stall.
                    if let Some(qs) = self.encode_queue_status(pkt.id) {
                        let _ = self.pending_responses.push_front(qs);
                    }
                    // Stock adds the Data bitfield to everything it sends;
                    // receivers use it to trust hop counts.
                    let mut data = pkt.data_raw.clone();
                    if pb::find_num(&data, 9).is_none() {
                        let _ = data.extend_from_slice(&[0x48, (pkt.want_response as u8) << 1]);
                    }
                    let hops = if pkt.hop_limit == 0 { self.settings.hop_limit } else { pkt.hop_limit };
                    self.create_packet_raw(pkt.to, pkt.id, pkt.channel, hops, pkt.want_ack, &data)
                        .map(ToRadioResponse::LoRaPacket)
                }
            }


            (3, 0) => {
                let (config_id, _) = decode_varint(&payload[1..]);
                self.build_config_response(config_id as u32)
            }


            (4, 0) => {

                self.reset_parser();
                None
            }

            _ => None,
        }
    }

    /// A Position the app sent (its phone's GPS): carries the time, and
    /// becomes our own position unless a fixed one is set.
    fn note_app_position(&mut self, position: &[u8]) {
        if let Some(t) = pb::find_num(position, 4) {
            self.set_time(t as u32, true);
        }
        let has_fix = pb::find_num(position, 1).is_some() && pb::find_num(position, 2).is_some();
        if has_fix && !self.settings.fixed_position && position.len() <= 96 {
            self.settings.position = position.to_vec();
        }
    }

    /// Queue a reply packet (from this node) for the app, ahead of anything
    /// else waiting.
    fn queue_local_reply(&mut self, to: u32, port: PortNum, payload: &[u8], request_id: u32, priority: Priority) {
        let payload = match Vec::from_slice(payload) {
            Ok(p) => p,
            Err(_) => return,
        };
        let response = MeshPacket {
            from: self.node_id,
            to,
            id: self.next_packet_id(),
            hop_limit: 0,
            priority,
            rx_time: self.epoch_now(),
            payload: PacketPayload::Decoded(DataPayload {
                port,
                port_num: port as u32,
                payload,
                request_id,
                ..Default::default()
            }),
            ..Default::default()
        };
        if let Some(encoded) = encode_fromradio_packet(&response) {
            let _ = self.pending_responses.push_front(encoded);
        }
    }

    /// Handle a MeshPacket the app addressed to this node: queue a QueueStatus,
    /// an implicit routing ACK (so sends show as delivered), and answer
    /// requests (node info, position, telemetry, admin) locally. These jump
    /// ahead of any still-pending config frames so the app sees them before
    /// its retransmit timers fire.
    #[inline(never)]
    fn handle_local_packet(&mut self, pkt: &ParsedToRadioPacket) -> Option<ToRadioResponse> {
        let reply_to = if pkt.from != 0 { pkt.from } else { self.node_id };

        if pkt.want_response {
            match pkt.port {
                PortNum::NodeInfo => {
                    let user = self.encode_user();
                    self.queue_local_reply(reply_to, PortNum::NodeInfo, &user, pkt.id, Priority::Default);
                }
                PortNum::Position => {
                    if let Some(pos) = self.own_position().map(|p| p.to_vec()) {
                        self.queue_local_reply(reply_to, PortNum::Position, &pos, pkt.id, Priority::Default);
                    }
                }
                PortNum::Telemetry => {
                    let t = self.encode_own_telemetry();
                    self.queue_local_reply(reply_to, PortNum::Telemetry, &t, pkt.id, Priority::Default);
                }
                _ => {}
            }
        }

        // Admin: the app blocks its connection flow on the GETs (it retries
        // canned-messages/ringtone and disconnects if unanswered); the SETs
        // are applied here and saved by the main loop.
        if pkt.port == PortNum::Admin && !pkt.payload.is_empty() {
            let mut resp = pb::W::new();
            let payload = pkt.payload.clone();
            for (field, v) in pb::R::new(&payload) {
                match field {
                    // get_channel_request carries index + 1
                    1 => {
                        let idx = (v.as_u32() as usize).saturating_sub(1);
                        resp.msg(2, &self.settings.encode_channel(idx));
                    }
                    3 => {
                        resp.bytes(4, &self.encode_user());
                    }
                    5 => {
                        let section = (v.as_u32().min(20) as u8) + 1;
                        resp.msg(6, &self.settings.encode_config(section, self.public_key.as_ref()));
                    }
                    7 => {
                        let mut module = pb::W::new();
                        module.bytes(v.as_u32().min(30) + 1, &[]);
                        resp.msg(8, &module);
                    }
                    10 => {
                        resp.bytes(11, b"");
                    }
                    12 => {
                        resp.bytes(13, &self.encode_metadata_body());
                    }
                    14 => {
                        resp.bytes(15, b"");
                    }
                    16 => {
                        resp.bytes(17, b"");
                    }
                    32 => self.apply_set_owner(v.as_bytes()),
                    33 => {
                        let a = self.settings.apply_set_channel(v.as_bytes());
                        if a.channels {
                            self.sync_channels();
                        }
                        self.radio_dirty |= a.radio;
                    }
                    34 => {
                        let role = self.settings.role;
                        let a = self.settings.apply_set_config(v.as_bytes());
                        if a.radio {
                            // The default channel name follows the preset.
                            self.sync_channels();
                        }
                        self.radio_dirty |= a.radio;
                        self.announce_user |= role != self.settings.role;
                    }
                    38 => self.db.remove(v.as_u32()),
                    39 | 40 => {
                        if let Some(n) = self.db.get_mut(v.as_u32()) {
                            n.favorite = field == 39;
                            self.db.dirty = true;
                            self.db.dirty_new = true;
                        }
                    }
                    41 => {
                        self.settings.set_fixed_position(v.as_bytes());
                        self.announce_position = true;
                    }
                    42 => self.settings.remove_fixed_position(),
                    43 => self.set_time(v.as_u32(), true),
                    47 | 48 => {
                        if let Some(n) = self.db.get_mut(v.as_u32()) {
                            n.ignored = field == 47;
                            self.db.dirty = true;
                            self.db.dirty_new = true;
                        }
                    }
                    // factory_reset_device / factory_reset_config
                    94 | 99 => {
                        self.settings = settings::Settings::default();
                        self.settings.dirty = true;
                        self.db.clear();
                        self.sync_channels();
                        self.radio_dirty = true;
                        self.reboot_in_secs = Some(3);
                    }
                    // reboot_seconds
                    97 => {
                        let secs = v.as_u64() as i64 as i32;
                        if secs >= 0 {
                            self.reboot_in_secs = Some(secs.clamp(1, 600) as u32);
                        }
                    }
                    100 => self.db.clear(),
                    _ => {}
                }
            }
            if !resp.is_empty() {
                self.queue_local_reply(reply_to, PortNum::Admin, &resp.0, pkt.id, Priority::Reliable);
            }
        }

        // Implicit ACK: Routing{} (error NONE) with request_id = packet id
        if pkt.id != 0 {
            self.queue_local_reply(reply_to, PortNum::Routing, &[], pkt.id, Priority::Ack);
        }

        // QueueStatus first: the app's send path blocks on it
        if let Some(qs) = self.encode_queue_status(pkt.id) {
            let _ = self.pending_responses.push_front(qs);
        }

        self.pending_responses.pop_front().map(ToRadioResponse::FromRadio)
    }

    /// FromRadio { queueStatus } (field 11): QueueStatus { res(1)=0, free(2),
    /// maxlen(3), mesh_packet_id(4) }. Sent after every ToRadio packet.
    fn encode_queue_status(&self, packet_id: u32) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        let mut qs = pb::W::new();
        qs.varint(2, 16).varint(3, 16).varint_nz(4, packet_id as u64);
        from_radio(11, &qs.0)
    }

    #[inline(never)]
    fn build_config_response(&mut self, config_id: u32) -> Option<ToRadioResponse> {
        // Nonces used by the phone apps to request partial dumps (PhoneAPI):
        const NONCE_ONLY_CONFIG: u32 = 69420;
        const NONCE_ONLY_DB: u32 = 69421;

        self.pending_responses.clear();
        self.dump_cursor = None;
        self.pending_complete = None;
        self.config_request_id = config_id;
        self.config_channel_index = 0;

        // Same order as stock PhoneAPI: my_info, own node, metadata,
        // channels, config, moduleConfig, the other nodes, config_complete.
        if config_id != NONCE_ONLY_DB {
            if let Some(my_info) = self.encode_privacy_myinfo() {
                let _ = self.pending_responses.push_back(my_info);
            }
        }
        if let Some(node_info) = self.encode_privacy_nodeinfo() {
            let _ = self.pending_responses.push_back(node_info);
        }
        if config_id != NONCE_ONLY_DB {
            if let Some(metadata) = self.encode_device_metadata() {
                let _ = self.pending_responses.push_back(metadata);
            }

            for i in 0..8u8 {
                if let Some(channel_config) = self.encode_channel_config(i) {
                    let _ = self.pending_responses.push_back(channel_config);
                }
            }

            // Config sections: device, position, power, network, display, lora,
            // bluetooth, security
            for section in 1..=8u8 {
                if let Some(config) = self.encode_config_section(section) {
                    let _ = self.pending_responses.push_back(config);
                }
            }

            // ModuleConfig sections: mqtt … paxcounter, all defaults
            for section in 1..=13u8 {
                if let Some(module) = self.encode_module_config_section(section) {
                    let _ = self.pending_responses.push_back(module);
                }
            }
        }

        if config_id != NONCE_ONLY_CONFIG {
            // Every node heard so far follows, one frame at a time.
            self.dump_cursor = Some(0);
        }
        self.pending_complete = Some(config_id);
        self.config_requests = self.config_requests.wrapping_add(1);

        self.pending_responses.pop_front().map(ToRadioResponse::FromRadio)
    }


    /// Next queued reply for the app (not the paced node dump: `poll_dump`).
    pub fn poll_pending_response(&mut self) -> Option<ToRadioResponse> {
        self.pending_responses.pop_front().map(ToRadioResponse::FromRadio)
    }


    pub fn has_pending_responses(&self) -> bool {
        !self.pending_responses.is_empty()
    }


    pub fn pending_response_count(&self) -> usize {
        self.pending_responses.len()
    }


    fn encode_privacy_myinfo(&self) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        // MyNodeInfo: my_node_num(1), reboot_count(8), min_app_version(11),
        // nodedb_count(15)
        let mut my_info = pb::W::new();
        my_info
            .varint(1, self.node_id as u64)
            .varint(8, 1)
            .varint(11, 20300)
            .varint(15, self.db.len() as u64 + 1);
        from_radio(3, &my_info.0)
    }

    /// DeviceMetadata message body (also used for admin get_device_metadata).
    fn encode_metadata_body(&self) -> Vec<u8, 64> {
        let mut meta = pb::W::new();
        meta.bytes(1, b"2.6.4.igigi")
            .varint(2, 23)
            .boolean(5, true)
            .varint_nz(7, self.settings.role as u64)
            .varint(9, 110) // HELTEC_V4
            .boolean(11, self.public_key.is_some());
        Vec::from_slice(&meta.0).unwrap_or_default()
    }

    /// FromRadio { metadata } — DeviceMetadata (field 13). The phone apps use
    /// firmware_version for compatibility checks during config download.
    fn encode_device_metadata(&self) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        from_radio(13, &self.encode_metadata_body())
    }

    /// FromRadio { config { <section> } } — Config is FromRadio field 5.
    fn encode_config_section(&self, section: u8) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        let config = self.settings.encode_config(section, self.public_key.as_ref());
        from_radio(5, &config.0)
    }

    /// FromRadio { moduleConfig { <section> } } — ModuleConfig is FromRadio
    /// field 9; sections mqtt=1 … paxcounter=13, all defaults.
    fn encode_module_config_section(&self, section: u8) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        let mut module = pb::W::new();
        module.bytes(section as u32, &[]);
        from_radio(9, &module.0)
    }


    /// Encode our User protobuf (id, names, hw_model, role, public key).
    pub fn encode_user(&self) -> Vec<u8, 128> {
        let id_str = format_node_id(self.node_id);
        let mut user = pb::W::new();
        user.bytes(1, id_str.as_bytes())
            .bytes(2, self.long_name.as_bytes())
            .bytes(3, self.short_name.as_bytes())
            .varint(5, 110) // HELTEC_V4
            .varint_nz(7, self.settings.role as u64);
        if let Some(k) = self.public_key.as_ref() {
            user.bytes(8, k);
        }
        Vec::from_slice(&user.0).unwrap_or_default()
    }

    /// FromRadio { node_info } for this node itself.
    fn encode_privacy_nodeinfo(&self) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        let mut node_info = pb::W::new();
        node_info.varint(1, self.node_id as u64).bytes(2, &self.encode_user());
        if let Some(pos) = self.own_position() {
            node_info.bytes(3, pos);
        }
        node_info.fixed32(5, self.epoch_now()).bytes(6, &self.own_device_metrics());
        from_radio(4, &node_info.0)
    }


    fn encode_channel_config(&self, index: u8) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        from_radio(10, &self.settings.encode_channel(index as usize).0)
    }


    fn encode_config_complete(&self, config_id: u32) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        // FromRadio.config_complete_id = field 7
        let mut w = pb::W::new();
        w.varint(7, config_id as u64);
        Vec::from_slice(&w.0).ok()
    }


    pub fn handle_admin_message(&mut self, payload: &[u8]) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        if payload.is_empty() {
            return None;
        }


        let tag = payload[0];
        let field_num = tag >> 3;

        match field_num {

            1 => self.encode_privacy_myinfo(),


            7 => self.encode_privacy_nodeinfo(),


            5 => {

                None
            }


            6 => {

                None
            }


            _ => None,
        }
    }
}


fn format_node_id(node_id: u32) -> heapless::String<16> {
    let mut s = heapless::String::new();
    let _ = s.push('!');

    for i in (0..8).rev() {
        let nibble = (node_id >> (i * 4)) & 0xF;
        let c = if nibble < 10 { b'0' + nibble as u8 } else { b'a' + (nibble - 10) as u8 };
        let _ = s.push(c as char);
    }
    s
}


pub enum ToRadioResponse {

    LoRaPacket(Vec<u8, 256>),

    FromRadio(Vec<u8, MAX_MESSAGE_SIZE>),
}


fn decode_varint(data: &[u8]) -> (u64, usize) {
    let mut result: u64 = 0;
    let mut shift = 0;
    let mut consumed = 0;

    for &byte in data {
        consumed += 1;
        result |= ((byte & 0x7F) as u64) << shift;
        if byte & 0x80 == 0 {
            break;
        }
        shift += 7;
        if shift >= 64 {
            break;
        }
    }

    (result, consumed)
}


fn encode_varint<const N: usize>(value: u64, buf: &mut Vec<u8, N>) -> bool {
    let mut v = value;
    loop {
        let byte = (v & 0x7F) as u8;
        v >>= 7;
        if v == 0 {
            return buf.push(byte).is_ok();
        } else {
            if buf.push(byte | 0x80).is_err() {
                return false;
            }
        }
    }
}


fn encode_sint32<const N: usize>(value: i32, buf: &mut Vec<u8, N>) -> bool {
    let encoded = ((value << 1) ^ (value >> 31)) as u32;
    encode_varint(encoded as u64, buf)
}


fn write_tag<const N: usize>(field: u32, wire_type: u8, buf: &mut Vec<u8, N>) -> bool {
    let tag = (field << 3) | (wire_type as u32);
    encode_varint(tag as u64, buf)
}


const WIRE_VARINT: u8 = 0;
const WIRE_32BIT: u8 = 5;
const WIRE_LEN: u8 = 2;


/// A ToRadio MeshPacket parsed from the phone app (BLE write or serial frame).
pub struct ParsedToRadioPacket {
    pub from: u32,
    pub to: u32,
    pub channel: u8,
    pub id: u32,
    pub want_ack: bool,
    pub port: PortNum,
    pub payload: Vec<u8, MAX_LORA_PAYLOAD>,
    pub want_response: bool,
    /// The Data message exactly as the app encoded it.
    pub data_raw: Vec<u8, MAX_LORA_PAYLOAD>,
    pub hop_limit: u8,
}

/// Parse ToRadio { packet: MeshPacket } per the real protobuf schema:
/// MeshPacket: from(1,fixed32) to(2,fixed32) channel(3,varint)
///             decoded(4,len) encrypted(5,len) id(6,fixed32) …
///             hop_limit(9,varint) want_ack(10,varint)
/// Data: portnum(1,varint) payload(2,len) want_response(3,varint) …
pub fn parse_toradio_meshpacket(payload: &[u8]) -> Option<ParsedToRadioPacket> {
    if payload.len() < 2 || payload[0] != 0x0A {
        return None;
    }
    let (mp_len, consumed) = decode_varint(&payload[1..]);
    let start = 1 + consumed;
    let end = start.checked_add(mp_len as usize)?;
    if end > payload.len() {
        return None;
    }
    let mp = &payload[start..end];

    let mut pkt = ParsedToRadioPacket {
        from: 0,
        to: 0xFFFFFFFF,
        channel: 0,
        id: 0,
        want_ack: false,
        port: PortNum::Unknown,
        payload: Vec::new(),
        want_response: false,
        data_raw: Vec::new(),
        hop_limit: 0,
    };

    let mut idx = 0;
    while idx < mp.len() {
        let tag = mp[idx];
        idx += 1;
        let field = tag >> 3;
        let wire = tag & 0x07;
        match wire {
            0 => {
                let (val, consumed) = decode_varint(&mp[idx..]);
                idx += consumed;
                match field {
                    3 => pkt.channel = val as u8,
                    9 => pkt.hop_limit = (val as u8).min(7),
                    10 => pkt.want_ack = val != 0,
                    _ => {}
                }
            }
            5 => {
                if idx + 4 > mp.len() {
                    return None;
                }
                let val = u32::from_le_bytes([mp[idx], mp[idx + 1], mp[idx + 2], mp[idx + 3]]);
                idx += 4;
                match field {
                    1 => pkt.from = val,
                    2 => pkt.to = val,
                    6 => pkt.id = val,
                    _ => {}
                }
            }
            2 => {
                let (len, consumed) = decode_varint(&mp[idx..]);
                idx += consumed;
                let sub_end = idx.checked_add(len as usize)?;
                if sub_end > mp.len() {
                    return None;
                }
                if field == 4 {
                    // Data submessage
                    let data = &mp[idx..sub_end];
                    pkt.data_raw.clear();
                    let _ = pkt.data_raw.extend_from_slice(data);
                    let mut d = 0;
                    while d < data.len() {
                        let dtag = data[d];
                        d += 1;
                        let dfield = dtag >> 3;
                        let dwire = dtag & 0x07;
                        match dwire {
                            0 => {
                                let (val, consumed) = decode_varint(&data[d..]);
                                d += consumed;
                                match dfield {
                                    1 => pkt.port = PortNum::from(val as u32),
                                    3 => pkt.want_response = val != 0,
                                    _ => {}
                                }
                            }
                            5 => {
                                d += 4;
                            }
                            2 => {
                                let (plen, consumed) = decode_varint(&data[d..]);
                                d += consumed;
                                let p_end = d.checked_add(plen as usize)?;
                                if p_end > data.len() {
                                    return None;
                                }
                                if dfield == 2 {
                                    let _ = pkt.payload.extend_from_slice(&data[d..p_end]);
                                }
                                d = p_end;
                            }
                            1 => {
                                d += 8;
                            }
                            _ => return None,
                        }
                    }
                }
                idx = sub_end;
            }
            1 => {
                idx += 8;
            }
            _ => return None,
        }
    }

    Some(pkt)
}

pub fn encode_fromradio_packet(packet: &MeshPacket) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {

    let mut mesh_buf: Vec<u8, 300> = Vec::new();


    if packet.from != 0 {
        if !write_tag(1, WIRE_32BIT, &mut mesh_buf) { return None; }
        if mesh_buf.extend_from_slice(&packet.from.to_le_bytes()).is_err() { return None; }
    }


    if packet.to != 0 {
        if !write_tag(2, WIRE_32BIT, &mut mesh_buf) { return None; }
        if mesh_buf.extend_from_slice(&packet.to.to_le_bytes()).is_err() { return None; }
    }


    if packet.channel != 0 {
        if !write_tag(3, WIRE_VARINT, &mut mesh_buf) { return None; }
        if !encode_varint(packet.channel as u64, &mut mesh_buf) { return None; }
    }


    match &packet.payload {
        PacketPayload::Decoded(data) if !data.raw.is_empty() => {
            // Exactly what the sender encoded: nothing lost in translation.
            if !write_tag(4, WIRE_LEN, &mut mesh_buf) { return None; }
            if !encode_varint(data.raw.len() as u64, &mut mesh_buf) { return None; }
            if mesh_buf.extend_from_slice(&data.raw).is_err() { return None; }
        }
        PacketPayload::Decoded(data) => {

            let mut data_buf: Vec<u8, MAX_LORA_PAYLOAD> = Vec::new();


            let port = if data.port_num != 0 { data.port_num } else { data.port as u32 };
            if !write_tag(1, WIRE_VARINT, &mut data_buf) { return None; }
            if !encode_varint(port as u64, &mut data_buf) { return None; }


            if !data.payload.is_empty() {
                if !write_tag(2, WIRE_LEN, &mut data_buf) { return None; }
                if !encode_varint(data.payload.len() as u64, &mut data_buf) { return None; }
                if data_buf.extend_from_slice(&data.payload).is_err() { return None; }
            }


            if data.want_response {
                if !write_tag(3, WIRE_VARINT, &mut data_buf) { return None; }
                if data_buf.push(1).is_err() { return None; }
            }


            if data.dest != 0 {
                if !write_tag(4, WIRE_32BIT, &mut data_buf) { return None; }
                if data_buf.extend_from_slice(&data.dest.to_le_bytes()).is_err() { return None; }
            }


            if data.source != 0 {
                if !write_tag(5, WIRE_32BIT, &mut data_buf) { return None; }
                if data_buf.extend_from_slice(&data.source.to_le_bytes()).is_err() { return None; }
            }


            if data.request_id != 0 {
                if !write_tag(6, WIRE_32BIT, &mut data_buf) { return None; }
                if data_buf.extend_from_slice(&data.request_id.to_le_bytes()).is_err() { return None; }
            }


            if data.reply_id != 0 {
                if !write_tag(7, WIRE_32BIT, &mut data_buf) { return None; }
                if data_buf.extend_from_slice(&data.reply_id.to_le_bytes()).is_err() { return None; }
            }


            if data.emoji != 0 {
                if !write_tag(8, WIRE_32BIT, &mut data_buf) { return None; }
                if data_buf.extend_from_slice(&data.emoji.to_le_bytes()).is_err() { return None; }
            }


            if !data_buf.is_empty() {
                if !write_tag(4, WIRE_LEN, &mut mesh_buf) { return None; }
                if !encode_varint(data_buf.len() as u64, &mut mesh_buf) { return None; }
                if mesh_buf.extend_from_slice(&data_buf).is_err() { return None; }
            }
        }
        PacketPayload::Encrypted(encrypted) => {

            if !encrypted.is_empty() {
                if !write_tag(5, WIRE_LEN, &mut mesh_buf) { return None; }
                if !encode_varint(encrypted.len() as u64, &mut mesh_buf) { return None; }
                if mesh_buf.extend_from_slice(encrypted).is_err() { return None; }
            }
        }
    }


    if packet.id != 0 {
        if !write_tag(6, WIRE_32BIT, &mut mesh_buf) { return None; }
        if mesh_buf.extend_from_slice(&packet.id.to_le_bytes()).is_err() { return None; }
    }


    if packet.rx_time != 0 {
        if !write_tag(7, WIRE_32BIT, &mut mesh_buf) { return None; }
        if mesh_buf.extend_from_slice(&packet.rx_time.to_le_bytes()).is_err() { return None; }
    }


    if packet.rx_snr != 0.0 {
        if !write_tag(8, WIRE_32BIT, &mut mesh_buf) { return None; }
        if mesh_buf.extend_from_slice(&packet.rx_snr.to_bits().to_le_bytes()).is_err() { return None; }
    }


    if packet.hop_limit != 0 {
        if !write_tag(9, WIRE_VARINT, &mut mesh_buf) { return None; }
        if !encode_varint(packet.hop_limit as u64, &mut mesh_buf) { return None; }
    }


    if packet.want_ack {
        if !write_tag(10, WIRE_VARINT, &mut mesh_buf) { return None; }
        if mesh_buf.push(1).is_err() { return None; }
    }


    let priority_val = packet.priority as u8;
    if priority_val != 0 {
        if !write_tag(11, WIRE_VARINT, &mut mesh_buf) { return None; }
        if !encode_varint(priority_val as u64, &mut mesh_buf) { return None; }
    }


    if packet.rx_rssi != 0 {
        if !write_tag(12, WIRE_VARINT, &mut mesh_buf) { return None; }
        // rx_rssi is a plain int32 in mesh.proto (not zig-zag): negatives
        // are sign-extended to a 64-bit varint.
        if !encode_varint(packet.rx_rssi as i64 as u64, &mut mesh_buf) { return None; }
    }


    if packet.via_mqtt {
        if !write_tag(14, WIRE_VARINT, &mut mesh_buf) { return None; }
        if mesh_buf.push(1).is_err() { return None; }
    }
    if packet.hop_start != 0 {
        if !write_tag(15, WIRE_VARINT, &mut mesh_buf) { return None; }
        if !encode_varint(packet.hop_start as u64, &mut mesh_buf) { return None; }
    }
    if packet.pki_encrypted {
        if !write_tag(17, WIRE_VARINT, &mut mesh_buf) { return None; }
        if mesh_buf.push(1).is_err() { return None; }
    }
    if packet.next_hop != 0 {
        if !write_tag(18, WIRE_VARINT, &mut mesh_buf) { return None; }
        if !encode_varint(packet.next_hop as u64, &mut mesh_buf) { return None; }
    }
    if packet.relay_node != 0 {
        if !write_tag(19, WIRE_VARINT, &mut mesh_buf) { return None; }
        if !encode_varint(packet.relay_node as u64, &mut mesh_buf) { return None; }
    }

    let mut from_radio_buf: Vec<u8, MAX_MESSAGE_SIZE> = Vec::new();


    if !mesh_buf.is_empty() {
        if !write_tag(2, WIRE_LEN, &mut from_radio_buf) { return None; }
        if !encode_varint(mesh_buf.len() as u64, &mut from_radio_buf) { return None; }
        if from_radio_buf.extend_from_slice(&mesh_buf).is_err() { return None; }
    }

    Some(from_radio_buf)
}

impl Default for MeshtasticHandler {
    fn default() -> Self {
        Self::new(0)
    }
}


pub const MAX_SERIAL_PAYLOAD: usize = 512;


pub const MAX_FRAME_SIZE: usize = 4 + MAX_SERIAL_PAYLOAD;


#[derive(Debug, Clone)]
pub struct MeshtasticFrame {

    pub payload: Vec<u8, MAX_SERIAL_PAYLOAD>,
}

impl MeshtasticFrame {

    pub fn new() -> Self {
        Self {
            payload: Vec::new(),
        }
    }


    pub fn with_payload(data: &[u8]) -> Option<Self> {
        if data.len() > MAX_SERIAL_PAYLOAD {
            return None;
        }
        let mut frame = Self::new();
        for &b in data {
            let _ = frame.payload.push(b);
        }
        Some(frame)
    }


    pub fn encode(&self) -> Vec<u8, MAX_FRAME_SIZE> {
        let mut buf = Vec::new();


        let _ = buf.push(SERIAL_SYNC[0]);
        let _ = buf.push(SERIAL_SYNC[1]);


        let len = self.payload.len() as u16;
        let _ = buf.push((len >> 8) as u8);
        let _ = buf.push(len as u8);


        for &b in &self.payload {
            let _ = buf.push(b);
        }

        buf
    }
}

impl Default for MeshtasticFrame {
    fn default() -> Self {
        Self::new()
    }
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParserState {
    WaitSync1,
    WaitSync2,
    WaitLenHigh,
    WaitLenLow,
    WaitPayload,
}


pub struct MeshtasticParser {
    state: ParserState,
    payload_len: u16,
    payload_idx: u16,
    payload: Vec<u8, MAX_SERIAL_PAYLOAD>,
}

impl Default for MeshtasticParser {
    fn default() -> Self {
        Self::new()
    }
}

impl MeshtasticParser {
    pub fn new() -> Self {
        Self {
            state: ParserState::WaitSync1,
            payload_len: 0,
            payload_idx: 0,
            payload: Vec::new(),
        }
    }


    pub fn reset(&mut self) {
        self.state = ParserState::WaitSync1;
        self.payload.clear();
        self.payload_len = 0;
        self.payload_idx = 0;
    }


    pub fn feed(&mut self, byte: u8) -> Option<MeshtasticFrame> {
        match self.state {
            ParserState::WaitSync1 => {
                if byte == SERIAL_SYNC[0] {
                    self.state = ParserState::WaitSync2;
                }
            }

            ParserState::WaitSync2 => {
                if byte == SERIAL_SYNC[1] {
                    self.state = ParserState::WaitLenHigh;
                } else if byte == SERIAL_SYNC[0] {

                } else {
                    self.reset();
                }
            }

            ParserState::WaitLenHigh => {
                self.payload_len = (byte as u16) << 8;
                self.state = ParserState::WaitLenLow;
            }

            ParserState::WaitLenLow => {
                self.payload_len |= byte as u16;
                if self.payload_len > MAX_SERIAL_PAYLOAD as u16 {
                    self.reset();
                    return None;
                }
                self.payload.clear();
                self.payload_idx = 0;
                if self.payload_len == 0 {

                    let frame = MeshtasticFrame::new();
                    self.reset();
                    return Some(frame);
                }
                self.state = ParserState::WaitPayload;
            }

            ParserState::WaitPayload => {
                let _ = self.payload.push(byte);
                self.payload_idx += 1;
                if self.payload_idx >= self.payload_len {

                    let frame = MeshtasticFrame {
                        payload: self.payload.clone(),
                    };
                    self.reset();
                    return Some(frame);
                }
            }
        }
        None
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_handler_creation() {
        let handler = MeshtasticHandler::new(0x12345678);
        assert_eq!(handler.node_id, 0x12345678);
        assert_eq!(handler.rx_count, 0);
        assert_eq!(handler.tx_count, 0);
    }

    #[test]
    fn test_packet_id_generation() {
        let mut handler = MeshtasticHandler::new(1);
        assert_eq!(handler.next_packet_id(), 1);
        assert_eq!(handler.next_packet_id(), 2);
        assert_eq!(handler.next_packet_id(), 3);
    }

    #[test]
    fn test_serial_frame() {
        let handler = MeshtasticHandler::new(1);
        let payload = b"test";

        let frame = handler.build_serial_frame(payload).unwrap();
        assert_eq!(frame[0], 0x94);
        assert_eq!(frame[1], 0xC3);
        assert_eq!(frame[2], 0x00);
        assert_eq!(frame[3], 0x04);

        let parsed = handler.parse_serial_frame(&frame).unwrap();
        assert_eq!(&parsed[..], payload);
    }
}

#[cfg(test)]
mod node_list_tests {
    use super::*;

    fn want_config(h: &mut MeshtasticHandler, id: u8) -> alloc::vec::Vec<alloc::vec::Vec<u8>> {
        let mut frame = MeshtasticFrame::new();
        frame.payload.extend_from_slice(&[0x18, id]).unwrap();
        let mut out = alloc::vec::Vec::new();
        if let Some(ToRadioResponse::FromRadio(f)) = h.process_toradio(&frame) {
            out.push(f.to_vec());
        }
        while let Some(ToRadioResponse::FromRadio(f)) = h.poll_pending_response() {
            out.push(f.to_vec());
        }
        while let Some(f) = h.poll_dump() {
            out.push(f.to_vec());
        }
        out
    }

    /// ToRadio { packet { to, decoded { portnum, payload, want_response }, id } }
    fn to_radio(to: u32, port: u32, payload: &[u8], id: u32, want_response: bool) -> MeshtasticFrame {
        let mut d = pb::W::new();
        d.varint(1, port as u64).bytes(2, payload).boolean(3, want_response);
        let mut mp = pb::W::new();
        mp.fixed32(2, to).msg(4, &d).fixed32(6, id);
        let mut tr = pb::W::new();
        tr.msg(1, &mp);
        let mut frame = MeshtasticFrame::new();
        frame.payload.extend_from_slice(&tr.0).unwrap();
        frame
    }

    fn admin(h: &mut MeshtasticHandler, msg: &pb::W) {
        let frame = to_radio(h.node_id, 6, &msg.0, 77, true);
        h.process_toradio(&frame);
        while h.poll_pending_response().is_some() {}
    }

    #[test]
    fn every_heard_node_reaches_an_app_that_connects_later() {
        let mut ours = MeshtasticHandler::new(0x1111_1111);
        let mut named = MeshtasticHandler::new(0x2222_2222);
        let mut silent = MeshtasticHandler::new(0x3333_3333);
        ours.tick(5_000);

        // One neighbour announces itself, another only sends a text: both
        // must be listed (stock lists every sender, named or not).
        let air = named.create_node_info_to(0xFFFF_FFFF, 0, true).unwrap();
        let pkt = ours.process_lora_packet(&air, -80, 6.0).expect("decodes");
        match pkt.payload {
            PacketPayload::Decoded(ref d) => {
                assert_eq!(d.port, PortNum::NodeInfo);
                assert!(d.want_response, "discovery request must ask for replies");
            }
            _ => panic!("not decoded"),
        }
        let mut air = silent.create_text_message(0xFFFF_FFFF, "hi").unwrap();
        // As if relayed twice: hop_start 3, hop_limit 1.
        air[12] = (air[12] & !0x07) | 1;
        ours.process_lora_packet(&air, -110, -9.5).unwrap();
        // Hearing a node again refreshes rather than duplicates; our own
        // packets never land in the list.
        let air = named.create_node_info_packet().unwrap();
        ours.process_lora_packet(&air, -80, 6.0).unwrap();
        let own = ours.create_node_info_packet().unwrap();
        ours.process_lora_packet(&own, -80, 6.0);
        assert_eq!(ours.db.len(), 2);
        assert!(ours.knows_node(0x2222_2222));
        assert!(!ours.knows_node(0x3333_3333), "no name yet: worth asking");

        // The clock arrives with the app; nodes heard earlier are back-dated.
        ours.tick(65_000);
        let mut m = pb::W::new();
        m.fixed32(43, 1_800_000_000);
        admin(&mut ours, &m);
        let frames = want_config(&mut ours, 7);

        let nodes: alloc::vec::Vec<&[u8]> =
            frames.iter().filter_map(|f| pb::find_bytes(f, 4)).collect();
        assert_eq!(nodes.len(), 3, "ourselves + two heard nodes");
        assert_eq!(pb::find_num(nodes[0], 1), Some(0x1111_1111));
        let n = nodes.iter().find(|n| pb::find_num(n, 1) == Some(0x2222_2222)).unwrap();
        assert!(pb::find_bytes(n, 2).is_some(), "name included");
        assert_eq!(pb::find_num(n, 9), Some(0), "direct neighbour");
        assert_eq!(pb::find_num(n, 5), Some(1_800_000_000 - 60), "heard 60 s before the clock was set");
        let s = nodes.iter().find(|n| pb::find_num(n, 1) == Some(0x3333_3333)).unwrap();
        assert!(pb::find_bytes(s, 2).is_none());
        assert_eq!(pb::find_num(s, 9), Some(2), "two hops away");
        // config_complete closes the download, after the nodes.
        assert_eq!(pb::find_num(frames.last().unwrap(), 7), Some(7));
        assert!(!ours.dump_pending());
        // my_info reports the node count.
        let my = frames.iter().find_map(|f| pb::find_bytes(f, 3)).unwrap();
        assert_eq!(pb::find_num(my, 15), Some(3));
        // All eight channel slots and the LoRa config are present.
        assert_eq!(frames.iter().filter(|f| pb::find_bytes(f, 10).is_some()).count(), 8);
        assert!(frames.iter().filter_map(|f| pb::find_bytes(f, 5)).any(|c| pb::find_bytes(c, 6).is_some()));
    }

    #[test]
    fn node_database_survives_a_reboot() {
        let mut ours = MeshtasticHandler::new(1);
        let mut other = MeshtasticHandler::new(0x4444_4444);
        ours.tick(1_000);
        ours.set_time(1_800_000_000, true);
        let air = other.create_node_info_packet().unwrap();
        ours.process_lora_packet(&air, -90, 2.0).unwrap();
        let blob = ours.nodedb_blob();

        let mut rebooted = MeshtasticHandler::new(1);
        rebooted.load_nodedb(&blob);
        assert!(rebooted.knows_node(0x4444_4444));
        let frames = want_config(&mut rebooted, 9);
        let n = frames
            .iter()
            .filter_map(|f| pb::find_bytes(f, 4))
            .find(|n| pb::find_num(n, 1) == Some(0x4444_4444))
            .expect("restored node is in the download");
        assert_eq!(pb::find_num(n, 5), Some(1_800_000_000));
    }

    #[test]
    fn app_sees_hops_relay_and_unlisted_ports_intact() {
        let mut ours = MeshtasticHandler::new(1);
        let mut other = MeshtasticHandler::new(0x5555_5555);
        // Port 73 (MAP_REPORT) has no name in PortNum.
        let mut d = pb::W::new();
        d.varint(1, 73).bytes(2, b"map").varint(9, 1);
        let mut air = other.create_packet_raw(0xFFFF_FFFF, 0x99, 0, 3, false, &d.0).unwrap();
        air[12] = (air[12] & !0x07) | 2; // one hop used
        air[15] = 0xAB; // relayer
        let pkt = ours.process_lora_packet(&air, -100, -3.0).unwrap();
        assert_eq!(pkt.hop_start, 3);
        assert_eq!(pkt.relay_node, 0xAB);
        let fr = encode_fromradio_packet(&pkt).unwrap();
        let mp = pb::find_bytes(&fr, 2).unwrap();
        assert_eq!(pb::find_num(mp, 15), Some(3), "hop_start");
        assert_eq!(pb::find_num(mp, 9), Some(2), "hop_limit");
        assert_eq!(pb::find_num(mp, 19), Some(0xAB), "relay_node");
        let data = pb::find_bytes(mp, 4).unwrap();
        assert_eq!(data, &d.0[..], "Data reaches the app byte for byte");
    }

    #[test]
    fn direct_messages_use_public_keys_once_exchanged() {
        let mut a = MeshtasticHandler::new(0xAAAA_0001);
        let mut b = MeshtasticHandler::new(0xBBBB_0002);
        a.set_private_key([0x11; 32]);
        b.set_private_key([0x22; 32]);
        // Before keys are known a DM is channel-encrypted.
        let dm = a.create_text_message(0xBBBB_0002, "plain").unwrap();
        assert_ne!(dm[13], 0);
        assert!(!b.process_lora_packet(&dm, -80, 5.0).unwrap().pki_encrypted);
        // NodeInfo both ways carries the keys.
        let ia = a.create_node_info_packet().unwrap();
        let ib = b.create_node_info_packet().unwrap();
        b.process_lora_packet(&ia, -80, 5.0).unwrap();
        a.process_lora_packet(&ib, -80, 5.0).unwrap();
        assert_eq!(a.db.get(0xBBBB_0002).unwrap().public_key(), b.public_key);

        let dm = a.create_text_message(0xBBBB_0002, "secret").unwrap();
        assert_eq!(dm[13], 0, "PKC packets carry channel hash 0");
        let got = b.process_lora_packet(&dm, -80, 5.0).unwrap();
        assert!(got.pki_encrypted);
        match got.payload {
            PacketPayload::Decoded(ref d) => assert_eq!(&d.payload[..], b"secret"),
            _ => panic!("PKC DM not decrypted"),
        }
        let fr = encode_fromradio_packet(&got).unwrap();
        assert_eq!(pb::find_num(pb::find_bytes(&fr, 2).unwrap(), 17), Some(1));
        // A third node cannot read it.
        let mut c = MeshtasticHandler::new(0xCCCC_0003);
        c.set_private_key([0x33; 32]);
        c.process_lora_packet(&ia, -80, 5.0).unwrap();
        assert!(matches!(c.process_lora_packet(&dm, -80, 5.0).unwrap().payload, PacketPayload::Encrypted(_)));
        // Acks and broadcasts stay on the channel.
        let ack = b.create_ack(0xAAAA_0001, 5, 0).unwrap();
        assert_ne!(ack[13], 0);
    }

    #[test]
    fn secondary_channel_set_from_the_app_decrypts() {
        let mut ours = MeshtasticHandler::new(1);
        let mut theirs = MeshtasticHandler::new(2);
        let mut cs = pb::W::new();
        cs.bytes(2, &[0x42; 32]).bytes(3, b"friends");
        let mut ch = pb::W::new();
        ch.varint(1, 1).msg(2, &cs).varint(3, 2);
        let mut m = pb::W::new();
        m.msg(33, &ch);
        admin(&mut theirs, &m);
        let mut d = pb::W::new();
        d.varint(1, 1).bytes(2, b"psst");
        let air = theirs.create_packet_raw(0xFFFF_FFFF, 0, 1, 3, false, &d.0).unwrap();
        // Without the channel we only see ciphertext...
        assert!(matches!(ours.process_lora_packet(&air, -80, 5.0).unwrap().payload, PacketPayload::Encrypted(_)));
        // ...with it, the text on channel index 1.
        admin(&mut ours, &m);
        assert!(ours.settings.dirty);
        let got = ours.process_lora_packet(&air, -80, 5.0).unwrap();
        assert_eq!(got.channel, 1);
        assert!(matches!(got.payload, PacketPayload::Decoded(ref d) if &d.payload[..] == b"psst"));
        // get_channel_request(2) returns it.
        let mut q = pb::W::new();
        q.varint(1, 2);
        let frame = to_radio(1, 6, &q.0, 5, true);
        let mut replies = alloc::vec::Vec::new();
        if let Some(ToRadioResponse::FromRadio(f)) = ours.process_toradio(&frame) {
            replies.push(f.to_vec());
        }
        while let Some(ToRadioResponse::FromRadio(f)) = ours.poll_pending_response() {
            replies.push(f.to_vec());
        }
        let found = replies.iter().filter_map(|f| pb::find_bytes(f, 2)).any(|mp| {
            pb::find_bytes(mp, 4)
                .and_then(|d| pb::find_bytes(d, 2))
                .and_then(|adm| pb::find_bytes(adm, 2))
                .map_or(false, |c| pb::find_num(c, 1) == Some(1) && pb::find_bytes(c, 2) == Some(&cs.0[..]))
        });
        assert!(found, "get_channel_response carries the stored settings");
    }

    #[test]
    fn lora_config_from_the_app_retunes_and_changes_the_default_channel_hash() {
        let mut ours = MeshtasticHandler::new(1);
        let before = ours.primary_channel.hash();
        let mut lora = pb::W::new();
        lora.boolean(1, true).varint(2, 4).varint(7, 1).varint(8, 4).boolean(9, true);
        let mut cfg = pb::W::new();
        cfg.msg(6, &lora);
        let mut m = pb::W::new();
        m.msg(34, &cfg);
        admin(&mut ours, &m);
        assert!(ours.radio_dirty);
        assert_eq!(ours.settings.radio().freq_hz, 913_125_000);
        assert_ne!(ours.primary_channel.hash(), before, "hash follows the MediumFast name");
        // Our packets now start with the configured hop limit.
        let air = ours.create_text_message(0xFFFF_FFFF, "x").unwrap();
        assert_eq!(air[12] & 0x07, 4);
        assert_eq!(air[12] >> 5, 4);
    }

    #[test]
    fn traceroute_records_this_hop() {
        let mut ours = MeshtasticHandler::new(0x0000_0A0A);
        let mut origin = MeshtasticHandler::new(0x0000_0B0B);
        // Request passing through us (destination is someone else).
        let air = origin
            .create_data_packet(0x0000_0C0C, PortNum::Traceroute, &[], 0, true, 0)
            .unwrap();
        let pkt = ours.process_lora_packet(&air, -90, 5.25).unwrap();
        let route = ours.alter_traceroute(&pkt).unwrap();
        assert_eq!(pb::repeated_fixed32(&route, 1), [0x0A0A]);
        assert_eq!(pb::repeated_int32(&route, 2), [21]);
        let relayed = ours.with_payload(&pkt, &route).unwrap();
        let frame = ours.encode_for_relay(&relayed).unwrap();
        assert_eq!(frame[12] & 0x07, 2, "one hop used");
        assert_eq!(frame[12] >> 5, 3, "hop_start preserved");
        assert_eq!(frame[15], 0x0A);
        // The destination decodes the altered packet under the same id.
        let mut dest = MeshtasticHandler::new(0x0000_0C0C);
        let got = dest.process_lora_packet(&frame, -95, -2.0).unwrap();
        assert_eq!(got.id, pkt.id);
        let final_route = dest.alter_traceroute(&got).unwrap();
        assert_eq!(pb::repeated_fixed32(&final_route, 1), [0x0A0A], "destination adds no id");
        assert_eq!(pb::repeated_int32(&final_route, 2), [21, -8]);
        let reply = dest.create_traceroute_reply(&got).unwrap();
        let back = origin.process_lora_packet(&reply, -70, 9.0).unwrap();
        match back.payload {
            PacketPayload::Decoded(ref d) => {
                assert_eq!(d.request_id, pkt.id);
                assert_eq!(pb::repeated_fixed32(&d.payload, 1), [0x0A0A]);
            }
            _ => panic!("reply not decoded"),
        }
        // Arriving back at the origin: only the return SNR is appended.
        let done = origin.alter_traceroute(&back).unwrap();
        assert_eq!(pb::repeated_int32(&done, 4), [36]);
        assert!(pb::repeated_fixed32(&done, 3).is_empty());
    }

    #[test]
    fn a_skipped_hop_is_marked_unknown_in_the_route() {
        let ours = MeshtasticHandler::new(7);
        let mut origin = MeshtasticHandler::new(8);
        let mut air = origin.create_data_packet(9, PortNum::Traceroute, &[], 0, true, 0).unwrap();
        air[12] = (air[12] & !0x07) | 1; // two hops already used, none recorded
        let mut probe = MeshtasticHandler::new(7);
        let pkt = probe.process_lora_packet(&air, -90, 1.0).unwrap();
        let route = ours.alter_traceroute(&pkt).unwrap();
        assert_eq!(pb::repeated_fixed32(&route, 1), [0xFFFF_FFFF, 0xFFFF_FFFF, 7]);
        assert_eq!(pb::repeated_int32(&route, 2), [-128, -128, 4]);
    }

    #[test]
    fn mesh_time_is_used_only_until_an_app_sets_the_clock() {
        let mut ours = MeshtasticHandler::new(1);
        let mut gps = MeshtasticHandler::new(2);
        ours.tick(10_000);
        assert_eq!(ours.epoch_now(), 0);
        let mut pos = pb::W::new();
        pos.fixed32(1, 400_000_000).fixed32(2, 100_000_000).fixed32(4, 1_790_000_000);
        let air = gps.create_data_packet(0xFFFF_FFFF, PortNum::Position, &pos.0, 0, false, 0).unwrap();
        ours.process_lora_packet(&air, -90, 1.0).unwrap();
        assert_eq!(ours.epoch_now(), 1_790_000_000);
        assert_eq!(ours.db.get(2).unwrap().position, pos.0);
        ours.tick(20_000);
        assert_eq!(ours.epoch_now(), 1_790_000_010);
        ours.set_time(1_800_000_000, true);
        let mut pos2 = pb::W::new();
        pos2.fixed32(1, 1).fixed32(2, 2).fixed32(4, 1_790_000_500);
        let air = gps.create_data_packet(0xFFFF_FFFF, PortNum::Position, &pos2.0, 0, false, 0).unwrap();
        ours.process_lora_packet(&air, -90, 1.0).unwrap();
        assert_eq!(ours.epoch_now(), 1_800_000_000, "app time is not overridden");
        // Nonsense times are ignored.
        let mut fresh = MeshtasticHandler::new(3);
        fresh.set_time(12345, true);
        assert_eq!(fresh.epoch_now(), 0);
    }

    #[test]
    fn own_telemetry_and_position_are_served() {
        let mut ours = MeshtasticHandler::new(1);
        ours.metrics = OwnMetrics { battery_level: 101, voltage: 4.1, channel_utilization: 7.5, air_util_tx: 0.5, uptime_secs: 99 };
        let t = ours.encode_own_telemetry();
        let dm = pb::find_bytes(&t, 2).unwrap();
        assert_eq!(pb::find_num(dm, 1), Some(101));
        assert_eq!(pb::find_num(dm, 5), Some(99));
        assert_eq!(pb::find_num(dm, 3), Some(7.5f32.to_bits() as u64));
        assert!(ours.create_position_packet().is_none(), "no position yet");
        let mut pos = pb::W::new();
        pos.fixed32(1, 400_000_000).fixed32(2, 100_000_000).int32(3, 120);
        let mut m = pb::W::new();
        m.msg(41, &pos);
        admin(&mut ours, &m);
        assert!(ours.settings.fixed_position && ours.announce_position);
        ours.set_time(1_800_000_000, true);
        let air = ours.create_position_packet().unwrap();
        let mut rx = MeshtasticHandler::new(2);
        let got = rx.process_lora_packet(&air, -80, 5.0).unwrap();
        match got.payload {
            PacketPayload::Decoded(ref d) => {
                assert_eq!(d.port, PortNum::Position);
                assert_eq!(pb::find_num(&d.payload, 1), Some(400_000_000));
                assert_eq!(pb::find_num(&d.payload, 4), Some(1_800_000_000));
            }
            _ => panic!(),
        }
    }
}
