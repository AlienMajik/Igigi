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
            0x0D => Some(RNodeCommand::Bootloader),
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
            0x31 => Some(RNodeCommand::LedIntensity),
            0x40 => Some(RNodeCommand::Random),
            0x47 => Some(RNodeCommand::Board),
            0x48 => Some(RNodeCommand::Platform),
            0x49 => Some(RNodeCommand::Mcu),
            0x4B => Some(RNodeCommand::RomInfo),
            0x50 => Some(RNodeCommand::FwVersion),
            0x53 => Some(RNodeCommand::SaveConfig),
            0x54 => Some(RNodeCommand::ResetConfig),
            0x56 => Some(RNodeCommand::Signature),
            0x57 => Some(RNodeCommand::HardwareSerial),
            0x60 => Some(RNodeCommand::TcxoVoltage),

            0x90 => Some(RNodeCommand::Error),
            0xA0 => Some(RNodeCommand::RomData),
            0xB0 => Some(RNodeCommand::Info),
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


    pub fn should_enable_ldro(&self) -> bool {


        if self.bandwidth <= 125_000 {
            self.spreading_factor >= 11
        } else if self.bandwidth <= 250_000 {
            self.spreading_factor >= 12
        } else {
            false
        }
    }


    /// LoRa symbol time in microseconds: (2^SF / bandwidth). Reported to RNS via
    /// CMD_STAT_PHYPRM, which it uses for its airtime accounting.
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
            ldro: self.should_enable_ldro(),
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
    pub const BOARD_HELTEC32: u8 = 0x3A;
    /// RNS requires firmware >= REQUIRED_FW_VER_MAJ.REQUIRED_FW_VER_MIN (1.52).
    pub const FW_VERSION_MAJ: u8 = 1;
    pub const FW_VERSION_MIN: u8 = 55;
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

    /// Board-level counters for the STAT_RX diagnostic (see process_frame).
    debug_radio_rx: u32,

    debug_radio_crc: u32,

    debug_dio1: u32,

    debug_chip_mode: u8,

    /// Split-packet reassembly: sequence of the packet in progress + buffer.
    rx_split_seq: Option<u8>,

    rx_split_buf: Vec<u8, MAX_DATA_SIZE>,

    /// Set whenever a host command changes `config` or the radio state.
    /// The main loop polls this (take_config_dirty) and pushes the new
    /// parameters into the SX1262 — storing them here alone leaves the
    /// radio on stale parameters while every getter echoes the new ones,
    /// which is invisible to RNS's validateRadioState().
    config_dirty: bool,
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
            debug_radio_rx: 0,
            debug_radio_crc: 0,
            debug_dio1: 0,
            debug_chip_mode: 0,
            rx_split_seq: None,
            rx_split_buf: Vec::new(),
            config_dirty: false,
        }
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

        if frame.command == KissCommand::DataFrame as u8 {
            return None;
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


            Some(RNodeCommand::StatRx) => {
                // Diagnostic extension: [rnode_rx(4), radio_rx(4), radio_crc_err(4),
                // dio1_irqs(4)] -- board-level counters injected by the main loop
                // via set_debug_counters(), for probing the RX chain end to end.
                let mut out = [0u8; 17];
                out[..4].copy_from_slice(&self.stats.rx_count.to_be_bytes());
                out[4..8].copy_from_slice(&self.debug_radio_rx.to_be_bytes());
                out[8..12].copy_from_slice(&self.debug_radio_crc.to_be_bytes());
                out[12..16].copy_from_slice(&self.debug_dio1.to_be_bytes());
                out[16] = self.debug_chip_mode;
                KissFrame::command_frame(RNodeCommand::StatRx, &out)
            }

            Some(RNodeCommand::StatTx) => {
                // [count_be32, total_bytes_be32]: byte total is diagnostic --
                // it exposes payload truncation between KISS parse and radio.
                let mut out = [0u8; 8];
                out[..4].copy_from_slice(&self.stats.tx_count.to_be_bytes());
                out[4..].copy_from_slice(&(self.stats.tx_bytes as u32).to_be_bytes());
                KissFrame::command_frame(RNodeCommand::StatTx, &out)
            }

            Some(RNodeCommand::StatRssi) => {
                KissFrame::command_frame(RNodeCommand::StatRssi, &self.stats.last_rssi.to_be_bytes())
            }

            Some(RNodeCommand::StatSnr) => {
                KissFrame::command_frame(RNodeCommand::StatSnr, &[self.stats.last_snr as u8])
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

            _ => {

                KissFrame::command_frame(RNodeCommand::Error, &[0xFF])
            }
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

        if split {
            // First or middle fragment.
            if self.rx_split_seq != Some(sequence) {
                self.rx_split_buf.clear();
                self.rx_split_seq = Some(sequence);
            }
            if self.rx_split_buf.extend_from_slice(payload).is_err() {
                // Oversized reassembly -- drop the whole packet.
                self.rx_split_buf.clear();
                self.rx_split_seq = None;
            }
            return None;
        }

        let mut frame = KissFrame::new(KissCommand::DataFrame as u8);
        if self.rx_split_seq.take() == Some(sequence) {
            // Final fragment of a split packet.
            let _ = self.rx_split_buf.extend_from_slice(payload);
            for &b in &self.rx_split_buf {
                let _ = frame.data.push(b);
            }
            self.rx_split_buf.clear();
        } else {
            // Ordinary single-fragment packet. A dangling reassembly from a
            // different sequence is stale -- discard it.
            self.rx_split_buf.clear();
            for &b in payload {
                let _ = frame.data.push(b);
            }
        }
        Some(frame)
    }

    /// Build the OTA fragments for a host payload: each fragment is
    /// [header][chunk], chunks of at most OTA_MTU bytes, one shared random
    /// sequence, FLAG_SPLIT on every fragment except the last.
    pub fn make_ota_fragments(
        &mut self,
        data: &[u8],
    ) -> heapless::Vec<heapless::Vec<u8, 255>, OTA_MAX_FRAGMENTS> {
        let mut fragments = heapless::Vec::new();
        let sequence = (self.next_random() as u8) & 0xF0;
        let mut chunks = data.chunks(OTA_MTU).peekable();
        while let Some(chunk) = chunks.next() {
            let mut frag = heapless::Vec::new();
            let flags = if chunks.peek().is_some() { OTA_FLAG_SPLIT } else { 0 };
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
        let encoded = (self.stats.last_rssi as i32 + 157).clamp(0, 255) as u8;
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


    pub fn set_debug_counters(&mut self, radio_rx: u32, radio_crc: u32, dio1: u32, chip_mode: u8) {
        self.debug_radio_rx = radio_rx;
        self.debug_radio_crc = radio_crc;
        self.debug_dio1 = dio1;
        self.debug_chip_mode = chip_mode;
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


        config.spreading_factor = 11;
        assert!(config.should_enable_ldro());


        config.spreading_factor = 12;
        assert!(config.should_enable_ldro());


        config.bandwidth = 500_000;
        assert!(!config.should_enable_ldro());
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
