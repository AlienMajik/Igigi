//! On-device user interface for the Heltec V4's 128x64 OLED and its single
//! PRG button.
//!
//! * Short press: next page (Home, Radio, Mesh, Message, System).
//! * Long press: open the mode switcher; short press moves the cursor,
//!   long press confirms, and it closes by itself when left alone.
//! * The screen sleeps after a few idle minutes and wakes on a press, an
//!   incoming message or a mode change.

use crate::display::{Display, ProtocolScreen, DISPLAY_HEIGHT, DISPLAY_WIDTH};
use core::fmt::Write;
use heapless::String;

/// The radio personality the board is currently running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Meshtastic,
    MeshCore,
    Reticulum,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Meshtastic, Mode::MeshCore, Mode::Reticulum];

    pub fn title(&self) -> &'static str {
        match self {
            Mode::Meshtastic => "MESHTASTIC",
            Mode::MeshCore => "MESHCORE",
            Mode::Reticulum => "RETICULUM",
        }
    }

    pub fn screen(&self) -> ProtocolScreen {
        match self {
            Mode::Meshtastic => ProtocolScreen::Meshtastic,
            Mode::MeshCore => ProtocolScreen::MeshCore,
            Mode::Reticulum => ProtocolScreen::RNode,
        }
    }

    pub fn to_u8(self) -> u8 {
        match self {
            Mode::Meshtastic => 1,
            Mode::MeshCore => 2,
            Mode::Reticulum => 3,
        }
    }

    pub fn from_u8(v: u8) -> Option<Mode> {
        match v {
            1 => Some(Mode::Meshtastic),
            2 => Some(Mode::MeshCore),
            3 => Some(Mode::Reticulum),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonEvent {
    Short,
    Long,
}

/// Debounced single-button reader. Long press fires while still held.
pub struct Button {
    pressed: bool,
    since: u32,
    long_fired: bool,
    last_raw: bool,
    raw_since: u32,
}

const DEBOUNCE_MS: u32 = 25;
const LONG_PRESS_MS: u32 = 700;

impl Button {
    pub const fn new() -> Self {
        Self { pressed: false, since: 0, long_fired: false, last_raw: false, raw_since: 0 }
    }

    /// `down` is the raw (already polarity-corrected) button level.
    pub fn poll(&mut self, down: bool, now: u32) -> Option<ButtonEvent> {
        if down != self.last_raw {
            self.last_raw = down;
            self.raw_since = now;
        }
        if now.wrapping_sub(self.raw_since) < DEBOUNCE_MS {
            return None;
        }
        if down && !self.pressed {
            self.pressed = true;
            self.since = now;
            self.long_fired = false;
        } else if down && self.pressed {
            if !self.long_fired && now.wrapping_sub(self.since) >= LONG_PRESS_MS {
                self.long_fired = true;
                return Some(ButtonEvent::Long);
            }
        } else if !down && self.pressed {
            self.pressed = false;
            if !self.long_fired {
                return Some(ButtonEvent::Short);
            }
        }
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Radio,
    Mesh,
    Message,
    System,
}

const PAGES: [Page; 5] = [Page::Home, Page::Radio, Page::Mesh, Page::Message, Page::System];

/// How the app is attached right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    None,
    Usb,
    Ble,
}

/// Everything the screens show, gathered by the main loop.
pub struct UiData<'a> {
    pub mode: Mode,
    pub link: Link,
    pub node_name: &'a str,
    pub node_id: u32,
    /// 64x64 picture a Reticulum host drew (8 bytes per row, MSB first).
    pub ext_fb: Option<&'a [u8; 512]>,
    pub battery_pct: u8,
    pub battery_mv: u32,
    pub usb_power: bool,
    pub freq_khz: u32,
    pub sf: u8,
    pub bw_hz: u32,
    pub cr: u8,
    pub tx_dbm: i8,
    pub rx_count: u32,
    pub tx_count: u32,
    pub rx_errors: u32,
    pub rssi: i16,
    pub snr_q4: i8,
    pub radio_ok: bool,
    /// Three mode-specific "label value" facts for the Mesh page.
    pub mesh_lines: [String<21>; 4],
    pub msg_from: &'a str,
    pub msg_text: &'a str,
    pub msg_count: u32,
    pub unread: u32,
    pub uptime_s: u32,
    pub heap_free_kb: u32,
    pub ble_clients: u16,
    pub version: &'a str,
}

/// What the main loop should do after a button event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiAction {
    None,
    SwitchMode(Mode),
    /// Send an advert / announce / node-info for the current mode.
    Announce,
    /// Show a Bluetooth pairing PIN (Reticulum mode).
    PairBluetooth,
}

const MENU_TIMEOUT_MS: u32 = 8_000;
const SCREEN_SLEEP_MS: u32 = 300_000;
const TOAST_MS: u32 = 5_000;

pub struct Ui {
    page: usize,
    menu: Option<usize>,
    menu_since: u32,
    last_input: u32,
    awake: bool,
    toast_until: u32,
    toast_title: String<21>,
    toast_text: String<64>,
    seen_msg_count: u32,
    pub dirty: bool,
}

const MENU_ITEMS: usize = 6;

impl Ui {
    pub fn new() -> Self {
        Self {
            page: 0,
            menu: None,
            menu_since: 0,
            last_input: 0,
            awake: true,
            toast_until: 0,
            toast_title: String::new(),
            toast_text: String::new(),
            seen_msg_count: 0,
            dirty: true,
        }
    }

    pub fn page(&self) -> Page {
        PAGES[self.page]
    }

    pub fn is_awake(&self) -> bool {
        self.awake
    }

    pub fn menu_open(&self) -> bool {
        self.menu.is_some()
    }

    /// Wake the screen (mode change, incoming message...).
    pub fn wake(&mut self, now: u32) {
        self.last_input = now;
        self.awake = true;
        self.dirty = true;
    }

    /// Show a short pop-up over whatever page is open.
    pub fn toast(&mut self, title: &str, text: &str, now: u32) {
        self.toast_title.clear();
        self.toast_text.clear();
        for c in title.chars().take(21) {
            let _ = self.toast_title.push(printable(c));
        }
        for c in text.chars().take(63) {
            let _ = self.toast_text.push(printable(c));
        }
        self.toast_until = now.wrapping_add(TOAST_MS);
        self.wake(now);
    }

    /// A pop-up that stays for `ms` (a pairing PIN needs longer than a
    /// status note). Any button press dismisses it.
    pub fn toast_for(&mut self, title: &str, text: &str, now: u32, ms: u32) {
        self.toast(title, text, now);
        self.toast_until = now.wrapping_add(ms);
    }

    pub fn on_button(&mut self, ev: ButtonEvent, current: Mode, now: u32) -> UiAction {
        self.dirty = true;
        if !self.awake {
            // The first press only wakes the screen.
            self.wake(now);
            return UiAction::None;
        }
        self.last_input = now;
        if (now.wrapping_sub(self.toast_until) as i32) < 0 {
            self.toast_until = now;
            return UiAction::None;
        }
        match (self.menu, ev) {
            (None, ButtonEvent::Short) => {
                self.page = (self.page + 1) % PAGES.len();
                UiAction::None
            }
            (None, ButtonEvent::Long) => {
                let cur = Mode::ALL.iter().position(|m| *m == current).unwrap_or(0);
                self.menu = Some(cur);
                self.menu_since = now;
                UiAction::None
            }
            (Some(i), ButtonEvent::Short) => {
                self.menu = Some((i + 1) % MENU_ITEMS);
                self.menu_since = now;
                UiAction::None
            }
            (Some(i), ButtonEvent::Long) => {
                self.menu = None;
                match i {
                    0..=2 => {
                        self.page = 0;
                        if Mode::ALL[i] != current {
                            UiAction::SwitchMode(Mode::ALL[i])
                        } else {
                            UiAction::None
                        }
                    }
                    3 => UiAction::Announce,
                    4 => UiAction::PairBluetooth,
                    _ => UiAction::None,
                }
            }
        }
    }

    /// Housekeeping; returns true when the screen needs redrawing.
    pub fn tick(&mut self, msg_count: u32, now: u32) -> bool {
        if self.menu.is_some() && now.wrapping_sub(self.menu_since) > MENU_TIMEOUT_MS {
            self.menu = None;
            self.dirty = true;
        }
        if msg_count != self.seen_msg_count {
            self.seen_msg_count = msg_count;
            self.dirty = true;
        }
        if self.awake && now.wrapping_sub(self.last_input) > SCREEN_SLEEP_MS {
            self.awake = false;
            self.dirty = true;
        }
        core::mem::replace(&mut self.dirty, false)
    }

    pub fn render<I2C, E>(&mut self, d: &mut Display<I2C>, data: &UiData, now: u32)
    where
        I2C: embedded_hal::i2c::I2c<Error = E>,
    {
        if !self.awake {
            if d.is_on() {
                let _ = d.power_off();
            }
            return;
        }
        if !d.is_on() {
            let _ = d.power_on();
        }
        d.clear();
        if let Some(sel) = self.menu {
            self.draw_menu(d, data, sel);
        } else if let (Some(fb), Page::Home) = (data.ext_fb, self.page()) {
            // The host owns the first page while its picture is switched on.
            for y in 0..64usize {
                for x in 0..64usize {
                    if fb[y * 8 + x / 8] & (0x80 >> (x % 8)) != 0 {
                        d.set_pixel(32 + x, y, true);
                    }
                }
            }
        } else {
            self.draw_banner(d, data);
            match self.page() {
                Page::Home => self.draw_home(d, data, now),
                Page::Radio => self.draw_radio(d, data),
                Page::Mesh => self.draw_mesh(d, data),
                Page::Message => self.draw_message(d, data),
                Page::System => self.draw_system(d, data),
            }
            self.draw_page_dots(d);
        }
        if (now.wrapping_sub(self.toast_until) as i32) < 0 {
            self.draw_toast(d);
        }
        let _ = d.flush();
    }

    fn draw_banner<I2C, E>(&self, d: &mut Display<I2C>, data: &UiData)
    where
        I2C: embedded_hal::i2c::I2c<Error = E>,
    {
        d.fill_rect(0, 0, DISPLAY_WIDTH, 9, true);
        d.draw_text_inverted(2, 1, data.mode.title());

        // Right side: link tag + battery glyph.
        let tag = match data.link {
            Link::Usb => "USB",
            Link::Ble => "BLE",
            Link::None => "",
        };
        let batt_x = DISPLAY_WIDTH - 16;
        if !tag.is_empty() {
            d.draw_text_inverted(batt_x - 4 - tag.len() * 6, 1, tag);
        }
        if data.unread > 0 {
            // Envelope marker for waiting messages.
            let x = batt_x - 4 - tag.len() * 6 - 10;
            d.fill_rect(x, 2, 7, 5, false);
            d.set_pixel(x + 1, 3, true);
            d.set_pixel(x + 2, 4, true);
            d.set_pixel(x + 3, 5, true);
            d.set_pixel(x + 4, 4, true);
            d.set_pixel(x + 5, 3, true);
        }
        // Battery outline (dark on the lit banner) with a fill level.
        d.fill_rect(batt_x, 2, 12, 5, false);
        d.fill_rect(batt_x + 12, 3, 1, 3, false);
        d.fill_rect(batt_x + 1, 3, 10, 3, true);
        if data.usb_power {
            // On external power: lightning tick instead of a level.
            d.set_pixel(batt_x + 6, 3, false);
            d.set_pixel(batt_x + 5, 4, false);
            d.set_pixel(batt_x + 6, 4, false);
            d.set_pixel(batt_x + 5, 5, false);
        } else {
            let fill = (data.battery_pct.min(100) as usize * 10 + 50) / 100;
            d.fill_rect(batt_x + 1, 3, fill, 3, false);
        }
    }

    fn draw_page_dots<I2C, E>(&self, d: &mut Display<I2C>)
    where
        I2C: embedded_hal::i2c::I2c<Error = E>,
    {
        let n = PAGES.len();
        let x0 = DISPLAY_WIDTH - n * 5 - 1;
        for i in 0..n {
            let x = x0 + i * 5;
            if i == self.page {
                d.fill_rect(x, 60, 3, 3, true);
            } else {
                d.set_pixel(x + 1, 61, true);
            }
        }
    }

    fn draw_home<I2C, E>(&self, d: &mut Display<I2C>, data: &UiData, now: u32)
    where
        I2C: embedded_hal::i2c::I2c<Error = E>,
    {
        d.draw_bitmap_24x24(1, 12, data.mode.screen().icon());

        let mut name: String<16> = String::new();
        for c in data.node_name.chars().take(16) {
            let _ = name.push(printable(c));
        }
        d.draw_text(30, 12, &name);

        let mut line: String<21> = String::new();
        match data.link {
            Link::None => {
                // Animated "waiting for an app" hint.
                let dots = ((now / 600) % 4) as usize;
                let _ = line.push_str("Open an app");
                for _ in 0..dots {
                    let _ = line.push('.');
                }
            }
            Link::Usb => {
                let _ = line.push_str("App on USB");
            }
            Link::Ble => {
                let _ = line.push_str("App on Bluetooth");
            }
        }
        d.draw_text(30, 22, &line);

        line.clear();
        let _ = write!(line, "{}.{:03} SF{}", data.freq_khz / 1000, data.freq_khz % 1000, data.sf);
        d.draw_text(30, 32, &line);

        d.draw_hline(0, 42, DISPLAY_WIDTH, true);

        line.clear();
        let _ = write!(line, "RX {}", data.rx_count);
        d.draw_text(0, 46, &line);
        line.clear();
        let _ = write!(line, "TX {}", data.tx_count);
        d.draw_text(54, 46, &line);

        // Signal bars from the last packet's RSSI.
        let bars = if data.rx_count == 0 {
            0
        } else {
            match data.rssi {
                r if r >= -70 => 5,
                r if r >= -85 => 4,
                r if r >= -100 => 3,
                r if r >= -112 => 2,
                _ => 1,
            }
        };
        for i in 0..5usize {
            let h = 2 + i * 2;
            let x = 104 + i * 5;
            if i < bars {
                d.fill_rect(x, 54 - h, 3, h, true);
            } else {
                d.draw_hline(x, 53, 3, true);
            }
        }

        line.clear();
        if data.unread > 0 {
            let _ = write!(line, "{} new message{}", data.unread, if data.unread == 1 { "" } else { "s" });
        } else if !data.radio_ok {
            let _ = line.push_str("RADIO FAULT");
        } else {
            let _ = line.push_str("Hold: switch mode");
        }
        d.draw_text(0, 56, &line);
    }

    fn draw_radio<I2C, E>(&self, d: &mut Display<I2C>, data: &UiData)
    where
        I2C: embedded_hal::i2c::I2c<Error = E>,
    {
        let mut line: String<21> = String::new();
        let _ = write!(line, "Freq {}.{:03} MHz", data.freq_khz / 1000, data.freq_khz % 1000);
        d.draw_text(0, 12, &line);

        line.clear();
        let bw_k = data.bw_hz / 1000;
        let bw_frac = (data.bw_hz % 1000) / 100;
        if bw_frac != 0 {
            let _ = write!(line, "SF{} BW{}.{} CR4/{}", data.sf, bw_k, bw_frac, data.cr);
        } else {
            let _ = write!(line, "SF{} BW{} CR4/{}", data.sf, bw_k, data.cr);
        }
        d.draw_text(0, 22, &line);

        line.clear();
        let _ = write!(line, "Power {} dBm", data.tx_dbm);
        d.draw_text(0, 32, &line);

        line.clear();
        if data.rx_count > 0 {
            let snr = data.snr_q4 as i32;
            let sign = if snr < 0 { "-" } else { "" };
            let _ = write!(
                line,
                "Last {}dBm {}{}.{}dB",
                data.rssi,
                sign,
                snr.abs() / 4,
                (snr.abs() % 4) * 25 / 10
            );
        } else {
            let _ = line.push_str("Nothing heard yet");
        }
        d.draw_text(0, 42, &line);

        line.clear();
        let _ = write!(line, "Errors {}", data.rx_errors);
        if !data.radio_ok {
            line.clear();
            let _ = line.push_str("RADIO FAULT");
        }
        d.draw_text(0, 52, &line);
    }

    fn draw_mesh<I2C, E>(&self, d: &mut Display<I2C>, data: &UiData)
    where
        I2C: embedded_hal::i2c::I2c<Error = E>,
    {
        for (i, l) in data.mesh_lines.iter().enumerate() {
            d.draw_text(0, 12 + i * 10, l);
        }
    }

    fn draw_message<I2C, E>(&self, d: &mut Display<I2C>, data: &UiData)
    where
        I2C: embedded_hal::i2c::I2c<Error = E>,
    {
        if data.msg_count == 0 {
            d.draw_text_centered(26, "No messages yet");
            d.draw_text_centered(38, "They show up here");
            return;
        }
        let mut from: String<21> = String::new();
        for c in data.msg_from.chars().take(21) {
            let _ = from.push(printable(c));
        }
        d.draw_text(0, 12, &from);
        d.draw_hline(0, 21, (from.len() * 6).min(DISPLAY_WIDTH), true);
        draw_wrapped(d, 0, 24, 4, data.msg_text);
    }

    fn draw_system<I2C, E>(&self, d: &mut Display<I2C>, data: &UiData)
    where
        I2C: embedded_hal::i2c::I2c<Error = E>,
    {
        let mut line: String<21> = String::new();
        let _ = write!(line, "{}", data.version);
        d.draw_text(0, 12, &line);

        line.clear();
        let _ = write!(line, "ID {:08X}", data.node_id);
        d.draw_text(0, 22, &line);

        line.clear();
        let (h, m) = (data.uptime_s / 3600, (data.uptime_s / 60) % 60);
        let _ = write!(line, "Up {}h{:02}m BLE {}", h, m, data.ble_clients);
        d.draw_text(0, 32, &line);

        line.clear();
        if data.usb_power {
            let _ = write!(line, "Power USB");
        } else {
            let _ = write!(line, "Batt {}% {}.{:02}V", data.battery_pct, data.battery_mv / 1000, (data.battery_mv % 1000) / 10);
        }
        d.draw_text(0, 42, &line);

        line.clear();
        let _ = write!(line, "Heap {}k", data.heap_free_kb);
        d.draw_text(0, 52, &line);
    }

    fn draw_menu<I2C, E>(&self, d: &mut Display<I2C>, data: &UiData, sel: usize)
    where
        I2C: embedded_hal::i2c::I2c<Error = E>,
    {
        d.fill_rect(0, 0, DISPLAY_WIDTH, 9, true);
        d.draw_text_inverted(2, 1, "SELECT MODE");
        let labels = ["Meshtastic", "MeshCore", "Reticulum", "Send advert", "Pair Bluetooth", "Back"];
        for (i, label) in labels.iter().enumerate() {
            let y = 10 + i * 9;
            let current = i < 3 && Mode::ALL[i] == data.mode;
            if i == sel {
                d.fill_rect(0, y - 1, DISPLAY_WIDTH, 9, true);
                d.draw_text_inverted(4, y, label);
                if current {
                    d.draw_text_inverted(DISPLAY_WIDTH - 8, y, "*");
                }
            } else {
                d.draw_text(4, y, label);
                if current {
                    d.draw_text(DISPLAY_WIDTH - 8, y, "*");
                }
            }
        }
        d.draw_text(0, 0, "");
        let _ = DISPLAY_HEIGHT;
    }

    fn draw_toast<I2C, E>(&self, d: &mut Display<I2C>)
    where
        I2C: embedded_hal::i2c::I2c<Error = E>,
    {
        // The pop-up owns everything below the header bar.
        d.fill_rect(0, 11, DISPLAY_WIDTH, DISPLAY_HEIGHT - 11, false);
        d.draw_rect(2, 13, DISPLAY_WIDTH - 4, 49, true);
        d.fill_rect(2, 13, DISPLAY_WIDTH - 4, 11, true);
        d.draw_text_inverted(6, 15, &self.toast_title);
        draw_wrapped_width(d, 6, 27, 3, 19, &self.toast_text);
    }
}

fn printable(c: char) -> char {
    if c == '\n' || c == '\r' || c == '\t' {
        ' '
    } else {
        c
    }
}

fn draw_wrapped<I2C, E>(d: &mut Display<I2C>, x: usize, y: usize, max_lines: usize, text: &str)
where
    I2C: embedded_hal::i2c::I2c<Error = E>,
{
    draw_wrapped_width(d, x, y, max_lines, 21, text)
}

/// Word-wrapped text; the last line ends in ".." when the text is cut.
fn draw_wrapped_width<I2C, E>(
    d: &mut Display<I2C>,
    x: usize,
    y: usize,
    max_lines: usize,
    width: usize,
    text: &str,
) where
    I2C: embedded_hal::i2c::I2c<Error = E>,
{
    let mut line: String<24> = String::new();
    let mut row = 0;
    let mut words = text.split(|c: char| c == ' ' || c == '\n' || c == '\r').peekable();
    while let Some(word) = words.next() {
        let wlen = word.chars().count();
        let need = if line.is_empty() { wlen } else { line.chars().count() + 1 + wlen };
        if need > width && !line.is_empty() {
            if row + 1 >= max_lines {
                // Out of rows with text left over.
                while line.chars().count() > width - 2 {
                    line.pop();
                }
                let _ = line.push_str("..");
                d.draw_text(x, y + row * 10, &line);
                return;
            }
            d.draw_text(x, y + row * 10, &line);
            row += 1;
            line.clear();
        }
        if !line.is_empty() {
            let _ = line.push(' ');
        }
        // Very long words are hard-split.
        for c in word.chars() {
            if line.chars().count() >= width {
                if row + 1 >= max_lines {
                    while line.chars().count() > width - 2 {
                        line.pop();
                    }
                    let _ = line.push_str("..");
                    d.draw_text(x, y + row * 10, &line);
                    return;
                }
                d.draw_text(x, y + row * 10, &line);
                row += 1;
                line.clear();
            }
            let _ = line.push(printable(c));
        }
    }
    if !line.is_empty() && row < max_lines {
        d.draw_text(x, y + row * 10, &line);
    }
}
