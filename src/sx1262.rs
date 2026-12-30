use embedded_hal::spi::SpiDevice;
use embedded_hal::digital::{InputPin, OutputPin};
use esp_idf_hal::delay::FreeRtos;


#[allow(dead_code)]
mod opcode {

    pub const SET_SLEEP: u8 = 0x84;
    pub const SET_STANDBY: u8 = 0x80;
    pub const SET_FS: u8 = 0xC1;
    pub const SET_TX: u8 = 0x83;
    pub const SET_RX: u8 = 0x82;
    pub const STOP_TIMER_ON_PREAMBLE: u8 = 0x9F;
    pub const SET_RX_DUTY_CYCLE: u8 = 0x94;
    pub const SET_CAD: u8 = 0xC5;
    pub const SET_TX_CONTINUOUS_WAVE: u8 = 0xD1;
    pub const SET_TX_INFINITE_PREAMBLE: u8 = 0xD2;
    pub const SET_REGULATOR_MODE: u8 = 0x96;
    pub const CALIBRATE: u8 = 0x89;
    pub const CALIBRATE_IMAGE: u8 = 0x98;
    pub const SET_PA_CONFIG: u8 = 0x95;
    pub const SET_RX_TX_FALLBACK_MODE: u8 = 0x93;


    pub const WRITE_REGISTER: u8 = 0x0D;
    pub const READ_REGISTER: u8 = 0x1D;
    pub const WRITE_BUFFER: u8 = 0x0E;
    pub const READ_BUFFER: u8 = 0x1E;


    pub const SET_DIO_IRQ_PARAMS: u8 = 0x08;
    pub const GET_IRQ_STATUS: u8 = 0x12;
    pub const CLEAR_IRQ_STATUS: u8 = 0x02;
    pub const SET_DIO2_AS_RF_SWITCH_CTRL: u8 = 0x9D;
    pub const SET_DIO3_AS_TCXO_CTRL: u8 = 0x97;


    pub const SET_RF_FREQUENCY: u8 = 0x86;
    pub const SET_PACKET_TYPE: u8 = 0x8A;
    pub const GET_PACKET_TYPE: u8 = 0x11;
    pub const SET_TX_PARAMS: u8 = 0x8E;
    pub const SET_MODULATION_PARAMS: u8 = 0x8B;
    pub const SET_PACKET_PARAMS: u8 = 0x8C;
    pub const SET_CAD_PARAMS: u8 = 0x88;
    pub const SET_BUFFER_BASE_ADDRESS: u8 = 0x8F;
    pub const SET_LORA_SYMB_NUM_TIMEOUT: u8 = 0xA0;


    pub const GET_STATUS: u8 = 0xC0;
    pub const GET_RX_BUFFER_STATUS: u8 = 0x13;
    pub const GET_PACKET_STATUS: u8 = 0x14;
    pub const GET_RSSI_INST: u8 = 0x15;
    pub const GET_STATS: u8 = 0x10;
    pub const RESET_STATS: u8 = 0x00;
    pub const GET_DEVICE_ERRORS: u8 = 0x17;
    pub const CLEAR_DEVICE_ERRORS: u8 = 0x07;
}


#[allow(dead_code)]
mod register {
    pub const WHITENING_INITIAL_MSB: u16 = 0x06B8;
    pub const WHITENING_INITIAL_LSB: u16 = 0x06B9;
    pub const CRC_INITIAL_MSB: u16 = 0x06BC;
    pub const CRC_INITIAL_LSB: u16 = 0x06BD;
    pub const CRC_POLYNOMIAL_MSB: u16 = 0x06BE;
    pub const CRC_POLYNOMIAL_LSB: u16 = 0x06BF;
    pub const SYNC_WORD_0: u16 = 0x06C0;
    pub const SYNC_WORD_1: u16 = 0x06C1;
    pub const NODE_ADDRESS: u16 = 0x06CD;
    pub const BROADCAST_ADDRESS: u16 = 0x06CE;
    pub const LORA_SYNC_WORD_MSB: u16 = 0x0740;
    pub const LORA_SYNC_WORD_LSB: u16 = 0x0741;
    pub const RANDOM_NUMBER_0: u16 = 0x0819;
    pub const RANDOM_NUMBER_1: u16 = 0x081A;
    pub const RANDOM_NUMBER_2: u16 = 0x081B;
    pub const RANDOM_NUMBER_3: u16 = 0x081C;
    pub const RX_GAIN: u16 = 0x08AC;
    pub const OCP_CONFIGURATION: u16 = 0x08E7;
    pub const XTA_TRIM: u16 = 0x0911;
    pub const XTB_TRIM: u16 = 0x0912;
}


#[allow(dead_code)]
pub mod irq {
    pub const TX_DONE: u16 = 1 << 0;
    pub const RX_DONE: u16 = 1 << 1;
    pub const PREAMBLE_DETECTED: u16 = 1 << 2;
    pub const SYNC_WORD_VALID: u16 = 1 << 3;
    pub const HEADER_VALID: u16 = 1 << 4;
    pub const HEADER_ERR: u16 = 1 << 5;
    pub const CRC_ERR: u16 = 1 << 6;
    pub const CAD_DONE: u16 = 1 << 7;
    pub const CAD_DETECTED: u16 = 1 << 8;
    pub const TIMEOUT: u16 = 1 << 9;
    pub const ALL: u16 = 0x03FF;
}


#[derive(Debug, Clone)]
pub struct RadioConfig {

    pub frequency: u32,

    pub spreading_factor: u8,

    pub bandwidth: u8,

    pub coding_rate: u8,

    pub tx_power: i8,

    pub sync_word: u8,

    pub preamble_length: u16,

    pub crc_enabled: bool,

    pub implicit_header: bool,

    /// Low data rate optimisation. It must match the sender or nothing
    /// decodes. `None`: on from 16 ms symbols, the RadioLib rule Meshtastic
    /// and MeshCore use. `Some`: exactly as given (RNode has its own rule).
    pub ldro: Option<bool>,
}

impl Default for RadioConfig {
    fn default() -> Self {
        Self {
            frequency: 915_000_000,
            spreading_factor: 9,
            bandwidth: 0x04,
            coding_rate: 1,
            tx_power: 14,
            sync_word: 0x12,
            preamble_length: 8,
            crc_enabled: true,
            implicit_header: false,
            ldro: None,
        }
    }
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadioState {
    Sleep,
    Standby,
    Tx,
    Rx,
    Cad,
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadioError {

    Spi,

    BusyTimeout,

    InvalidConfig,

    TxTimeout,

    RxTimeout,

    CrcError,

    BufferOverflow,
}


pub struct Sx1262<SPI, NSS, RESET, BUSY, DIO1, CTX = NoFemCtx> {
    spi: SPI,
    nss: NSS,
    reset: RESET,
    busy: BUSY,
    dio1: DIO1,
    // Heltec V4.3 KCT8103L front-end CTX pin (GPIO5): HIGH selects the TX PA
    // path, LOW selects the RX LNA path. Unused/harmless on V4.2 (GC1109 is
    // switched by SX1262 DIO2).
    fem_ctx: Option<CTX>,

    pub config: RadioConfig,
    state: RadioState,
    image_cal: (u8, u8),
    /// SNR of the last received packet in quarter-dB steps.
    pub last_snr_q4: i8,
    /// Receive with the front-end LNA bypassed (V4.3 KCT8103L: CTX HIGH in RX).
    pub lna_bypass: bool,
    /// Receiver at full sensitivity (2 mA more) rather than power saving.
    pub rx_boost: bool,
}

/// SX126x bandwidth code -> Hz.
pub fn bandwidth_hz(code: u8) -> Option<u32> {
    Some(match code {
        0x00 => 7_810,
        0x08 => 10_420,
        0x01 => 15_630,
        0x09 => 20_830,
        0x02 => 31_250,
        0x0A => 41_670,
        0x03 => 62_500,
        0x04 => 125_000,
        0x05 => 250_000,
        0x06 => 500_000,
        _ => return None,
    })
}

/// Nearest SX126x bandwidth code for a bandwidth in Hz.
pub fn bandwidth_code(hz: u32) -> u8 {
    const TABLE: [(u32, u8); 10] = [
        (7_810, 0x00),
        (10_420, 0x08),
        (15_630, 0x01),
        (20_830, 0x09),
        (31_250, 0x02),
        (41_670, 0x0A),
        (62_500, 0x03),
        (125_000, 0x04),
        (250_000, 0x05),
        (500_000, 0x06),
    ];
    let mut best = TABLE[7];
    for e in TABLE {
        if e.0.abs_diff(hz) < best.0.abs_diff(hz) {
            best = e;
        }
    }
    best.1
}

/// CalibrateImage parameters for the band containing `freq_hz`
/// (SX1261/2 datasheet table 9-2).
fn image_cal_for(freq_hz: u32) -> (u8, u8) {
    match freq_hz / 1_000_000 {
        0..=445 => (0x6B, 0x6F),
        446..=600 => (0x75, 0x81),
        601..=800 => (0xC1, 0xC5),
        801..=880 => (0xD7, 0xDB),
        _ => (0xE1, 0xE9),
    }
}

/// Placeholder pin type for builds without a FEM CTX pin.
pub struct NoFemCtx;

impl embedded_hal::digital::ErrorType for NoFemCtx {
    type Error = core::convert::Infallible;
}

impl OutputPin for NoFemCtx {
    fn set_low(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
    fn set_high(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}

impl<SPI, NSS, RESET, BUSY, DIO1, CTX, E> Sx1262<SPI, NSS, RESET, BUSY, DIO1, CTX>
where
    SPI: SpiDevice<Error = E>,
    NSS: OutputPin,
    RESET: OutputPin,
    BUSY: InputPin,
    DIO1: InputPin,
    CTX: OutputPin,
{

    pub fn new(spi: SPI, nss: NSS, reset: RESET, busy: BUSY, dio1: DIO1) -> Self {
        Self {
            spi,
            nss,
            reset,
            busy,
            dio1,
            fem_ctx: None,
            config: RadioConfig::default(),
            state: RadioState::Sleep,
            image_cal: (0xE1, 0xE9),
            last_snr_q4: 0,
            lna_bypass: false,
            rx_boost: true,
        }
    }

    /// Attach the front-end module TX/RX select pin (Heltec V4.3 KCT8103L CTX).
    pub fn with_fem_ctx(mut self, ctx: CTX) -> Self {
        self.fem_ctx = Some(ctx);
        self
    }

    fn fem_tx_path(&mut self) {
        if let Some(ctx) = self.fem_ctx.as_mut() {
            let _ = ctx.set_high();
        }
    }

    fn fem_rx_path(&mut self) {
        let bypass = self.lna_bypass;
        if let Some(ctx) = self.fem_ctx.as_mut() {
            let _ = if bypass { ctx.set_high() } else { ctx.set_low() };
        }
    }


    pub fn init(&mut self) -> Result<(), RadioError> {

        self.reset()?;


        self.wait_busy_extended()?;


        self.write_command(&[
            opcode::SET_DIO3_AS_TCXO_CTRL,
            0x02,
            0x00,
            0x01,
            0x40,
        ])?;


        self.delay_ms(10);
        self.wait_busy_extended()?;


        self.write_command(&[opcode::SET_STANDBY, 0x01])?;
        self.state = RadioState::Standby;
        self.wait_busy()?;


        self.write_command(&[opcode::SET_REGULATOR_MODE, 0x01])?;
        self.wait_busy()?;


        self.write_command(&[opcode::CALIBRATE, 0x7F])?;
        self.wait_busy_extended()?;


        self.clear_errors()?;


        self.write_command(&[
            opcode::CALIBRATE_IMAGE,
            0xE1,
            0xE9,
        ])?;
        self.wait_busy()?;
        self.image_cal = (0xE1, 0xE9);


        self.write_command(&[opcode::SET_DIO2_AS_RF_SWITCH_CTRL, 0x01])?;


        self.write_command(&[opcode::SET_PACKET_TYPE, 0x01])?;


        self.configure(&self.config.clone())?;

        Ok(())
    }


    pub fn reset(&mut self) -> Result<(), RadioError> {

        let _ = self.reset.set_low();

        FreeRtos::delay_ms(1);

        let _ = self.reset.set_high();

        FreeRtos::delay_ms(10);
        Ok(())
    }


    fn wait_busy(&mut self) -> Result<(), RadioError> {

        for _ in 0..100 {

            match self.busy.is_high() {
                Ok(false) => return Ok(()),
                Ok(true) => {},
                Err(_) => {},
            }

            FreeRtos::delay_ms(1);
        }
        Err(RadioError::BusyTimeout)
    }


    fn wait_busy_extended(&mut self) -> Result<(), RadioError> {


        for _ in 0..500 {
            match self.busy.is_high() {
                Ok(false) => return Ok(()),
                Ok(true) => {},
                Err(_) => {},
            }

            FreeRtos::delay_ms(1);
        }
        Err(RadioError::BusyTimeout)
    }


    fn delay_ms(&self, ms: u32) {
        FreeRtos::delay_ms(ms);
    }


    fn write_command(&mut self, data: &[u8]) -> Result<(), RadioError> {
        self.wait_busy()?;
        let _ = self.nss.set_low();
        let result = self.spi.write(data);
        let _ = self.nss.set_high();
        result.map_err(|_| RadioError::Spi)
    }


    fn transfer(&mut self, tx: &[u8], rx: &mut [u8]) -> Result<(), RadioError> {
        self.wait_busy()?;
        let _ = self.nss.set_low();
        let result = self.spi.transfer(rx, tx);
        let _ = self.nss.set_high();
        result.map_err(|_| RadioError::Spi)
    }


    pub fn set_standby(&mut self) -> Result<(), RadioError> {
        self.fem_rx_path();
        self.write_command(&[opcode::SET_STANDBY, 0x01])?;
        self.state = RadioState::Standby;
        Ok(())
    }


    pub fn configure(&mut self, config: &RadioConfig) -> Result<(), RadioError> {

        log::info!("[SX1262] ========== RADIO CONFIG ==========");
        log::info!("[SX1262] Freq: {} Hz, SF: {}, BW: {}, CR: {}",
            config.frequency, config.spreading_factor, config.bandwidth, config.coding_rate);
        log::info!("[SX1262] TX Power: {}, Sync: 0x{:02X}, Preamble: {}",
            config.tx_power, config.sync_word, config.preamble_length);
        log::info!("[SX1262] CRC: {}, ImplicitHdr: {}, LDRO: {:?}",
            config.crc_enabled, config.implicit_header, config.ldro);
        log::info!("[SX1262] ===================================");


        if config.spreading_factor < 5 || config.spreading_factor > 12 {
            return Err(RadioError::InvalidConfig);
        }
        if bandwidth_hz(config.bandwidth).is_none() {
            return Err(RadioError::InvalidConfig);
        }

        // SetRfFrequency/SetModulationParams/SetPacketParams are only honoured in
        // STDBY. Reconfiguring while the chip is in RX silently keeps the old
        // parameters, so drop to standby first. Callers must re-arm RX afterwards.
        self.set_standby()?;

        let freq_reg = ((config.frequency as u64 * (1 << 25)) / 32_000_000) as u32;
        self.write_command(&[
            opcode::SET_RF_FREQUENCY,
            (freq_reg >> 24) as u8,
            (freq_reg >> 16) as u8,
            (freq_reg >> 8) as u8,
            freq_reg as u8,
        ])?;

        // Image rejection is calibrated per band; redo it when the band
        // changes (the chip powers up calibrated for 902-928 MHz only).
        let cal = image_cal_for(config.frequency);
        if cal != self.image_cal {
            self.write_command(&[opcode::CALIBRATE_IMAGE, cal.0, cal.1])?;
            self.wait_busy()?;
            self.image_cal = cal;
        }


        self.write_command(&[
            opcode::SET_PA_CONFIG,
            0x04,
            0x07,
            0x00,
            0x01,
        ])?;


        let power = config.tx_power.max(-9).min(22) as u8;
        self.write_command(&[
            opcode::SET_TX_PARAMS,
            power.wrapping_add(9),
            0x04,
        ])?;


        let bw_hz: u32 = bandwidth_hz(config.bandwidth).unwrap_or(125_000);
        let symbol_time_us =
            (((1u64 << config.spreading_factor) * 1_000_000) / bw_hz as u64) as u32;
        let ldro_required = symbol_time_us > 16380;
        let ldro = config.ldro.unwrap_or(ldro_required) as u8;
        self.write_command(&[
            opcode::SET_MODULATION_PARAMS,
            config.spreading_factor,
            config.bandwidth,
            config.coding_rate,
            ldro,
        ])?;


        let header_type = if config.implicit_header { 0x01 } else { 0x00 };
        let crc_type = if config.crc_enabled { 0x01 } else { 0x00 };
        let mut config = config.clone();
        if config.spreading_factor < 7 && config.preamble_length < 12 {
            config.preamble_length = 12;
        }
        let config = &config;
        self.write_command(&[
            opcode::SET_PACKET_PARAMS,
            (config.preamble_length >> 8) as u8,
            config.preamble_length as u8,
            header_type,
            255,
            crc_type,
            0x00,
        ])?;


        let mut iq_config = self.read_register(0x0736)?;
        iq_config |= 0x04;
        self.write_register(0x0736, iq_config)?;


        let sync_msb = (config.sync_word & 0xF0) | 0x04;
        let sync_lsb = ((config.sync_word & 0x0F) << 4) | 0x04;
        log::info!("[SX1262] Sync word: input=0x{:02X} -> MSB=0x{:02X}, LSB=0x{:02X}",
            config.sync_word, sync_msb, sync_lsb);
        self.write_register(register::LORA_SYNC_WORD_MSB, sync_msb)?;
        self.write_register(register::LORA_SYNC_WORD_LSB, sync_lsb)?;


        self.write_command(&[opcode::SET_BUFFER_BASE_ADDRESS, 0x00, 0x00])?;


        self.write_command(&[
            opcode::SET_DIO_IRQ_PARAMS,
            (irq::ALL >> 8) as u8,
            irq::ALL as u8,
            (irq::ALL >> 8) as u8,
            irq::ALL as u8,
            0x00, 0x00,
            0x00, 0x00,
        ])?;


        self.write_register(register::RX_GAIN, if self.rx_boost { 0x96 } else { 0x94 })?;
        self.apply_rx_patch()?;

        self.config = config.clone();
        Ok(())
    }

    /// Undocumented SX1262 receive-sensitivity fix (bit 0 of register 0x08B5),
    /// recommended by Heltec/Semtech and applied by stock Meshtastic. A full
    /// calibration clears it, so it is re-applied after every calibration.
    fn apply_rx_patch(&mut self) -> Result<(), RadioError> {
        let v = self.read_register(0x08B5)?;
        self.write_register(0x08B5, v | 0x01)
    }

    /// Lowest-power state; the configuration is lost.
    pub fn sleep(&mut self) -> Result<(), RadioError> {
        self.set_standby()?;
        self.write_command(&[opcode::SET_SLEEP, 0x00])?;
        self.state = RadioState::Sleep;
        Ok(())
    }

    pub fn rx_patch_state(&mut self) -> Result<u8, RadioError> {
        self.read_register(0x08B5)
    }

    /// Un-stick the receiver's gain control. The SX126x AGC can latch at a
    /// wrong gain after strong interference and a standby/RX cycle does not
    /// clear it; a warm sleep powers the analog front end down and does.
    /// Same sequence as stock Meshtastic's resetAGC(). Ends in receive.
    pub fn reset_agc(&mut self) -> Result<(), RadioError> {
        self.fem_rx_path();
        self.write_command(&[opcode::SET_STANDBY, 0x00])?;
        // Warm sleep: configuration is retained.
        self.write_command(&[opcode::SET_SLEEP, 0x04])?;
        FreeRtos::delay_ms(2);
        // A falling edge on NSS wakes the chip.
        let _ = self.nss.set_low();
        FreeRtos::delay_ms(1);
        let _ = self.nss.set_high();
        self.wait_busy_extended()?;
        self.write_command(&[opcode::SET_STANDBY, 0x00])?;
        self.write_command(&[opcode::CALIBRATE, 0x7F])?;
        FreeRtos::delay_ms(5);
        self.wait_busy_extended()?;
        let cal = self.image_cal;
        self.write_command(&[opcode::CALIBRATE_IMAGE, cal.0, cal.1])?;
        // Image calibration keeps running after BUSY drops.
        FreeRtos::delay_ms(50);
        self.wait_busy_extended()?;
        self.write_command(&[opcode::SET_DIO2_AS_RF_SWITCH_CTRL, 0x01])?;
        self.write_register(register::RX_GAIN, if self.rx_boost { 0x96 } else { 0x94 })?;
        self.apply_rx_patch()?;
        self.start_rx(0)
    }


    fn write_register(&mut self, addr: u16, value: u8) -> Result<(), RadioError> {
        self.write_command(&[
            opcode::WRITE_REGISTER,
            (addr >> 8) as u8,
            addr as u8,
            value,
        ])
    }


    fn read_register(&mut self, addr: u16) -> Result<u8, RadioError> {
        let mut rx = [0u8; 5];
        self.transfer(
            &[
                opcode::READ_REGISTER,
                (addr >> 8) as u8,
                addr as u8,
                0x00,
            ],
            &mut rx,
        )?;
        Ok(rx[4])
    }


    pub fn transmit(&mut self, data: &[u8]) -> Result<(), RadioError> {
        if data.len() > 255 {
            return Err(RadioError::BufferOverflow);
        }


        self.set_standby()?;


        let mut cmd = heapless::Vec::<u8, 258>::new();
        let _ = cmd.push(opcode::WRITE_BUFFER);
        let _ = cmd.push(0x00);
        for &b in data {
            let _ = cmd.push(b);
        }
        self.write_command(&cmd)?;


        let header_type = if self.config.implicit_header { 0x01 } else { 0x00 };
        let crc_type = if self.config.crc_enabled { 0x01 } else { 0x00 };
        self.write_command(&[
            opcode::SET_PACKET_PARAMS,
            (self.config.preamble_length >> 8) as u8,
            self.config.preamble_length as u8,
            header_type,
            data.len() as u8,
            crc_type,
            0x00,
        ])?;


        self.write_command(&[opcode::CLEAR_IRQ_STATUS, 0x03, 0xFF])?;

        self.fem_tx_path();
        self.write_command(&[opcode::SET_TX, 0x00, 0x00, 0x00])?;
        self.state = RadioState::Tx;


        self.wait_tx_done()?;

        self.state = RadioState::Standby;
        Ok(())
    }


    fn wait_tx_done(&mut self) -> Result<(), RadioError> {

        // One and a half times the longest packet (255 bytes) with these
        // settings: about 13 s at SF12/125 kHz CR 4/8 before the margin.
        let sf = self.config.spreading_factor as u64;
        let sym_us = (1_000_000u64 << sf) / bandwidth_hz(self.config.bandwidth).unwrap_or(125_000) as u64;
        let blocks = (255 * 8 + 44) / (4 * (sf - 2)) + 1;
        let symbols = self.config.preamble_length as u64 + 13 + blocks * (self.config.coding_rate as u64 + 4);
        let limit_ms = (symbols * sym_us * 3 / 2000).max(2_000) as u32;

        for ms in 0..limit_ms {

            if self.dio1.is_high().unwrap_or(false) {
                let irq = self.get_irq_status()?;
                if irq & irq::TX_DONE != 0 {
                    self.write_command(&[opcode::CLEAR_IRQ_STATUS, 0x03, 0xFF])?;


                    self.start_rx(0)?;
                    return Ok(());
                }
            }

            // The slowest settings take longer than the watchdog allows.
            #[cfg(target_arch = "xtensa")]
            if ms % 1000 == 0 {
                unsafe { esp_idf_sys::esp_task_wdt_reset() };
            }
            FreeRtos::delay_ms(1);
        }
        self.set_standby()?;
        Err(RadioError::TxTimeout)
    }


    pub fn get_irq_status(&mut self) -> Result<u16, RadioError> {
        let mut rx = [0u8; 4];
        self.transfer(&[opcode::GET_IRQ_STATUS, 0, 0, 0], &mut rx)?;
        Ok(((rx[2] as u16) << 8) | (rx[3] as u16))
    }


    pub fn get_status(&mut self) -> Result<(u8, u8), RadioError> {
        let mut rx = [0u8; 2];
        self.transfer(&[opcode::GET_STATUS, 0], &mut rx)?;

        let status = rx[1];
        let chip_mode = (status >> 4) & 0x07;
        let cmd_status = (status >> 1) & 0x07;
        Ok((chip_mode, cmd_status))
    }


    pub fn get_errors(&mut self) -> Result<u16, RadioError> {
        let mut rx = [0u8; 4];
        self.transfer(&[opcode::GET_DEVICE_ERRORS, 0, 0, 0], &mut rx)?;
        Ok(((rx[2] as u16) << 8) | (rx[3] as u16))
    }


    pub fn clear_errors(&mut self) -> Result<(), RadioError> {
        self.write_command(&[opcode::CLEAR_DEVICE_ERRORS, 0x00, 0x00])
    }


    pub fn clear_irq(&mut self, flags: u16) -> Result<(), RadioError> {
        self.write_command(&[
            opcode::CLEAR_IRQ_STATUS,
            (flags >> 8) as u8,
            flags as u8,
        ])
    }


    pub fn start_rx(&mut self, timeout_ms: u32) -> Result<(), RadioError> {
        self.fem_rx_path();
        self.set_standby()?;


        self.write_command(&[opcode::CLEAR_IRQ_STATUS, 0x03, 0xFF])?;


        let timeout_ticks = if timeout_ms == 0 {
            0xFFFFFF
        } else {
            ((timeout_ms as u64 * 64) / 1000).min(0xFFFFFF) as u32
        };


        self.write_command(&[
            opcode::SET_RX,
            (timeout_ticks >> 16) as u8,
            (timeout_ticks >> 8) as u8,
            timeout_ticks as u8,
        ])?;

        self.state = RadioState::Rx;
        Ok(())
    }


    /// (RSSI dBm, SNR in quarter dB) of the last frame, good or broken.
    pub fn packet_signal(&mut self) -> Result<(i16, i8), RadioError> {
        let mut st = [0u8; 5];
        self.transfer(&[opcode::GET_PACKET_STATUS, 0, 0, 0, 0], &mut st)?;
        Ok((-(st[2] as i16 / 2), st[3] as i8))
    }

    pub fn read_packet(&mut self) -> Result<(heapless::Vec<u8, 256>, i16, i8), RadioError> {

        let mut buf_status = [0u8; 4];
        self.transfer(&[opcode::GET_RX_BUFFER_STATUS, 0, 0, 0], &mut buf_status)?;
        let payload_len = buf_status[2];
        let start_offset = buf_status[3];

        if payload_len == 0 {
            return Err(RadioError::RxTimeout);
        }


        let mut pkt_status = [0u8; 5];
        self.transfer(&[opcode::GET_PACKET_STATUS, 0, 0, 0, 0], &mut pkt_status)?;
        let rssi = -(pkt_status[2] as i16 / 2);
        self.last_snr_q4 = pkt_status[3] as i8;
        let snr = pkt_status[3] as i8 / 4;


        let mut data = heapless::Vec::<u8, 256>::new();
        let mut read_cmd = [0u8; 258];
        read_cmd[0] = opcode::READ_BUFFER;
        read_cmd[1] = start_offset;
        read_cmd[2] = 0;

        let len = payload_len as usize + 3;
        let mut rx_buf = [0u8; 258];
        self.transfer(&read_cmd[..len], &mut rx_buf[..len])?;

        for i in 0..payload_len as usize {
            let _ = data.push(rx_buf[3 + i]);
        }

        Ok((data, rssi, snr))
    }

    pub fn cad(&mut self) -> Result<bool, RadioError> {
        self.set_standby()?;


        self.write_command(&[
            opcode::SET_CAD_PARAMS,
            0x04,
            24,
            10,
            0x00,
            0x00, 0x00, 0x00,
        ])?;


        self.write_command(&[opcode::CLEAR_IRQ_STATUS, 0x03, 0xFF])?;


        self.write_command(&[opcode::SET_CAD])?;
        self.state = RadioState::Cad;


        for _ in 0..1000 {
            if self.dio1.is_high().unwrap_or(false) {
                let irq = self.get_irq_status()?;
                if irq & irq::CAD_DONE != 0 {
                    let detected = irq & irq::CAD_DETECTED != 0;
                    self.write_command(&[opcode::CLEAR_IRQ_STATUS, 0x03, 0xFF])?;
                    self.state = RadioState::Standby;
                    return Ok(detected);
                }
            }

            FreeRtos::delay_ms(1);
        }
        self.set_standby()?;
        Err(RadioError::BusyTimeout)
    }


    pub fn state(&self) -> RadioState {
        self.state
    }


    pub fn get_rssi(&mut self) -> Result<i16, RadioError> {
        let mut rx = [0u8; 3];
        self.transfer(&[opcode::GET_RSSI_INST, 0, 0], &mut rx)?;
        Ok(-(rx[2] as i16 / 2))
    }


    pub fn random(&mut self) -> Result<u32, RadioError> {

        self.start_rx(0)?;

        FreeRtos::delay_ms(10);
        self.set_standby()?;


        let mut random = 0u32;
        let mut rx = [0u8; 3];

        for (i, addr) in [
            register::RANDOM_NUMBER_0,
            register::RANDOM_NUMBER_1,
            register::RANDOM_NUMBER_2,
            register::RANDOM_NUMBER_3,
        ].iter().enumerate() {
            self.transfer(&[
                opcode::READ_REGISTER,
                (*addr >> 8) as u8,
                *addr as u8,
            ], &mut rx)?;
            random |= (rx[2] as u32) << (i * 8);
        }

        Ok(random)
    }
}
