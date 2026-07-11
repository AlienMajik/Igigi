# LunarCore — Working State & TODO

Snapshot: 2026-07-11. Firmware **v1.2.0**, hardware-verified on Heltec WiFi LoRa 32 **V4**.

## What works (verified on hardware + phone)

- **Meshtastic over BLE** — connects, stays connected, completes config handshake,
  shows as Heltec V4. (Empty node list is expected when no other Meshtastic nodes
  are in range.)
- **MeshCore over BLE** — connects, shows the device; companion protocol implemented
  in `src/meshcore_companion.rs`. No PIN pairing needed.
- **USB-C (native USB-Serial-JTAG)** — protocol auto-detection + AT commands +
  RNode/KISS + Meshtastic serial, all verified.
- **Header UART (GPIO43/44)** — same, plus firmware logs.
- Persistent node identity in NVS (survives reboots).

## Build / flash / monitor

```bash
. ~/export-esp.sh
cargo build --release --bin lunarcore
espflash flash --after watchdog-reset target/xtensa-esp32s3-espidf/release/lunarcore
```
- Always reset with `--after watchdog-reset` (plain RTS reset drops this board into USB download mode).
- Logs appear on USB-C and the UART header; muted on USB while an app sends protocol data.
- Prebuilt merged image: `lunarcore-esp32s3-v1.2.0.bin` (flash to 0x0).
- Linux: install the ModemManager-ignore udev rule (see README) or it grabs the port.

## Not yet verified / TODO

- **Over-the-air mesh messaging** between real nodes — needs a second radio to test.
  Meshtastic radio config is correct by spec (US LongFast 906.875 MHz / 250 kHz / SF11 / CR4/5).
- **MeshCore messaging** to another MeshCore node — companion link works; on-air
  send/receive path not exercised.
- **Battery %** — only meaningful with a battery on the JST connector.
- MeshCore companion: `GET_CHANNEL` / `GET_CUSTOM_VARS` currently reply `OK` instead of
  full data — fine for connecting, revisit if channel/custom-var UI misbehaves.
- Region is hardcoded to US-style defaults; no region selection yet.
- Dead files not in the module tree: `wifi.rs`, `power.rs`, `ota.rs`, `contact.rs`,
  `identity.rs`, `packet_id.rs`.

## Key source map

- `src/main.rs` — init, main loop, transport routing (UART / USB / BLE-NUS / BLE-Meshtastic).
- `src/ble.rs` — NimBLE glue: NUS + Meshtastic GATT services, advertising, notify.
- `src/serialio.rs` — UART + native USB-Serial-JTAG (EP1 register I/O) + BLE-NUS TX buffer + log muting.
- `src/meshtastic/` — Meshtastic protocol (mod.rs = handler, packet.rs = LoRa frame, channel.rs = crypto/hash).
- `src/meshcore_companion.rs` — MeshCore BLE companion protocol.
- `src/sx1262.rs` — LoRa radio driver (incl. V4.3 FEM CTX pin switching).
- `sdkconfig.defaults` — ESP-IDF config (NimBLE, USB console, 1 kHz tick).
