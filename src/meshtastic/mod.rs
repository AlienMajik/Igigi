pub mod protobuf;
pub mod channel;
pub mod packet;
pub mod encryption;

pub use protobuf::*;
pub use channel::*;
pub use packet::*;
pub use encryption::*;

use heapless::Vec;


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

    /// Nodes heard on the mesh (from their NodeInfo), so an app that
    /// connects later still learns about them.
    pub nodes: Vec<KnownNode, MAX_KNOWN_NODES>,
    /// Next stored node to hand to the app after its config download.
    replay_cursor: Option<usize>,
    /// Bumped each time an app asks for its config (i.e. connects).
    pub config_requests: u32,

    parser: MeshtasticParser,


    pending_responses: heapless::Deque<Vec<u8, MAX_MESSAGE_SIZE>, 40>,

    config_request_id: u32,

    config_channel_index: u8,
}

pub const MAX_KNOWN_NODES: usize = 40;

/// A node heard on the mesh: its number and the User record it announced.
#[derive(Debug, Clone)]
pub struct KnownNode {
    pub num: u32,
    pub user: Vec<u8, 100>,
    pub snr: f32,
    pub rssi: i32,
    pub channel: u8,
    /// Order of arrival, for evicting the stalest entry.
    pub seq: u32,
}

impl MeshtasticHandler {

    /// Remember (or refresh) a node from a NodeInfo packet it sent.
    fn remember_node(&mut self, pkt: &MeshPacket) {
        let d = match pkt.payload {
            PacketPayload::Decoded(ref d) if d.port == PortNum::NodeInfo => d,
            _ => return,
        };
        if pkt.from == self.node_id || pkt.from == 0 || d.payload.is_empty() {
            return;
        }
        let user = match Vec::from_slice(&d.payload) {
            Ok(u) => u,
            Err(_) => return,
        };
        let seq = self.nodes.iter().map(|n| n.seq).max().unwrap_or(0).wrapping_add(1);
        let node = KnownNode {
            num: pkt.from,
            user,
            snr: pkt.rx_snr,
            rssi: pkt.rx_rssi,
            channel: pkt.channel,
            seq,
        };
        if let Some(slot) = self.nodes.iter_mut().find(|n| n.num == pkt.from) {
            *slot = node;
        } else if self.nodes.is_full() {
            if let Some(slot) = self.nodes.iter_mut().min_by_key(|n| n.seq) {
                *slot = node;
            }
        } else {
            let _ = self.nodes.push(node);
        }
    }

    /// Do we have this node's name yet?
    pub fn knows_node(&self, num: u32) -> bool {
        num == self.node_id || self.nodes.iter().any(|n| n.num == num)
    }

    /// True while stored nodes are still waiting to be handed to the app.
    pub fn replay_pending(&self) -> bool {
        self.replay_cursor.is_some()
    }

    /// The next stored node, as the NodeInfo packet the app would have seen
    /// had it been connected when the node announced itself.
    pub fn next_replay(&mut self) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        let i = self.replay_cursor?;
        let node = match self.nodes.get(i) {
            Some(n) => n.clone(),
            None => {
                self.replay_cursor = None;
                return None;
            }
        };
        self.replay_cursor = Some(i + 1);
        let pkt = MeshPacket {
            from: node.num,
            to: 0xFFFF_FFFF,
            channel: node.channel,
            id: self.next_packet_id(),
            hop_limit: 0,
            want_ack: false,
            priority: Priority::Default,
            rx_time: 0,
            rx_snr: node.snr,
            rx_rssi: node.rssi,
            payload: PacketPayload::Decoded(DataPayload {
                port: PortNum::NodeInfo,
                payload: Vec::from_slice(&node.user).ok()?,
                want_response: false,
                dest: 0,
                source: 0,
                request_id: 0,
                reply_id: 0,
                emoji: 0,
            }),
        };
        encode_fromradio_packet(&pkt)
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
                let _ = write!(n, "LunarCore {:04x}", node_id & 0xFFFF);
                n
            },
            short_name: {
                use core::fmt::Write;
                let mut n = heapless::String::new();
                let _ = write!(n, "{:04x}", node_id & 0xFFFF);
                n
            },
            owner_dirty: false,
            nodes: Vec::new(),
            replay_cursor: None,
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
    /// "duplicate" -- LunarCore's first transmissions after each reboot were
    /// discarded by real nodes exactly this way.
    pub fn seed_packet_id(&mut self, seed: u32) {
        self.last_packet_id = if seed == 0 { 1 } else { seed };
    }


    pub fn process_lora_packet(&mut self, data: &[u8], rssi: i32, snr: f32) -> Option<MeshPacket> {
        if data.len() <= LORA_HEADER_SIZE {
            return None;
        }


        let mut packet = packet::parse_lora_packet(data)?;


        packet.rx_rssi = rssi;
        packet.rx_snr = snr;


        let decrypted = self.decrypt_packet(&packet)?;

        self.rx_count += 1;
        self.remember_node(&decrypted);

        Some(decrypted)
    }


    fn decrypt_packet(&self, packet: &MeshPacket) -> Option<MeshPacket> {
        let mut result = packet.clone();

        if let PacketPayload::Encrypted(ref encrypted) = packet.payload {
            // packet.channel carries the channel hash; find a matching channel
            let (channel, index) = if packet.channel == self.primary_channel.hash() {
                (&self.primary_channel, 0u8)
            } else if let Some((i, ch)) = self
                .secondary_channels
                .iter()
                .enumerate()
                .find_map(|(i, c)| c.as_ref().filter(|c| c.hash() == packet.channel).map(|c| (i, c)))
            {
                (ch, (i + 1) as u8)
            } else {
                // Unknown hash: leave encrypted (still relayed/reported)
                return Some(result);
            };

            let decrypted = channel.decrypt(packet.id, packet.from, encrypted)?;

            if let Some(data) = protobuf::decode_data(&decrypted) {
                result.payload = PacketPayload::Decoded(data);
                result.channel = index;
            }
        }

        Some(result)
    }


    pub fn create_packet(
        &mut self,
        to: u32,
        port: PortNum,
        payload: &[u8],
        want_ack: bool,
    ) -> Option<Vec<u8, 256>> {
        let packet_id = self.next_packet_id();


        // Addressing lives in the LoRa header; stock firmware sends the inner
        // Data with dest/source zeroed, so leave them out here too.
        let data = DataPayload {
            port,
            payload: Vec::from_slice(payload).ok()?,
            ..Default::default()
        };


        let encoded = protobuf::encode_data(&data)?;


        let encrypted = self.primary_channel.encrypt(packet_id, self.node_id, &encoded)?;


        let lora_packet = packet::build_lora_packet(
            self.node_id,
            to,
            packet_id,
            self.primary_channel.hash(),
            DEFAULT_HOP_LIMIT,
            want_ack,
            &encrypted,
        )?;

        self.tx_count += 1;

        Some(lora_packet)
    }


    pub fn create_text_message(&mut self, to: u32, text: &str) -> Option<Vec<u8, 256>> {
        self.create_packet(to, PortNum::TextMessage, text.as_bytes(), true)
    }


    pub fn create_position_packet(&mut self) -> Option<Vec<u8, 256>> {
        let position = self.position.as_ref()?;
        let encoded = protobuf::encode_position(position)?;
        self.create_packet(0xFFFFFFFF, PortNum::Position, &encoded, false)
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
        let data = DataPayload {
            port: PortNum::NodeInfo,
            payload: Vec::from_slice(&user).ok()?,
            request_id,
            want_response: want_replies,
            ..Default::default()
        };
        let encoded = protobuf::encode_data(&data)?;
        let id = self.next_packet_id();
        self.create_packet_raw(to, id, 0, DEFAULT_HOP_LIMIT, false, &encoded)
    }

    /// Routing ACK for a packet another node sent us with want_ack:
    /// Data { portnum = ROUTING, payload = Routing { error_reason = NONE },
    /// request_id = the packet being acknowledged }.
    pub fn create_ack(&mut self, to: u32, request_id: u32, channel_index: u8) -> Option<Vec<u8, 256>> {
        let data = DataPayload {
            port: PortNum::Routing,
            payload: Vec::from_slice(&[0x18, 0x00]).ok()?,
            request_id,
            ..Default::default()
        };
        let encoded = protobuf::encode_data(&data)?;
        let id = self.next_packet_id();
        self.create_packet_raw(to, id, channel_index, DEFAULT_HOP_LIMIT, false, &encoded)
    }

    /// Encrypt and frame an already-encoded Data message. Used for packets
    /// from the app so its packet id and every Data field (reply id, emoji,
    /// want_response, ...) reach the mesh exactly as the app wrote them --
    /// the id is what delivery acknowledgements are matched on.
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
        let channel = match channel_index {
            0 => &self.primary_channel,
            n => self
                .secondary_channels
                .get(n as usize - 1)
                .and_then(|c| c.as_ref())
                .unwrap_or(&self.primary_channel),
        };
        let encrypted = channel.encrypt(id, self.node_id, data)?;
        let lora_packet = packet::build_lora_packet(
            self.node_id,
            to,
            id,
            channel.hash(),
            hop_limit.clamp(1, 7),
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
            payload: PacketPayload::Decoded(DataPayload {
                port: PortNum::Routing,
                payload: Vec::new(),
                want_response: false,
                dest: 0,
                source: 0,
                request_id,
                reply_id: 0,
                emoji: 0,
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
            self.set_owner_names(l, s);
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
                    self.create_packet_raw(
                        pkt.to,
                        pkt.id,
                        pkt.channel,
                        pkt.hop_limit,
                        pkt.want_ack,
                        &pkt.data_raw,
                    )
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


    /// Handle a MeshPacket the app addressed to this node: queue a QueueStatus,
    /// an implicit routing ACK (so sends show as delivered), and answer
    /// NodeInfo exchanges with our own user info. These jump ahead of any
    /// still-pending config frames so the app sees them before its
    /// retransmit timers fire.
    fn handle_local_packet(&mut self, pkt: &ParsedToRadioPacket) -> Option<ToRadioResponse> {
        let reply_to = if pkt.from != 0 { pkt.from } else { self.node_id };

        // NodeInfo exchange: reply with our User info
        if pkt.port == PortNum::NodeInfo && pkt.want_response {
            let user = self.encode_user();
            let mut payload: Vec<u8, MAX_LORA_PAYLOAD> = Vec::new();
            let _ = payload.extend_from_slice(&user);
            let response = MeshPacket {
                from: self.node_id,
                to: reply_to,
                channel: 0,
                id: self.next_packet_id(),
                hop_limit: 0,
                want_ack: false,
                priority: Priority::Default,
                rx_time: 0,
                rx_snr: 0.0,
                rx_rssi: 0,
                payload: PacketPayload::Decoded(DataPayload {
                    port: PortNum::NodeInfo,
                    payload,
                    want_response: false,
                    dest: 0,
                    source: 0,
                    request_id: pkt.id,
                    reply_id: 0,
                    emoji: 0,
                }),
            };
            if let Some(encoded) = encode_fromradio_packet(&response) {
                let _ = self.pending_responses.push_front(encoded);
            }
        }

        // Admin GET requests: the app blocks its connection flow on these
        // (it retries canned-messages/ringtone and disconnects if unanswered).
        if pkt.port == PortNum::Admin && !pkt.payload.is_empty() {
            // Field numbers above 15 (set_owner = 32, ...) use a two-byte tag.
            let (admin_tag, tag_len) = decode_varint(&pkt.payload);
            let admin_field = (admin_tag >> 3) as u32;
            let mut admin_resp: Vec<u8, 160> = Vec::new();
            match admin_field {
                // get_owner_request(3) -> get_owner_response(4): User
                3 => {
                    let user = self.encode_user();
                    let _ = write_tag(4, WIRE_LEN, &mut admin_resp);
                    let _ = encode_varint(user.len() as u64, &mut admin_resp);
                    let _ = admin_resp.extend_from_slice(&user);
                }
                // get_config_request(5, ConfigType) -> get_config_response(6)
                5 => {
                    let (cfg_type, _) = decode_varint(&pkt.payload[1..]);
                    let config = self.encode_config_message(cfg_type as u8 + 1);
                    let _ = write_tag(6, WIRE_LEN, &mut admin_resp);
                    let _ = encode_varint(config.len() as u64, &mut admin_resp);
                    let _ = admin_resp.extend_from_slice(&config);
                }
                // get_module_config_request(7, type) -> get_module_config_response(8)
                7 => {
                    let (mod_type, _) = decode_varint(&pkt.payload[1..]);
                    let mut module: Vec<u8, 8> = Vec::new();
                    let _ = write_tag(mod_type as u32 + 1, WIRE_LEN, &mut module);
                    let _ = encode_varint(0, &mut module);
                    let _ = write_tag(8, WIRE_LEN, &mut admin_resp);
                    let _ = encode_varint(module.len() as u64, &mut admin_resp);
                    let _ = admin_resp.extend_from_slice(&module);
                }
                // get_canned_message_module_messages_request(10) -> response(11): ""
                10 => {
                    let _ = write_tag(11, WIRE_LEN, &mut admin_resp);
                    let _ = encode_varint(0, &mut admin_resp);
                }
                // get_device_metadata_request(12) -> response(13)
                12 => {
                    let meta = self.encode_metadata_body();
                    let _ = write_tag(13, WIRE_LEN, &mut admin_resp);
                    let _ = encode_varint(meta.len() as u64, &mut admin_resp);
                    let _ = admin_resp.extend_from_slice(&meta);
                }
                // get_ringtone_request(14) -> response(15): ""
                14 => {
                    let _ = write_tag(15, WIRE_LEN, &mut admin_resp);
                    let _ = encode_varint(0, &mut admin_resp);
                }
                // get_device_connection_status_request(16) -> response(17): {}
                16 => {
                    let _ = write_tag(17, WIRE_LEN, &mut admin_resp);
                    let _ = encode_varint(0, &mut admin_resp);
                }
                // set_owner(32): User.
                32 => {
                    if pkt.payload.len() > tag_len {
                        let (len, c) = decode_varint(&pkt.payload[tag_len..]);
                        let start = tag_len + c;
                        if let Some(end) = start.checked_add(len as usize) {
                            if end <= pkt.payload.len() {
                                let mut user: Vec<u8, MAX_LORA_PAYLOAD> = Vec::new();
                                let _ = user.extend_from_slice(&pkt.payload[start..end]);
                                self.apply_set_owner(&user);
                            }
                        }
                    }
                }
                // Other sets (set_channel=33, set_config=34, …): the routing
                // ACK below is all the app needs.
                _ => {}
            }
            if !admin_resp.is_empty() {
                let mut payload: Vec<u8, MAX_LORA_PAYLOAD> = Vec::new();
                let _ = payload.extend_from_slice(&admin_resp);
                let response = MeshPacket {
                    from: self.node_id,
                    to: reply_to,
                    channel: 0,
                    id: self.next_packet_id(),
                    hop_limit: 0,
                    want_ack: false,
                    priority: Priority::Reliable,
                    rx_time: 0,
                    rx_snr: 0.0,
                    rx_rssi: 0,
                    payload: PacketPayload::Decoded(DataPayload {
                        port: PortNum::Admin,
                        payload,
                        want_response: false,
                        dest: 0,
                        source: 0,
                        request_id: pkt.id,
                        reply_id: 0,
                        emoji: 0,
                    }),
                };
                if let Some(encoded) = encode_fromradio_packet(&response) {
                    let _ = self.pending_responses.push_front(encoded);
                }
            }
        }

        // Implicit ACK: Routing{} (error NONE) with request_id = packet id
        if pkt.id != 0 {
            let ack = MeshPacket {
                from: self.node_id,
                to: reply_to,
                channel: 0,
                id: self.next_packet_id(),
                hop_limit: 0,
                want_ack: false,
                priority: Priority::Ack,
                rx_time: 0,
                rx_snr: 0.0,
                rx_rssi: 0,
                payload: PacketPayload::Decoded(DataPayload {
                    port: PortNum::Routing,
                    payload: Vec::new(),
                    want_response: false,
                    dest: 0,
                    source: 0,
                    request_id: pkt.id,
                    reply_id: 0,
                    emoji: 0,
                }),
            };
            if let Some(encoded) = encode_fromradio_packet(&ack) {
                let _ = self.pending_responses.push_front(encoded);
            }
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
        let mut buf: Vec<u8, MAX_MESSAGE_SIZE> = Vec::new();

        let _ = write_tag(1, WIRE_VARINT, &mut buf);
        let _ = encode_varint(0, &mut buf);

        let mut qs: Vec<u8, 24> = Vec::new();
        let _ = write_tag(2, WIRE_VARINT, &mut qs);
        let _ = encode_varint(16, &mut qs);
        let _ = write_tag(3, WIRE_VARINT, &mut qs);
        let _ = encode_varint(16, &mut qs);
        if packet_id != 0 {
            let _ = write_tag(4, WIRE_VARINT, &mut qs);
            let _ = encode_varint(packet_id as u64, &mut qs);
        }

        let _ = write_tag(11, WIRE_LEN, &mut buf);
        let _ = encode_varint(qs.len() as u64, &mut buf);
        let _ = buf.extend_from_slice(&qs);

        Some(buf)
    }

    fn build_config_response(&mut self, config_id: u32) -> Option<ToRadioResponse> {
        // Nonces used by the phone apps to request partial dumps (PhoneAPI):
        const NONCE_ONLY_CONFIG: u32 = 69420;
        const NONCE_ONLY_DB: u32 = 69421;

        self.pending_responses.clear();
        self.config_request_id = config_id;
        self.config_channel_index = 0;

        if config_id != NONCE_ONLY_DB {
            // Config dump, in the same order as real firmware:
            // my_info, own node_info, metadata, channels, config, moduleConfig
            if let Some(my_info) = self.encode_privacy_myinfo() {
                let _ = self.pending_responses.push_back(my_info);
            }

            if let Some(node_info) = self.encode_privacy_nodeinfo() {
                let _ = self.pending_responses.push_back(node_info);
            }

            if let Some(metadata) = self.encode_device_metadata() {
                let _ = self.pending_responses.push_back(metadata);
            }

            if let Some(channel_config) = self.encode_channel_config(0) {
                let _ = self.pending_responses.push_back(channel_config);
            }

            for i in 0..7 {
                if self.secondary_channels[i].is_some() {
                    if let Some(channel_config) = self.encode_channel_config((i + 1) as u8) {
                        let _ = self.pending_responses.push_back(channel_config);
                    }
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
            // Node database dump (just ourselves)
            if let Some(node_info) = self.encode_privacy_nodeinfo() {
                let _ = self.pending_responses.push_back(node_info);
            }
        }

        if config_id != NONCE_ONLY_CONFIG {
            // Follow the download with every node heard so far.
            self.replay_cursor = Some(0);
        }
        self.config_requests = self.config_requests.wrapping_add(1);
        if let Some(complete) = self.encode_config_complete(config_id) {
            let _ = self.pending_responses.push_back(complete);
        }


        self.pending_responses.pop_front().map(ToRadioResponse::FromRadio)
    }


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
        let mut buf: Vec<u8, MAX_MESSAGE_SIZE> = Vec::new();


        let _ = write_tag(1, WIRE_VARINT, &mut buf);
        let _ = encode_varint(0, &mut buf);


        // MyNodeInfo: my_node_num(1), reboot_count(8), min_app_version(11)
        let mut my_info: Vec<u8, 64> = Vec::new();

        let _ = write_tag(1, WIRE_VARINT, &mut my_info);
        let _ = encode_varint(self.node_id as u64, &mut my_info);

        let _ = write_tag(8, WIRE_VARINT, &mut my_info);
        let _ = encode_varint(1, &mut my_info);

        let _ = write_tag(11, WIRE_VARINT, &mut my_info);
        let _ = encode_varint(20300, &mut my_info);


        // FromRadio.my_info = field 3
        let _ = write_tag(3, WIRE_LEN, &mut buf);
        let _ = encode_varint(my_info.len() as u64, &mut buf);
        let _ = buf.extend_from_slice(&my_info);

        Some(buf)
    }

    /// DeviceMetadata message body (also used for admin get_device_metadata).
    fn encode_metadata_body(&self) -> Vec<u8, 64> {
        let mut meta: Vec<u8, 64> = Vec::new();

        // firmware_version(1)
        let fw = b"2.6.4.lunar";
        let _ = write_tag(1, WIRE_LEN, &mut meta);
        let _ = encode_varint(fw.len() as u64, &mut meta);
        let _ = meta.extend_from_slice(fw);
        // device_state_version(2)
        let _ = write_tag(2, WIRE_VARINT, &mut meta);
        let _ = encode_varint(23, &mut meta);
        // hasBluetooth(5)
        let _ = write_tag(5, WIRE_VARINT, &mut meta);
        let _ = encode_varint(1, &mut meta);
        // hw_model(9) = 110 (HELTEC_V4)
        let _ = write_tag(9, WIRE_VARINT, &mut meta);
        let _ = encode_varint(110, &mut meta);

        meta
    }

    /// FromRadio { metadata } — DeviceMetadata (field 13). The phone apps use
    /// firmware_version for compatibility checks during config download.
    fn encode_device_metadata(&self) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        let mut buf: Vec<u8, MAX_MESSAGE_SIZE> = Vec::new();

        let _ = write_tag(1, WIRE_VARINT, &mut buf);
        let _ = encode_varint(0, &mut buf);

        let meta = self.encode_metadata_body();

        // FromRadio.metadata = field 13
        let _ = write_tag(13, WIRE_LEN, &mut buf);
        let _ = encode_varint(meta.len() as u64, &mut buf);
        let _ = buf.extend_from_slice(&meta);

        Some(buf)
    }

    /// Config message with one populated oneof section (device=1 … security=8).
    fn encode_config_message(&self, section: u8) -> Vec<u8, 48> {
        let mut section_body: Vec<u8, 32> = Vec::new();
        match section {
            6 => {
                // LoRaConfig: use_preset(1)=true, modem_preset(2)=LONG_FAST,
                // region(7)=US, hop_limit(8)=3, tx_enabled(9)=true
                let _ = write_tag(1, WIRE_VARINT, &mut section_body);
                let _ = encode_varint(1, &mut section_body);
                let _ = write_tag(7, WIRE_VARINT, &mut section_body);
                let _ = encode_varint(1, &mut section_body);
                let _ = write_tag(8, WIRE_VARINT, &mut section_body);
                let _ = encode_varint(3, &mut section_body);
                let _ = write_tag(9, WIRE_VARINT, &mut section_body);
                let _ = encode_varint(1, &mut section_body);
            }
            7 => {
                // BluetoothConfig: enabled(1)=true, mode(2)=NO_PIN(2)
                let _ = write_tag(1, WIRE_VARINT, &mut section_body);
                let _ = encode_varint(1, &mut section_body);
                let _ = write_tag(2, WIRE_VARINT, &mut section_body);
                let _ = encode_varint(2, &mut section_body);
            }
            _ => {
                // Other sections: defaults (empty message)
            }
        }

        let mut config: Vec<u8, 48> = Vec::new();
        let _ = write_tag(section as u32, WIRE_LEN, &mut config);
        let _ = encode_varint(section_body.len() as u64, &mut config);
        let _ = config.extend_from_slice(&section_body);
        config
    }

    /// FromRadio { config { <section> } } — Config is FromRadio field 5.
    fn encode_config_section(&self, section: u8) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        let mut buf: Vec<u8, MAX_MESSAGE_SIZE> = Vec::new();

        let _ = write_tag(1, WIRE_VARINT, &mut buf);
        let _ = encode_varint(0, &mut buf);

        let config = self.encode_config_message(section);

        // FromRadio.config = field 5
        let _ = write_tag(5, WIRE_LEN, &mut buf);
        let _ = encode_varint(config.len() as u64, &mut buf);
        let _ = buf.extend_from_slice(&config);

        Some(buf)
    }

    /// FromRadio { moduleConfig { <section> } } — ModuleConfig is FromRadio
    /// field 9; sections mqtt=1 … paxcounter=13, all defaults.
    fn encode_module_config_section(&self, section: u8) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        let mut buf: Vec<u8, MAX_MESSAGE_SIZE> = Vec::new();

        let _ = write_tag(1, WIRE_VARINT, &mut buf);
        let _ = encode_varint(0, &mut buf);

        let mut module: Vec<u8, 8> = Vec::new();
        let _ = write_tag(section as u32, WIRE_LEN, &mut module);
        let _ = encode_varint(0, &mut module);

        // FromRadio.moduleConfig = field 9
        let _ = write_tag(9, WIRE_LEN, &mut buf);
        let _ = encode_varint(module.len() as u64, &mut buf);
        let _ = buf.extend_from_slice(&module);

        Some(buf)
    }


    /// Encode our User protobuf (id, long/short name, hw_model).
    fn encode_user(&self) -> Vec<u8, 96> {
        let mut user: Vec<u8, 96> = Vec::new();

        let id_str = format_node_id(self.node_id);
        let _ = write_tag(1, WIRE_LEN, &mut user);
        let _ = encode_varint(id_str.len() as u64, &mut user);
        let _ = user.extend_from_slice(id_str.as_bytes());

        let _ = write_tag(2, WIRE_LEN, &mut user);
        let _ = encode_varint(self.long_name.len() as u64, &mut user);
        let _ = user.extend_from_slice(self.long_name.as_bytes());

        let _ = write_tag(3, WIRE_LEN, &mut user);
        let _ = encode_varint(self.short_name.len() as u64, &mut user);
        let _ = user.extend_from_slice(self.short_name.as_bytes());

        // User.hw_model(5) = 110 (HELTEC_V4); role stays default CLIENT
        let _ = write_tag(5, WIRE_VARINT, &mut user);
        let _ = encode_varint(110, &mut user);

        user
    }

    fn encode_privacy_nodeinfo(&self) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        let mut buf: Vec<u8, MAX_MESSAGE_SIZE> = Vec::new();


        let _ = write_tag(1, WIRE_VARINT, &mut buf);
        let _ = encode_varint(0, &mut buf);


        let mut node_info: Vec<u8, 128> = Vec::new();


        let _ = write_tag(1, WIRE_VARINT, &mut node_info);
        let _ = encode_varint(self.node_id as u64, &mut node_info);


        let user = self.encode_user();
        let _ = write_tag(2, WIRE_LEN, &mut node_info);
        let _ = encode_varint(user.len() as u64, &mut node_info);
        let _ = node_info.extend_from_slice(&user);


        // FromRadio.node_info = field 4
        let _ = write_tag(4, WIRE_LEN, &mut buf);
        let _ = encode_varint(node_info.len() as u64, &mut buf);
        let _ = buf.extend_from_slice(&node_info);

        Some(buf)
    }


    fn encode_channel_config(&self, index: u8) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        let mut buf: Vec<u8, MAX_MESSAGE_SIZE> = Vec::new();


        let _ = write_tag(1, WIRE_VARINT, &mut buf);
        let _ = encode_varint(0, &mut buf);


        let mut channel: Vec<u8, 64> = Vec::new();


        let _ = write_tag(1, WIRE_VARINT, &mut channel);
        let _ = encode_varint(index as u64, &mut channel);


        let mut settings: Vec<u8, 48> = Vec::new();


        let name = self.primary_channel.name_str();
        if !name.is_empty() {
            let _ = write_tag(2, WIRE_LEN, &mut settings);
            let _ = encode_varint(name.len() as u64, &mut settings);
            let _ = settings.extend_from_slice(name.as_bytes());
        }


        let _ = write_tag(2, WIRE_LEN, &mut channel);
        let _ = encode_varint(settings.len() as u64, &mut channel);
        let _ = channel.extend_from_slice(&settings);


        // Channel.role(3) = PRIMARY
        let _ = write_tag(3, WIRE_VARINT, &mut channel);
        let _ = encode_varint(1, &mut channel);


        // FromRadio.channel = field 10
        let _ = write_tag(10, WIRE_LEN, &mut buf);
        let _ = encode_varint(channel.len() as u64, &mut buf);
        let _ = buf.extend_from_slice(&channel);

        Some(buf)
    }


    fn encode_config_complete(&self, config_id: u32) -> Option<Vec<u8, MAX_MESSAGE_SIZE>> {
        let mut buf: Vec<u8, MAX_MESSAGE_SIZE> = Vec::new();


        let _ = write_tag(1, WIRE_VARINT, &mut buf);
        let _ = encode_varint(0, &mut buf);


        // FromRadio.config_complete_id = field 7
        let _ = write_tag(7, WIRE_VARINT, &mut buf);
        let _ = encode_varint(config_id as u64, &mut buf);

        Some(buf)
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
        hop_limit: DEFAULT_HOP_LIMIT,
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
        PacketPayload::Decoded(data) => {

            let mut data_buf: Vec<u8, MAX_LORA_PAYLOAD> = Vec::new();


            if !write_tag(1, WIRE_VARINT, &mut data_buf) { return None; }
            if !encode_varint(data.port as u64, &mut data_buf) { return None; }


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

    #[test]
    fn heard_nodes_are_replayed_to_an_app_that_connects_later() {
        let mut ours = MeshtasticHandler::new(0x1111_1111);
        let mut theirs = MeshtasticHandler::new(0x2222_2222);

        // A neighbour announces itself while no app is attached.
        let air = theirs.create_node_info_to(0xFFFF_FFFF, 0, true).unwrap();
        let pkt = ours.process_lora_packet(&air, -80, 6.0).expect("decodes");
        match pkt.payload {
            PacketPayload::Decoded(ref d) => {
                assert_eq!(d.port, PortNum::NodeInfo);
                assert!(d.want_response, "discovery request must ask for replies");
            }
            _ => panic!("not decoded"),
        }
        assert_eq!(ours.nodes.len(), 1);
        assert_eq!(ours.nodes[0].num, 0x2222_2222);
        // Hearing it again refreshes rather than duplicates.
        let air = theirs.create_node_info_packet().unwrap();
        ours.process_lora_packet(&air, -80, 6.0).unwrap();
        assert_eq!(ours.nodes.len(), 1);
        // Our own packets never land in the list.
        let own = ours.create_node_info_packet().unwrap();
        ours.process_lora_packet(&own, -80, 6.0);
        assert_eq!(ours.nodes.len(), 1);

        // Nothing to replay until an app asks for its config.
        assert!(!ours.replay_pending());
        let mut frame = MeshtasticFrame::new();
        frame.payload.extend_from_slice(&[0x18, 0x07]).unwrap();
        ours.process_toradio(&frame);
        while ours.poll_pending_response().is_some() {}
        assert!(ours.replay_pending());
        let fr = ours.next_replay().expect("one stored node");
        // FromRadio.packet (tag 0x12) carrying the neighbour's number.
        assert_eq!(fr[0], 0x12);
        assert!(fr.windows(4).any(|w| w == 0x2222_2222u32.to_le_bytes()));
        assert!(ours.next_replay().is_none());
        assert!(!ours.replay_pending());
    }

    #[test]
    fn node_list_evicts_the_stalest_entry_when_full() {
        let mut ours = MeshtasticHandler::new(1);
        for n in 0..(MAX_KNOWN_NODES as u32 + 5) {
            let mut other = MeshtasticHandler::new(0x1000 + n);
            let air = other.create_node_info_packet().unwrap();
            ours.process_lora_packet(&air, -90, 1.0).unwrap();
        }
        assert_eq!(ours.nodes.len(), MAX_KNOWN_NODES);
        assert!(ours.nodes.iter().all(|k| k.num >= 0x1005));
    }
}
