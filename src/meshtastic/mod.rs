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
pub mod modules;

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

/// Milliseconds from `at` to `now` on the wrapping uptime counter. A stamp
/// taken moments after `now` was read counts as zero, not as 49 days.
pub fn ms_since(now: u32, at: u32) -> u32 {
    let d = now.wrapping_sub(at);
    if (d as i32) < 0 && d > u32::MAX - 60_000 { 0 } else { d }
}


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
    Alert = 11,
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
            10 => PortNum::DetectionSensor,
            11 => PortNum::Alert,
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
    /// Which app the frame being handled came from (`APP_USB` or a
    /// Bluetooth connection), set by the main loop.
    pub client: u16,
    /// Config downloads in progress, at most one per app.
    dumps: Vec<Dump, MAX_DUMPS>,
    /// Settings changed the radio tuning; main re-tunes and clears this.
    pub radio_dirty: bool,
    /// The app asked for a reboot in this many seconds.
    pub reboot_in_secs: Option<u32>,
    pub shutdown_in_secs: Option<u32>,
    /// The app imported (`Some`) or reset (`None`) the encryption key.
    pub key_change: Option<Option<[u8; 32]>>,
    /// The app asked to save, load or delete the on-board settings backup.
    pub backup: Option<Backup>,
    /// Fills a buffer from the hardware random generator.
    pub rng: Option<fn(&mut [u8])>,
    session: Option<([u8; 8], u32)>,
    pub link: LinkStatus,
    pub counters: Counters,
    /// Our name, key or position changed: tell the mesh soon.
    pub announce_user: bool,
    pub announce_position: bool,
    nonce_state: u32,
    /// Bumped each time an app asks for its config (i.e. connects).
    pub config_requests: u32,

    parser: MeshtasticParser,


    pending_responses: alloc::collections::VecDeque<Vec<u8, MAX_MESSAGE_SIZE>>,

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backup {
    Save,
    Restore,
    Remove,
}

/// What the app is told about the board's connections.
#[derive(Debug, Clone, Copy, Default)]
pub struct LinkStatus {
    pub ble: bool,
    pub serial: bool,
}

/// Figures for `LocalStats`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Counters {
    pub tx: u32,
    pub rx: u32,
    pub rx_bad: u32,
    pub rx_dupe: u32,
    pub relayed: u32,
    pub relay_cancelled: u32,
    pub tx_dropped: u32,
    pub heap_total: u32,
    pub heap_free: u32,
    pub noise_floor: i32,
}

/// What to do with a queued relay another node just performed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overheard {
    Cancel,
    Late,
    Keep,
}

const ROLE_ROUTER: u8 = 2;
const ROLE_ROUTER_LATE: u8 = 11;
const ROLE_CLIENT_BASE: u8 = 12;

fn is_backbone(role: u64) -> bool {
    [ROLE_ROUTER, ROLE_ROUTER_LATE, ROLE_CLIENT_BASE].iter().any(|&r| r as u64 == role)
}

/// Version of the stock firmware whose app protocol this one matches.
pub const PROTOCOL_VERSION: &str = "2.8.4.igigi";

/// `Routing.Error` values.
pub const ERR_NO_INTERFACE: u8 = 4;
pub const ERR_TOO_LARGE: u8 = 7;
pub const ERR_DUTY_CYCLE: u8 = 9;
const ERR_NO_CHANNEL: u8 = 6;
const ERR_BAD_REQUEST: u8 = 32;
const ERR_NOT_AUTHORIZED: u8 = 33;
const ERR_PKI_FAILED: u8 = 34;
const ERR_UNKNOWN_KEY: u8 = 35;
const ERR_BAD_SESSION: u8 = 36;
const ERR_KEY_UNAUTHORIZED: u8 = 37;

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

/// The app on USB, as opposed to a Bluetooth connection handle.
pub const APP_USB: u16 = 0xFFFF;
/// USB and three Bluetooth connections.
const MAX_DUMPS: usize = 4;

/// The paced part of one app's config download.
struct Dump {
    client: u16,
    /// Next stored node to hand over.
    cursor: Option<usize>,
    /// config_complete_id that closes the download.
    complete: u32,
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
            Some((epoch, at)) => epoch.wrapping_add(ms_since(self.now_ms, at) / 1000),
            None => 0,
        }
    }

    /// Advance the uptime clock. Re-anchors the wall clock well before the
    /// 32-bit millisecond counter can wrap past it.
    pub fn tick(&mut self, now_ms: u32) {
        self.now_ms = now_ms;
        if let Some((epoch, at)) = self.time_base {
            let elapsed = ms_since(now_ms, at);
            if elapsed > 24 * 60 * 60 * 1000 {
                self.time_base = Some((epoch.wrapping_add(elapsed / 1000), now_ms));
            }
        }
    }

    /// When a node was last heard, as unix time (0 = unknown). Nodes heard
    /// before the clock was set are back-dated from their uptime stamp.
    pub fn node_last_heard(&self, n: &nodedb::Node) -> u32 {
        match (n.heard_ms, self.time_base) {
            (Some(h), Some(_)) => self.epoch_now().saturating_sub(ms_since(self.now_ms, h) / 1000),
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

    fn channel_exists(&self, index: u8) -> bool {
        index == 0 || self.secondary_channels.get(index as usize - 1).map_or(false, |c| c.is_some())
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
            PortNum::NodeInfo => {
                self.db.learn_user(pkt.from, &d.payload);
            }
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
    /// How exact it is, or whether it goes out at all, is each channel's
    /// "position precision" setting.
    pub fn create_own_position_packet(&mut self, to: u32, request_id: u32, channel: u8) -> Option<Vec<u8, 256>> {
        let mut pos = modules::blur_position(self.own_position()?, self.settings.position_precision(channel as usize))?;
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
        self.create_data_packet(to, PortNum::Position, &pos, request_id, false, channel)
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
            bitfield: Some(self.settings.bitfield(want_response)),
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

    /// True while a config download still has nodes (or its closing
    /// config_complete) to hand over.
    pub fn dump_pending(&self) -> bool {
        !self.dumps.is_empty()
    }

    /// Apps with a config download in progress.
    pub fn dump_clients(&self) -> Vec<u16, MAX_DUMPS> {
        self.dumps.iter().map(|d| d.client).collect()
    }

    /// The app is gone, or starts over.
    pub fn end_dump(&mut self, client: u16) {
        self.dumps.retain(|d| d.client != client);
    }

    /// Next lazily generated frame of an app's config download: one stored
    /// node per call, then config_complete. The main loop paces these so a
    /// slow link (BLE) is never flooded.
    #[inline(never)]
    pub fn poll_dump(&mut self, client: u16) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        let d = self.dumps.iter().position(|d| d.client == client)?;
        while let Some(i) = self.dumps[d].cursor {
            match self.db.nodes.get(i) {
                Some(n) => {
                    self.dumps[d].cursor = Some(i + 1);
                    if n.num == self.node_id {
                        continue;
                    }
                    let info = nodedb::NodeDb::encode_node_info(n, self.node_last_heard(n));
                    return from_radio(4, &info.0);
                }
                None => self.dumps[d].cursor = None,
            }
        }
        let id = self.dumps.remove(d).complete;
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
            client: APP_USB,
            dumps: Vec::new(),
            radio_dirty: false,
            reboot_in_secs: None,
            shutdown_in_secs: None,
            key_change: None,
            backup: None,
            rng: None,
            session: None,
            link: LinkStatus::default(),
            counters: Counters::default(),
            announce_user: false,
            announce_position: false,
            nonce_state: node_id ^ 0x9E37_79B9,
            config_requests: 0,
            parser: MeshtasticParser::new(),
            pending_responses: alloc::collections::VecDeque::new(),
            config_request_id: 0,
            config_channel_index: 0,
        }
    }


    pub fn set_channel_key(&mut self, psk: &[u8]) {
        self.primary_channel.set_key(psk);
    }


    pub fn next_packet_id(&mut self) -> u32 {
        // Counter below, random above, like stock. With plain counting anyone
        // could send junk under our number with the ids we would use next,
        // and neighbours would drop our real packets as duplicates.
        self.last_packet_id = self.last_packet_id.wrapping_add(1);
        if let Some(rng) = self.rng {
            let mut r = [0u8; 4];
            rng(&mut r);
            self.last_packet_id = (self.last_packet_id & 0x3FF) | (u32::from_le_bytes(r) << 10);
        }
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
        // Not a sender: an answer would go to nobody or to everybody.
        if packet.from == 0 || packet.from == 0xFFFF_FFFF {
            return None;
        }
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
            bitfield: Some(self.settings.bitfield(false)),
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
        {
            // The first channel that shares positions, as stock does.
            let ch = (0..8).find(|&c| self.settings.position_precision(c) > 0)?;
            self.create_own_position_packet(0xFFFF_FFFF, 0, ch as u8)
        }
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

    /// Would go out under the recipient's key if it were shorter.
    fn key_known_but_too_long(&self, to: u32, data: &[u8]) -> bool {
        // Only the port field matters for the choice, so ask with that alone.
        let mut port = pb::W::new();
        port.varint(1, pb::find_num(data, 1).unwrap_or(0));
        self.pkc_key_for(to, data).is_none() && self.pkc_key_for(to, &port.0).is_some()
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
            None if !self.channel_exists(channel_index) => return None,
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

    /// A frame on `channel` that carries another node's number as sender
    /// (store & forward replays messages under their author's name).
    pub fn create_packet_as(&mut self, from: u32, to: u32, channel: u8, hops: u8, data: &[u8]) -> Option<Vec<u8, 256>> {
        if !self.channel_exists(channel) {
            return None;
        }
        let id = self.next_packet_id();
        let ch = self.channel_by_index(channel);
        let enc = ch.encrypt(id, from, data)?;
        let hash = ch.hash();
        self.tx_count += 1;
        packet::build_lora_packet(from, to, id, hash, hops.min(7), false, &enc)
    }

    /// FromRadio { clientNotification }: a message the app shows its user.
    pub fn encode_notification(&self, level: u8, kind: u8, text: &str, reply_id: u32) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        let mut n = pb::W::new();
        n.varint_nz(1, reply_id as u64)
            .fixed32(2, self.epoch_now())
            .varint(3, level as u64)
            .bytes(4, text.as_bytes())
            .varint_nz(5, kind as u64);
        from_radio(16, &n.0)
    }

    /// `Telemetry { local_stats }` for the attached app.
    pub fn local_stats_fromradio(&mut self) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        let (m, c) = (self.metrics, self.counters);
        let now = self.epoch_now();
        let online = if now == 0 {
            0
        } else {
            self.db.nodes.iter().filter(|n| now.saturating_sub(self.node_last_heard(n)) < 7200).count()
        };
        let mut l = pb::W::new();
        l.varint(1, m.uptime_secs as u64)
            .float(2, m.channel_utilization)
            .float(3, m.air_util_tx)
            .varint(4, c.tx as u64)
            .varint(5, c.rx as u64)
            .varint(6, c.rx_bad as u64)
            .varint(7, online as u64 + 1)
            .varint(8, self.db.len() as u64 + 1)
            .varint(9, c.rx_dupe as u64)
            .varint(10, c.relayed as u64)
            .varint(11, c.relay_cancelled as u64)
            .varint(12, c.heap_total as u64)
            .varint(13, c.heap_free as u64)
            .varint(14, c.tx_dropped as u64)
            .int32(15, c.noise_floor);
        let mut t = pb::W::new();
        t.fixed32(1, now).msg(6, &l);
        self.local_fromradio(PortNum::Telemetry, &t.0)
    }

    fn local_fromradio(&mut self, port: PortNum, payload: &[u8]) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        let pkt = MeshPacket {
            from: self.node_id,
            to: 0xFFFF_FFFF,
            id: self.next_packet_id(),
            hop_limit: 0,
            rx_time: self.epoch_now(),
            priority: Priority::Background,
            payload: PacketPayload::Decoded(DataPayload {
                port,
                port_num: port as u32,
                payload: Vec::from_slice(payload).ok()?,
                ..Default::default()
            }),
            ..Default::default()
        };
        encode_fromradio_packet(&pkt)
    }

    fn is_favorite(&self, num: u32) -> bool {
        self.db.get(num).map_or(false, |n| n.favorite)
    }

    fn role_of(&self, num: u32) -> u64 {
        self.db.get(num).and_then(|n| pb::find_num(&n.user, 7)).unwrap_or(0)
    }

    /// Relay ahead of the clients: routers always, a base station for its
    /// own favourites when it hears them directly.
    pub fn relays_early(&self, from: u32, direct: bool) -> bool {
        match self.settings.role {
            ROLE_ROUTER => true,
            ROLE_CLIENT_BASE => direct && self.is_favorite(from) && !is_backbone(self.role_of(from)),
            _ => false,
        }
    }

    pub fn on_overheard_relay(&self, from: u32, to: u32) -> Overheard {
        match self.settings.role {
            ROLE_ROUTER => Overheard::Keep,
            ROLE_ROUTER_LATE => Overheard::Late,
            ROLE_CLIENT_BASE if self.is_favorite(from) || self.is_favorite(to) => Overheard::Late,
            _ => Overheard::Cancel,
        }
    }

    /// Between two favourite routers a packet does not use up a hop. The
    /// header names the relayer by its last byte only: it has to be clear
    /// who that is.
    pub fn keeps_hops(&self, relayer: u8) -> bool {
        if !is_backbone(self.settings.role as u64) || relayer == 0 {
            return false;
        }
        let mut with_byte = self.db.nodes.iter().filter(|n| n.num as u8 == relayer);
        match (with_byte.next(), with_byte.next()) {
            (Some(n), None) => n.favorite && is_backbone(self.role_of(n.num)),
            _ => false,
        }
    }

    /// A message picked on the board: the frame, and the copy for the app.
    pub fn create_canned_message(&mut self, text: &str) -> Option<(Vec<u8, 256>, Vec<u8, MAX_MESSAGE_SIZE>)> {
        let mut body: Vec<u8, 237> = Vec::from_slice(text.as_bytes()).ok()?;
        if self.settings.module_on(settings::module::CANNED, 11) {
            body.push(7).ok()?;
        }
        let air = self.create_data_packet(0xFFFF_FFFF, PortNum::TextMessage, &body, 0, false, 0)?;
        let sealed = packet::parse_lora_packet(&air)?;
        let mut open = self.decrypt_packet(&sealed)?;
        open.rx_time = self.epoch_now();
        let copy = encode_fromradio_packet(&open)?;
        Some((air, copy))
    }

    /// Does the rebroadcast mode let this packet through?
    pub fn relay_mode_allows(&self, pkt: &MeshPacket) -> bool {
        let decoded = match pkt.payload {
            PacketPayload::Decoded(ref d) => Some(d.port_num),
            _ => None,
        };
        match self.settings.rebroadcast_mode {
            // LOCAL_ONLY: only what our own channels can read
            2 => decoded.is_some(),
            // KNOWN_ONLY: ... and only from nodes we know by name
            3 => decoded.is_some() && self.db.get(pkt.from).map_or(false, |n| n.has_user()),
            4 => false,
            // CORE_PORTNUMS_ONLY
            5 => decoded.map_or(true, |p| matches!(p, 1 | 3 | 4 | 5 | 6 | 7 | 8 | 11 | 12 | 35 | 65 | 67 | 70)),
            _ => true,
        }
    }

    // ------------------------------------------------------------------
    // MQTT, carried by the phone ("proxy to client")
    // ------------------------------------------------------------------

    fn mqtt_on(&self) -> bool {
        self.settings.module_on(settings::module::MQTT, 1) && self.settings.module_on(settings::module::MQTT, 9)
    }

    fn mqtt_root(&self) -> &str {
        match core::str::from_utf8(self.settings.module_bytes(settings::module::MQTT, 8)) {
            Ok(r) if !r.is_empty() => r,
            _ => "msh",
        }
    }

    fn mqtt_public_server(&self) -> bool {
        matches!(self.settings.module_bytes(settings::module::MQTT, 2), b"" | b"mqtt.meshtastic.org")
    }

    /// A frame we sent or heard, wrapped for the MQTT server the phone is
    /// connected to. `None` when it is not to be uploaded.
    pub fn mqtt_uplink(&mut self, raw: &[u8]) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        if !self.mqtt_on() || !(0..8).any(|i| self.settings.channel_flag(i, 5)) {
            return None;
        }
        let sealed = packet::parse_lora_packet(raw)?;
        if sealed.via_mqtt {
            return None;
        }
        let ours = sealed.from == self.node_id;
        let open = self.decrypt_packet(&sealed)?;
        let port = match open.payload {
            PacketPayload::Decoded(ref d) => {
                // Other people's traffic only with their consent.
                if !ours && self.mqtt_public_server() && d.bitfield.unwrap_or(0) & 1 == 0 {
                    return None;
                }
                Some(d.port_num)
            }
            _ => None,
        };
        if self.mqtt_public_server() && matches!(port, Some(10) | Some(66)) {
            return None;
        }
        let pki = open.pki_encrypted || (port.is_none() && sealed.channel == 0 && sealed.to != 0xFFFF_FFFF);
        if !pki && (port.is_none() || !self.settings.channel_flag(open.channel as usize, 5)) {
            return None;
        }
        let encrypted = self.settings.module_on(settings::module::MQTT, 5);
        // Admin messages carry keys: only ever as they went over the air.
        let body = if encrypted || port == Some(6) {
            encode_fromradio_packet(&sealed)?
        } else {
            port?;
            encode_fromradio_packet(&open)?
        };
        let mut packet = pb::W(pb::find_bytes(&body, 2)?.to_vec());
        if pki && pb::find_num(&packet.0, 17).is_none() {
            packet.varint(17, 1);
        }
        let name: alloc::string::String =
            if pki { "PKI".into() } else { self.settings.channel_name(open.channel as usize).into() };
        let id = format_node_id(self.node_id);
        let mut env = pb::W::new();
        env.msg(1, &packet).bytes(2, name.as_bytes()).bytes(3, id.as_bytes());
        let topic = alloc::format!("{}/2/e/{}/{}", self.mqtt_root(), name, id.as_str());
        let mut m = pb::W::new();
        m.bytes(1, topic.as_bytes()).bytes(2, &env.0);
        from_radio(14, &m.0)
    }

    /// A message the phone received from the MQTT server, turned back into
    /// the LoRa frame it came from, marked "via MQTT".
    fn mqtt_downlink(&self, message: &[u8]) -> Option<Vec<u8, 256>> {
        if !self.mqtt_on() {
            return None;
        }
        let env = pb::find_bytes(message, 2)?;
        let mp = pb::find_bytes(env, 1)?;
        let name = core::str::from_utf8(pb::find_bytes(env, 2)?).ok()?;
        if pb::find_bytes(env, 3)? == format_node_id(self.node_id).as_bytes() {
            return None;
        }
        let num = |f| pb::find_num(mp, f).unwrap_or(0) as u32;
        let (from, to, id) = (num(1), num(2), num(6));
        if from == 0 || id == 0 || from == self.node_id || num(9) > 7 || num(15) > 7 {
            return None;
        }
        let index = (0..8).find(|&i| self.settings.channel_flag(i, 6) && self.settings.channel_name(i) == name);
        let (hash, payload): (u8, Vec<u8, 256>) = if name == "PKI" {
            // Only useful if some channel accepts downlink at all, and only
            // for us or between nodes we both know.
            if !(0..8).any(|i| self.settings.channel_flag(i, 6)) {
                return None;
            }
            let known = |n| self.db.get(n).map_or(false, |x| x.has_user());
            if to != self.node_id && !(known(from) && known(to)) {
                return None;
            }
            (0, Vec::from_slice(pb::find_bytes(mp, 5)?).ok()?)
        } else {
            let ch = self.channel_by_index(index? as u8);
            match pb::find_bytes(mp, 5) {
                Some(sealed) => (ch.hash(), Vec::from_slice(sealed).ok()?),
                None => {
                    let d = pb::find_bytes(mp, 4)?;
                    let encrypted_only = self.settings.module_on(settings::module::MQTT, 5);
                    if encrypted_only || pb::find_num(d, 1) == Some(6) {
                        return None;
                    }
                    (ch.hash(), ch.encrypt(id, from, d)?)
                }
            }
        };
        // The public server must not flood the local mesh.
        let hops = if self.mqtt_public_server() { 0 } else { num(9) as u8 };
        let mut f = packet::build_lora_packet(from, to, id, hash, hops, num(10) != 0, &payload)?;
        f[12] = (f[12] & 0x1F) | (num(15) as u8) << 5 | 0x10;
        Some(f)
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
                        self.pending_responses.push_front(qs);
                    }
                    let mut pkt = pkt;
                    if pkt.port == PortNum::Position {
                        // The channel decides how exactly we may be found.
                        let bits = self.settings.position_precision(pkt.channel as usize);
                        match modules::blur_position(&pkt.payload, bits) {
                            Some(p) => {
                                let mut w = pb::W::new();
                                for (f, v) in pb::R::new(&pkt.data_raw) {
                                    if f == 2 { w.bytes(2, &p); } else { w.val(f, v); }
                                }
                                pkt.data_raw = Vec::from_slice(&w.0).ok()?;
                            }
                            None => {
                                if let Some(nak) = self.encode_app_nak(pkt.id, ERR_NOT_AUTHORIZED) {
                                    self.pending_responses.push_back(nak);
                                }
                                return None;
                            }
                        }
                    }
                    // Stock adds the Data bitfield to everything it sends;
                    // receivers use it to trust hop counts.
                    let mut data = pkt.data_raw.clone();
                    if pb::find_num(&data, 9).is_none() {
                        let _ = data.extend_from_slice(&[0x48, self.settings.bitfield(pkt.want_response) as u8]);
                    }
                    if pkt.pki && !matches!(pkt.port, PortNum::Position | PortNum::NodeInfo | PortNum::Routing | PortNum::Traceroute) {
                        // The app may know a key this board has forgotten.
                        let known = self.db.get(pkt.to).and_then(|n| n.public_key());
                        if known.is_some() && pkt.public_key.is_some() && known != pkt.public_key {
                            // One of the two is wrong; do not guess.
                            if let Some(nak) = self.encode_app_nak(pkt.id, ERR_PKI_FAILED) {
                                self.pending_responses.push_back(nak);
                            }
                            return None;
                        }
                        if let (Some(k), None) = (pkt.public_key, known) {
                            let mut user = pb::W(self.db.get(pkt.to).map_or(alloc::vec::Vec::new(), |n| n.user.to_vec()));
                            user.bytes(8, &k);
                            self.db.set_user(pkt.to, &user.0);
                        }
                        // Never fall back to the shared channel key for
                        // something meant for one person's eyes.
                        if self.pkc_key_for(pkt.to, &data).is_none() {
                            let known = self.db.get(pkt.to).and_then(|n| n.public_key()).is_some();
                            let reason = if known { ERR_TOO_LARGE } else { ERR_UNKNOWN_KEY };
                            if let Some(nak) = self.encode_app_nak(pkt.id, reason) {
                                self.pending_responses.push_back(nak);
                            }
                            return None;
                        }
                    }
                    if self.key_known_but_too_long(pkt.to, &data) {
                        // The app did not mark it private, but it would have
                        // been. Do not let a few bytes decide who can read it.
                        if let Some(nak) = self.encode_app_nak(pkt.id, ERR_TOO_LARGE) {
                            self.pending_responses.push_back(nak);
                        }
                        return None;
                    }
                    if self.pkc_key_for(pkt.to, &data).is_none() && !self.channel_exists(pkt.channel) {
                        // Never send it on another channel instead.
                        if let Some(nak) = self.encode_app_nak(pkt.id, ERR_NO_CHANNEL) {
                            self.pending_responses.push_back(nak);
                        }
                        return None;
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

            // mqttClientProxyMessage
            (6, 2) => self.mqtt_downlink(pb::find_bytes(payload, 6)?).map(ToRadioResponse::Inject),

            // heartbeat: stock answers with its queue status
            (7, 2) => self.encode_queue_status(0).map(ToRadioResponse::FromRadio),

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
            self.pending_responses.push_front(encoded);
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
        let mut error = 0;
        if pkt.port == PortNum::Admin && !pkt.payload.is_empty() {
            let payload = pkt.payload.clone();
            if self.settings.is_managed() && !admin_is_request(&payload) {
                error = ERR_NOT_AUTHORIZED;
            } else {
                let (resp, e) = self.handle_admin(&payload);
                error = e;
                if !resp.is_empty() {
                    self.queue_local_reply(reply_to, PortNum::Admin, &resp.0, pkt.id, Priority::Reliable);
                }
            }
        }

        // Implicit ACK: Routing{} (error NONE) with request_id = packet id
        if pkt.id != 0 {
            let body = [0x18, error];
            let body = if error == 0 { &[][..] } else { &body[..] };
            self.queue_local_reply(reply_to, PortNum::Routing, body, pkt.id, Priority::Ack);
        }

        // QueueStatus first: the app's send path blocks on it
        if let Some(qs) = self.encode_queue_status(pkt.id) {
            self.pending_responses.push_front(qs);
        }

        self.pending_responses.pop_front().map(ToRadioResponse::FromRadio)
    }

    /// One AdminMessage, from the attached app or an authorised remote node.
    /// Returns the response (empty if there is none) and a `Routing.Error`.
    #[inline(never)]
    fn handle_admin(&mut self, payload: &[u8]) -> (pb::W, u8) {
        let mut resp = pb::W::new();
        let mut error = 0;
        for (field, v) in pb::R::new(payload) {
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
                    resp.msg(8, &self.settings.encode_module(v.as_u32().min(30) as usize + 1));
                }
                10 => {
                    resp.bytes(11, &self.settings.canned);
                }
                12 => {
                    resp.bytes(13, &self.encode_metadata_body());
                }
                14 => {
                    resp.bytes(15, &self.settings.ringtone);
                }
                16 => {
                    let (mut b, mut s, mut c) = (pb::W::new(), pb::W::new(), pb::W::new());
                    b.boolean(3, self.link.ble);
                    s.varint(1, 115_200).boolean(2, self.link.serial);
                    c.msg(3, &b).msg(4, &s);
                    resp.msg(17, &c);
                }
                19 => {
                    let mut pins = pb::W::new();
                    for (f, v) in pb::R::new(&self.settings.modules[settings::module::REMOTE_HARDWARE]) {
                        if f == 3 {
                            let mut p = pb::W::new();
                            p.varint(1, self.node_id as u64).bytes(2, v.as_bytes());
                            pins.msg(1, &p);
                        }
                    }
                    resp.msg(20, &pins);
                }
                24..=26 => {
                    // Only the board's own flash (location 0) exists.
                    if v.as_u32() == 0 {
                        self.backup = Some(match field {
                            24 => Backup::Save,
                            25 => Backup::Restore,
                            _ => Backup::Remove,
                        });
                    } else {
                        error = ERR_BAD_REQUEST;
                    }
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
                    if let Some(k) = pb::find_bytes(v.as_bytes(), 8).and_then(|s| pb::find_bytes(s, 2)) {
                        if k.len() == 32 && k.iter().any(|&b| b != 0) {
                            let mut key = [0u8; 32];
                            key.copy_from_slice(k);
                            key[0] &= 248;
                            key[31] = (key[31] & 127) | 64;
                            if self.private_key != Some(key) {
                                self.set_private_key(key);
                                self.key_change = Some(Some(key));
                                self.announce_user = true;
                            }
                        }
                    }
                    let a = self.settings.apply_set_config(v.as_bytes());
                    if a.radio {
                        // The default channel name follows the preset.
                        self.sync_channels();
                    }
                    self.radio_dirty |= a.radio;
                    self.announce_user |= role != self.settings.role;
                }
                35 => {
                    if !self.settings.apply_set_module(v.as_bytes()) {
                        error = ERR_BAD_REQUEST;
                    }
                }
                36 if v.as_bytes().len() <= 200 => {
                    self.settings.canned = v.as_bytes().to_vec();
                    self.settings.ext_dirty = true;
                }
                37 if v.as_bytes().len() <= 230 => {
                    self.settings.ringtone = v.as_bytes().to_vec();
                    self.settings.ext_dirty = true;
                }
                38 => self.db.remove(v.as_u32()),
                39 | 40 => self.flag_node(v.as_u32(), |n| n.favorite = field == 39),
                41 => {
                    self.settings.set_fixed_position(v.as_bytes());
                    self.announce_position = true;
                }
                42 => self.settings.remove_fixed_position(),
                43 => self.set_time(v.as_u32(), true),
                44 => {
                    resp.bytes(45, &self.settings.ui_config);
                }
                46 if v.as_bytes().len() <= 400 => {
                    self.settings.ui_config = v.as_bytes().to_vec();
                    self.settings.ext_dirty = true;
                }
                47 | 48 => self.flag_node(v.as_u32(), |n| n.ignored = field == 47),
                49 => self.flag_node(v.as_u32(), |n| n.muted = !n.muted),
                // begin / commit edit: saving already waits for a pause
                64 | 65 => {}
                66 => {
                    let c = v.as_bytes();
                    let num = pb::find_num(c, 1).unwrap_or(0) as u32;
                    if num == 0 || num == self.node_id {
                        error = ERR_BAD_REQUEST;
                        continue;
                    }
                    if let Some(u) = pb::find_bytes(c, 2) {
                        self.db.set_user(num, u);
                    }
                    let ignore = pb::find_num(c, 3).unwrap_or(0) != 0;
                    let verified = pb::find_num(c, 4).unwrap_or(0) != 0;
                    self.db.entry(num);
                    self.flag_node(num, |n| {
                        n.ignored = ignore;
                        // Keep a contact added on purpose from being evicted.
                        n.favorite |= !ignore;
                        n.verified |= verified;
                    });
                }
                // factory_reset_device / factory_reset_config
                94 | 99 => {
                    let lna_fixed = self.settings.lna_fixed;
                    self.settings = settings::Settings::default();
                    self.settings.lna_fixed = lna_fixed;
                    self.settings.dirty = true;
                    self.settings.ext_dirty = true;
                    self.db.clear();
                    self.sync_channels();
                    self.radio_dirty = true;
                    if field == 94 {
                        self.key_change = Some(None);
                    }
                    self.reboot_in_secs = Some(3);
                }
                97 | 98 => {
                    let secs = v.as_u64() as i64 as i32;
                    if secs >= 0 {
                        let secs = Some(secs.clamp(1, 600) as u32);
                        if field == 97 {
                            self.reboot_in_secs = secs;
                        } else {
                            self.shutdown_in_secs = secs;
                        }
                    }
                }
                100 => self.db.clear(),
                101 => {} // session passkey, checked by the caller
                // Responses need no answer; anything else is not offered here.
                2 | 4 | 6 | 8 | 11 | 13 | 15 | 17 | 20 | 45 => {}
                _ => error = ERR_BAD_REQUEST,
            }
        }
        (resp, error)
    }

    fn flag_node(&mut self, num: u32, f: impl FnOnce(&mut nodedb::Node)) {
        if let Some(n) = self.db.get_mut(num) {
            f(n);
            self.db.dirty = true;
            self.db.dirty_new = true;
        }
    }

    /// An AdminMessage that arrived over the air for this node. Only a node
    /// whose public key is one of ours to obey is served, only under
    /// public-key encryption, and every change needs the session key that
    /// comes with an earlier answer (so a recorded command cannot be
    /// replayed). Returns the frame to answer with.
    #[inline(never)]
    pub fn handle_remote_admin(&mut self, pkt: &MeshPacket) -> Option<Vec<u8, 256>> {
        let payload = match pkt.payload {
            PacketPayload::Decoded(ref d) if d.port == PortNum::Admin && pkt.to == self.node_id => d.payload.clone(),
            _ => return None,
        };
        // Answers to requests the attached app made itself.
        if pb::R::new(&payload).all(|(f, _)| matches!(f, 2 | 4 | 6 | 8 | 11 | 13 | 15 | 17 | 20 | 45 | 101)) {
            return None;
        }
        let key = self.db.get(pkt.from).and_then(|n| n.public_key());
        let trusted = pkt.pki_encrypted && key.map_or(false, |k| self.settings.admin_keys().any(|a| a == k));
        let refuse = if !pkt.pki_encrypted {
            ERR_NOT_AUTHORIZED
        } else if !trusted {
            ERR_KEY_UNAUTHORIZED
        } else if !admin_is_request(&payload) && !self.session_ok(pb::find_bytes(&payload, 101)) {
            ERR_BAD_SESSION
        } else {
            0
        };
        if refuse != 0 {
            return self.create_data_packet(pkt.from, PortNum::Routing, &[0x18, refuse], pkt.id, false, pkt.channel);
        }
        let (mut resp, error) = self.handle_admin(&payload);
        if resp.is_empty() {
            return self.create_data_packet(pkt.from, PortNum::Routing, &[0x18, error], pkt.id, false, pkt.channel);
        }
        if let Some(k) = self.session_key() {
            resp.bytes(101, &k);
        }
        // Encrypted or not at all: it may hold channel keys.
        let mut d = pb::W::new();
        d.varint(1, 6).bytes(2, &resp.0).fixed32(6, pkt.id).varint(9, 0);
        if self.pkc_key_for(pkt.from, &d.0).is_none() {
            return self.create_data_packet(pkt.from, PortNum::Routing, &[0x18, ERR_TOO_LARGE], pkt.id, false, 0);
        }
        let hops = self.settings.hop_limit;
        self.create_packet_raw(pkt.from, 0, 0, hops, false, &d.0)
    }

    /// Current session key, renewed when older than 150 s.
    fn session_key(&mut self) -> Option<[u8; 8]> {
        if let Some((k, at)) = self.session {
            if ms_since(self.now_ms, at) < 150_000 {
                return Some(k);
            }
        }
        let mut k = [0u8; 8];
        (self.rng?)(&mut k);
        self.session = Some((k, self.now_ms));
        Some(k)
    }

    fn session_ok(&self, given: Option<&[u8]>) -> bool {
        match (self.session, given) {
            (Some((k, at)), Some(g)) => ms_since(self.now_ms, at) < 300_000 && g == k,
            _ => false,
        }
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
        self.end_dump(self.client);
        self.config_request_id = config_id;
        self.config_channel_index = 0;

        // Same order as stock PhoneAPI: my_info, own node, metadata,
        // channels, config, moduleConfig, the other nodes, config_complete.
        if config_id != NONCE_ONLY_DB {
            if let Some(my_info) = self.encode_privacy_myinfo() {
                self.pending_responses.push_back(my_info);
            }
            if let Some(ui) = from_radio(17, &self.settings.ui_config) {
                self.pending_responses.push_back(ui);
            }
        }
        if let Some(node_info) = self.encode_privacy_nodeinfo() {
            self.pending_responses.push_back(node_info);
        }
        if config_id != NONCE_ONLY_DB {
            if let Some(metadata) = self.encode_device_metadata() {
                self.pending_responses.push_back(metadata);
            }
            if let Some(map) = from_radio(19, &settings::region_preset_map().0) {
                self.pending_responses.push_back(map);
            }

            for i in 0..8u8 {
                if let Some(channel_config) = self.encode_channel_config(i) {
                    self.pending_responses.push_back(channel_config);
                }
            }

            // Config sections: device, position, power, network, display, lora,
            // bluetooth, security, session key, device UI
            for section in 1..=settings::CONFIG_SECTIONS as u8 {
                if let Some(config) = self.encode_config_section(section) {
                    self.pending_responses.push_back(config);
                }
            }

            for section in 1..=settings::MODULE_SECTIONS as u8 {
                if let Some(module) = self.encode_module_config_section(section) {
                    self.pending_responses.push_back(module);
                }
            }
        }

        // Every node heard so far follows, one frame at a time.
        if self.dumps.is_full() {
            self.dumps.remove(0);
        }
        let _ = self.dumps.push(Dump {
            client: self.client,
            cursor: (config_id != NONCE_ONLY_CONFIG).then_some(0),
            complete: config_id,
        });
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
            .varint(11, 30200)
            .bytes(13, b"heltec-v4")
            .varint(15, self.db.len() as u64 + 1);
        from_radio(3, &my_info.0)
    }

    /// DeviceMetadata message body (also used for admin get_device_metadata).
    fn encode_metadata_body(&self) -> Vec<u8, 128> {
        let mut meta = pb::W::new();
        // Pages for things this board or firmware does not have: serial
        // module, audio, ambient light, pax counter, WiFi and
        // TAK. (Range test is offered, though stock 2.8 hides it.)
        const EXCLUDED: u64 = 0x0002 | 0x0080 | 0x0400 | 0x1000 | 0x4000 | 0x20000;
        meta.bytes(1, PROTOCOL_VERSION.as_bytes())
            .varint(2, 25)
            .boolean(3, true)
            .boolean(5, true)
            .varint_nz(7, self.settings.role as u64)
            .varint(9, 110) // HELTEC_V4
            .boolean(10, self.settings.module_on(settings::module::REMOTE_HARDWARE, 1))
            .boolean(11, self.public_key.is_some())
            .varint(12, EXCLUDED);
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
    /// field 9; sections mqtt=1 … mesh_beacon=17.
    fn encode_module_config_section(&self, section: u8) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        from_radio(9, &self.settings.encode_module(section as usize).0)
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


/// Does this AdminMessage only ask for something?
fn admin_is_request(payload: &[u8]) -> bool {
    pb::R::new(payload).all(|(f, _)| matches!(f, 1 | 3 | 5 | 7 | 10 | 12 | 14 | 16 | 19 | 44 | 101))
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

    /// Treat as if it had just been received.
    Inject(Vec<u8, 256>),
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
    /// The app wants public-key encryption, and with which key.
    pub pki: bool,
    pub public_key: Option<[u8; 32]>,
}

/// Parse ToRadio { packet: MeshPacket } per the real protobuf schema:
/// MeshPacket: from(1,fixed32) to(2,fixed32) channel(3,varint)
///             decoded(4,len) encrypted(5,len) id(6,fixed32) …
///             hop_limit(9,varint) want_ack(10,varint)
/// Data: portnum(1,varint) payload(2,len) want_response(3,varint) …
pub fn parse_toradio_meshpacket(payload: &[u8]) -> Option<ParsedToRadioPacket> {
    let mp = pb::find_bytes(payload, 1)?;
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
        pki: false,
        public_key: None,
    };
    for (field, v) in pb::R::new(mp) {
        match field {
            1 => pkt.from = v.as_u32(),
            2 => pkt.to = v.as_u32(),
            3 => pkt.channel = v.as_u32() as u8,
            4 => pkt.data_raw = Vec::from_slice(v.as_bytes()).ok()?,
            6 => pkt.id = v.as_u32(),
            9 => pkt.hop_limit = v.as_u32().min(7) as u8,
            10 => pkt.want_ack = v.as_u32() != 0,
            16 => pkt.public_key = <[u8; 32]>::try_from(v.as_bytes()).ok(),
            17 => pkt.pki = v.as_u32() != 0,
            _ => {}
        }
    }
    for (field, v) in pb::R::new(&pkt.data_raw) {
        match field {
            1 => pkt.port = PortNum::from(v.as_u32()),
            2 => pkt.payload = Vec::from_slice(v.as_bytes()).ok()?,
            3 => pkt.want_response = v.as_u32() != 0,
            _ => {}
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
        while let Some(f) = h.poll_dump(h.client) {
            out.push(f.to_vec());
        }
        out
    }

    #[test]
    fn two_apps_can_download_the_setup_at_the_same_time() {
        let mut h = MeshtasticHandler::new(0x1111_1111);
        let ask = |h: &mut MeshtasticHandler, client: u16, id: u8| {
            let mut frame = MeshtasticFrame::new();
            frame.payload.extend_from_slice(&[0x18, id]).unwrap();
            h.client = client;
            let _ = h.process_toradio(&frame);
            while h.poll_pending_response().is_some() {}
        };
        ask(&mut h, 1, 41);
        ask(&mut h, 2, 42);
        let last = |h: &mut MeshtasticHandler, c| core::iter::from_fn(|| h.poll_dump(c)).last().unwrap();
        assert_eq!(pb::find_num(&last(&mut h, 1), 7), Some(41));
        assert_eq!(h.dump_clients().as_slice(), &[2]);
        assert_eq!(pb::find_num(&last(&mut h, 2), 7), Some(42));
        assert!(!h.dump_pending());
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
    fn clock_does_not_jump_when_the_stamp_is_newer_than_the_tick() {
        // The main loop reads the time once per pass; an app frame handled
        // later in the same pass anchors the clock a few ms "ahead" of it.
        let mut m = MeshtasticHandler::new(1);
        m.tick(100_020);
        m.set_time(1_800_000_000, true);
        m.tick(100_000);
        assert_eq!(m.epoch_now(), 1_800_000_000);
        m.tick(101_020);
        assert_eq!(m.epoch_now(), 1_800_000_001);
        // Still right after weeks, across the counter's wrap.
        let mut t = 101_020u32;
        for _ in 0..60 * 24 {
            t = t.wrapping_add(3_600_000);
            m.tick(t);
        }
        assert_eq!(m.epoch_now(), 1_800_000_001 + 60 * 24 * 3600);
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
        assert!(ours.create_position_packet().is_none(), "not shared on this channel");
        let share = |m: &mut MeshtasticHandler| {
            let mut ms = pb::W::new();
            ms.varint(1, 32);
            let mut cs = pb::W::new();
            cs.bytes(2, &[3; 32]).msg(7, &ms);
            let mut ch = pb::W::new();
            ch.msg(2, &cs).varint(3, 1);
            m.settings.apply_set_channel(&ch.0);
            m.sync_channels();
        };
        share(&mut ours);
        let air = ours.create_position_packet().unwrap();
        let mut rx = MeshtasticHandler::new(2);
        share(&mut rx);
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

    // ---- parity with stock 2.8.4 ----

    // ---- security audit, v1.7.1 ----

    #[test]
    fn a_stranger_cannot_replace_a_known_key() {
        let (a, mut b) = pair();
        let good = a.public_key.unwrap();
        assert_eq!(b.db.get(0xAAAA_0001).unwrap().public_key(), Some(good));
        // Same node number, another key or none.
        for key in [Some([0x66; 32]), None] {
            let mut evil = MeshtasticHandler::new(0xAAAA_0001);
            if let Some(k) = key {
                evil.set_private_key(k);
            }
            let info = evil.create_node_info_packet().unwrap();
            b.process_lora_packet(&info, -80, 5.0);
            assert_eq!(b.db.get(0xAAAA_0001).unwrap().public_key(), Some(good));
        }
        // Removing the node lets it introduce itself again.
        b.db.remove(0xAAAA_0001);
        let mut new = MeshtasticHandler::new(0xAAAA_0001);
        new.set_private_key([0x66; 32]);
        b.process_lora_packet(&new.create_node_info_packet().unwrap(), -80, 5.0);
        assert_eq!(b.db.get(0xAAAA_0001).unwrap().public_key(), new.public_key);
    }

    #[test]
    fn hostile_lengths_are_refused() {
        // On the board (32 bits) the largest one wrapped around; here it is
        // the conversion and bounds that are tested.
        for len in [&[0x7F][..], &[0xFF, 0xFF, 0xFF, 0xFF, 0x0F], &[0xFF; 9], &[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 1]] {
            let mut d = vec![8, 1, 0x12];
            d.extend_from_slice(len);
            assert!(protobuf::decode_data(&d).is_none());
        }
    }

    #[test]
    fn packet_ids_cannot_be_predicted_and_bad_senders_are_dropped() {
        let (mut a, mut b) = pair();
        a.rng = Some(test_rng);
        let ids: std::vec::Vec<u32> = (0..50).map(|_| a.next_packet_id()).collect();
        assert!(ids.windows(2).all(|w| w[1] != w[0].wrapping_add(1)));
        for from in [0u32, 0xFFFF_FFFF] {
            let mut f = a.create_text_message(0xBBBB_0002, "x").unwrap();
            f[4..8].copy_from_slice(&from.to_le_bytes());
            assert!(b.process_lora_packet(&f, -80, 5.0).is_none());
        }
        assert!(a.create_packet_raw(0xFFFF_FFFF, 0, 4, 3, false, &[8, 1]).is_none(), "channel 4 does not exist");
    }

    #[test]
    fn a_long_direct_message_does_not_fall_back_to_the_channel_key() {
        let (a, _) = pair();
        let data = |n: usize| {
            let mut d = pb::W::new();
            d.varint(1, 1).bytes(2, &std::vec![b'x'; n]);
            d.0
        };
        assert!(!a.key_known_but_too_long(0xBBBB_0002, &data(200)));
        assert!(a.key_known_but_too_long(0xBBBB_0002, &data(230)));
        assert!(!a.key_known_but_too_long(0xFFFF_FFFF, &data(230)), "broadcasts use the channel");
        assert!(!a.key_known_but_too_long(0xCCCC_0003, &data(230)), "no key known");
    }

    #[test]
    fn random_and_damaged_packets_never_panic() {
        let mut x = 0x1234_5678u32;
        let mut rnd = move || {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x
        };
        let (mut a, mut b) = pair();
        for i in 0..60_000u32 {
            let f: std::vec::Vec<u8> = if i % 3 == 0 {
                (0..rnd() % 256).map(|_| rnd() as u8).collect()
            } else {
                // Well encrypted rubbish, starting like a real message.
                let port = [1u32, 3, 4, 5, 6, 34, 65, 66, 67, 70, 71][rnd() as usize % 11];
                let mut d = pb::W::new();
                let body: std::vec::Vec<u8> = (0..rnd() % 60).map(|_| rnd() as u8).collect();
                d.varint(1, port as u64).bytes(2, &body);
                let mut d = d.0;
                for _ in 0..rnd() % 4 {
                    let at = rnd() as usize % d.len();
                    d[at] = rnd() as u8;
                }
                let to = if i % 2 == 0 { 0xBBBB_0002 } else { 0xFFFF_FFFF };
                a.create_packet_raw(to, 0, 0, 3, false, &d).map_or(vec![], |v| v.to_vec())
            };
            if let Some(p) = b.process_lora_packet(&f, -80, 5.0) {
                let _ = b.handle_remote_admin(&p);
                let _ = b.create_traceroute_reply(&p);
                let _ = encode_fromradio_packet(&p);
            }
            let app: std::vec::Vec<u8> = (0..rnd() % 80).map(|_| rnd() as u8).collect();
            let _ = parse_toradio_meshpacket(&app);
        }
    }

    fn test_rng(b: &mut [u8]) {
        use std::sync::atomic::{AtomicU8, Ordering};
        static N: AtomicU8 = AtomicU8::new(1);
        for x in b.iter_mut() {
            *x = N.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn pair() -> (MeshtasticHandler, MeshtasticHandler) {
        let mut a = MeshtasticHandler::new(0xAAAA_0001);
        let mut b = MeshtasticHandler::new(0xBBBB_0002);
        for (h, k) in [(&mut a, 0x11), (&mut b, 0x22)] {
            h.set_private_key([k; 32]);
            h.rng = Some(test_rng);
            h.tick(1_000);
            h.set_time(1_800_000_000, true);
        }
        let ia = a.create_node_info_packet().unwrap();
        let ib = b.create_node_info_packet().unwrap();
        b.process_lora_packet(&ia, -80, 5.0).unwrap();
        a.process_lora_packet(&ib, -80, 5.0).unwrap();
        (a, b)
    }

    fn decoded(p: &MeshPacket) -> &DataPayload {
        match p.payload {
            PacketPayload::Decoded(ref d) => d,
            _ => panic!("not decoded"),
        }
    }

    /// `a` sends an AdminMessage to `b`; returns b's answer as a reads it.
    fn remote(a: &mut MeshtasticHandler, b: &mut MeshtasticHandler, m: &pb::W) -> DataPayload {
        let air = a.create_data_packet(b.node_id, PortNum::Admin, &m.0, 0, true, 0).unwrap();
        let got = b.process_lora_packet(&air, -80, 5.0).unwrap();
        let answer = b.handle_remote_admin(&got).expect("always answered");
        decoded(&a.process_lora_packet(&answer, -80, 5.0).unwrap()).clone()
    }

    #[test]
    fn remote_admin_needs_the_right_key_and_a_live_session() {
        let (mut a, mut b) = pair();
        let mut get = pb::W::new();
        get.varint(5, 5); // LoRa config
        let mut set = pb::W::new();
        set.bytes(36, b"Remote|Set");

        // Not an administrator: refused, nothing changes.
        assert_eq!(&remote(&mut a, &mut b, &get).payload[..], &[0x18, ERR_KEY_UNAUTHORIZED]);
        assert_eq!(&remote(&mut a, &mut b, &set).payload[..], &[0x18, ERR_KEY_UNAUTHORIZED]);

        let mut sec = pb::W::new();
        sec.bytes(3, &a.public_key.unwrap());
        let mut cfg = pb::W::new();
        cfg.msg(8, &sec);
        let mut m = pb::W::new();
        m.msg(34, &cfg);
        admin(&mut b, &m);

        // A change without a session key is refused.
        assert_eq!(&remote(&mut a, &mut b, &set).payload[..], &[0x18, ERR_BAD_SESSION]);
        let r = remote(&mut a, &mut b, &get);
        assert_eq!(r.port, PortNum::Admin);
        assert!(pb::find_bytes(&r.payload, 6).is_some());
        let key = pb::find_bytes(&r.payload, 101).unwrap().to_vec();
        let mut wrong = set.clone();
        wrong.bytes(101, &[0; 8]);
        assert_eq!(&remote(&mut a, &mut b, &wrong).payload[..], &[0x18, ERR_BAD_SESSION]);
        let mut good = set.clone();
        good.bytes(101, &key);
        assert_eq!(&remote(&mut a, &mut b, &good).payload[..], &[0x18, 0]);
        assert_eq!(b.settings.canned, b"Remote|Set");
        // The key dies after five minutes.
        b.tick(302_000);
        assert_eq!(&remote(&mut a, &mut b, &good).payload[..], &[0x18, ERR_BAD_SESSION]);

        // The same command on a shared channel instead of public keys.
        let mut c = MeshtasticHandler::new(0xCCCC_0003);
        let air = c.create_data_packet(b.node_id, PortNum::Admin, &get.0, 0, true, 0).unwrap();
        let got = b.process_lora_packet(&air, -80, 5.0).unwrap();
        assert!(!got.pki_encrypted);
        let ans = b.handle_remote_admin(&got).unwrap();
        assert_eq!(&decoded(&c.process_lora_packet(&ans, -80, 5.0).unwrap()).payload[..], &[0x18, ERR_NOT_AUTHORIZED]);
    }

    #[test]
    fn a_managed_node_takes_no_changes_from_the_attached_app() {
        let mut h = MeshtasticHandler::new(1);
        let mut sec = pb::W::new();
        sec.bytes(3, &[9; 32]).boolean(4, true);
        let mut cfg = pb::W::new();
        cfg.msg(8, &sec);
        let mut m = pb::W::new();
        m.msg(34, &cfg);
        admin(&mut h, &m);
        let mut m = pb::W::new();
        m.bytes(36, b"nope");
        admin(&mut h, &m);
        assert_eq!(h.settings.canned, settings::DEFAULT_CANNED);
    }

    #[test]
    fn the_whole_configuration_is_downloaded() {
        let mut h = MeshtasticHandler::new(1);
        let frames = want_config(&mut h, 7);
        for i in 1..=10 {
            assert!(frames.iter().filter_map(|f| pb::find_bytes(f, 5)).any(|c| pb::find_bytes(c, i).is_some()), "config {i}");
        }
        for i in 1..=17 {
            assert!(frames.iter().filter_map(|f| pb::find_bytes(f, 9)).any(|c| pb::find_bytes(c, i).is_some()), "module {i}");
        }
        assert!(frames.iter().any(|f| pb::find_bytes(f, 19).is_some()), "region map");
        let meta = frames.iter().find_map(|f| pb::find_bytes(f, 13)).unwrap();
        assert_eq!(pb::find_bytes(meta, 1), Some(PROTOCOL_VERSION.as_bytes()));
        assert_eq!(pb::find_num(meta, 11), None);
    }

    #[test]
    fn routers_repeat_and_clients_stand_back() {
        let (_, mut b) = pair();
        let a = 0xAAAA_0001;
        assert_eq!(b.on_overheard_relay(a, 0xFFFF_FFFF), Overheard::Cancel);
        assert!(!b.relays_early(a, true));
        b.settings.role = ROLE_ROUTER;
        assert_eq!(b.on_overheard_relay(a, 0xFFFF_FFFF), Overheard::Keep);
        assert!(b.relays_early(a, false));
        assert!(!b.keeps_hops(1), "not a favourite router");
        b.db.get_mut(a).unwrap().favorite = true;
        assert!(!b.keeps_hops(1), "a client");
        let mut u = pb::W(b.db.get(a).unwrap().user.to_vec());
        u.varint(7, 2);
        b.db.set_user(a, &u.0);
        assert!(b.keeps_hops(1));
        b.settings.role = ROLE_CLIENT_BASE;
        assert_eq!(b.on_overheard_relay(a, 0xFFFF_FFFF), Overheard::Late);
        assert_eq!(b.on_overheard_relay(5, 6), Overheard::Cancel);
    }

    #[test]
    fn canned_message_goes_out_and_shows_in_the_app() {
        let (mut a, mut b) = pair();
        assert_eq!(a.settings.canned_list(), ["Hi", "Bye", "Yes", "No", "Ok"]);
        let (air, copy) = a.create_canned_message("Hi").unwrap();
        assert_eq!(&decoded(&b.process_lora_packet(&air, -80, 5.0).unwrap()).payload[..], b"Hi");
        let mp = pb::find_bytes(&copy, 2).unwrap();
        assert_eq!(pb::find_num(mp, 1), Some(0xAAAA_0001));
        assert_eq!(pb::find_bytes(pb::find_bytes(mp, 4).unwrap(), 2), Some(&b"Hi"[..]));
    }

    #[test]
    fn a_full_node_list_fits_in_flash() {
        let mut h = MeshtasticHandler::new(1);
        for i in 0..nodedb::MAX_NODES as u32 {
            let mut u = pb::W::new();
            u.bytes(1, b"!00000000").bytes(2, &[b'x'; 39]).bytes(3, b"abcd").bytes(4, &[1; 6]).varint(5, 110).varint(7, 2).bytes(8, &[7; 32]);
            h.db.set_user(100 + i, &u.0);
        }
        assert_eq!(h.db.len(), nodedb::MAX_NODES);
        let n = h.nodedb_blob().len();
        assert!(n < 60 * 1024, "{n}");
    }

    /// Apps put the recipient's key (field 16) and "encrypt with it"
    /// (field 17) into direct messages. Up to v1.6.1 those two-byte tags
    /// were misread and such messages vanished.
    #[test]
    fn direct_message_with_the_recipients_key_attached() {
        let (mut a, mut b) = pair();
        let build = |to: u32, key: &[u8]| {
            let mut d = pb::W::new();
            d.varint(1, 1).bytes(2, b"for you");
            let mut mp = pb::W::new();
            mp.fixed32(2, to).msg(4, &d).fixed32(6, 0x1234_5678).boolean(10, true).bytes(16, key).boolean(17, true);
            let mut tr = pb::W::new();
            tr.msg(1, &mp);
            let mut f = MeshtasticFrame::new();
            f.payload.extend_from_slice(&tr.0).unwrap();
            f
        };
        let key = b.public_key.unwrap();
        for forgotten in [false, true] {
            if forgotten {
                a.db.clear();
            }
            let Some(ToRadioResponse::LoRaPacket(air)) = a.process_toradio(&build(b.node_id, &key)) else { panic!("dropped") };
            let got = b.process_lora_packet(&air, -80, 5.0).unwrap();
            assert!(got.pki_encrypted);
            assert_eq!((got.id, got.want_ack), (0x1234_5678, true));
            assert_eq!(&decoded(&got).payload[..], b"for you");
        }
        // No key at all: refused, not sent for everyone to read.
        while a.poll_pending_response().is_some() {}
        assert!(a.process_toradio(&build(0x7777_7777, &[])).is_none());
        assert!(a.has_pending_responses());
    }

    #[test]
    fn relay_modes() {
        let (mut a, mut b) = pair();
        let air = a.create_text_message(0xFFFF_FFFF, "x").unwrap();
        let text = b.process_lora_packet(&air, -80, 5.0).unwrap();
        let mut noise = text.clone();
        noise.payload = PacketPayload::Encrypted(Vec::new());
        let mut stranger = text.clone();
        stranger.from = 99;
        let mut odd = text.clone();
        if let PacketPayload::Decoded(ref mut d) = odd.payload {
            d.port_num = 256;
        }
        for (mode, want) in [(0, [true, true, true, true]), (2, [true, false, true, true]), (3, [true, false, false, true]), (4, [false; 4]), (5, [true, true, true, false])] {
            b.settings.rebroadcast_mode = mode;
            let got = [&text, &noise, &stranger, &odd].map(|p| b.relay_mode_allows(p));
            assert_eq!(got, want, "mode {mode}");
        }
    }

    fn enable(h: &mut MeshtasticHandler, section: usize, body: &pb::W) {
        let mut c = pb::W::new();
        c.msg(section as u32, body);
        let mut m = pb::W::new();
        m.msg(35, &c);
        admin(h, &m);
    }

    fn private_channel(h: &mut MeshtasticHandler, name: &str) {
        let mut cs = pb::W::new();
        cs.bytes(2, &[0x42; 32]).bytes(3, name.as_bytes()).boolean(5, true).boolean(6, true);
        let mut ch = pb::W::new();
        ch.msg(2, &cs).varint(3, 1);
        let mut m = pb::W::new();
        m.msg(33, &ch);
        admin(h, &m);
    }

    #[test]
    fn mqtt_through_the_phone_goes_up_and_comes_down() {
        let (mut a, mut b) = pair();
        for h in [&mut a, &mut b] {
            private_channel(h, "club");
            for sealed in [true, false] {
                let mut q = pb::W::new();
                q.boolean(1, true).bytes(2, b"broker.local").boolean(5, sealed).bytes(8, b"msh/US").boolean(9, true);
                enable(h, settings::module::MQTT, &q);
            }
        }
        let air = a.create_text_message(0xFFFF_FFFF, "over the net").unwrap();
        let up = a.mqtt_uplink(&air).expect("uplinked");
        let msg = pb::find_bytes(&up, 14).unwrap().to_vec();
        assert_eq!(pb::find_bytes(&msg, 1), Some(&b"msh/US/2/e/club/!aaaa0001"[..]));
        // The other phone hands it to its board, which treats it as heard.
        let mut tr = pb::W::new();
        tr.bytes(6, &msg);
        let mut f = MeshtasticFrame::new();
        f.payload.extend_from_slice(&tr.0).unwrap();
        let Some(ToRadioResponse::Inject(raw)) = b.process_toradio(&f) else { panic!("not accepted") };
        let got = b.process_lora_packet(&raw, 0, 0.0).unwrap();
        assert!(got.via_mqtt);
        assert_eq!(&decoded(&got).payload[..], b"over the net");
        // It is not sent back up, and our own echo is dropped.
        assert!(b.mqtt_uplink(&raw).is_none());
        assert!(a.process_toradio(&f).is_none());
        // Off means off.
        enable(&mut b, settings::module::MQTT, &pb::W::new());
        assert!(b.process_toradio(&f).is_none());
        assert!(b.mqtt_uplink(&air).is_none());
    }

    struct Pins {
        level: [bool; 49],
        writes: usize,
    }
    impl Default for Pins {
        fn default() -> Self {
            Pins { level: [false; 49], writes: 0 }
        }
    }
    impl modules::Gpio for Pins {
        fn input(&mut self, _: u8, _: bool) {}
        fn output(&mut self, pin: u8, high: bool) {
            self.level[pin as usize] = high;
            self.writes += 1;
        }
        fn read(&mut self, pin: u8) -> bool {
            self.level[pin as usize]
        }
    }

    fn airs(out: alloc::vec::Vec<modules::Out>) -> alloc::vec::Vec<Vec<u8, 256>> {
        out.into_iter().filter_map(|o| if let modules::Out::Air(f, _) = o { Some(f) } else { None }).collect()
    }

    #[test]
    fn store_and_forward_replays_what_a_node_missed() {
        let (mut a, mut b) = pair();
        let mut c = MeshtasticHandler::new(0xCCCC_0003);
        for h in [&mut a, &mut b, &mut c] {
            private_channel(h, "club");
        }
        let mut s = pb::W::new();
        s.boolean(1, true).boolean(6, true);
        enable(&mut b, settings::module::STORE_FORWARD, &s);
        let (mut m, mut pins) = (modules::Modules::new(), Pins::default());
        let mut ids = alloc::vec::Vec::new();
        for t in ["one", "two"] {
            let air = c.create_text_message(0xFFFF_FFFF, t).unwrap();
            let p = b.process_lora_packet(&air, -80, 5.0).unwrap();
            ids.push(p.id);
            m.on_packet(&mut b, &p, 2_000, &mut pins);
        }
        assert_eq!(m.stored_messages(), 2);
        // CLIENT_HISTORY from a node that came back into range.
        let mut req = pb::W::new();
        req.varint(1, 65);
        let air = a.create_data_packet(b.node_id, PortNum::StoreForward, &req.0, 0, false, 0).unwrap();
        let p = b.process_lora_packet(&air, -80, 5.0).unwrap();
        let head = airs(m.on_packet(&mut b, &p, 3_000, &mut pins));
        let h = a.process_lora_packet(&head[0], -80, 5.0).unwrap();
        let hist = pb::find_bytes(&decoded(&h).payload, 3).unwrap();
        assert_eq!(pb::find_num(hist, 1), Some(2));
        let mut got = alloc::vec::Vec::new();
        for t in (4..40).map(|s| s * 1_000) {
            b.tick(t);
            for f in airs(m.tick(&mut b, t, 0.0, &mut pins)) {
                let p = a.process_lora_packet(&f, -80, 5.0).unwrap();
                assert_eq!(p.from, 0xCCCC_0003, "under its author's name");
                got.push(pb::find_bytes(&decoded(&p).payload, 5).unwrap().to_vec());
            }
        }
        assert_eq!(got, [b"one".to_vec(), b"two".to_vec()]);
        // Asking again brings nothing twice.
        let p = b.process_lora_packet(&air, -80, 5.0).unwrap();
        let head = airs(m.on_packet(&mut b, &p, 50_000, &mut pins));
        let h = a.process_lora_packet(&head[0], -80, 5.0).unwrap();
        assert_eq!(pb::find_num(pb::find_bytes(&decoded(&h).payload, 3).unwrap(), 1), None);
    }

    #[test]
    fn pins_the_board_needs_are_never_touched() {
        let (mut a, mut b) = pair();
        for h in [&mut a, &mut b] {
            private_channel(h, "gpio");
        }
        let mut hw = pb::W::new();
        hw.boolean(1, true).boolean(2, true);
        enable(&mut b, settings::module::REMOTE_HARDWARE, &hw);
        let (mut m, mut pins) = (modules::Modules::new(), Pins::default());
        // Write every pin high.
        let mut w = pb::W::new();
        w.varint(1, 1).varint(2, u64::MAX).varint(3, u64::MAX);
        let mut d = pb::W::new();
        d.varint(1, 2).bytes(2, &w.0).varint(9, 0);
        // Port 2 to a node with a known key would go PKC: broadcast instead.
        let air = a.create_packet_raw(0xFFFF_FFFF, 0, 0, 3, false, &d.0).unwrap();
        let p = b.process_lora_packet(&air, -80, 5.0).unwrap();
        m.on_packet(&mut b, &p, 2_000, &mut pins);
        for i in 0..49u32 {
            assert_eq!(pins.level[i as usize], modules::pin_free(i), "pin {i}");
        }
        // The same command on the public channel is ignored.
        let mut open = MeshtasticHandler::new(7);
        enable(&mut open, settings::module::REMOTE_HARDWARE, &hw);
        let air = MeshtasticHandler::new(8).create_packet_raw(0xFFFF_FFFF, 0, 0, 3, false, &d.0).unwrap();
        let p = open.process_lora_packet(&air, -80, 5.0).unwrap();
        let mut pins = Pins::default();
        modules::Modules::new().on_packet(&mut open, &p, 2_000, &mut pins);
        assert_eq!(pins.writes, 0);
    }

    #[test]
    fn range_test_alerts_and_sensor() {
        let (mut a, mut b) = pair();
        let mut rt = pb::W::new();
        rt.boolean(1, true).varint(2, 30);
        enable(&mut b, settings::module::RANGE_TEST, &rt);
        let mut en = pb::W::new();
        en.boolean(1, true).varint(2, 500).varint(3, 47).boolean(4, true).boolean(5, true);
        enable(&mut b, settings::module::EXT_NOTIFICATION, &en);
        let mut ds = pb::W::new();
        ds.boolean(1, true).varint(2, 45).bytes(5, b"Door").varint(6, 48).varint(7, 3);
        enable(&mut b, settings::module::DETECTION_SENSOR, &ds);
        let (mut m, mut pins) = (modules::Modules::new(), Pins::default());
        let (mut seq, mut door) = (0, 0);
        for t in (1..1000u32).map(|x| x * 100) {
            pins.level[48] = t > 20_000;
            for f in airs(m.tick(&mut b, t, 0.0, &mut pins)) {
                let p = a.process_lora_packet(&f, -80, 5.0).unwrap();
                let d = decoded(&p);
                match d.port_num {
                    66 => {
                        assert_eq!(p.hop_limit, 0);
                        seq += 1;
                    }
                    10 => {
                        assert_eq!(&d.payload[..], b"Door detected");
                        door += 1;
                    }
                    p => panic!("unexpected port {p}"),
                }
            }
        }
        assert_eq!((seq, door), (4, 1));
        // A message pulses the pin for half a second.
        let air = a.create_text_message(0xFFFF_FFFF, "ding").unwrap();
        let p = b.process_lora_packet(&air, -80, 5.0).unwrap();
        m.on_packet(&mut b, &p, 100_000, &mut pins);
        assert!(pins.level[47]);
        m.tick(&mut b, 100_600, 0.0, &mut pins);
        assert!(!pins.level[47]);
    }

    #[test]
    fn repeated_positions_and_floods_are_not_relayed() {
        let (mut a, mut b) = pair();
        let mut m = modules::Modules::new();
        let mut pos = pb::W::new();
        pos.fixed32(1, 400_000_000).fixed32(2, 100_000_000);
        let air = a.create_data_packet(0xFFFF_FFFF, PortNum::Position, &pos.0, 0, false, 0).unwrap();
        let p = b.process_lora_packet(&air, -80, 5.0).unwrap();
        assert!(m.worth_relaying(&b, &p, 1_000));
        assert!(!m.worth_relaying(&b, &p, 60_000));
        assert!(m.worth_relaying(&b, &p, 7 * 3_600_000));
        let mut t = pb::W::new();
        t.varint(8, 60).varint(9, 2);
        enable(&mut b, settings::module::TRAFFIC, &t);
        let air = a.create_text_message(0xFFFF_FFFF, "spam").unwrap();
        let p = b.process_lora_packet(&air, -80, 5.0).unwrap();
        let mut m = modules::Modules::new();
        let got: alloc::vec::Vec<bool> = (0..4).map(|i| m.worth_relaying(&b, &p, i * 100)).collect();
        assert_eq!(got, [true, true, false, false]);
        assert!(m.worth_relaying(&b, &p, 61_000));
    }

    #[test]
    fn phone_position_follows_the_channel_setting() {
        let mut h = MeshtasticHandler::new(1);
        let mut pos = pb::W::new();
        pos.fixed32(1, 407_128_000).fixed32(2, 100_000_000);
        let f = to_radio(0xFFFF_FFFF, 3, &pos.0, 5, false);
        assert!(h.process_toradio(&f).is_none(), "sharing is off by default");
        private_channel(&mut h, "club");
        let mut ms = pb::W::new();
        ms.varint(1, 13);
        h.settings.channels[0].settings.extend_from_slice(&{ let mut w = pb::W::new(); w.msg(7, &ms); w.0 });
        let Some(ToRadioResponse::LoRaPacket(air)) = h.process_toradio(&f) else { panic!() };
        let mut rx = MeshtasticHandler::new(2);
        private_channel(&mut rx, "club");
        let got = rx.process_lora_packet(&air, -80, 5.0).unwrap();
        let lat = pb::find_num(&decoded(&got).payload, 1).unwrap() as i64;
        assert!(lat != 407_128_000 && (lat - 407_128_000).abs() < 1 << 18);
        assert_eq!(pb::find_num(&decoded(&got).payload, 23), Some(13));
    }
}
