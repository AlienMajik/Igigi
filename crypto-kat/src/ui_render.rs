//! Renders the real OLED UI code on the host and writes each screen as a
//! PBM image, so layout can be checked without a board:
//!
//!     cd crypto-kat && UI_DUMP_DIR=/some/dir cargo test ui_render -- --nocapture

use crate::display::{Display, ProtocolScreen, DISPLAY_HEIGHT, DISPLAY_WIDTH};
use crate::ui::{ButtonEvent, Link, Mode, Ui, UiAction, UiData};
use heapless::String;

struct NullI2c;

impl embedded_hal::i2c::ErrorType for NullI2c {
    type Error = core::convert::Infallible;
}

impl embedded_hal::i2c::I2c for NullI2c {
    fn transaction(
        &mut self,
        _address: u8,
        _operations: &mut [embedded_hal::i2c::Operation<'_>],
    ) -> Result<(), Self::Error> {
        Ok(())
    }
}

fn dump(d: &Display<NullI2c>, name: &str) {
    let mut lit = 0usize;
    let mut pbm = format!("P1\n{} {}\n", DISPLAY_WIDTH, DISPLAY_HEIGHT);
    for y in 0..DISPLAY_HEIGHT {
        for x in 0..DISPLAY_WIDTH {
            let on = d.get_pixel(x, y);
            lit += on as usize;
            pbm.push(if on { '1' } else { '0' });
            pbm.push(' ');
        }
        pbm.push('\n');
    }
    // Every screen must draw something, and none may be a solid block.
    assert!(lit > 150, "{name}: nearly blank ({lit} px)");
    assert!(lit < 6000, "{name}: nearly solid ({lit} px)");
    if let Ok(dir) = std::env::var("UI_DUMP_DIR") {
        std::fs::write(format!("{dir}/{name}.pbm"), pbm).unwrap();
    }
}

fn lines(a: &str, b: &str, c: &str, d: &str) -> [String<21>; 4] {
    let mut l: [String<21>; 4] = Default::default();
    for (i, t) in [a, b, c, d].iter().enumerate() {
        let _ = l[i].push_str(t);
    }
    l
}

fn data(mode: Mode) -> UiData<'static> {
    let (freq_khz, sf, bw_hz, name, ml) = match mode {
        Mode::Meshtastic => (
            906_875, 11, 250_000, "LunarCore 5651",
            lines("Preset LongFast US", "Decoded 12", "Sent 3", "Relay on  n=4"),
        ),
        Mode::MeshCore => (
            910_525, 7, 62_500, "Lunar-67B8",
            lines("Contacts 14/160", "Channels 2  Queue 0", "Waiting msgs 3", "Repeat off  Dups 21"),
        ),
        Mode::Reticulum => (
            906_875, 11, 250_000, "RNode interface",
            lines("Host attached", "Radio online", "RX 40  TX 12", "RNode KISS interface"),
        ),
    };
    UiData {
        mode,
        link: if mode == Mode::Reticulum { Link::Usb } else { Link::Ble },
        node_name: name,
        node_id: 0xdb84_5651,
        ext_fb: None,
        battery_pct: 78,
        battery_mv: 3980,
        usb_power: mode == Mode::Reticulum,
        freq_khz,
        sf,
        bw_hz,
        cr: 5,
        tx_dbm: 22,
        rx_count: 128,
        tx_count: 17,
        rx_errors: 2,
        rssi: -97,
        snr_q4: 23,
        radio_ok: true,
        mesh_lines: ml,
        msg_from: "Alice",
        msg_text: "Anyone on the hill repeater tonight? Signal is great from here.",
        msg_count: 4,
        unread: 3,
        uptime_s: 93_784,
        heap_free_kb: 212,
        ble_clients: 1,
        version: "LunarCore v1.3.0",
    }
}

#[test]
fn ui_render_all_screens() {
    let mut d = Display::new(NullI2c);
    for mode in Mode::ALL {
        let tag = mode.title().to_lowercase();
        let mut ui = Ui::new();
        let mut now = 1000u32;
        ui.wake(now);
        // Walk every page with short presses.
        for page in 0..5 {
            ui.tick(4, now);
            ui.render(&mut d, &data(mode), now);
            dump(&d, &format!("{tag}-page{page}"));
            now += 500;
            assert_eq!(ui.on_button(ButtonEvent::Short, mode, now), UiAction::None);
        }
        // Long press opens the mode menu.
        now += 500;
        assert_eq!(ui.on_button(ButtonEvent::Long, mode, now), UiAction::None);
        assert!(ui.menu_open());
        ui.render(&mut d, &data(mode), now);
        dump(&d, &format!("{tag}-menu"));
        // Toast for a new message.
        let mut ui = Ui::new();
        ui.wake(now);
        ui.toast("Alice", "Anyone on the hill repeater tonight?", now);
        ui.render(&mut d, &data(mode), now);
        dump(&d, &format!("{tag}-toast"));
    }
}

#[test]
fn ui_menu_selects_each_mode() {
    // Long press opens the menu; short presses move; long press selects.
    for (steps, want) in [
        (0usize, Mode::Meshtastic),
        (1, Mode::MeshCore),
        (2, Mode::Reticulum),
    ] {
        let mut ui = Ui::new();
        let mut now = 1000u32;
        ui.wake(now);
        // Start from a mode other than the target so a switch is reported.
        let current = if want == Mode::Meshtastic { Mode::MeshCore } else { Mode::Meshtastic };
        ui.on_button(ButtonEvent::Long, current, now);
        // The menu opens on the current mode; walk to the wanted entry.
        let mut guard = 0;
        loop {
            now += 300;
            match ui.on_button(ButtonEvent::Long, current, now) {
                UiAction::SwitchMode(m) if m == want => break,
                _ => {}
            }
            // Not the one: reopen and advance one further.
            guard += 1;
            assert!(guard < 8, "could not reach {:?} (steps {})", want, steps);
            if !ui.menu_open() {
                ui.on_button(ButtonEvent::Long, current, now);
            }
            for _ in 0..guard {
                now += 300;
                ui.on_button(ButtonEvent::Short, current, now);
            }
        }
    }
}

#[test]
fn ui_sleeps_and_wakes() {
    let mut ui = Ui::new();
    ui.wake(0);
    assert!(ui.is_awake());
    ui.tick(0, 6 * 60 * 1000);
    assert!(!ui.is_awake());
    // First press only wakes the screen.
    assert_eq!(ui.on_button(ButtonEvent::Short, Mode::MeshCore, 6 * 60 * 1000 + 10), UiAction::None);
    assert!(ui.is_awake());
    let _ = ProtocolScreen::MeshCore;
}
