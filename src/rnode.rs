extern crate alloc;
use heapless::Vec;
use crate::crypto::sha256::Sha256;


pub const FEND: u8 = 0xC0;


pub const FESC: u8 = 0xDB;


pub const TFEND: u8 = 0xDC;


pub const TFESC: u8 = 0xDD;


pub const MAX_DATA_SIZE: usize = 512;


pub const MAX_FRAME_SIZE: usize = MAX_DATA_SIZE * 2 + 4;


/// RNode OTA header: high nibble = random sequence, low nibble = flags.
pub const OTA_FLAG_SPLIT: u8 = 0x01;

/// Max payload bytes per LoRa fragment (255 minus the 1-byte OTA header).
pub const OTA_MTU: usize = 254;

/// RNS decodes CMD_STAT_RSSI as `byte - RSSI_OFFSET`.
pub const RSSI_OFFSET: i32 = 157;

/// Enough for MAX_DATA_SIZE (512) plus slack.
pub const OTA_MAX_FRAGMENTS: usize = 4;


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum KissCommand {

    DataFrame = 0x00,

    TxDelay = 0x01,

    Persistence = 0x02,

    SlotTime = 0x03,

    TxTail = 0x04,

    FullDuplex = 0x05,

    SetHardware = 0x06,

    Return = 0xFF,
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum RNodeCommand {


    Frequency = 0x01,

    Bandwidth = 0x02,

    TxPower = 0x03,

    SpreadingFactor = 0x04,

    CodingRate = 0x05,

    RadioState = 0x06,

    RadioLock = 0x07,

    Detect = 0x08,

    Promisc = 0x0E,

    Ready = 0x0F,


    PreambleLength = 0x10,

    SymbolTimeout = 0x11,

    SyncWord = 0x12,

    CrcMode = 0x13,

    ImplicitHeader = 0x14,

    Ldro = 0x15,


    Leave = 0x0A,

    // Airtime limits (short/long). RNode firmware puts these at 0x0B/0x0C; we
    // previously had Save/ResetConfig here, so an RNS airtime-limit command was
    // being read as "reset the radio config".
    StAlock = 0x0B,

    LtAlock = 0x0C,

    Bootloader = 0x0D,

    SaveConfig = 0x53,

    ResetConfig = 0x54,


    StatRx = 0x21,

    StatTx = 0x22,

    StatRssi = 0x23,

    StatSnr = 0x24,

    StatChtm = 0x25,

    StatPhyPrm = 0x26,

    StatBattery = 0x27,

    StatCsma = 0x28,


    Blink = 0x30,

    LedIntensity = 0x31,

    Random = 0x40,

    FwVersion = 0x50,

    Platform = 0x48,

    Mcu = 0x49,

    Board = 0x47,

    RomInfo = 0x4B,


    // 0x55 is CMD_RESET in RNode firmware, so the device serial moved to 0x57.
    HardwareSerial = 0x57,

    Signature = 0x56,


    TcxoVoltage = 0x60,


    Error = 0x90,

    RomData = 0xA0,

    Info = 0xB0,


    DataRssi = 0xFE,
}

impl RNodeCommand {
    pub fn from_byte(b: u8) -> Option<Self> {
        match b {

            0x01 => Some(RNodeCommand::Frequency),
            0x02 => Some(RNodeCommand::Bandwidth),
            0x03 => Some(RNodeCommand::TxPower),
            0x04 => Some(RNodeCommand::SpreadingFactor),
            0x05 => Some(RNodeCommand::CodingRate),
            0x06 => Some(RNodeCommand::RadioState),
            0x07 => Some(RNodeCommand::RadioLock),
            0x08 => Some(RNodeCommand::Detect),
            0x0A => Some(RNodeCommand::Leave),
            0x0B => Some(RNodeCommand::StAlock),
            0x0C => Some(RNodeCommand::LtAlock),
            0x0E => Some(RNodeCommand::Promisc),
            0x0F => Some(RNodeCommand::Ready),

            0x10 => Some(RNodeCommand::PreambleLength),
            0x11 => Some(RNodeCommand::SymbolTimeout),
            0x12 => Some(RNodeCommand::SyncWord),
            0x13 => Some(RNodeCommand::CrcMode),
            0x14 => Some(RNodeCommand::ImplicitHeader),
            0x15 => Some(RNodeCommand::Ldro),

            0x21 => Some(RNodeCommand::StatRx),
            0x22 => Some(RNodeCommand::StatTx),
            0x23 => Some(RNodeCommand::StatRssi),
            0x24 => Some(RNodeCommand::StatSnr),
            0x25 => Some(RNodeCommand::StatChtm),
            0x26 => Some(RNodeCommand::StatPhyPrm),
            0x27 => Some(RNodeCommand::StatBattery),
            0x28 => Some(RNodeCommand::StatCsma),

            0x30 => Some(RNodeCommand::Blink),
            0x40 => Some(RNodeCommand::Random),
            0x47 => Some(RNodeCommand::Board),
            0x48 => Some(RNodeCommand::Platform),
            0x49 => Some(RNodeCommand::Mcu),
            0x50 => Some(RNodeCommand::FwVersion),

            0x90 => Some(RNodeCommand::Error),
            // 0xFE is CMD_UNKNOWN in RNode/RNS -- never treat it as a command.
            _ => None,
        }
    }
}


#[derive(Debug, Clone)]
pub struct KissFrame {

    pub command: u8,

    pub data: Vec<u8, MAX_DATA_SIZE>,
}

impl KissFrame {

    pub fn new(command: u8) -> Self {
        Self {
            command,
            data: Vec::new(),
        }
    }


    pub fn data_frame(data: &[u8]) -> Option<Self> {
        if data.len() > MAX_DATA_SIZE {
            return None;
        }
        let mut frame = Self::new(KissCommand::DataFrame as u8);
        for &b in data {
            let _ = frame.data.push(b);
        }
        Some(frame)
    }


    pub fn command_frame(cmd: RNodeCommand, data: &[u8]) -> Option<Self> {
        if data.len() > MAX_DATA_SIZE {
            return None;
        }
        let mut frame = Self::new(cmd as u8);
        for &b in data {
            let _ = frame.data.push(b);
        }
        Some(frame)
    }


    pub fn encode(&self) -> Vec<u8, MAX_FRAME_SIZE> {
        let mut buf = Vec::new();


        let _ = buf.push(FEND);


        escape_byte(self.command, &mut buf);


        for &b in &self.data {
            escape_byte(b, &mut buf);
        }


        let _ = buf.push(FEND);

        buf
    }


    pub fn port(&self) -> u8 {
        (self.command >> 4) & 0x0F
    }


    pub fn cmd_type(&self) -> u8 {
        self.command & 0x0F
    }
}


fn escape_byte(byte: u8, buf: &mut Vec<u8, MAX_FRAME_SIZE>) {
    match byte {
        FEND => {
            let _ = buf.push(FESC);
            let _ = buf.push(TFEND);
        }
        FESC => {
            let _ = buf.push(FESC);
            let _ = buf.push(TFESC);
        }
        _ => {
            let _ = buf.push(byte);
        }
    }
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParserState {

    WaitStart,

    WaitCommand,

    ReadData,

    Escape,
}


pub struct KissParser {
    state: ParserState,
    command: u8,
    data: Vec<u8, MAX_DATA_SIZE>,
}

impl Default for KissParser {
    fn default() -> Self {
        Self::new()
    }
}

impl KissParser {
    pub fn new() -> Self {
        Self {
            state: ParserState::WaitStart,
            command: 0,
            data: Vec::new(),
        }
    }


    pub fn reset(&mut self) {
        self.state = ParserState::WaitStart;
        self.command = 0;
        self.data.clear();
    }


    pub fn feed(&mut self, byte: u8) -> Option<KissFrame> {
        match self.state {
            ParserState::WaitStart => {
                if byte == FEND {
                    self.state = ParserState::WaitCommand;
                    self.data.clear();
                }
            }

            ParserState::WaitCommand => {
                match byte {
                    FEND => {

                    }
                    FESC => {

                        self.state = ParserState::Escape;
                    }
                    _ => {
                        self.command = byte;
                        self.state = ParserState::ReadData;
                    }
                }
            }

            ParserState::ReadData => {
                match byte {
                    FEND => {

                        let frame = KissFrame {
                            command: self.command,
                            data: self.data.clone(),
                        };
                        self.reset();
                        // A FEND both closes this frame and opens the next:
                        // hosts may separate frames with a single FEND, and
                        // dropping to WaitStart here would lose every other
                        // frame in such a stream.
                        self.state = ParserState::WaitCommand;
                        return Some(frame);
                    }
                    FESC => {
                        self.state = ParserState::Escape;
                    }
                    _ => {
                        let _ = self.data.push(byte);
                    }
                }
            }

            ParserState::Escape => {
                let unescaped = match byte {
                    TFEND => FEND,
                    TFESC => FESC,
                    _ => byte,
                };
                let _ = self.data.push(unescaped);
                self.state = ParserState::ReadData;
            }
        }
        None
    }
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RNodeState {

    Offline,

    Online,

    Transmitting,

    Receiving,
}


#[derive(Debug, Clone)]
pub struct RNodeConfig {

    pub frequency: u32,

    pub bandwidth: u32,

    pub tx_power: i8,

    pub spreading_factor: u8,

    pub coding_rate: u8,

    pub preamble_length: u16,

    pub sync_word: u8,

    pub crc_enabled: bool,

    pub implicit_header: bool,

    pub ldro: bool,
}

impl Default for RNodeConfig {
    fn default() -> Self {
        Self {
            frequency: 868_100_000,
            bandwidth: 125_000,
            tx_power: 14,
            spreading_factor: 9,
            coding_rate: 5,
            preamble_length: 8,
            sync_word: 0x12,
            crc_enabled: true,
            implicit_header: false,
            ldro: false,
        }
    }
}

impl RNodeConfig {

    pub fn eu868() -> Self {
        Self {
            frequency: 868_100_000,
            ..Default::default()
        }
    }


    pub fn us915() -> Self {
        Self {
            frequency: 915_000_000,
            ..Default::default()
        }
    }


    pub fn bandwidth_to_hz(bw_value: u8) -> u32 {
        match bw_value {
            0 => 125_000,
            1 => 250_000,
            2 => 500_000,
            _ => 125_000,
        }
    }


    pub fn hz_to_bandwidth(hz: u32) -> u8 {
        match hz {
            0..=187_500 => 0,
            187_501..=375_000 => 1,
            _ => 2,
        }
    }


    pub fn coding_rate_to_ratio(cr: u8) -> (u8, u8) {
        (4, cr)
    }


    /// RNode firmware's `handleLowDataRate()`, whole-number division
    /// included: a 16.384 ms symbol (SF11/125 kHz, SF12/250 kHz, SF10/62.5
    /// kHz) counts as 16 and leaves the optimisation OFF, where RadioLib
    /// turns it on. Both ends must agree or every packet fails its CRC.
    pub fn should_enable_ldro(&self) -> bool {
        let khz = (self.bandwidth / 1000).max(1);
        (1u32 << self.spreading_factor) / khz > 16
    }


    /// LoRa symbol time in microseconds: (2^SF / bandwidth). Reported to RNS via
    /// CMD_STAT_PHYPRM, which it uses for its airtime accounting.
    /// Preamble length RNode firmware uses for these parameters: long
    /// enough to last 24 ms, and never under 18 symbols.
    pub fn reference_preamble(&self) -> u16 {
        let sym = self.symbol_time_us().max(1);
        ((24_000 + sym - 1) / sym).clamp(18, 0xFFFF) as u16
    }

    pub fn symbol_time_us(&self) -> u32 {
        if self.bandwidth == 0 {
            return 0;
        }
        ((1u64 << self.spreading_factor) * 1_000_000 / self.bandwidth as u64) as u32
    }


    pub fn packet_airtime_ms(&self, payload_len: usize) -> u32 {
        let sf = self.spreading_factor as f32;
        let bw = self.bandwidth as f32;
        let cr = self.coding_rate as f32;
        let pl = payload_len as f32;
        let preamble = self.preamble_length as f32;


        let t_sym = (2.0_f32.powf(sf)) / bw * 1000.0;


        let t_preamble = (preamble + 4.25) * t_sym;


        let de = if self.should_enable_ldro() { 1.0 } else { 0.0 };
        let h = if self.implicit_header { 1.0 } else { 0.0 };
        let crc = if self.crc_enabled { 1.0 } else { 0.0 };

        let numerator = 8.0 * pl - 4.0 * sf + 28.0 + 16.0 * crc - 20.0 * h;
        let denominator = 4.0 * (sf - 2.0 * de);
        let n_payload = 8.0 + (numerator / denominator).ceil().max(0.0) * (cr);

        let t_payload = n_payload * t_sym;

        (t_preamble + t_payload) as u32
    }


    #[cfg(feature = "sx1262")]
    pub fn to_radio_config(&self) -> crate::sx1262::RadioConfig {
        crate::sx1262::RadioConfig {
            frequency: self.frequency,
            spreading_factor: self.spreading_factor,
            bandwidth: Self::hz_to_bandwidth(self.bandwidth),
            coding_rate: self.coding_rate.saturating_sub(4),
            tx_power: self.tx_power,
            sync_word: self.sync_word,
            preamble_length: self.preamble_length,
            crc_enabled: self.crc_enabled,
            implicit_header: self.implicit_header,
            ldro: Some(self.should_enable_ldro()),
        }
    }
}


#[derive(Debug, Clone, Default)]
pub struct RNodeStats {

    pub rx_count: u32,

    pub rx_bytes: u64,

    pub tx_count: u32,

    pub tx_bytes: u64,

    pub last_rssi: i16,

    pub last_snr: i8,

    pub airtime_used: u64,

    pub channel_busy: u64,
}


/// Reticulum's RNodeInterface probes with CMD_DETECT / CMD_FW_VERSION /
/// CMD_PLATFORM / CMD_MCU and expects *binary* answers, not strings. These are the
/// values real RNode firmware reports.
pub mod rnode_id {
    /// Reply payload for CMD_DETECT. RNS sets `detected = True` only on this byte.
    pub const DETECT_RESP: u8 = 0x46;
    /// KISS.PLATFORM_ESP32
    pub const PLATFORM_ESP32: u8 = 0x80;
    /// RNode firmware MCU_ESP32
    pub const MCU_ESP32: u8 = 0x81;
    /// RNode firmware BOARD_HELTEC32_V3 (closest match for the Heltec V4).
    pub const BOARD_HELTEC32: u8 = 0x3F;
    /// RNS requires firmware >= REQUIRED_FW_VER_MAJ.REQUIRED_FW_VER_MIN (1.52).
    pub const FW_VERSION_MAJ: u8 = 1;
    pub const FW_VERSION_MIN: u8 = 0x56;
}

#[derive(Debug, Clone)]
pub struct RNodeIdentity {

    pub serial: [u8; 16],

    pub platform: u8,

    pub mcu: u8,

    pub board: u8,

    pub fw_version_maj: u8,

    pub fw_version_min: u8,

    pub hw_revision: u8,
}

impl Default for RNodeIdentity {
    fn default() -> Self {
        Self {
            serial: [0u8; 16],
            platform: rnode_id::PLATFORM_ESP32,
            mcu: rnode_id::MCU_ESP32,
            board: rnode_id::BOARD_HELTEC32,
            fw_version_maj: rnode_id::FW_VERSION_MAJ,
            fw_version_min: rnode_id::FW_VERSION_MIN,
            hw_revision: 1,
        }
    }
}

impl RNodeIdentity {

    pub fn identity_hash(&self) -> [u8; 32] {
        let mut data = [0u8; 64];
        data[..16].copy_from_slice(&self.serial);
        data[16] = self.platform;
        data[17] = self.mcu;
        data[18] = self.board;
        data[19] = self.fw_version_maj;
        data[20] = self.fw_version_min;
        data[21] = self.hw_revision;
        Sha256::hash(&data)
    }
}


pub struct RNodeHandler {

    parser: KissParser,

    config: RNodeConfig,

    state: RNodeState,

    locked: bool,

    promiscuous: bool,

    stats: RNodeStats,

    identity: RNodeIdentity,

    random_seed: u32,

    battery_mv: u16,

    led_intensity: u8,

    airtime_limit: u32,

    airtime_limit_long: u32,

    /// Split-packet reassembly: sequence of the packet in progress + buffer.
    rx_split_seq: Option<u8>,

    rx_split_buf: Vec<u8, MAX_DATA_SIZE>,

    /// Set whenever a host command changes `config` or the radio state.
    /// The main loop polls this (take_config_dirty) and pushes the new
    /// parameters into the SX1262 — storing them here alone leaves the
    /// radio on stale parameters while every getter echoes the new ones,
    /// which is invisible to RNS's validateRadioState().
    config_dirty: bool,
    /// RNode firmware compatibility state (stats, EEPROM, framebuffer).
    pub ext: RNodeExt,
    /// Millisecond clock, set by the main loop.
    now_ms: u32,
}

impl RNodeHandler {

    pub fn new() -> Self {
        Self {
            parser: KissParser::new(),
            config: RNodeConfig::default(),
            state: RNodeState::Offline,
            locked: false,
            promiscuous: false,
            stats: RNodeStats::default(),
            identity: RNodeIdentity::default(),
            random_seed: 0,
            battery_mv: 0,
            airtime_limit_long: 0,
            led_intensity: 64,
            airtime_limit: 0,
            rx_split_seq: None,
            rx_split_buf: Vec::new(),
            config_dirty: false,
            ext: RNodeExt::new(),
            now_ms: 0,
        }
    }

    pub fn set_now(&mut self, now_ms: u32) {
        self.now_ms = now_ms;
    }


    pub fn with_identity(identity: RNodeIdentity) -> Self {
        Self {
            identity,
            ..Self::new()
        }
    }


    pub fn set_serial(&mut self, serial: &[u8; 16]) {
        self.identity.serial = *serial;
    }


    pub fn set_battery_voltage(&mut self, mv: u16) {
        self.battery_mv = mv;
    }


    /// Rough Li-ion charge estimate (3.0 V empty .. 4.2 V full) for CMD_STAT_BAT.
    fn battery_percent(&self) -> u8 {
        const EMPTY_MV: u16 = 3000;
        const FULL_MV: u16 = 4200;
        if self.battery_mv <= EMPTY_MV {
            return 0;
        }
        let span = (FULL_MV - EMPTY_MV) as u32;
        (((self.battery_mv - EMPTY_MV) as u32 * 100) / span).min(100) as u8
    }


    pub fn set_random_seed(&mut self, seed: u32) {
        self.random_seed = seed;
    }


    pub fn next_random(&mut self) -> u32 {

        self.random_seed = self.random_seed.wrapping_mul(1103515245).wrapping_add(12345);
        self.random_seed
    }


    pub fn feed_serial(&mut self, byte: u8) -> Option<KissFrame> {
        self.parser.feed(byte)
    }


    pub fn reset_parser(&mut self) {
        self.parser.reset();
    }


    pub fn process_frame(&mut self, frame: &KissFrame) -> Option<KissFrame> {
        let reply = self.process_frame_inner(frame);
        if self.config_dirty {
            self.config.preamble_length = self.config.reference_preamble();
        }
        reply
    }

    fn process_frame_inner(&mut self, frame: &KissFrame) -> Option<KissFrame> {

        if frame.command == KissCommand::DataFrame as u8 {
            return None;
        }
        let now = self.now_ms;
        if let Some(reply) = self.process_reference(frame, now) {
            return reply;
        }

        match RNodeCommand::from_byte(frame.command) {


            Some(RNodeCommand::Frequency) => {
                if frame.data.len() >= 4 && !self.locked {
                    self.config.frequency = u32::from_be_bytes([
                        frame.data[0], frame.data[1], frame.data[2], frame.data[3]
                    ]);
                    self.config_dirty = true;
                }

                KissFrame::command_frame(RNodeCommand::Frequency, &self.config.frequency.to_be_bytes())
            }

            Some(RNodeCommand::Bandwidth) => {
                if frame.data.len() >= 4 && !self.locked {
                    self.config.bandwidth = u32::from_be_bytes([
                        frame.data[0], frame.data[1], frame.data[2], frame.data[3]
                    ]);
                    self.config.ldro = self.config.should_enable_ldro();
                    self.config_dirty = true;
                }
                KissFrame::command_frame(RNodeCommand::Bandwidth, &self.config.bandwidth.to_be_bytes())
            }

            Some(RNodeCommand::TxPower) => {
                if frame.data.len() >= 1 && !self.locked {

                    let power = (frame.data[0] as i8).max(-9).min(22);
                    self.config.tx_power = power;
                    self.config_dirty = true;
                }
                KissFrame::command_frame(RNodeCommand::TxPower, &[self.config.tx_power as u8])
            }

            Some(RNodeCommand::SpreadingFactor) => {
                if frame.data.len() >= 1 && !self.locked {
                    let sf = frame.data[0].max(7).min(12);
                    self.config.spreading_factor = sf;

                    self.config.ldro = self.config.should_enable_ldro();
                    self.config_dirty = true;
                }
                KissFrame::command_frame(RNodeCommand::SpreadingFactor, &[self.config.spreading_factor])
            }

            Some(RNodeCommand::CodingRate) => {
                if frame.data.len() >= 1 && !self.locked {
                    let cr = frame.data[0].max(5).min(8);
                    self.config.coding_rate = cr;
                    self.config_dirty = true;
                }
                KissFrame::command_frame(RNodeCommand::CodingRate, &[self.config.coding_rate])
            }

            Some(RNodeCommand::PreambleLength) => {
                if frame.data.len() >= 2 && !self.locked {
                    self.config.preamble_length = u16::from_be_bytes([frame.data[0], frame.data[1]]);
                    self.config_dirty = true;
                }
                KissFrame::command_frame(RNodeCommand::PreambleLength, &self.config.preamble_length.to_be_bytes())
            }

            Some(RNodeCommand::SyncWord) => {
                if frame.data.len() >= 1 && !self.locked {
                    self.config.sync_word = frame.data[0];
                    self.config_dirty = true;
                }
                KissFrame::command_frame(RNodeCommand::SyncWord, &[self.config.sync_word])
            }

            Some(RNodeCommand::CrcMode) => {
                if frame.data.len() >= 1 && !self.locked {
                    self.config.crc_enabled = frame.data[0] != 0;
                    self.config_dirty = true;
                }
                KissFrame::command_frame(RNodeCommand::CrcMode, &[if self.config.crc_enabled { 1 } else { 0 }])
            }

            Some(RNodeCommand::ImplicitHeader) => {
                if frame.data.len() >= 1 && !self.locked {
                    self.config.implicit_header = frame.data[0] != 0;
                    self.config_dirty = true;
                }
                KissFrame::command_frame(RNodeCommand::ImplicitHeader, &[if self.config.implicit_header { 1 } else { 0 }])
            }

            Some(RNodeCommand::Ldro) => {
                if frame.data.len() >= 1 && !self.locked {
                    self.config.ldro = frame.data[0] != 0;
                    self.config_dirty = true;
                }
                KissFrame::command_frame(RNodeCommand::Ldro, &[if self.config.ldro { 1 } else { 0 }])
            }


            Some(RNodeCommand::RadioState) => {
                // 0xFF is RADIO_STATE_ASK -- a query, not "switch on". Treating it as
                // a set would silently power the radio up behind RNS's back.
                if frame.data.len() >= 1 && frame.data[0] != 0xFF {
                    self.state = if frame.data[0] != 0 {
                        RNodeState::Online
                    } else {
                        RNodeState::Offline
                    };
                    self.config_dirty = true;
                }
                KissFrame::command_frame(
                    RNodeCommand::RadioState,
                    &[if self.state != RNodeState::Offline { 1 } else { 0 }],
                )
            }

            Some(RNodeCommand::RadioLock) => {
                if frame.data.len() >= 1 {
                    self.locked = frame.data[0] != 0;
                }
                KissFrame::command_frame(RNodeCommand::RadioLock, &[if self.locked { 1 } else { 0 }])
            }

            Some(RNodeCommand::Promisc) => {
                if frame.data.len() >= 1 {
                    self.promiscuous = frame.data[0] != 0;
                }
                KissFrame::command_frame(RNodeCommand::Promisc, &[if self.promiscuous { 1 } else { 0 }])
            }


            Some(RNodeCommand::Detect) => {
                // RNS only sets `detected` when this payload is exactly DETECT_RESP.
                KissFrame::command_frame(RNodeCommand::Detect, &[rnode_id::DETECT_RESP])
            }

            Some(RNodeCommand::Ready) => {

                KissFrame::command_frame(RNodeCommand::Ready, &[0x01])
            }

            // RNS reads exactly two bytes here and refuses anything below 1.52.
            Some(RNodeCommand::FwVersion) => {
                KissFrame::command_frame(
                    RNodeCommand::FwVersion,
                    &[self.identity.fw_version_maj, self.identity.fw_version_min],
                )
            }

            Some(RNodeCommand::Platform) => {
                KissFrame::command_frame(RNodeCommand::Platform, &[self.identity.platform])
            }

            Some(RNodeCommand::Mcu) => {
                KissFrame::command_frame(RNodeCommand::Mcu, &[self.identity.mcu])
            }

            Some(RNodeCommand::Board) => {
                KissFrame::command_frame(RNodeCommand::Board, &[self.identity.board])
            }

            Some(RNodeCommand::HardwareSerial) => {
                KissFrame::command_frame(RNodeCommand::HardwareSerial, &self.identity.serial)
            }

            Some(RNodeCommand::Signature) => {

                let hash = self.identity.identity_hash();
                KissFrame::command_frame(RNodeCommand::Signature, &hash)
            }


            // Stock RNode replies with plain 4-byte big-endian counters; the
            // extended debug payloads used during the v1.2.5 RX bring-up are
            // gone (a strict host could choke on the oversized frames).
            Some(RNodeCommand::StatRx) => {
                KissFrame::command_frame(RNodeCommand::StatRx, &self.stats.rx_count.to_be_bytes())
            }

            Some(RNodeCommand::StatTx) => {
                KissFrame::command_frame(RNodeCommand::StatTx, &self.stats.tx_count.to_be_bytes())
            }

            // Same single-byte encodings the RX path pushes unsolicited
            // (rssi_frame / snr_frame) -- what RNS's readLoop parses.
            Some(RNodeCommand::StatRssi) => {
                let encoded = (self.stats.last_rssi as i32 + RSSI_OFFSET).clamp(0, 255) as u8;
                KissFrame::command_frame(RNodeCommand::StatRssi, &[encoded])
            }

            Some(RNodeCommand::StatSnr) => {
                let quarter_db = (self.stats.last_snr as i32 * 4).clamp(-128, 127) as i8;
                KissFrame::command_frame(RNodeCommand::StatSnr, &[quarter_db as u8])
            }

            // RNode reports battery as [state, percent].
            Some(RNodeCommand::StatBattery) => {
                let pct = self.battery_percent();
                KissFrame::command_frame(RNodeCommand::StatBattery, &[0x01, pct])
            }

            // Channel-time metrics: [airtime_short, airtime_long, ch_util_short, ch_util_long],
            // each a percentage scaled to 0..255 in RNode firmware.
            Some(RNodeCommand::StatChtm) => {
                let util = if self.stats.channel_busy > 0 {
                    ((self.stats.airtime_used * 100) / self.stats.channel_busy).min(100) as u8
                } else {
                    0u8
                };
                KissFrame::command_frame(RNodeCommand::StatChtm, &[util, util, util, util])
            }

            // Physical parameters RNS uses for airtime maths: symbol time (ms, u16),
            // symbol rate (u16), preamble symbols (u16), csma slot time.
            Some(RNodeCommand::StatPhyPrm) => {
                let sym_us = self.config.symbol_time_us();
                let sym_ms = (sym_us / 1000).min(u16::MAX as u32) as u16;
                let sym_rate = if sym_us > 0 { (1_000_000 / sym_us).min(u16::MAX as u32) as u16 } else { 0 };
                let preamble = self.config.preamble_length;
                let mut payload = [0u8; 6];
                payload[0..2].copy_from_slice(&sym_ms.to_be_bytes());
                payload[2..4].copy_from_slice(&sym_rate.to_be_bytes());
                payload[4..6].copy_from_slice(&preamble.to_be_bytes());
                KissFrame::command_frame(RNodeCommand::StatPhyPrm, &payload)
            }

            Some(RNodeCommand::StatCsma) => {
                KissFrame::command_frame(RNodeCommand::StatCsma, &[0x00, 0x00, 0x00])
            }

            // Short/long airtime limits, sent by RNS as a percentage byte.
            Some(RNodeCommand::StAlock) => {
                if frame.data.len() >= 1 {
                    self.airtime_limit = frame.data[0] as u32;
                }
                KissFrame::command_frame(RNodeCommand::StAlock, &[self.airtime_limit as u8])
            }

            Some(RNodeCommand::LtAlock) => {
                if frame.data.len() >= 1 {
                    self.airtime_limit_long = frame.data[0] as u32;
                }
                KissFrame::command_frame(RNodeCommand::LtAlock, &[self.airtime_limit_long as u8])
            }


            Some(RNodeCommand::Blink) => {


                KissFrame::command_frame(RNodeCommand::Blink, &[0x01])
            }

            Some(RNodeCommand::LedIntensity) => {
                if frame.data.len() >= 1 {
                    self.led_intensity = frame.data[0];
                }
                KissFrame::command_frame(RNodeCommand::LedIntensity, &[self.led_intensity])
            }

            Some(RNodeCommand::Random) => {

                let r = self.next_random();
                KissFrame::command_frame(RNodeCommand::Random, &r.to_be_bytes())
            }


            Some(RNodeCommand::Leave) => {

                self.state = RNodeState::Offline;
                None
            }

            Some(RNodeCommand::SaveConfig) => {

                KissFrame::command_frame(RNodeCommand::SaveConfig, &[0x01])
            }

            Some(RNodeCommand::ResetConfig) => {
                if !self.locked {
                    self.config = RNodeConfig::default();
                }
                KissFrame::command_frame(RNodeCommand::ResetConfig, &[0x01])
            }

            Some(RNodeCommand::Bootloader) => {


                KissFrame::command_frame(RNodeCommand::Bootloader, &[0x01])
            }


            Some(RNodeCommand::Error) => {

                if !frame.data.is_empty() {
                    KissFrame::command_frame(RNodeCommand::Error, &frame.data)
                } else {
                    None
                }
            }

            // Anything else is ignored. An error reply would make RNS
            // declare a hardware failure and take the interface down.
            _ => None,
        }
    }


    /// Deliver a received LoRa packet to the host.
    ///
    /// It must go out as CMD_DATA (0x00) carrying only the raw packet bytes: RNS
    /// collects received packets from CMD_DATA and treats 0xFE as CMD_UNKNOWN, so
    /// the old DataRssi(0xFE) frame -- with RSSI/SNR appended to the payload -- was
    /// silently discarded by Reticulum. RSSI and SNR go in their own stat frames,
    /// the way real RNode firmware reports them.
    /// Parse an over-the-air RNode packet. Real RNode firmware prepends one
    /// header byte to every LoRa payload: high nibble = random sequence, low
    /// nibble = flags (FLAG_SPLIT for all fragments of a split packet except
    /// the last, which carries the same sequence with the flag clear).
    /// Returns a CMD_DATA frame when a complete packet is available; None
    /// while buffering fragments of a split packet.
    pub fn process_lora_packet(&mut self, data: &[u8], rssi: i16, snr: i8) -> Option<KissFrame> {
        self.stats.rx_count += 1;
        self.stats.rx_bytes += data.len() as u64;
        self.stats.last_rssi = rssi;
        self.stats.last_snr = snr;

        if data.is_empty() {
            return None;
        }
        let header = data[0];
        let sequence = header >> 4;
        let split = header & OTA_FLAG_SPLIT != 0;
        let payload = &data[1..];

        // RNode firmware splits a packet over 254 bytes into exactly two
        // LoRa frames, and BOTH carry the same header: sequence + FLAG_SPLIT.
        // The second frame with a matching sequence completes the packet.
        let mut frame = KissFrame::new(KissCommand::DataFrame as u8);
        if split {
            if self.rx_split_seq == Some(sequence) && !self.rx_split_buf.is_empty() {
                // Second half.
                self.rx_split_seq = None;
                let _ = self.rx_split_buf.extend_from_slice(payload);
                for &b in &self.rx_split_buf {
                    let _ = frame.data.push(b);
                }
                self.rx_split_buf.clear();
                return Some(frame);
            }
            // First half (or the first half of a new packet after a lost
            // second half): keep it and wait.
            self.rx_split_buf.clear();
            self.rx_split_seq = Some(sequence);
            if self.rx_split_buf.extend_from_slice(payload).is_err() {
                self.rx_split_buf.clear();
                self.rx_split_seq = None;
            }
            return None;
        }

        // Ordinary single-frame packet; a half still waiting is stale.
        self.rx_split_seq = None;
        self.rx_split_buf.clear();
        for &b in payload {
            let _ = frame.data.push(b);
        }
        Some(frame)
    }

    /// Build the OTA fragments for a host payload: each fragment is
    /// [header][chunk], chunks of at most OTA_MTU bytes. A payload that
    /// needs two frames carries the same header -- sequence + FLAG_SPLIT --
    /// on both, exactly as RNode firmware sends it.
    pub fn make_ota_fragments(
        &mut self,
        data: &[u8],
    ) -> heapless::Vec<heapless::Vec<u8, 255>, OTA_MAX_FRAGMENTS> {
        let mut fragments = heapless::Vec::new();
        let sequence = (self.next_random() as u8) & 0xF0;
        let flags = if data.len() > OTA_MTU { OTA_FLAG_SPLIT } else { 0 };
        // Two frames at most (508 bytes), as in RNode firmware.
        for chunk in data.chunks(OTA_MTU).take(2) {
            let mut frag = heapless::Vec::new();
            let _ = frag.push(sequence | flags);
            if frag.extend_from_slice(chunk).is_err() {
                break;
            }
            if fragments.push(frag).is_err() {
                break;
            }
        }
        fragments
    }


    /// CMD_STAT_RSSI: one byte, RSSI + 157 (RNS subtracts RSSI_OFFSET = 157).
    pub fn rssi_frame(&self) -> Option<KissFrame> {
        let encoded = (self.stats.last_rssi as i32 + RSSI_OFFSET).clamp(0, 255) as u8;
        KissFrame::command_frame(RNodeCommand::StatRssi, &[encoded])
    }


    /// CMD_STAT_SNR: one signed byte in quarter-dB units (RNS multiplies by 0.25).
    pub fn snr_frame(&self) -> Option<KissFrame> {
        let quarter_db = (self.stats.last_snr as i32 * 4).clamp(-128, 127) as i8;
        KissFrame::command_frame(RNodeCommand::StatSnr, &[quarter_db as u8])
    }


    pub fn process_lora_packet_raw(&mut self, data: &[u8]) -> KissFrame {
        self.stats.rx_count += 1;
        self.stats.rx_bytes += data.len() as u64;


        let mut frame = KissFrame::new(KissCommand::DataFrame as u8);
        for &b in data {
            let _ = frame.data.push(b);
        }
        frame
    }


    pub fn get_tx_data<'a>(&mut self, frame: &'a KissFrame) -> Option<&'a [u8]> {
        if frame.command == KissCommand::DataFrame as u8 {
            self.stats.tx_count += 1;
            self.stats.tx_bytes += frame.data.len() as u64;

            let airtime = self.config.packet_airtime_ms(frame.data.len()) as u64;
            self.stats.airtime_used += airtime;
            Some(&frame.data)
        } else {
            None
        }
    }


    pub fn record_channel_busy(&mut self, ms: u64) {
        self.stats.channel_busy += ms;
    }


    pub fn config(&self) -> &RNodeConfig {
        &self.config
    }


    pub fn config_mut(&mut self) -> &mut RNodeConfig {
        &mut self.config
    }


    pub fn state(&self) -> RNodeState {
        self.state
    }


    pub fn set_state(&mut self, state: RNodeState) {
        self.state = state;
    }


    pub fn stats(&self) -> &RNodeStats {
        &self.stats
    }


    pub fn reset_stats(&mut self) {
        self.stats = RNodeStats::default();
    }


    pub fn identity(&self) -> &RNodeIdentity {
        &self.identity
    }




    /// True once, after any host command changed the radio config or state.
    /// The caller must react by pushing `config()` into the actual radio.
    pub fn take_config_dirty(&mut self) -> bool {
        let dirty = self.config_dirty;
        self.config_dirty = false;
        dirty
    }


    pub fn is_online(&self) -> bool {
        self.state != RNodeState::Offline
    }


    pub fn is_locked(&self) -> bool {
        self.locked
    }


    pub fn is_promiscuous(&self) -> bool {
        self.promiscuous
    }


    pub fn check_airtime_limit(&self, packet_len: usize) -> bool {
        if self.airtime_limit == 0 {
            return true;
        }
        let airtime = self.config.packet_airtime_ms(packet_len) as u64;

        self.stats.airtime_used + airtime <= self.airtime_limit as u64
    }
}

impl Default for RNodeHandler {
    fn default() -> Self {
        Self::new()
    }
}


// ====================== RNode firmware compatibility ======================
//
// Everything below follows markqvist/RNode_Firmware 1.86 (Framing.h, ROM.h,
// Utilities.h, RNode_Firmware.ino) for the Heltec LoRa32 V4: command codes,
// reply layouts, EEPROM image, airtime accounting and CSMA parameters.
// RNode Firmware is Copyright (C) 2024 Mark Qvist, GPL-3.0-or-later. Rewritten
// in Rust and changed for Igigi; see THIRD-PARTY-NOTICES.md.

/// RNode firmware command bytes not covered by `RNodeCommand`.
pub mod cmd {
    pub const IMPLICIT: u8 = 0x09;
    pub const STAT_TEMP: u8 = 0x29;
    pub const FB_EXT: u8 = 0x41;
    pub const FB_READ: u8 = 0x42;
    pub const FB_WRITE: u8 = 0x43;
    pub const FB_READL: u8 = 0x44;
    pub const DISP_INT: u8 = 0x45;
    pub const BT_CTRL: u8 = 0x46;
    pub const ROM_READ: u8 = 0x51;
    pub const ROM_WRITE: u8 = 0x52;
    pub const CONF_SAVE: u8 = 0x53;
    pub const CONF_DELETE: u8 = 0x54;
    pub const RESET: u8 = 0x55;
    pub const DEV_HASH: u8 = 0x56;
    pub const DEV_SIG: u8 = 0x57;
    pub const FW_HASH: u8 = 0x58;
    pub const UNLOCK_ROM: u8 = 0x59;
    pub const HASHES: u8 = 0x60;
    pub const FW_UPD: u8 = 0x61;
    pub const BT_PIN: u8 = 0x62;
    pub const DISP_ADDR: u8 = 0x63;
    pub const DISP_BLNK: u8 = 0x64;
    pub const NP_INT: u8 = 0x65;
    pub const DISP_READ: u8 = 0x66;
    pub const DISP_ROT: u8 = 0x67;
    pub const DISP_RCND: u8 = 0x68;
    pub const DIS_IA: u8 = 0x69;
    pub const CFG_READ: u8 = 0x6D;
    pub const BT_UNPAIR: u8 = 0x70;
    pub const RESET_BYTE: u8 = 0xF8;
}

/// EEPROM layout (ROM.h).
pub mod rom {
    pub const SIZE: usize = 200;
    pub const CONFIG_SIZE: usize = 256;
    pub const ADDR_PRODUCT: usize = 0x00;
    pub const ADDR_MODEL: usize = 0x01;
    pub const ADDR_HW_REV: usize = 0x02;
    pub const ADDR_SERIAL: usize = 0x03;
    pub const ADDR_MADE: usize = 0x07;
    pub const ADDR_CHKSUM: usize = 0x0B;
    pub const ADDR_SIGNATURE: usize = 0x1B;
    pub const ADDR_INFO_LOCK: usize = 0x9B;
    pub const ADDR_CONF_SF: usize = 0x9C;
    pub const ADDR_CONF_CR: usize = 0x9D;
    pub const ADDR_CONF_TXP: usize = 0x9E;
    pub const ADDR_CONF_BW: usize = 0x9F;
    pub const ADDR_CONF_FREQ: usize = 0xA3;
    pub const ADDR_CONF_OK: usize = 0xA7;
    pub const ADDR_CONF_BT: usize = 0xB0;
    pub const ADDR_CONF_DINT: usize = 0xB2;
    pub const LOCK_BYTE: u8 = 0x73;
    /// Heltec LoRa32 V4, 850-950 MHz, 28 dBm.
    pub const PRODUCT_H32_V4: u8 = 0xC3;
    pub const MODEL_C8: u8 = 0xC8;
    pub const BOARD_HELTEC32_V4: u8 = 0x3F;
    /// Highest antenna power the V4's amplifier delivers (PA_MAX_OUTPUT).
    pub const PA_MAX_OUTPUT: i8 = 28;
}

/// Something the host asked for that only the firmware's main loop can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RNodeAction {
    /// CMD_RESET: restart the device.
    Reset,
    BtStart,
    BtStop,
    /// CMD_BT_CTRL 0x02: open the pairing window and report the PIN.
    BtPair,
    /// CMD_BT_UNPAIR: forget every bonded device.
    BtUnpair,
    /// CMD_CONF_SAVE: keep the current radio parameters across reboots.
    ConfSave,
    ConfDelete,
    /// The external framebuffer was switched or drawn to.
    Display,
}

/// MD5 (RFC 1321), used only for the EEPROM info checksum that RNode
/// tools verify.
pub fn md5(data: &[u8]) -> [u8; 16] {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];
    let mut h: [u32; 4] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let total = (data.len() + 9 + 63) / 64 * 64;
    let mut block = [0u8; 64];
    let mut off = 0;
    while off < total {
        for (i, b) in block.iter_mut().enumerate() {
            let p = off + i;
            *b = if p < data.len() {
                data[p]
            } else if p == data.len() {
                0x80
            } else if p >= total - 8 {
                (bit_len >> (8 * (p - (total - 8)))) as u8
            } else {
                0
            };
        }
        let mut m = [0u32; 16];
        for (i, w) in m.iter_mut().enumerate() {
            *w = u32::from_le_bytes([block[i * 4], block[i * 4 + 1], block[i * 4 + 2], block[i * 4 + 3]]);
        }
        let (mut a, mut b, mut c, mut d) = (h[0], h[1], h[2], h[3]);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let t = d;
            d = c;
            c = b;
            b = b.wrapping_add(
                a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]).rotate_left(S[i]),
            );
            a = t;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        off += 64;
    }
    let mut out = [0u8; 16];
    for (i, w) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&w.to_le_bytes());
    }
    out
}

/// KISS-encode one frame with any payload length into `out`.
pub fn kiss_encode_into(out: &mut alloc::vec::Vec<u8>, command: u8, data: &[u8]) {
    out.push(FEND);
    out.push(command);
    for &b in data {
        match b {
            FEND => out.extend_from_slice(&[FESC, TFEND]),
            FESC => out.extend_from_slice(&[FESC, TFESC]),
            _ => out.push(b),
        }
    }
    out.push(FEND);
}

const AT_BIN_MS: u32 = 7_500;
const AT_BINS: usize = 480; // one hour

/// Airtime and channel-load bookkeeping in the reference firmware's
/// 7.5-second bins: "short" is the current and previous bin, "long" the
/// last hour.
pub struct AirtimeBins {
    tx: [u16; AT_BINS],
    busy: [u16; AT_BINS],
    bin: u32,
}

impl AirtimeBins {
    pub const fn new() -> Self {
        Self { tx: [0; AT_BINS], busy: [0; AT_BINS], bin: 0 }
    }

    fn roll(&mut self, now_ms: u32) {
        let cur = now_ms / AT_BIN_MS;
        let steps = cur.wrapping_sub(self.bin).min(AT_BINS as u32);
        for i in 1..=steps {
            let b = (self.bin.wrapping_add(i) as usize) % AT_BINS;
            self.tx[b] = 0;
            self.busy[b] = 0;
        }
        self.bin = cur;
    }

    fn add(arr: &mut [u16; AT_BINS], bin: u32, ms: u32) {
        let i = (bin as usize) % AT_BINS;
        arr[i] = (arr[i] as u32 + ms).min(AT_BIN_MS) as u16;
    }

    /// We transmitted for `ms`.
    pub fn note_tx(&mut self, now_ms: u32, ms: u32) {
        self.roll(now_ms);
        Self::add(&mut self.tx, self.bin, ms);
        Self::add(&mut self.busy, self.bin, ms);
    }

    /// The channel carried someone else's signal for `ms`.
    pub fn note_busy(&mut self, now_ms: u32, ms: u32) {
        self.roll(now_ms);
        Self::add(&mut self.busy, self.bin, ms);
    }

    fn short(arr: &[u16; AT_BINS], bin: u32) -> f32 {
        let cur = arr[(bin as usize) % AT_BINS] as u32;
        let prev = arr[(bin.wrapping_add(AT_BINS as u32 - 1) as usize) % AT_BINS] as u32;
        (cur + prev) as f32 / (2 * AT_BIN_MS) as f32
    }

    fn long(arr: &[u16; AT_BINS]) -> f32 {
        arr.iter().map(|&v| v as u32).sum::<u32>() as f32 / (AT_BINS as u32 * AT_BIN_MS) as f32
    }

    /// (airtime short, airtime long, channel load short, channel load long)
    /// as fractions 0..1.
    pub fn figures(&mut self, now_ms: u32) -> (f32, f32, f32, f32) {
        self.roll(now_ms);
        (
            Self::short(&self.tx, self.bin),
            Self::long(&self.tx),
            Self::short(&self.busy, self.bin),
            Self::long(&self.busy),
        )
    }
}

/// State added for RNode firmware compatibility.
pub struct RNodeExt {
    pub air: AirtimeBins,
    /// Airtime limits as fractions x 10000 (0 = none).
    pub st_alock: u16,
    pub lt_alock: u16,
    pub current_rssi: i16,
    pub noise_floor: i16,
    pub interference: bool,
    pub implicit_len: u8,
    pub ext_fb: bool,
    pub fb: [u8; 512],
    pub fw_hash_target: [u8; 32],
    pub conf_saved: bool,
    pub bt_enabled: bool,
    pub display_intensity: u8,
    pub battery_state: u8,
    pub action: Option<RNodeAction>,
    /// Multi-frame and unsolicited output, already KISS-encoded.
    pub out: alloc::vec::Vec<u8>,
    last_stats_ms: u32,
    last_bat_ms: u32,
    phy_due: bool,
}

impl RNodeExt {
    pub fn new() -> Self {
        Self {
            air: AirtimeBins::new(),
            st_alock: 0,
            lt_alock: 0,
            current_rssi: -120,
            noise_floor: -120,
            interference: false,
            implicit_len: 0,
            ext_fb: false,
            fb: [0; 512],
            fw_hash_target: [0; 32],
            conf_saved: false,
            bt_enabled: true,
            display_intensity: 0xFF,
            battery_state: 0,
            action: None,
            out: alloc::vec::Vec::new(),
            last_stats_ms: 0,
            last_bat_ms: 0,
            phy_due: false,
        }
    }
}

impl RNodeHandler {
    /// Hash that identifies this build to RNode tools.
    fn firmware_hash(&self) -> [u8; 32] {
        let mut d = [0u8; 20];
        d[..16].copy_from_slice(b"LunarCore RNode ");
        d[16] = self.identity.fw_version_maj;
        d[17] = self.identity.fw_version_min;
        d[18] = self.identity.board;
        Sha256::hash(&d)
    }

    /// The 200-byte EEPROM image RNode tools read to identify the device:
    /// product, model, serial, a valid checksum, the info lock, and the
    /// saved radio configuration when there is one.
    pub fn rom_image(&self) -> [u8; rom::SIZE] {
        let mut e = [0xFFu8; rom::SIZE];
        e[rom::ADDR_PRODUCT] = rom::PRODUCT_H32_V4;
        e[rom::ADDR_MODEL] = rom::MODEL_C8;
        e[rom::ADDR_HW_REV] = self.identity.hw_revision;
        e[rom::ADDR_SERIAL..rom::ADDR_SERIAL + 4].copy_from_slice(&self.identity.serial[..4]);
        // "Made" timestamp: 2026-12-24 00:00 UTC.
        e[rom::ADDR_MADE..rom::ADDR_MADE + 4].copy_from_slice(&1_798_070_400u32.to_be_bytes());
        let sum = md5(&e[..rom::ADDR_CHKSUM]);
        e[rom::ADDR_CHKSUM..rom::ADDR_CHKSUM + 16].copy_from_slice(&sum);
        for b in &mut e[rom::ADDR_SIGNATURE..rom::ADDR_SIGNATURE + 128] {
            *b = 0;
        }
        e[rom::ADDR_INFO_LOCK] = rom::LOCK_BYTE;
        if self.ext.conf_saved {
            e[rom::ADDR_CONF_SF] = self.config.spreading_factor;
            e[rom::ADDR_CONF_CR] = self.config.coding_rate;
            e[rom::ADDR_CONF_TXP] = self.config.tx_power as u8;
            e[rom::ADDR_CONF_BW..rom::ADDR_CONF_BW + 4].copy_from_slice(&self.config.bandwidth.to_be_bytes());
            e[rom::ADDR_CONF_FREQ..rom::ADDR_CONF_FREQ + 4]
                .copy_from_slice(&self.config.frequency.to_be_bytes());
            e[rom::ADDR_CONF_OK] = rom::LOCK_BYTE;
        } else {
            for b in &mut e[rom::ADDR_CONF_SF..=rom::ADDR_CONF_OK] {
                *b = 0;
            }
        }
        e[rom::ADDR_CONF_BT] = if self.ext.bt_enabled { rom::LOCK_BYTE } else { 0 };
        e[rom::ADDR_CONF_DINT] = self.ext.display_intensity;
        e
    }

    /// Saved radio configuration for flash: freq, bw (BE), sf, cr, txp.
    pub fn conf_blob(&self) -> [u8; 11] {
        let mut b = [0u8; 11];
        b[..4].copy_from_slice(&self.config.frequency.to_be_bytes());
        b[4..8].copy_from_slice(&self.config.bandwidth.to_be_bytes());
        b[8] = self.config.spreading_factor;
        b[9] = self.config.coding_rate;
        b[10] = self.config.tx_power as u8;
        b
    }

    /// Restore a configuration saved with CMD_CONF_SAVE.
    pub fn load_conf_blob(&mut self, b: &[u8]) -> bool {
        if b.len() < 11 {
            return false;
        }
        let freq = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        let bw = u32::from_be_bytes([b[4], b[5], b[6], b[7]]);
        if !(137_000_000..=1_020_000_000).contains(&freq) || !(7_800..=500_000).contains(&bw) {
            return false;
        }
        self.config.frequency = freq;
        self.config.bandwidth = bw;
        self.config.spreading_factor = b[8].clamp(5, 12);
        self.config.coding_rate = b[9].clamp(5, 8);
        self.config.tx_power = (b[10] as i8).clamp(-9, rom::PA_MAX_OUTPUT);
        self.config.ldro = self.config.should_enable_ldro();
        self.config.preamble_length = self.config.reference_preamble();
        self.ext.conf_saved = true;
        true
    }

    /// CSMA slot time, ms: 12 symbols, between 24 and 100 ms.
    pub fn csma_slot_ms(&self) -> u32 {
        ((self.config.symbol_time_us() * 12 + 999) / 1000).clamp(24, 100)
    }

    /// Distributed inter-frame space: two slots.
    pub fn difs_ms(&self) -> u32 {
        2 * self.csma_slot_ms()
    }

    /// Random wait before transmitting on a clear channel: DIFS plus
    /// 0..=14 slots (contention band 1).
    pub fn csma_backoff_ms(&mut self) -> u32 {
        let slots = self.next_random() >> 16 & 0x0F;
        self.difs_ms() + slots.min(14) * self.csma_slot_ms()
    }

    /// May a frame be sent now, given the host's airtime limits?
    pub fn airtime_allows_tx(&mut self, now_ms: u32) -> bool {
        let (ats, atl, _, _) = self.ext.air.figures(now_ms);
        let st = self.ext.st_alock as f32 / 10_000.0;
        let lt = self.ext.lt_alock as f32 / 10_000.0;
        !(st > 0.0 && ats >= st) && !(lt > 0.0 && atl >= lt)
    }

    /// Account for one of our transmissions.
    pub fn note_tx(&mut self, now_ms: u32, payload_len: usize) {
        let ms = self.config.packet_airtime_ms(payload_len);
        self.ext.air.note_tx(now_ms, ms);
    }

    /// Account for a received frame of `payload_len` bytes.
    pub fn note_rx(&mut self, now_ms: u32, payload_len: usize) {
        let ms = self.config.packet_airtime_ms(payload_len);
        self.ext.air.note_busy(now_ms, ms);
    }

    /// Latest idle-channel readings from the radio.
    pub fn set_channel_rssi(&mut self, current: i16, noise_floor: i16) {
        self.ext.current_rssi = current;
        self.ext.noise_floor = noise_floor;
        // Same rule as the reference: well above the floor with no packet.
        self.ext.interference = current > noise_floor + 11;
    }

    pub fn set_battery_state(&mut self, state: u8) {
        self.ext.battery_state = state;
    }

    pub fn take_action(&mut self) -> Option<RNodeAction> {
        self.ext.action.take()
    }

    /// Encoded frames waiting to go to the host.
    pub fn take_output(&mut self) -> Option<alloc::vec::Vec<u8>> {
        if self.ext.out.is_empty() {
            None
        } else {
            Some(core::mem::take(&mut self.ext.out))
        }
    }

    /// Externally drawn 64x64 image (8 bytes per row, MSB first), if the
    /// host switched the display to it.
    pub fn external_framebuffer(&self) -> Option<&[u8; 512]> {
        if self.ext.ext_fb {
            Some(&self.ext.fb)
        } else {
            None
        }
    }

    /// The host is gone: stop showing its picture. True if one was shown.
    pub fn drop_external_framebuffer(&mut self) -> bool {
        core::mem::take(&mut self.ext.ext_fb)
    }

    /// Raw data rate with the current parameters, bits per second.
    pub fn bitrate_bps(&self) -> u32 {
        let c = &self.config;
        let bits = c.spreading_factor as u64 * c.bandwidth as u64 * 4;
        (bits / (c.coding_rate.max(5) as u64) >> c.spreading_factor) as u32
    }

    /// CMD_BT_PIN: tell a host on the cable which PIN to enter.
    pub fn indicate_bt_pin(&mut self, pin: u32) {
        kiss_encode_into(&mut self.ext.out, cmd::BT_PIN, &pin.to_be_bytes());
    }

    fn channel_stats(&mut self, now_ms: u32) -> [u8; 11] {
        let (ats, atl, cus, cul) = self.ext.air.figures(now_ms);
        let q = |f: f32| ((f * 10_000.0) as u32).min(10_000) as u16;
        let r = |v: i16| (v as i32 + RSSI_OFFSET).clamp(0, 254) as u8;
        let mut p = [0u8; 11];
        p[0..2].copy_from_slice(&q(ats).to_be_bytes());
        p[2..4].copy_from_slice(&q(atl).to_be_bytes());
        p[4..6].copy_from_slice(&q(cus).to_be_bytes());
        p[6..8].copy_from_slice(&q(cul).to_be_bytes());
        p[8] = r(self.ext.current_rssi);
        p[9] = r(self.ext.noise_floor);
        p[10] = if self.ext.interference { r(self.ext.current_rssi) } else { 0xFF };
        p
    }

    fn phy_stats(&self) -> [u8; 12] {
        let sym_us = self.config.symbol_time_us();
        // Symbol time in microseconds (RNS divides by 1000 for ms).
        let lst = sym_us.min(u16::MAX as u32) as u16;
        let lsr = if sym_us > 0 { (1_000_000 / sym_us).min(u16::MAX as u32) as u16 } else { 0 };
        let prs = self.config.preamble_length;
        let prt = ((prs as u32 * sym_us + 500) / 1000).min(u16::MAX as u32) as u16;
        let mut p = [0u8; 12];
        p[0..2].copy_from_slice(&lst.to_be_bytes());
        p[2..4].copy_from_slice(&lsr.to_be_bytes());
        p[4..6].copy_from_slice(&prs.to_be_bytes());
        p[6..8].copy_from_slice(&prt.to_be_bytes());
        p[8..10].copy_from_slice(&(self.csma_slot_ms() as u16).to_be_bytes());
        p[10..12].copy_from_slice(&(self.difs_ms() as u16).to_be_bytes());
        p
    }

    /// Reports the reference firmware pushes on its own: channel statistics
    /// every 7.5 s, battery every 15 s, and the PHY/CSMA parameters after
    /// every radio (re)configuration. Output lands in `take_output()`.
    pub fn periodic(&mut self, now_ms: u32) {
        if self.ext.phy_due {
            self.ext.phy_due = false;
            let phy = self.phy_stats();
            kiss_encode_into(&mut self.ext.out, RNodeCommand::StatPhyPrm as u8, &phy);
            kiss_encode_into(&mut self.ext.out, RNodeCommand::StatCsma as u8, &[1, 0, 14]);
        }
        if now_ms.wrapping_sub(self.ext.last_stats_ms) >= AT_BIN_MS {
            self.ext.last_stats_ms = now_ms;
            let st = self.channel_stats(now_ms);
            kiss_encode_into(&mut self.ext.out, RNodeCommand::StatChtm as u8, &st);
        }
        if now_ms.wrapping_sub(self.ext.last_bat_ms) >= 15_000 {
            self.ext.last_bat_ms = now_ms;
            let bat = [self.ext.battery_state, self.battery_percent()];
            kiss_encode_into(&mut self.ext.out, RNodeCommand::StatBattery as u8, &bat);
        }
    }

    /// Commands handled exactly as RNode firmware 1.86 does. `Some(reply)`
    /// when the command was dealt with here (the reply itself may be None:
    /// many commands are silent); `None` to fall through to the older
    /// handler below.
    fn process_reference(&mut self, frame: &KissFrame, now_ms: u32) -> Option<Option<KissFrame>> {
        let d = &frame.data[..];
        let first = d.first().copied();
        let reply = |c: u8, data: &[u8]| -> Option<KissFrame> {
            let mut f = KissFrame::new(c);
            f.data.extend_from_slice(data).ok()?;
            Some(f)
        };
        Some(match frame.command {
            // 0 as the value is a query, like 0xFF for the single-byte ones.
            0x01 if d.len() >= 4 && d[..4] == [0; 4] => {
                reply(0x01, &self.config.frequency.to_be_bytes())
            }
            0x02 if d.len() >= 4 && d[..4] == [0; 4] => {
                reply(0x02, &self.config.bandwidth.to_be_bytes())
            }
            0x03 => {
                if let Some(v) = first {
                    if v != 0xFF && !self.locked {
                        let p = (v as i8).clamp(-9, rom::PA_MAX_OUTPUT);
                        if p != self.config.tx_power {
                            self.config.tx_power = p;
                            self.config_dirty = true;
                        }
                    }
                }
                reply(0x03, &[self.config.tx_power as u8])
            }
            0x04 if first == Some(0xFF) => reply(0x04, &[self.config.spreading_factor]),
            0x05 if first == Some(0xFF) => reply(0x05, &[self.config.coding_rate]),
            0x04 => {
                if let Some(v) = first {
                    if !self.locked {
                        self.config.spreading_factor = v.clamp(5, 12);
                        self.config.ldro = self.config.should_enable_ldro();
                        self.config_dirty = true;
                        self.ext.phy_due = true;
                    }
                }
                reply(0x04, &[self.config.spreading_factor])
            }
            0x02 => {
                // Bandwidth changes the symbol time: report the new PHY
                // figures after the older handler has applied it.
                self.ext.phy_due = true;
                return None;
            }
            0x06 => {
                if first == Some(0x01) {
                    self.ext.phy_due = true;
                }
                return None;
            }
            cmd::IMPLICIT => {
                if let Some(v) = first {
                    self.ext.implicit_len = v;
                }
                reply(cmd::IMPLICIT, &[self.ext.implicit_len])
            }
            // CMD_LEAVE: the host is going away.
            0x0A => {
                if first == Some(0xFF) {
                    self.ext.ext_fb = false;
                    self.ext.action = Some(RNodeAction::Display);
                }
                None
            }
            // Airtime limits: u16, percent x 100. 0 or >= 100 % means none.
            0x0B | 0x0C => {
                if d.len() >= 2 {
                    let at = u16::from_be_bytes([d[0], d[1]]);
                    let at = if at >= 10_000 { 0 } else { at };
                    if frame.command == 0x0B {
                        self.ext.st_alock = at;
                    } else {
                        self.ext.lt_alock = at;
                    }
                }
                let v = if frame.command == 0x0B { self.ext.st_alock } else { self.ext.lt_alock };
                reply(frame.command, &v.to_be_bytes())
            }
            0x0F => reply(0x0F, &[0x01]),
            0x25 => {
                let st = self.channel_stats(now_ms);
                reply(0x25, &st)
            }
            0x26 => {
                let p = self.phy_stats();
                reply(0x26, &p)
            }
            0x27 => {
                let b = [self.ext.battery_state, self.battery_percent()];
                reply(0x27, &b)
            }
            0x28 => reply(0x28, &[1, 0, 14]),
            // No temperature sensor on this board: the reference stays silent.
            cmd::STAT_TEMP => None,
            0x30 => None,
            0x40 => {
                let r = (self.next_random() >> 16) as u8;
                reply(0x40, &[r])
            }
            cmd::FB_EXT => {
                match first {
                    Some(0x00) => self.ext.ext_fb = false,
                    Some(0x01) => self.ext.ext_fb = true,
                    _ => {}
                }
                self.ext.action = Some(RNodeAction::Display);
                reply(cmd::FB_EXT, &[self.ext.ext_fb as u8])
            }
            cmd::FB_WRITE => {
                if d.len() >= 9 {
                    let line = (d[0] as usize).min(63);
                    self.ext.fb[line * 8..line * 8 + 8].copy_from_slice(&d[1..9]);
                    if self.ext.ext_fb {
                        self.ext.action = Some(RNodeAction::Display);
                    }
                }
                None
            }
            cmd::FB_READ => {
                if first != Some(0x00) {
                    let fb = self.ext.fb;
                    kiss_encode_into(&mut self.ext.out, cmd::FB_READ, &fb);
                }
                None
            }
            cmd::DISP_READ => {
                if first != Some(0x00) {
                    // Display area, then status area: 512 bytes each.
                    let mut both = [0u8; 1024];
                    both[..512].copy_from_slice(&self.ext.fb);
                    kiss_encode_into(&mut self.ext.out, cmd::DISP_READ, &both);
                }
                None
            }
            cmd::DISP_INT => {
                if let Some(v) = first {
                    self.ext.display_intensity = v;
                }
                None
            }
            cmd::BT_CTRL => {
                self.ext.action = match first {
                    Some(0x00) => {
                        self.ext.bt_enabled = false;
                        Some(RNodeAction::BtStop)
                    }
                    Some(0x01) => {
                        self.ext.bt_enabled = true;
                        Some(RNodeAction::BtStart)
                    }
                    Some(0x02) => {
                        self.ext.bt_enabled = true;
                        Some(RNodeAction::BtPair)
                    }
                    _ => None,
                };
                None
            }
            cmd::BT_UNPAIR => {
                if first == Some(0x01) {
                    self.ext.action = Some(RNodeAction::BtUnpair);
                }
                None
            }
            0x47 => reply(0x47, &[self.identity.board]),
            cmd::ROM_READ => {
                let image = self.rom_image();
                kiss_encode_into(&mut self.ext.out, cmd::ROM_READ, &image);
                None
            }
            cmd::CFG_READ => {
                let cfg = [0u8; rom::CONFIG_SIZE];
                kiss_encode_into(&mut self.ext.out, cmd::CFG_READ, &cfg);
                None
            }
            cmd::CONF_SAVE => {
                self.ext.conf_saved = true;
                self.ext.action = Some(RNodeAction::ConfSave);
                None
            }
            cmd::CONF_DELETE => {
                self.ext.conf_saved = false;
                self.ext.action = Some(RNodeAction::ConfDelete);
                None
            }
            cmd::RESET => {
                if first == Some(cmd::RESET_BYTE) {
                    self.ext.action = Some(RNodeAction::Reset);
                }
                None
            }
            cmd::DEV_HASH => {
                if first != Some(0x00) {
                    let h = self.identity.identity_hash();
                    reply(cmd::DEV_HASH, &h)
                } else {
                    None
                }
            }
            cmd::FW_HASH => {
                if d.len() >= 32 {
                    self.ext.fw_hash_target.copy_from_slice(&d[..32]);
                }
                None
            }
            cmd::HASHES => {
                let fw = self.firmware_hash();
                let target = if self.ext.fw_hash_target == [0; 32] { fw } else { self.ext.fw_hash_target };
                let mut p = [0u8; 33];
                match first {
                    Some(0x01) => {
                        p[0] = 0x01;
                        p[1..].copy_from_slice(&target);
                        reply(cmd::HASHES, &p)
                    }
                    Some(0x02) => {
                        p[0] = 0x02;
                        p[1..].copy_from_slice(&fw);
                        reply(cmd::HASHES, &p)
                    }
                    _ => None,
                }
            }
            // The identity, signature and firmware of this device are not
            // the host's to rewrite; display and Wi-Fi settings that have
            // no meaning here are accepted and ignored. None of these get
            // an error reply: RNS treats CMD_ERROR as a hardware failure
            // and takes the interface down.
            cmd::ROM_WRITE | cmd::UNLOCK_ROM | cmd::DEV_SIG | cmd::FW_UPD | cmd::FB_READL
            | cmd::BT_PIN | cmd::DISP_ADDR | cmd::DISP_BLNK | cmd::NP_INT | cmd::DISP_ROT
            | cmd::DISP_RCND | cmd::DIS_IA | 0x6A..=0x6C | 0x6E | 0x80..=0x85 => None,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod reference_tests {
    use super::*;

    fn cmd_frame(c: u8, data: &[u8]) -> KissFrame {
        let mut f = KissFrame::new(c);
        f.data.extend_from_slice(data).unwrap();
        f
    }

    /// Decode a KISS byte stream into (command, payload) frames.
    fn decode(stream: &[u8]) -> alloc::vec::Vec<(u8, alloc::vec::Vec<u8>)> {
        let mut p = KissParser::new();
        let mut out = alloc::vec::Vec::new();
        for &b in stream {
            if let Some(f) = p.feed(b) {
                out.push((f.command, f.data.to_vec()));
            }
        }
        out
    }

    #[test]
    fn md5_matches_rfc1321() {
        let hex = |d: [u8; 16]| d.iter().map(|b| format!("{:02x}", b)).collect::<String>();
        assert_eq!(hex(md5(b"")), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex(md5(b"abc")), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(hex(md5(b"message digest")), "f96b697d7cb7938d525a2f31aaf161d0");
        assert_eq!(
            hex(md5(b"12345678901234567890123456789012345678901234567890123456789012345678901234567890")),
            "57edf4a22be3c955ac49da2e2107b67a"
        );
    }

    #[test]
    fn rom_image_is_a_provisioned_heltec_v4() {
        let mut h = RNodeHandler::new();
        h.set_serial(&[0xDE, 0xAD, 0xBE, 0xEF, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let f = cmd_frame(cmd::ROM_READ, &[0x00]);
        assert!(h.process_frame(&f).is_none());
        let frames = decode(&h.take_output().unwrap());
        assert_eq!(frames.len(), 1);
        let (c, e) = &frames[0];
        assert_eq!(*c, cmd::ROM_READ);
        assert_eq!(e.len(), 200);
        assert_eq!(e[0], 0xC3);
        assert_eq!(e[1], 0xC8);
        assert_eq!(&e[3..7], &[0xDE, 0xAD, 0xBE, 0xEF]);
        // What rnodeconf checks: MD5 over the first 11 bytes, and the lock.
        assert_eq!(&e[0x0B..0x1B], &md5(&e[..0x0B]));
        assert_eq!(e[0x9B], 0x73);
        assert_eq!(e[0xA7], 0x00, "no saved configuration yet");
    }

    #[test]
    fn stat_reports_have_the_lengths_reticulum_parses() {
        let mut h = RNodeHandler::new();
        h.set_channel_rssi(-97, -104);
        let chtm = h.process_frame(&cmd_frame(0x25, &[0x01])).unwrap();
        assert_eq!(chtm.data.len(), 11);
        assert_eq!(chtm.data[8], (-97 + 157) as u8);
        assert_eq!(chtm.data[9], (-104 + 157) as u8);
        assert_eq!(chtm.data[10], 0xFF, "no interference");
        let phy = h.process_frame(&cmd_frame(0x26, &[0x01])).unwrap();
        assert_eq!(phy.data.len(), 12);
        // Default SF9 / 125 kHz: 4.096 ms symbols, reported in microseconds.
        assert_eq!(u16::from_be_bytes([phy.data[0], phy.data[1]]), 4096);
        assert_eq!(u16::from_be_bytes([phy.data[2], phy.data[3]]), 244);
        assert_eq!(u16::from_be_bytes([phy.data[8], phy.data[9]]), 50, "12-symbol CSMA slot");
        // SF7 / 125 kHz: 1.024 ms symbols need 24 of them to last 24 ms;
        // slow settings stay at the 18-symbol minimum.
        h.process_frame(&cmd_frame(0x04, &[7]));
        assert_eq!(h.config().preamble_length, 24);
        h.process_frame(&cmd_frame(0x04, &[11]));
        assert_eq!(h.config().preamble_length, 18);
        assert_eq!(h.process_frame(&cmd_frame(0x28, &[0x01])).unwrap().data.len(), 3);
        assert_eq!(h.process_frame(&cmd_frame(0x27, &[0x01])).unwrap().data.len(), 2);
    }

    #[test]
    fn airtime_limits_are_two_bytes_and_enforced() {
        let mut h = RNodeHandler::new();
        // 5.00 % short-term limit.
        let r = h.process_frame(&cmd_frame(0x0B, &[0x01, 0xF4])).unwrap();
        assert_eq!(&r.data[..], &[0x01, 0xF4]);
        assert!(h.airtime_allows_tx(1_000));
        // 1 s on air inside a 15 s window is 6.7 %: over the limit.
        h.ext.air.note_tx(1_000, 1_000);
        assert!(!h.airtime_allows_tx(2_000));
        // Two bins later the short window is clear again.
        assert!(h.airtime_allows_tx(20_000));
        // 100 % (or more) switches the limit off, as in the reference.
        h.process_frame(&cmd_frame(0x0B, &[0x27, 0x10]));
        h.ext.air.note_tx(20_000, 5_000);
        assert!(h.airtime_allows_tx(21_000));
    }

    #[test]
    fn unknown_and_ignored_commands_never_answer_with_an_error() {
        let mut h = RNodeHandler::new();
        for c in [cmd::ROM_WRITE, cmd::UNLOCK_ROM, cmd::FW_UPD, cmd::DISP_BLNK, cmd::DIS_IA, 0x6A, 0x84, 0x77, 0xEE] {
            let r = h.process_frame(&cmd_frame(c, &[0x01, 0x02]));
            assert!(r.is_none(), "command {c:#x} must stay silent");
        }
        assert!(h.take_output().is_none());
    }

    #[test]
    fn power_goes_to_28_dbm_and_queries_do_not_change_settings() {
        let mut h = RNodeHandler::new();
        assert_eq!(h.process_frame(&cmd_frame(0x03, &[30])).unwrap().data[0], 28);
        assert_eq!(h.process_frame(&cmd_frame(0x03, &[0xFF])).unwrap().data[0], 28);
        h.process_frame(&cmd_frame(0x04, &[11]));
        assert_eq!(h.process_frame(&cmd_frame(0x04, &[0xFF])).unwrap().data[0], 11);
        h.process_frame(&cmd_frame(0x01, &906_875_000u32.to_be_bytes()));
        let q = h.process_frame(&cmd_frame(0x01, &[0, 0, 0, 0])).unwrap();
        assert_eq!(&q.data[..], &906_875_000u32.to_be_bytes());
        assert_eq!(h.process_frame(&cmd_frame(0x47, &[0])).unwrap().data[0], 0x3F);
        assert_eq!(h.process_frame(&cmd_frame(0x50, &[0])).unwrap().data[..], [1, 0x56]);
    }

    #[test]
    fn framebuffer_bluetooth_and_reset_requests_reach_the_firmware() {
        let mut h = RNodeHandler::new();
        assert_eq!(h.process_frame(&cmd_frame(cmd::FB_EXT, &[0x01])).unwrap().data[0], 1);
        assert_eq!(h.take_action(), Some(RNodeAction::Display));
        let mut line = [0u8; 9];
        line[0] = 2;
        line[1..].copy_from_slice(&[0xAA; 8]);
        h.process_frame(&cmd_frame(cmd::FB_WRITE, &line));
        assert_eq!(&h.external_framebuffer().unwrap()[16..24], &[0xAA; 8]);
        h.process_frame(&cmd_frame(cmd::FB_READ, &[0x01]));
        let frames = decode(&h.take_output().unwrap());
        assert_eq!(frames[0].1.len(), 512);
        h.process_frame(&cmd_frame(cmd::DISP_READ, &[0x01]));
        // Display area + status area; no byte needs escaping here.
        assert_eq!(h.take_output().unwrap().len(), 1024 + 3);

        h.process_frame(&cmd_frame(cmd::BT_CTRL, &[0x02]));
        assert_eq!(h.take_action(), Some(RNodeAction::BtPair));
        h.indicate_bt_pin(123_456);
        let frames = decode(&h.take_output().unwrap());
        assert_eq!(frames[0], (cmd::BT_PIN, 123_456u32.to_be_bytes().to_vec()));
        h.process_frame(&cmd_frame(cmd::RESET, &[0x00]));
        assert_eq!(h.take_action(), None);
        h.process_frame(&cmd_frame(cmd::RESET, &[0xF8]));
        assert_eq!(h.take_action(), Some(RNodeAction::Reset));
    }

    #[test]
    fn saved_configuration_round_trips() {
        let mut h = RNodeHandler::new();
        h.process_frame(&cmd_frame(0x01, &914_875_000u32.to_be_bytes()));
        h.process_frame(&cmd_frame(0x02, &125_000u32.to_be_bytes()));
        h.process_frame(&cmd_frame(0x04, &[8]));
        h.process_frame(&cmd_frame(0x05, &[6]));
        h.process_frame(&cmd_frame(0x03, &[22]));
        h.process_frame(&cmd_frame(cmd::CONF_SAVE, &[0x00]));
        assert_eq!(h.take_action(), Some(RNodeAction::ConfSave));
        let blob = h.conf_blob();
        let e = h.rom_image();
        assert_eq!(e[0xA7], 0x73);
        assert_eq!(&e[0xA3..0xA7], &914_875_000u32.to_be_bytes());
        let mut again = RNodeHandler::new();
        assert!(again.load_conf_blob(&blob));
        assert_eq!(again.config().frequency, 914_875_000);
        assert_eq!(again.config().spreading_factor, 8);
        assert_eq!(again.config().coding_rate, 6);
        assert!(!again.load_conf_blob(&[0; 11]));
    }

    #[test]
    fn periodic_reports_follow_the_reference_schedule() {
        let mut h = RNodeHandler::new();
        h.process_frame(&cmd_frame(0x06, &[0x01]));
        h.periodic(10_000);
        let kinds: alloc::vec::Vec<u8> =
            decode(&h.take_output().unwrap()).iter().map(|f| f.0).collect();
        assert_eq!(kinds, [0x26, 0x28, 0x25], "PHY and CSMA after radio start, then channel stats");
        h.periodic(12_000);
        assert!(h.take_output().is_none());
        h.periodic(17_600);
        let kinds: alloc::vec::Vec<u8> =
            decode(&h.take_output().unwrap()).iter().map(|f| f.0).collect();
        assert_eq!(kinds, [0x25, 0x27]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_encode() {
        let frame = KissFrame::data_frame(&[0x00, 0xC0, 0xDB, 0xFF]).unwrap();
        let encoded = frame.encode();


        assert_eq!(encoded[0], FEND);
        assert_eq!(encoded[1], 0x00);
        assert_eq!(encoded[2], 0x00);
        assert_eq!(encoded[3], FESC);
        assert_eq!(encoded[4], TFEND);
        assert_eq!(encoded[5], FESC);
        assert_eq!(encoded[6], TFESC);
        assert_eq!(encoded[7], 0xFF);
        assert_eq!(encoded[8], FEND);
    }

    #[test]
    fn test_parser() {
        let mut parser = KissParser::new();


        let bytes = [FEND, 0x00, 0x01, 0x02, 0x03, FEND];

        for (i, &byte) in bytes.iter().enumerate() {
            let result = parser.feed(byte);
            if i == bytes.len() - 1 {
                assert!(result.is_some());
                let frame = result.unwrap();
                assert_eq!(frame.command, 0x00);
                assert_eq!(frame.data.len(), 3);
            } else {
                assert!(result.is_none());
            }
        }
    }

    #[test]
    fn test_parser_escape() {
        let mut parser = KissParser::new();


        let bytes = [FEND, 0x00, FESC, TFEND, FEND];

        for &byte in &bytes {
            if let Some(frame) = parser.feed(byte) {
                assert_eq!(frame.data.len(), 1);
                assert_eq!(frame.data[0], FEND);
            }
        }
    }

    #[test]
    fn test_rnode_config() {
        let mut handler = RNodeHandler::new();


        let frame = KissFrame::command_frame(
            RNodeCommand::Frequency,
            &915_000_000u32.to_be_bytes(),
        ).unwrap();
        handler.process_frame(&frame);
        assert_eq!(handler.config().frequency, 915_000_000);


        let frame = KissFrame::command_frame(
            RNodeCommand::SpreadingFactor,
            &[10],
        ).unwrap();
        handler.process_frame(&frame);
        assert_eq!(handler.config().spreading_factor, 10);
    }

    #[test]
    fn test_rnode_statistics() {
        let mut handler = RNodeHandler::new();


        let _ = handler.process_lora_packet(&[0x01, 0x02, 0x03], -80, 5);
        assert_eq!(handler.stats().rx_count, 1);
        assert_eq!(handler.stats().rx_bytes, 3);
        assert_eq!(handler.stats().last_rssi, -80);
        assert_eq!(handler.stats().last_snr, 5);


        let _ = handler.process_lora_packet(&[0x04, 0x05], -90, 3);
        assert_eq!(handler.stats().rx_count, 2);
        assert_eq!(handler.stats().rx_bytes, 5);
    }

    #[test]
    fn test_rnode_airtime() {
        let config = RNodeConfig::default();


        let airtime = config.packet_airtime_ms(50);
        assert!(airtime > 50);
        assert!(airtime < 500);
    }

    #[test]
    fn test_rnode_ldro_calculation() {
        let mut config = RNodeConfig::default();


        config.spreading_factor = 9;
        config.bandwidth = 125_000;
        assert!(!config.should_enable_ldro());


        // (sf, bandwidth, on?) worked out from RNode firmware 1.86.
        for (sf, bw, on) in [
            (10, 125_000, false),
            (11, 125_000, false),
            (12, 125_000, true),
            (11, 250_000, false),
            (12, 250_000, false),
            (12, 500_000, false),
            (10, 62_500, false),
            (11, 62_500, true),
            (9, 31_250, false),
            (10, 31_250, true),
        ] {
            config.spreading_factor = sf;
            config.bandwidth = bw;
            assert_eq!(config.should_enable_ldro(), on, "SF{sf} {bw} Hz");
        }
    }

    #[test]
    fn ldro_follows_whichever_parameter_the_host_sets_last() {
        let set = |h: &mut RNodeHandler, c: u8, d: &[u8]| {
            let mut f = KissFrame::new(c);
            f.data.extend_from_slice(d).unwrap();
            h.process_frame(&f);
        };
        let mut h = RNodeHandler::new();
        // RNS order: bandwidth, then spreading factor.
        set(&mut h, 0x02, &125_000u32.to_be_bytes());
        set(&mut h, 0x04, &[11]);
        assert!(!h.config().ldro);
        // Bandwidth last must be followed too.
        set(&mut h, 0x02, &62_500u32.to_be_bytes());
        assert!(h.config().ldro);
        set(&mut h, 0x02, &125_000u32.to_be_bytes());
        assert!(!h.config().ldro);
    }

    #[test]
    fn host_picture_goes_away_with_the_host() {
        let mut h = RNodeHandler::new();
        h.ext.ext_fb = true;
        assert!(h.external_framebuffer().is_some());
        assert!(h.drop_external_framebuffer());
        assert!(h.external_framebuffer().is_none());
        assert!(!h.drop_external_framebuffer());
    }

    #[test]
    fn test_rnode_identity_hash() {
        let mut identity = RNodeIdentity::default();
        identity.serial = [0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08,
                          0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10];

        let hash1 = identity.identity_hash();
        let hash2 = identity.identity_hash();


        assert_eq!(hash1, hash2);


        identity.serial[0] = 0xFF;
        let hash3 = identity.identity_hash();
        assert_ne!(hash1, hash3);
    }

    #[test]
    fn test_rnode_airtime_limit() {
        let mut handler = RNodeHandler::new();
        handler.airtime_limit = 1000;


        assert!(handler.check_airtime_limit(10));


    }

    #[test]
    fn test_rnode_all_commands() {
        let mut handler = RNodeHandler::new();


        let detect_frame = KissFrame::command_frame(RNodeCommand::Detect, &[]).unwrap();
        assert!(handler.process_frame(&detect_frame).is_some());

        let ready_frame = KissFrame::command_frame(RNodeCommand::Ready, &[]).unwrap();
        assert!(handler.process_frame(&ready_frame).is_some());

        let fw_frame = KissFrame::command_frame(RNodeCommand::FwVersion, &[]).unwrap();
        assert!(handler.process_frame(&fw_frame).is_some());

        let platform_frame = KissFrame::command_frame(RNodeCommand::Platform, &[]).unwrap();
        assert!(handler.process_frame(&platform_frame).is_some());
    }
}
