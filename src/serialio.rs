//! Unified byte-stream I/O for Igigi.
//!
//! The Heltec V4 exposes its USB-C port through the ESP32-S3's native
//! USB-Serial-JTAG peripheral (there is no CP2102 bridge like the V3), so app
//! traffic over USB arrives via that peripheral, not UART0. UART0 (GPIO43/44)
//! remains available on the header. BLE NUS is a third byte stream; its TX
//! side is buffered here and drained by the main loop into GATT notifications.
//!
//! USB access is done directly through the USB-Serial-JTAG EP1 registers
//! (polled, no driver). Log output uses ESP-IDF's secondary console on the
//! same port — the proven-working path on this board — and is globally muted
//! while an app is using USB as a protocol channel so log text can never
//! corrupt protocol framing.

use core::cell::{Cell, RefCell};
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use esp_idf_hal::uart::UartDriver;
use heapless::Vec;

pub const BLE_TX_BUFFER: usize = 4096;

/// After an app sends bytes over USB, keep logs muted this long past the last
/// received byte. Matches the serial protocol idle reset.
const USB_LOG_MUTE_MS: u32 = 30_000;

static LAST_USB_RX_MS: AtomicU32 = AtomicU32::new(0);
static LOGS_MUTED: AtomicBool = AtomicBool::new(false);
/// An app session is live on the USB port: logs stay muted however quiet the
/// app is (a silent listener must not get console text in its data stream).
static SESSION_HELD: AtomicBool = AtomicBool::new(false);

pub fn hold_mute(held: bool) {
    SESSION_HELD.store(held, Ordering::SeqCst);
}

// ESP32-S3 USB-Serial-JTAG EP1 data/status registers (TRM chapter 30).
const USJ_EP1_REG: *mut u32 = esp_idf_sys::DR_REG_USB_SERIAL_JTAG_BASE as *mut u32;
const USJ_EP1_CONF_REG: *mut u32 = (esp_idf_sys::DR_REG_USB_SERIAL_JTAG_BASE + 4) as *mut u32;
const USJ_WR_DONE: u32 = 1 << 0;
const USJ_IN_EP_DATA_FREE: u32 = 1 << 1;
const USJ_OUT_EP_DATA_AVAIL: u32 = 1 << 2;

fn now_ms() -> u32 {
    #[cfg(target_arch = "xtensa")]
    unsafe {
        esp_idf_sys::xTaskGetTickCount() as u32
    }
    #[cfg(not(target_arch = "xtensa"))]
    0
}

/// Silence all log output (Rust and C side). Called as soon as an app sends
/// protocol bytes over USB so logs on the shared secondary console can't
/// corrupt frames.
pub fn mute_logs() {
    if !LOGS_MUTED.swap(true, Ordering::SeqCst) {
        log::set_max_level(log::LevelFilter::Off);
        #[cfg(target_arch = "xtensa")]
        unsafe {
            esp_idf_sys::esp_log_level_set(
                b"*\0".as_ptr() as *const core::ffi::c_char,
                esp_idf_sys::esp_log_level_t_ESP_LOG_NONE,
            );
        }
    }
}

/// NimBLE reports every change of the advertisement, which is twice in three
/// seconds.
pub fn quiet_nimble() {
    #[cfg(target_arch = "xtensa")]
    unsafe {
        esp_idf_sys::esp_log_level_set(c"NimBLE".as_ptr(), esp_idf_sys::esp_log_level_t_ESP_LOG_WARN);
    }
}

pub fn unmute_logs() {
    if LOGS_MUTED.swap(false, Ordering::SeqCst) {
        log::set_max_level(log::LevelFilter::Info);
        #[cfg(target_arch = "xtensa")]
        unsafe {
            esp_idf_sys::esp_log_level_set(
                b"*\0".as_ptr() as *const core::ffi::c_char,
                esp_idf_sys::esp_log_level_t_ESP_LOG_INFO,
            );
            quiet_nimble();
        }
    }
}

/// Unmute once USB has been idle long enough for the protocol to have reset.
pub fn maybe_unmute(now: u32) {
    if LOGS_MUTED.load(Ordering::SeqCst) {
        if SESSION_HELD.load(Ordering::SeqCst) {
            return;
        }
        let last = LAST_USB_RX_MS.load(Ordering::Relaxed);
        // Signed: `last` may be a few ms ahead of `now` when bytes arrived in
        // the same main-loop iteration; unsigned underflow would unmute (and
        // corrupt an active protocol stream with log bytes).
        if last == 0 || (now.wrapping_sub(last) as i32) > USB_LOG_MUTE_MS as i32 {
            unmute_logs();
        }
    }
}

/// Read available bytes from the USB-C port (EP1 RX FIFO), non-blocking.
pub fn usb_read(buf: &mut [u8]) -> usize {
    #[cfg(target_arch = "xtensa")]
    {
        let mut n = 0;
        unsafe {
            while n < buf.len()
                && (core::ptr::read_volatile(USJ_EP1_CONF_REG) & USJ_OUT_EP_DATA_AVAIL) != 0
            {
                buf[n] = (core::ptr::read_volatile(USJ_EP1_REG) & 0xFF) as u8;
                n += 1;
            }
        }
        if n > 0 {
            LAST_USB_RX_MS.store(now_ms(), Ordering::Relaxed);
        }
        n
    }
    #[cfg(not(target_arch = "xtensa"))]
    {
        let _ = buf;
        0
    }
}

/// Set when the host stopped taking data; cleared when it takes some again.
static USB_HOST_STALLED: AtomicBool = AtomicBool::new(false);

/// Write bytes to the USB-C port (EP1 TX FIFO), polled.
///
/// A host that has gone away must never stall the main loop, and one that
/// has just spoken must not lose the answer:
/// - If the host sent something within the last 1.5 s it is alive and
///   reading, so a full FIFO (often stale output from before it attached)
///   is waited out, up to 250 ms.
/// - Otherwise a full FIFO gets one short wait; after that the host counts
///   as stalled and whole writes are dropped at once until it drains.
pub fn usb_write(data: &[u8]) -> usize {
    #[cfg(target_arch = "xtensa")]
    {
        let free = || unsafe { (core::ptr::read_volatile(USJ_EP1_CONF_REG) & USJ_IN_EP_DATA_FREE) != 0 };
        let kick = || unsafe { core::ptr::write_volatile(USJ_EP1_CONF_REG, USJ_WR_DONE) };
        let last_rx = LAST_USB_RX_MS.load(Ordering::Relaxed);
        let host_talking = last_rx != 0 && now_ms().wrapping_sub(last_rx) < 1_500;
        if !free() {
            if USB_HOST_STALLED.load(Ordering::Relaxed) && !host_talking {
                return 0;
            }
            kick();
        }
        let start = now_ms();
        let mut written = 0;
        for &b in data {
            let mut spins = 0u32;
            while !free() {
                spins += 1;
                let give_up = if host_talking {
                    now_ms().wrapping_sub(start) > 250
                } else {
                    spins > 50_000
                };
                if give_up {
                    kick();
                    USB_HOST_STALLED.store(true, Ordering::Relaxed);
                    return written;
                }
            }
            unsafe { core::ptr::write_volatile(USJ_EP1_REG, b as u32) };
            written += 1;
        }
        // Signal the peripheral to send the (possibly partial) packet.
        kick();
        USB_HOST_STALLED.store(false, Ordering::Relaxed);
        written
    }
    #[cfg(not(target_arch = "xtensa"))]
    {
        let _ = data;
        0
    }
}

// Interrupt status registers: bit 3 = "serial IN endpoint is empty", set
// each time the host takes what was queued for it (TRM chapter 30).
const USJ_INT_RAW_REG: *mut u32 = (esp_idf_sys::DR_REG_USB_SERIAL_JTAG_BASE + 0x08) as *mut u32;
const USJ_INT_CLR_REG: *mut u32 = (esp_idf_sys::DR_REG_USB_SERIAL_JTAG_BASE + 0x14) as *mut u32;
const USJ_SERIAL_IN_EMPTY: u32 = 1 << 3;

/// Write a small, complete frame and report whether the host actually took
/// it. A program that has the port open takes data within a millisecond;
/// if nothing happens in 40 ms nobody is reading, and a long frame written
/// now would be cut off part-way and corrupt the next session's stream.
pub fn usb_write_probe(data: &[u8]) -> bool {
    #[cfg(target_arch = "xtensa")]
    unsafe {
        core::ptr::write_volatile(USJ_INT_CLR_REG, USJ_SERIAL_IN_EMPTY);
        if usb_write(data) < data.len() {
            return false;
        }
        let start = now_ms();
        while now_ms().wrapping_sub(start) < 40 {
            if core::ptr::read_volatile(USJ_INT_RAW_REG) & USJ_SERIAL_IN_EMPTY != 0 {
                USB_HOST_STALLED.store(false, Ordering::Relaxed);
                return true;
            }
        }
        USB_HOST_STALLED.store(true, Ordering::Relaxed);
        false
    }
    #[cfg(not(target_arch = "xtensa"))]
    {
        let _ = data;
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SerialSource {
    Uart,
    UsbJtag,
    BleNus,
}

pub struct SerialIo<'d> {
    uart: UartDriver<'d>,
    active: Cell<SerialSource>,
    ble_tx: RefCell<Vec<u8, BLE_TX_BUFFER>>,
}

impl<'d> SerialIo<'d> {
    pub fn new(uart: UartDriver<'d>) -> Self {
        Self {
            uart,
            active: Cell::new(SerialSource::Uart),
            ble_tx: RefCell::new(Vec::new()),
        }
    }

    pub fn set_active(&self, source: SerialSource) {
        self.active.set(source);
    }

    pub fn active(&self) -> SerialSource {
        self.active.get()
    }

    /// Write to the currently active byte stream.
    pub fn write(&self, data: &[u8]) -> usize {
        match self.active.get() {
            SerialSource::Uart => self.uart.write(data).unwrap_or(0),
            SerialSource::UsbJtag => usb_write(data),
            SerialSource::BleNus => {
                let mut buf = self.ble_tx.borrow_mut();
                let n = data.len().min(buf.capacity() - buf.len());
                let _ = buf.extend_from_slice(&data[..n]);
                n
            }
        }
    }

    /// Write a short complete frame and say whether the other end is
    /// taking data (only the USB port can tell; other streams say yes).
    pub fn write_probe(&self, data: &[u8]) -> bool {
        match self.active.get() {
            SerialSource::UsbJtag => usb_write_probe(data),
            _ => self.write(data) == data.len(),
        }
    }

    /// Non-blocking read from the header UART (GPIO43/44).
    pub fn read_uart(&self, buf: &mut [u8]) -> usize {
        self.uart.read(buf, 0).unwrap_or(0)
    }

    /// Non-blocking read from the native USB-C port. Mutes logs as soon as
    /// protocol bytes arrive so console output can't corrupt frames.
    pub fn read_usb(&self, buf: &mut [u8]) -> usize {
        let n = usb_read(buf);
        if n > 0 {
            mute_logs();
        }
        n
    }

    /// Take buffered BLE NUS TX data, if any. The main loop sends it out as
    /// GATT notifications.
    pub fn take_ble_tx(&self) -> Option<Vec<u8, BLE_TX_BUFFER>> {
        let mut buf = self.ble_tx.borrow_mut();
        if buf.is_empty() {
            None
        } else {
            let out = buf.clone();
            buf.clear();
            Some(out)
        }
    }
}
