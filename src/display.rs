use heapless::String;


pub const SSD1306_ADDR: u8 = 0x3C;


pub const DISPLAY_WIDTH: usize = 128;
pub const DISPLAY_HEIGHT: usize = 64;


pub const DISPLAY_PAGES: usize = DISPLAY_HEIGHT / 8;


pub const FRAMEBUFFER_SIZE: usize = DISPLAY_WIDTH * DISPLAY_PAGES;


const CMD_SET_CONTRAST: u8 = 0x81;
const CMD_DISPLAY_ALL_ON_RESUME: u8 = 0xA4;
const CMD_DISPLAY_ALL_ON: u8 = 0xA5;
const CMD_NORMAL_DISPLAY: u8 = 0xA6;
const CMD_INVERT_DISPLAY: u8 = 0xA7;
const CMD_DISPLAY_OFF: u8 = 0xAE;
const CMD_DISPLAY_ON: u8 = 0xAF;
const CMD_SET_DISPLAY_OFFSET: u8 = 0xD3;
const CMD_SET_COM_PINS: u8 = 0xDA;
const CMD_SET_VCOM_DETECT: u8 = 0xDB;
const CMD_SET_DISPLAY_CLOCK_DIV: u8 = 0xD5;
const CMD_SET_PRECHARGE: u8 = 0xD9;
const CMD_SET_MULTIPLEX: u8 = 0xA8;
const CMD_SET_LOW_COLUMN: u8 = 0x00;
const CMD_SET_HIGH_COLUMN: u8 = 0x10;
const CMD_SET_START_LINE: u8 = 0x40;
const CMD_MEMORY_MODE: u8 = 0x20;
const CMD_COLUMN_ADDR: u8 = 0x21;
const CMD_PAGE_ADDR: u8 = 0x22;
const CMD_COM_SCAN_INC: u8 = 0xC0;
const CMD_COM_SCAN_DEC: u8 = 0xC8;
const CMD_SEG_REMAP: u8 = 0xA0;
const CMD_CHARGE_PUMP: u8 = 0x8D;
const CMD_DEACTIVATE_SCROLL: u8 = 0x2E;


const CONTROL_CMD_SINGLE: u8 = 0x80;
const CONTROL_CMD_STREAM: u8 = 0x00;
const CONTROL_DATA_STREAM: u8 = 0x40;


static FONT_5X7: [u8; 320] = [

    0x00, 0x00, 0x00, 0x00, 0x00,

    0x00, 0x00, 0x5F, 0x00, 0x00,

    0x00, 0x07, 0x00, 0x07, 0x00,

    0x14, 0x7F, 0x14, 0x7F, 0x14,

    0x24, 0x2A, 0x7F, 0x2A, 0x12,

    0x23, 0x13, 0x08, 0x64, 0x62,

    0x36, 0x49, 0x55, 0x22, 0x50,

    0x00, 0x05, 0x03, 0x00, 0x00,

    0x00, 0x1C, 0x22, 0x41, 0x00,

    0x00, 0x41, 0x22, 0x1C, 0x00,

    0x08, 0x2A, 0x1C, 0x2A, 0x08,

    0x08, 0x08, 0x3E, 0x08, 0x08,

    0x00, 0x50, 0x30, 0x00, 0x00,

    0x08, 0x08, 0x08, 0x08, 0x08,

    0x00, 0x60, 0x60, 0x00, 0x00,

    0x20, 0x10, 0x08, 0x04, 0x02,

    0x3E, 0x51, 0x49, 0x45, 0x3E,

    0x00, 0x42, 0x7F, 0x40, 0x00,

    0x42, 0x61, 0x51, 0x49, 0x46,

    0x21, 0x41, 0x45, 0x4B, 0x31,

    0x18, 0x14, 0x12, 0x7F, 0x10,

    0x27, 0x45, 0x45, 0x45, 0x39,

    0x3C, 0x4A, 0x49, 0x49, 0x30,

    0x01, 0x71, 0x09, 0x05, 0x03,

    0x36, 0x49, 0x49, 0x49, 0x36,

    0x06, 0x49, 0x49, 0x29, 0x1E,

    0x00, 0x36, 0x36, 0x00, 0x00,

    0x00, 0x56, 0x36, 0x00, 0x00,

    0x00, 0x08, 0x14, 0x22, 0x41,

    0x14, 0x14, 0x14, 0x14, 0x14,

    0x41, 0x22, 0x14, 0x08, 0x00,

    0x02, 0x01, 0x51, 0x09, 0x06,

    0x32, 0x49, 0x79, 0x41, 0x3E,

    0x7E, 0x11, 0x11, 0x11, 0x7E,

    0x7F, 0x49, 0x49, 0x49, 0x36,

    0x3E, 0x41, 0x41, 0x41, 0x22,

    0x7F, 0x41, 0x41, 0x22, 0x1C,

    0x7F, 0x49, 0x49, 0x49, 0x41,

    0x7F, 0x09, 0x09, 0x01, 0x01,

    0x3E, 0x41, 0x41, 0x51, 0x32,

    0x7F, 0x08, 0x08, 0x08, 0x7F,

    0x00, 0x41, 0x7F, 0x41, 0x00,

    0x20, 0x40, 0x41, 0x3F, 0x01,

    0x7F, 0x08, 0x14, 0x22, 0x41,

    0x7F, 0x40, 0x40, 0x40, 0x40,

    0x7F, 0x02, 0x04, 0x02, 0x7F,

    0x7F, 0x04, 0x08, 0x10, 0x7F,

    0x3E, 0x41, 0x41, 0x41, 0x3E,

    0x7F, 0x09, 0x09, 0x09, 0x06,

    0x3E, 0x41, 0x51, 0x21, 0x5E,

    0x7F, 0x09, 0x19, 0x29, 0x46,

    0x46, 0x49, 0x49, 0x49, 0x31,

    0x01, 0x01, 0x7F, 0x01, 0x01,

    0x3F, 0x40, 0x40, 0x40, 0x3F,

    0x1F, 0x20, 0x40, 0x20, 0x1F,

    0x7F, 0x20, 0x18, 0x20, 0x7F,

    0x63, 0x14, 0x08, 0x14, 0x63,

    0x03, 0x04, 0x78, 0x04, 0x03,

    0x61, 0x51, 0x49, 0x45, 0x43,

    0x00, 0x00, 0x7F, 0x41, 0x41,

    0x02, 0x04, 0x08, 0x10, 0x20,

    0x41, 0x41, 0x7F, 0x00, 0x00,

    0x04, 0x02, 0x01, 0x02, 0x04,

    0x40, 0x40, 0x40, 0x40, 0x40,
];


/// Lowercase and the rest of ASCII (0x60..=0x7F), same 5x7 column format.
/// Without these, mixed-case text (names, messages) rendered as blanks.
static FONT_LOWER: [u8; 160] = [
    0x00, 0x01, 0x02, 0x04, 0x00, // `
    0x20, 0x54, 0x54, 0x54, 0x78, // a
    0x7F, 0x48, 0x44, 0x44, 0x38, // b
    0x38, 0x44, 0x44, 0x44, 0x20, // c
    0x38, 0x44, 0x44, 0x48, 0x7F, // d
    0x38, 0x54, 0x54, 0x54, 0x18, // e
    0x08, 0x7E, 0x09, 0x01, 0x02, // f
    0x0C, 0x52, 0x52, 0x52, 0x3E, // g
    0x7F, 0x08, 0x04, 0x04, 0x78, // h
    0x00, 0x44, 0x7D, 0x40, 0x00, // i
    0x20, 0x40, 0x44, 0x3D, 0x00, // j
    0x7F, 0x10, 0x28, 0x44, 0x00, // k
    0x00, 0x41, 0x7F, 0x40, 0x00, // l
    0x7C, 0x04, 0x18, 0x04, 0x78, // m
    0x7C, 0x08, 0x04, 0x04, 0x78, // n
    0x38, 0x44, 0x44, 0x44, 0x38, // o
    0x7C, 0x14, 0x14, 0x14, 0x08, // p
    0x08, 0x14, 0x14, 0x18, 0x7C, // q
    0x7C, 0x08, 0x04, 0x04, 0x08, // r
    0x48, 0x54, 0x54, 0x54, 0x20, // s
    0x04, 0x3F, 0x44, 0x40, 0x20, // t
    0x3C, 0x40, 0x40, 0x20, 0x7C, // u
    0x1C, 0x20, 0x40, 0x20, 0x1C, // v
    0x3C, 0x40, 0x30, 0x40, 0x3C, // w
    0x44, 0x28, 0x10, 0x28, 0x44, // x
    0x0C, 0x50, 0x50, 0x50, 0x3C, // y
    0x44, 0x64, 0x54, 0x4C, 0x44, // z
    0x00, 0x08, 0x36, 0x41, 0x00, // {
    0x00, 0x00, 0x7F, 0x00, 0x00, // |
    0x00, 0x41, 0x36, 0x08, 0x00, // }
    0x08, 0x04, 0x08, 0x10, 0x08, // ~
    0x7F, 0x41, 0x41, 0x41, 0x7F, // box (unprintable)
];


pub struct Display<I2C> {

    i2c: I2C,

    framebuffer: [u8; FRAMEBUFFER_SIZE],

    power_on: bool,

    inverted: bool,
    flipped: bool,

    contrast: u8,
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayError {

    I2cError,

    InvalidCoordinates,

    BufferOverflow,
}

impl<I2C, E> Display<I2C>
where
    I2C: embedded_hal::i2c::I2c<Error = E>,
{

    pub fn new(i2c: I2C) -> Self {
        Self {
            i2c,
            framebuffer: [0u8; FRAMEBUFFER_SIZE],
            power_on: false,
            inverted: false,
            flipped: false,
            contrast: 0x7F,
        }
    }


    pub fn init(&mut self) -> Result<(), DisplayError> {

        let init_cmds: [u8; 26] = [
            CMD_DISPLAY_OFF,
            CMD_SET_DISPLAY_CLOCK_DIV, 0x80,
            CMD_SET_MULTIPLEX, 0x3F,
            CMD_SET_DISPLAY_OFFSET, 0x00,
            CMD_SET_START_LINE | 0x00,
            CMD_CHARGE_PUMP, 0x14,
            CMD_MEMORY_MODE, 0x00,
            CMD_SEG_REMAP | 0x01,
            CMD_COM_SCAN_DEC,
            CMD_SET_COM_PINS, 0x12,
            CMD_SET_CONTRAST, self.contrast,
            CMD_SET_PRECHARGE, 0xF1,
            CMD_SET_VCOM_DETECT, 0x40,
            CMD_DISPLAY_ALL_ON_RESUME,
            CMD_NORMAL_DISPLAY,
            CMD_DEACTIVATE_SCROLL,
            CMD_DISPLAY_ON,
        ];

        for cmd in init_cmds {
            self.write_command(cmd)?;
        }

        self.power_on = true;
        self.clear();
        self.flush()?;

        Ok(())
    }


    fn write_command(&mut self, cmd: u8) -> Result<(), DisplayError> {
        let buf = [CONTROL_CMD_SINGLE, cmd];
        self.i2c.write(SSD1306_ADDR, &buf).map_err(|_| DisplayError::I2cError)
    }


    fn write_commands(&mut self, cmds: &[u8]) -> Result<(), DisplayError> {
        for &cmd in cmds {
            self.write_command(cmd)?;
        }
        Ok(())
    }


    pub fn flush(&mut self) -> Result<(), DisplayError> {

        self.write_commands(&[CMD_COLUMN_ADDR, 0, (DISPLAY_WIDTH - 1) as u8])?;

        self.write_commands(&[CMD_PAGE_ADDR, 0, (DISPLAY_PAGES - 1) as u8])?;


        const CHUNK_SIZE: usize = 128;
        for chunk in self.framebuffer.chunks(CHUNK_SIZE) {
            let mut buf = [0u8; CHUNK_SIZE + 1];
            buf[0] = CONTROL_DATA_STREAM;
            buf[1..1 + chunk.len()].copy_from_slice(chunk);
            self.i2c.write(SSD1306_ADDR, &buf[..1 + chunk.len()])
                .map_err(|_| DisplayError::I2cError)?;
        }

        Ok(())
    }


    pub fn clear(&mut self) {
        self.framebuffer.fill(0);
    }


    pub fn fill(&mut self) {
        self.framebuffer.fill(0xFF);
    }


    pub fn set_pixel(&mut self, x: usize, y: usize, on: bool) {
        if x >= DISPLAY_WIDTH || y >= DISPLAY_HEIGHT {
            return;
        }

        let page = y / 8;
        let bit = y % 8;
        let idx = page * DISPLAY_WIDTH + x;

        if on {
            self.framebuffer[idx] |= 1 << bit;
        } else {
            self.framebuffer[idx] &= !(1 << bit);
        }
    }


    pub fn get_pixel(&self, x: usize, y: usize) -> bool {
        if x >= DISPLAY_WIDTH || y >= DISPLAY_HEIGHT {
            return false;
        }

        let page = y / 8;
        let bit = y % 8;
        let idx = page * DISPLAY_WIDTH + x;

        (self.framebuffer[idx] >> bit) & 1 != 0
    }


    pub fn draw_hline(&mut self, x: usize, y: usize, width: usize, on: bool) {
        for dx in 0..width {
            self.set_pixel(x + dx, y, on);
        }
    }


    pub fn draw_vline(&mut self, x: usize, y: usize, height: usize, on: bool) {
        for dy in 0..height {
            self.set_pixel(x, y + dy, on);
        }
    }


    pub fn draw_rect(&mut self, x: usize, y: usize, width: usize, height: usize, on: bool) {
        self.draw_hline(x, y, width, on);
        self.draw_hline(x, y + height - 1, width, on);
        self.draw_vline(x, y, height, on);
        self.draw_vline(x + width - 1, y, height, on);
    }


    pub fn fill_rect(&mut self, x: usize, y: usize, width: usize, height: usize, on: bool) {
        for dy in 0..height {
            self.draw_hline(x, y + dy, width, on);
        }
    }


    pub fn draw_char(&mut self, x: usize, y: usize, c: char) -> usize {
        self.draw_char_polarity(x, y, c, false)
    }

    /// `inverted` draws dark glyphs on a lit background (for banner bars).
    fn draw_char_polarity(&mut self, x: usize, y: usize, c: char, inverted: bool) -> usize {
        // Anything outside printable ASCII (emoji, accents) shows as a box.
        let c = if (c as u32) < 32 { return 0 } else if (c as u32) > 126 { 127u8 } else { c as u8 };
        let glyph: &[u8] = if c < 96 {
            let idx = ((c - 32) as usize) * 5;
            &FONT_5X7[idx..idx + 5]
        } else {
            let idx = ((c - 96) as usize) * 5;
            &FONT_LOWER[idx..idx + 5]
        };

        for col in 0..5 {
            let bits = glyph[col];
            for row in 0..7 {
                let on = (bits >> row) & 1 != 0;
                self.set_pixel(x + col, y + row, on != inverted);
            }
        }

        6
    }


    pub fn draw_text(&mut self, x: usize, y: usize, text: &str) {
        let mut cx = x;
        for c in text.chars() {
            if cx >= DISPLAY_WIDTH {
                break;
            }
            cx += self.draw_char(cx, y, c);
        }
    }


    pub fn draw_text_inverted(&mut self, x: usize, y: usize, text: &str) {
        let mut cx = x;
        for c in text.chars() {
            if cx >= DISPLAY_WIDTH {
                break;
            }
            cx += self.draw_char_polarity(cx, y, c, true);
        }
    }


    pub fn draw_text_centered(&mut self, y: usize, text: &str) {
        let width = text.len() * 6;
        let x = if width < DISPLAY_WIDTH {
            (DISPLAY_WIDTH - width) / 2
        } else {
            0
        };
        self.draw_text(x, y, text);
    }


    pub fn set_contrast(&mut self, contrast: u8) -> Result<(), DisplayError> {
        self.contrast = contrast;
        self.write_commands(&[CMD_SET_CONTRAST, contrast])
    }


    pub fn power_on(&mut self) -> Result<(), DisplayError> {
        self.write_command(CMD_DISPLAY_ON)?;
        self.power_on = true;
        Ok(())
    }


    pub fn power_off(&mut self) -> Result<(), DisplayError> {
        self.write_command(CMD_DISPLAY_OFF)?;
        self.power_on = false;
        Ok(())
    }


    pub fn invert(&mut self, invert: bool) -> Result<(), DisplayError> {
        self.inverted = invert;
        if invert {
            self.write_command(CMD_INVERT_DISPLAY)
        } else {
            self.write_command(CMD_NORMAL_DISPLAY)
        }
    }


    /// Upside down for a board mounted the other way; dark on light.
    pub fn set_orientation(&mut self, flip: bool, inverted: bool) -> Result<(), DisplayError> {
        if flip != self.flipped {
            self.flipped = flip;
            let (seg, com) = if flip {
                (CMD_SEG_REMAP, CMD_COM_SCAN_INC)
            } else {
                (CMD_SEG_REMAP | 0x01, CMD_COM_SCAN_DEC)
            };
            self.write_commands(&[seg, com])?;
            // The new column order applies to data written from now on.
            self.flush()?;
        }
        if inverted != self.inverted {
            self.invert(inverted)?;
        }
        Ok(())
    }

    pub fn is_on(&self) -> bool {
        self.power_on
    }


    pub fn framebuffer(&self) -> &[u8; FRAMEBUFFER_SIZE] {
        &self.framebuffer
    }


    pub fn framebuffer_mut(&mut self) -> &mut [u8; FRAMEBUFFER_SIZE] {
        &mut self.framebuffer
    }
}


pub struct StatusDisplay<I2C> {
    display: Display<I2C>,
}


/// Which protocol "skin" the OLED shows. Each active protocol gets its own
/// splash + themed status screen so you can tell at a glance what the node
/// is currently speaking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtocolScreen {
    Igigi,
    MeshCore,
    Meshtastic,
    RNode,
    AtConsole,
}

impl ProtocolScreen {
    pub fn title(&self) -> &'static str {
        match self {
            ProtocolScreen::Igigi => "IGIGI",
            ProtocolScreen::MeshCore => "MESHCORE",
            ProtocolScreen::Meshtastic => "MESHTASTIC",
            ProtocolScreen::RNode => "RNODE",
            ProtocolScreen::AtConsole => "AT CONSOLE",
        }
    }

    pub fn tagline(&self) -> &'static str {
        match self {
            ProtocolScreen::Igigi => "Unified Mesh",
            ProtocolScreen::MeshCore => "Companion Radio",
            ProtocolScreen::Meshtastic => "LongFast US",
            ProtocolScreen::RNode => "Reticulum",
            ProtocolScreen::AtConsole => "Serial Console",
        }
    }

    pub fn icon(&self) -> &'static [u8; 72] {
        match self {
            ProtocolScreen::Igigi => &MOON_PHASES[3],
            ProtocolScreen::MeshCore => &ICON_MESHCORE,
            ProtocolScreen::Meshtastic => &ICON_MESHTASTIC,
            ProtocolScreen::RNode => &ICON_RNODE,
            ProtocolScreen::AtConsole => &ICON_TERMINAL,
        }
    }
}


pub struct StatusContent {

    pub screen: ProtocolScreen,

    /// Current radio tuning, for the params line: frequency in kHz,
    /// spreading factor, bandwidth in kHz.
    pub freq_khz: u32,

    pub sf: u8,

    pub bw_khz: u16,

    pub node_id: u32,

    pub battery_pct: u8,

    pub rx_count: u32,

    pub tx_count: u32,

    pub rssi: i16,

    pub connected: bool,

    pub irq_status: u16,

    pub last_irq: u16,

    pub rx_errors: u32,

    pub chip_mode: u8,

    pub device_errors: u16,

    pub repeater_active: bool,

    pub relay_count: u32,
}

impl<I2C, E> StatusDisplay<I2C>
where
    I2C: embedded_hal::i2c::I2c<Error = E>,
{

    pub fn new(i2c: I2C) -> Self {
        Self {
            display: Display::new(i2c),
        }
    }


    pub fn init(&mut self) -> Result<(), DisplayError> {
        self.display.init()
    }


    pub fn show_splash(&mut self) -> Result<(), DisplayError> {
        self.display.clear();


        self.display.draw_rect(0, 0, DISPLAY_WIDTH, DISPLAY_HEIGHT, true);


        self.display.draw_text_centered(8, "Igigi");
        self.display.draw_text_centered(18, "v1.0.0");


        self.display.draw_text_centered(32, "Unified Mesh");
        self.display.draw_text_centered(42, "Bridge Firmware");


        self.display.draw_text_centered(54, "MC | MT | RN");

        self.display.flush()
    }


    pub fn show_status(&mut self, status: &StatusContent) -> Result<(), DisplayError> {
        self.display.clear();

        // Inverted banner: protocol name left, battery right.
        self.display.fill_rect(0, 0, DISPLAY_WIDTH, 9, true);
        self.display.draw_text_inverted(2, 1, status.screen.title());
        let batt_str = format_battery(status.battery_pct);
        self.display.draw_text_inverted(
            DISPLAY_WIDTH - 2 - batt_str.len() * 6, 1, &batt_str);


        self.display.draw_text(0, 12, "ID");
        let id_str = format_hex32(status.node_id);
        self.display.draw_text(18, 12, &id_str);
        if status.connected {
            self.display.draw_text(74, 12, "LINKED");
        } else if status.repeater_active {
            self.display.draw_text(74, 12, "RLY:");
            let count_str = format_u32(status.relay_count);
            self.display.draw_text(98, 12, &count_str);
        } else {
            self.display.draw_text(74, 12, "WAITING");
        }

        // Radio tuning line, e.g. "906.875MHz SF11 250k"
        let freq_str = format_freq_khz(status.freq_khz);
        self.display.draw_text(0, 22, &freq_str);
        self.display.draw_text(66, 22, "SF");
        let sf_str = format_u32(status.sf as u32);
        self.display.draw_text(78, 22, &sf_str);
        let bw_str = format_u32(status.bw_khz as u32);
        self.display.draw_text(94, 22, &bw_str);
        self.display.draw_text(94 + bw_str.len() * 6, 22, "k");


        self.display.draw_text(0, 32, "RX");
        let rx_str = format_u32(status.rx_count);
        self.display.draw_text(18, 32, &rx_str);

        self.display.draw_text(52, 32, "TX");
        let tx_str = format_u32(status.tx_count);
        self.display.draw_text(70, 32, &tx_str);

        let rssi_str = format_i16(status.rssi);
        let rssi_x = DISPLAY_WIDTH - 18 - rssi_str.len() * 6;
        self.display.draw_text(rssi_x, 32, &rssi_str);
        self.display.draw_text(DISPLAY_WIDTH - 18, 32, "dBm");


        self.display.draw_hline(0, 44, DISPLAY_WIDTH, true);


        self.display.draw_text(0, 48, "M:");
        let mode_str = chip_mode_str(status.chip_mode);
        self.display.draw_text(12, 48, mode_str);
        self.display.draw_text(48, 48, "E:");
        let err_str = format_hex16(status.device_errors);
        self.display.draw_text(60, 48, &err_str);
        self.display.draw_text(96, 48, "RE:");
        let re_str = format_u32(status.rx_errors);
        self.display.draw_text(114, 48, &re_str);


        self.display.draw_text(0, 56, "IRQ:");
        let irq_str = format_hex16(status.irq_status);
        self.display.draw_text(24, 56, &irq_str);
        self.display.draw_text(60, 56, "LAST:");
        let last_str = format_hex16(status.last_irq);
        self.display.draw_text(90, 56, &last_str);

        self.display.flush()
    }


    /// Branded full-screen splash shown when a protocol becomes active:
    /// protocol icon, name, and a context line (e.g. the radio tuning).
    pub fn show_protocol_splash(
        &mut self,
        screen: ProtocolScreen,
        subtitle: &str,
    ) -> Result<(), DisplayError> {
        self.display.clear();

        let icon_x = (DISPLAY_WIDTH - 24) / 2;
        self.display.draw_bitmap_24x24(icon_x, 3, screen.icon());

        self.display.draw_text_centered(33, screen.title());

        let subtitle = if subtitle.is_empty() { screen.tagline() } else { subtitle };
        self.display.draw_text_centered(45, subtitle);

        // Corner ticks instead of a full frame -- lighter look.
        for &(x, y) in &[(0usize, 0usize), (DISPLAY_WIDTH - 8, 0)] {
            self.display.draw_hline(x, y, 8, true);
        }
        for &(x, y) in &[(0usize, 63usize), (DISPLAY_WIDTH - 8, 63)] {
            self.display.draw_hline(x, y, 8, true);
        }
        self.display.draw_vline(0, 0, 8, true);
        self.display.draw_vline(DISPLAY_WIDTH - 1, 0, 8, true);
        self.display.draw_vline(0, 56, 8, true);
        self.display.draw_vline(DISPLAY_WIDTH - 1, 56, 8, true);

        self.display.flush()
    }


    pub fn show_error(&mut self, msg: &str) -> Result<(), DisplayError> {
        self.display.clear();

        self.display.draw_text_centered(20, "ERROR");
        self.display.draw_hline(20, 30, DISPLAY_WIDTH - 40, true);
        self.display.draw_text_centered(36, msg);

        self.display.flush()
    }


    pub fn show_message(&mut self, line1: &str, line2: &str) -> Result<(), DisplayError> {
        self.display.clear();

        self.display.draw_text_centered(24, line1);
        self.display.draw_text_centered(36, line2);

        self.display.flush()
    }


    pub fn power_off(&mut self) -> Result<(), DisplayError> {
        self.display.power_off()
    }


    pub fn power_on(&mut self) -> Result<(), DisplayError> {
        self.display.power_on()
    }


    pub fn display(&mut self) -> &mut Display<I2C> {
        &mut self.display
    }
}


fn format_battery(pct: u8) -> String<4> {
    let mut s = String::new();
    if pct >= 100 {
        let _ = s.push_str("100");
    } else if pct >= 10 {
        let _ = s.push((b'0' + pct / 10) as char);
        let _ = s.push((b'0' + pct % 10) as char);
    } else {
        let _ = s.push((b'0' + pct) as char);
    }
    let _ = s.push('%');
    s
}

fn format_hex32(val: u32) -> String<8> {
    const HEX: &[u8] = b"0123456789ABCDEF";
    let mut s = String::new();
    for i in (0..8).rev() {
        let nibble = ((val >> (i * 4)) & 0xF) as usize;
        let _ = s.push(HEX[nibble] as char);
    }
    s
}

fn format_hex16(val: u16) -> String<4> {
    const HEX: &[u8] = b"0123456789ABCDEF";
    let mut s = String::new();
    for i in (0..4).rev() {
        let nibble = ((val >> (i * 4)) & 0xF) as usize;
        let _ = s.push(HEX[nibble] as char);
    }
    s
}

fn format_u32(val: u32) -> String<10> {
    let mut s = String::new();
    if val == 0 {
        let _ = s.push('0');
        return s;
    }

    let mut v = val;
    let mut digits = [0u8; 10];
    let mut count = 0;

    while v > 0 {
        digits[count] = (v % 10) as u8;
        v /= 10;
        count += 1;
    }

    for i in (0..count).rev() {
        let _ = s.push((b'0' + digits[i]) as char);
    }
    s
}

fn format_i16(val: i16) -> String<6> {
    let mut s = String::new();
    if val < 0 {
        let _ = s.push('-');
        let abs = (-(val as i32)) as u32;
        let formatted = format_u32(abs);
        let _ = s.push_str(&formatted);
    } else {
        let formatted = format_u32(val as u32);
        let _ = s.push_str(&formatted);
    }
    s
}


/// kHz -> "906.875MHz".
fn format_freq_khz(khz: u32) -> String<12> {
    let mut s = String::new();
    let mhz = format_u32(khz / 1000);
    let _ = s.push_str(&mhz);
    let _ = s.push('.');
    let frac = khz % 1000;
    let _ = s.push((b'0' + (frac / 100) as u8) as char);
    let _ = s.push((b'0' + (frac / 10 % 10) as u8) as char);
    let _ = s.push((b'0' + (frac % 10) as u8) as char);
    let _ = s.push_str("MHz");
    s
}


fn chip_mode_str(mode: u8) -> &'static str {
    match mode {
        2 => "STBY_RC",
        3 => "STBY_X",
        4 => "FS",
        5 => "RX",
        6 => "TX",
        _ => "???",
    }
}


static MOON_PHASES: [[u8; 72]; 8] = [

    [
        0x00,0x00,0x00,0x00,0x00,0xE0,0xF0,0x38,0x1C,0x0C,0x06,0x06,
        0x06,0x06,0x0C,0x1C,0x38,0xF0,0xE0,0x00,0x00,0x00,0x00,0x00,
        0x00,0x00,0x00,0x1F,0x7F,0xE0,0x80,0x00,0x00,0x00,0x00,0x00,
        0x00,0x00,0x00,0x00,0x00,0x80,0xE0,0x7F,0x1F,0x00,0x00,0x00,
        0x00,0x00,0x00,0x00,0x00,0x07,0x0F,0x1C,0x38,0x30,0x60,0x60,
        0x60,0x60,0x30,0x38,0x1C,0x0F,0x07,0x00,0x00,0x00,0x00,0x00,
    ],

    [
        0x00,0x00,0x00,0x00,0x00,0xE0,0xF0,0x38,0x1C,0x0C,0x06,0x06,
        0x06,0x06,0x0C,0x1C,0x38,0xF0,0xE0,0x00,0x00,0x00,0x00,0x00,
        0x00,0x00,0x00,0x1F,0x7F,0xFF,0xFF,0xFE,0xFC,0xF8,0xF0,0xE0,
        0xC0,0x80,0x00,0x00,0x00,0x80,0xE0,0x7F,0x1F,0x00,0x00,0x00,
        0x00,0x00,0x00,0x00,0x00,0x07,0x0F,0x1C,0x38,0x31,0x63,0x63,
        0x63,0x63,0x31,0x38,0x1C,0x0F,0x07,0x00,0x00,0x00,0x00,0x00,
    ],

    [
        0x00,0x00,0x00,0x00,0x00,0xE0,0xF0,0x38,0x1C,0x0C,0x06,0x06,
        0xFE,0xFE,0xFC,0xFC,0xF8,0xF0,0xE0,0x00,0x00,0x00,0x00,0x00,
        0x00,0x00,0x00,0x1F,0x7F,0xFF,0xFF,0xFE,0xFC,0xF8,0xF0,0xE0,
        0xFF,0xFF,0xFF,0xFF,0xFF,0xFF,0xFF,0x7F,0x1F,0x00,0x00,0x00,
        0x00,0x00,0x00,0x00,0x00,0x07,0x0F,0x1C,0x38,0x30,0x60,0x60,
        0x7F,0x7F,0x3F,0x3F,0x1F,0x0F,0x07,0x00,0x00,0x00,0x00,0x00,
    ],

    [
        0x00,0x00,0x00,0x00,0x00,0xE0,0xF0,0xF8,0xFC,0xFC,0xFE,0xFE,
        0xFE,0xFE,0xFC,0xFC,0xF8,0xF0,0xE0,0x00,0x00,0x00,0x00,0x00,
        0x00,0x00,0x00,0x1F,0x7F,0xFF,0xFF,0xFF,0xFF,0xFF,0xFF,0xFF,
        0xFF,0xFF,0xFF,0xFF,0xFF,0xFF,0xFF,0x7F,0x1F,0x00,0x00,0x00,
        0x00,0x00,0x00,0x00,0x00,0x07,0x0F,0x1F,0x3F,0x3F,0x7F,0x7F,
        0x7F,0x7F,0x3F,0x3F,0x1F,0x0F,0x07,0x00,0x00,0x00,0x00,0x00,
    ],

    [
        0x00,0x00,0x00,0x00,0x00,0xE0,0xF0,0xF8,0xFC,0xFC,0xFE,0xFE,
        0xFE,0xFE,0xFC,0xFC,0xF8,0xF0,0xE0,0x00,0x00,0x00,0x00,0x00,
        0x00,0x00,0x00,0x1F,0x7F,0xFF,0xFF,0xFF,0xFF,0xFF,0xFF,0xFF,
        0xFF,0xFF,0xFF,0xFF,0xFF,0xFF,0xFF,0x7F,0x1F,0x00,0x00,0x00,
        0x00,0x00,0x00,0x00,0x00,0x07,0x0F,0x1F,0x3F,0x3F,0x7F,0x7F,
        0x7F,0x7F,0x3F,0x3F,0x1F,0x0F,0x07,0x00,0x00,0x00,0x00,0x00,
    ],

    [
        0x00,0x00,0x00,0x00,0x00,0xE0,0xF0,0xF8,0xFC,0xFC,0xFE,0xFE,
        0xFE,0xFE,0xFC,0xFC,0xF8,0xF0,0xE0,0x00,0x00,0x00,0x00,0x00,
        0x00,0x00,0x00,0x1F,0x7F,0xFF,0xFF,0xFF,0xFF,0xFF,0xFF,0xFF,
        0xFF,0xFF,0xFF,0xFF,0xFF,0xFF,0xFF,0x7F,0x1F,0x00,0x00,0x00,
        0x00,0x00,0x00,0x00,0x00,0x07,0x0F,0x1F,0x3F,0x3F,0x7F,0x7F,
        0x7F,0x7F,0x3F,0x3F,0x1F,0x0F,0x07,0x00,0x00,0x00,0x00,0x00,
    ],

    [
        0x00,0x00,0x00,0x00,0x00,0xE0,0xF0,0xF8,0xFC,0xFC,0xFE,0xFE,
        0x06,0x06,0x0C,0x1C,0x38,0xF0,0xE0,0x00,0x00,0x00,0x00,0x00,
        0x00,0x00,0x00,0x1F,0x7F,0xFF,0xFF,0xFF,0xFF,0xFF,0xFF,0xFF,
        0x00,0x00,0x00,0x00,0x00,0x80,0xE0,0x7F,0x1F,0x00,0x00,0x00,
        0x00,0x00,0x00,0x00,0x00,0x07,0x0F,0x1F,0x3F,0x3F,0x7F,0x7F,
        0x60,0x60,0x30,0x38,0x1C,0x0F,0x07,0x00,0x00,0x00,0x00,0x00,
    ],

    [
        0x00,0x00,0x00,0x00,0x00,0xE0,0xF0,0xF8,0xFC,0xFC,0xFE,0xFE,
        0x06,0x06,0x0C,0x1C,0x38,0xF0,0xE0,0x00,0x00,0x00,0x00,0x00,
        0x00,0x00,0x00,0x1F,0x7F,0xFF,0xFF,0x07,0x03,0x01,0x00,0x00,
        0x00,0x00,0x00,0x00,0x00,0x80,0xE0,0x7F,0x1F,0x00,0x00,0x00,
        0x00,0x00,0x00,0x00,0x00,0x07,0x0F,0x1F,0x3F,0x3F,0x7F,0x7F,
        0x60,0x60,0x30,0x38,0x1C,0x0F,0x07,0x00,0x00,0x00,0x00,0x00,
    ],
];


// 24x24 protocol icons, same layout as MOON_PHASES (bitmap[page*24 + col],
// LSB = top row of page). Generated from ASCII art (tools kept in scratchpad).

// M-shaped polyline of linked nodes.
static ICON_MESHTASTIC: [u8; 72] = [
    0x00,0x30,0x78,0x78,0xB0,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
    0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x30,0xF8,0x78,0x30,0x00,
    0x00,0x00,0x00,0x00,0x01,0x07,0x1C,0x70,0xC0,0x00,0x30,0x78,
    0xF8,0x78,0x30,0x00,0xC0,0x70,0x1C,0x07,0x01,0x00,0x00,0x00,
    0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x01,0x07,0x1C,0x38,
    0x3F,0x38,0x1C,0x07,0x01,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
];

// Hexagon shell with a filled core node.
static ICON_MESHCORE: [u8; 72] = [
    0x00,0x00,0x00,0x00,0x00,0x80,0xC0,0x60,0x30,0x18,0x0C,0x0C,
    0x0C,0x0C,0x18,0x30,0x60,0xC0,0x80,0x00,0x00,0x00,0x00,0x00,
    0x00,0x00,0x00,0xFE,0x03,0x01,0x00,0x00,0x00,0x30,0x78,0x78,
    0x78,0x78,0x30,0x00,0x00,0x00,0x01,0x03,0xFE,0x00,0x00,0x00,
    0x00,0x00,0x00,0x01,0x03,0x06,0x0C,0x18,0x30,0x60,0xC0,0xC0,
    0xC0,0xC0,0x60,0x30,0x18,0x0C,0x06,0x03,0x01,0x00,0x00,0x00,
];

// Reticle: circle + crosshairs + centre block (Reticulum).
static ICON_RNODE: [u8; 72] = [
    0x00,0x00,0x00,0xC0,0x20,0x10,0x08,0x0C,0x04,0x04,0x04,0x7F,
    0x7F,0x04,0x04,0x04,0x08,0x08,0x10,0x20,0xC0,0x00,0x00,0x00,
    0x18,0x3C,0xFF,0x24,0x00,0x00,0x00,0x00,0x00,0x18,0x18,0x18,
    0x18,0x18,0x18,0x00,0x00,0x00,0x00,0x00,0x24,0xFF,0x3C,0x18,
    0x00,0x00,0x00,0x03,0x04,0x08,0x10,0x30,0x20,0x20,0x20,0xFE,
    0xFE,0x20,0x20,0x20,0x10,0x10,0x08,0x04,0x03,0x00,0x00,0x00,
];

// Terminal box with a ">_" prompt.
static ICON_TERMINAL: [u8; 72] = [
    0x00,0xFC,0x04,0x04,0x24,0x64,0xC4,0x84,0x04,0x04,0x04,0x04,
    0x04,0x04,0x04,0x04,0x04,0x04,0x04,0x04,0x04,0x04,0xFC,0x00,
    0x00,0xFF,0x00,0x00,0x00,0x00,0x80,0xC1,0x63,0x36,0x1C,0x08,
    0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0xFF,0x00,
    0x00,0x3F,0x20,0x20,0x22,0x23,0x21,0x20,0x20,0x20,0x20,0x24,
    0x24,0x24,0x24,0x24,0x24,0x24,0x24,0x20,0x20,0x20,0x3F,0x00,
];



/// Boot animation: frames that show the name, and frames in all.
const NAME_FRAMES: usize = 10;
pub const BOOT_FRAMES: usize = NAME_FRAMES + 52;
const GROUND: i32 = 60;

impl<I2C, E> Display<I2C>
where
    I2C: embedded_hal::i2c::I2c<Error = E>,
{
    /// `set_pixel` for coordinates that may lie off the screen.
    fn put(&mut self, x: i32, y: i32, on: bool) {
        if x >= 0 && y >= 0 {
            self.set_pixel(x as usize, y as usize, on);
        }
    }

    fn dot(&mut self, x: i32, y: i32) {
        self.put(x, y, true);
    }

    fn disc(&mut self, cx: i32, cy: i32, r: i32, on: bool) {
        for y in -r..=r {
            for x in -r..=r {
                if x * x + y * y <= r * r + r / 2 {
                    self.put(cx + x, cy + y, on);
                }
            }
        }
    }

    fn draw_char_scaled(&mut self, x: i32, y: i32, c: char, scale: i32) {
        let idx = (c as usize).wrapping_sub(32) * 5;
        let Some(glyph) = FONT_5X7.get(idx..idx + 5) else { return };
        for (col, bits) in glyph.iter().enumerate() {
            for row in 0..7 {
                if bits >> row & 1 != 0 {
                    for i in 0..scale * scale {
                        self.dot(x + col as i32 * scale + i % scale, y + row * scale + i / scale);
                    }
                }
            }
        }
    }

    /// Stone courses, 44 high and 60 wide, standing on `base`.
    fn draw_pyramid(&mut self, cx: i32, base: i32) {
        for h in 0..44 {
            let half = (44 - h) * 30 / 44;
            let y = base - h;
            if y > GROUND {
                continue;
            }
            self.dot(cx - half, y);
            self.dot(cx + half, y);
            let course = h / 7;
            for x in -half..=half {
                if h % 7 == 0 || (x + 64 + course % 2 * 6) % 12 == 0 {
                    self.dot(cx + x, y);
                }
            }
        }
    }

    /// A curly little maltipoo, standing on the ground line with its body
    /// centred on `cx`. `step` moves the legs, `lift` (0-4) raises a hind
    /// leg, `wag` swings the tail.
    fn draw_dog(&mut self, cx: i32, face_left: bool, step: i32, lift: i32, wag: i32) {
        let s = if face_left { -1 } else { 1 };
        let y = GROUND - 13 - (step / 2 % 2);
        let at = |dx: i32| cx + dx * s;
        // Tail: a pom-pom held high.
        let sway = [0, 1, 2, 1][(wag % 4) as usize];
        self.disc(at(-11), y - 6, 1, true);
        self.disc(at(-13 + sway), y - 10, 3, true);
        // Legs, with fluffy feet.
        for (i, dx) in [8, 4, -5, -9].into_iter().enumerate() {
            if i == 3 && lift > 0 {
                for k in 0..11 {
                    self.disc(at(-8 - k), y + 3 - k * lift / 7, 1, true);
                }
                self.disc(at(-19), y + 2 - lift * 10 / 7, 2, true);
                continue;
            }
            let swing = if step > 0 { [-1, 0, 1, 0][((step + i as i32 * 2) % 4) as usize] } else { 0 };
            for h in 4..13 {
                let w = if h >= 11 { 2 } else { 1 };
                for x in -1..=w {
                    self.dot(at(dx + x + if h > 7 { swing } else { 0 }), y + h);
                }
            }
        }
        // Body: overlapping curls.
        for (dx, dy, r) in [(-7, 0, 5), (-2, -1, 5), (3, 0, 5), (7, -1, 5), (-4, 3, 4), (4, 3, 4)] {
            self.disc(at(dx), y + dy, r, true);
        }
        // Head, topknot and muzzle, set off from the body by a dark rim.
        self.disc(at(12), y - 10, 8, false);
        for (dx, dy, r) in [(12, -10, 6), (9, -15, 3), (13, -16, 3), (16, -14, 2), (18, -8, 3)] {
            self.disc(at(dx), y + dy, r, true);
        }
        // Floppy ear.
        self.disc(at(8), y - 8, 4, false);
        self.disc(at(7), y - 8, 3, true);
        self.disc(at(7), y - 5, 2, true);
        // Eye and nose.
        for (dx, dy) in [(14, -11), (15, -11), (14, -12), (15, -12), (19, -9), (20, -9), (20, -8), (17, -6), (18, -6)] {
            self.put(at(dx), y + dy, false);
        }
    }


    pub fn draw_bitmap_24x24(&mut self, x: usize, y: usize, bitmap: &[u8; 72]) {
        for col in 0..24 {
            for page in 0..3 {
                let byte = bitmap[page * 24 + col];
                for bit in 0..8 {
                    let px_y = y + page * 8 + bit;
                    let px_x = x + col;
                    if px_x < DISPLAY_WIDTH && px_y < DISPLAY_HEIGHT {
                        self.set_pixel(px_x, px_y, (byte >> bit) & 1 != 0);
                    }
                }
            }
        }
    }


    pub fn draw_bitmap_32x32(&mut self, x: usize, y: usize, bitmap: &[u8; 128]) {
        for col in 0..32 {
            for page in 0..4 {
                let byte = bitmap[page * 32 + col];
                for bit in 0..8 {
                    let px_y = y + page * 8 + bit;
                    let px_x = x + col;
                    if px_x < DISPLAY_WIDTH && px_y < DISPLAY_HEIGHT {
                        self.set_pixel(px_x, px_y, (byte >> bit) & 1 != 0);
                    }
                }
            }
        }
    }
}

impl<I2C, E> StatusDisplay<I2C>
where
    I2C: embedded_hal::i2c::I2c<Error = E>,
{


    /// Power-on sequence, about four seconds.
    pub fn boot_animation(&mut self, delay_fn: &mut dyn FnMut(u32)) -> Result<(), DisplayError> {
        for f in 0..BOOT_FRAMES {
            self.draw_boot_frame(f);
            self.display.flush()?;
            delay_fn(if f == NAME_FRAMES - 1 { 500 } else { 20 });
        }
        delay_fn(500);
        Ok(())
    }

    /// One frame: the name, then a maltipoo trots up to a pyramid, turns
    /// round, and lifts a leg.
    pub fn draw_boot_frame(&mut self, f: usize) {
        let d = &mut self.display;
        d.clear();
        if f < NAME_FRAMES {
            // The letters drop in one after another.
            for (i, c) in "IGIGI".chars().enumerate() {
                let drop = (f as i32 + 2 - i as i32).clamp(0, 4);
                if drop > 0 {
                    d.draw_char_scaled(6 + i as i32 * 24, 16 - (4 - drop) * 10, c, 4);
                }
            }
            if f + 2 >= NAME_FRAMES {
                d.draw_text_centered(52, "3 meshes, 1 board");
            }
            return;
        }
        let f = (f - NAME_FRAMES) as i32;
        // The name shrinks into the corner while the pyramid rises.
        d.draw_text(2, 2, "IGIGI");
        let rise = (6 - f).max(0) * 8;
        d.draw_pyramid(98, GROUND + rise);
        d.draw_hline(0, GROUND as usize, DISPLAY_WIDTH, true);
        for (x, y) in [(44usize, 6usize), (58, 14), (118, 7), (24, 17)] {
            d.set_pixel(x, y, (f + x as i32) % 7 != 0);
        }

        const ARRIVED: i32 = 20;
        const RELIEF: i32 = 24;
        const DONE: i32 = 44;
        if f < ARRIVED {
            let x = -20 + f * 3;
            d.draw_dog(x, false, f, 0, f);
        } else if f < RELIEF {
            // Turned round, leg going up.
            d.draw_dog(38, true, 0, f - ARRIVED + 1, 0);
        } else if f < DONE {
            d.draw_dog(38, true, 0, 4, 0);
            let t = f - RELIEF;
            // Stream: drops along an arc from the dog to the stones.
            for i in 0..=(t * 4).min(20) {
                if (i + 18 - t % 3) % 3 != 0 {
                    let y = 53 - i / 4 + i * i / 50;
                    d.dot(52 + i, y);
                    d.dot(52 + i, y + 1);
                }
            }
            let puddle = ((t - 4).max(0) / 2).min(8);
            for y in 0..2 {
                for x in -puddle..=puddle {
                    if puddle > 0 {
                        d.dot(66 + x, GROUND + 1 + y);
                    }
                }
            }
        } else {
            // All done: tail wagging.
            d.draw_dog(38, true, 0, (DONE + 2 - f).max(0), f);
            for y in 0..2 {
                for x in -8..=8 {
                    d.dot(66 + x, GROUND + 1 + y);
                }
            }
        }
    }


    pub fn show_init_progress(&mut self, step: &str, progress: u8) -> Result<(), DisplayError> {
        self.display.clear();


        self.display.draw_text_centered(8, "INITIALIZING");


        self.display.draw_text_centered(24, step);


        let bar_width = 100;
        let bar_x = (DISPLAY_WIDTH - bar_width) / 2;
        let bar_y = 40;
        let filled = (bar_width as u32 * progress as u32 / 100) as usize;

        self.display.draw_rect(bar_x, bar_y, bar_width, 8, true);
        self.display.fill_rect(bar_x + 1, bar_y + 1, filled.saturating_sub(2), 6, true);


        let pct_str = format_battery(progress);
        self.display.draw_text_centered(52, &pct_str);

        self.display.flush()
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_battery() {
        assert_eq!(&format_battery(0)[..], "0%");
        assert_eq!(&format_battery(5)[..], "5%");
        assert_eq!(&format_battery(50)[..], "50%");
        assert_eq!(&format_battery(100)[..], "100%");
    }

    #[test]
    fn test_format_hex32() {
        assert_eq!(&format_hex32(0)[..], "00000000");
        assert_eq!(&format_hex32(0xDEADBEEF)[..], "DEADBEEF");
        assert_eq!(&format_hex32(0x12345678)[..], "12345678");
    }

    #[test]
    fn test_format_u32() {
        assert_eq!(&format_u32(0)[..], "0");
        assert_eq!(&format_u32(123)[..], "123");
        assert_eq!(&format_u32(999999)[..], "999999");
    }

    #[test]
    fn test_format_i16() {
        assert_eq!(&format_i16(0)[..], "0");
        assert_eq!(&format_i16(100)[..], "100");
        assert_eq!(&format_i16(-50)[..], "-50");
        assert_eq!(&format_i16(-128)[..], "-128");
    }
}
