# LunarCore — Working State & TODO

Snapshot: 2026-07-12. Firmware **v1.2.1**, hardware-verified on Heltec WiFi LoRa 32 **V4**.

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
- **curve25519 is RFC-correct** — ed25519 (RFC 8032) and x25519 (RFC 7748) both pass
  known-answer vectors on-target. See "Crypto" below.

## Build / flash / monitor

```bash
. ~/export-esp.sh
cargo build --release --bin lunarcore
espflash flash --after watchdog-reset target/xtensa-esp32s3-espidf/release/lunarcore
```
- Always reset with `--after watchdog-reset` (plain RTS reset drops this board into USB download mode).
- `espflash reset` / `espflash monitor` need an explicit `--port /dev/ttyACM0`, else they
  try to prompt for a port and fail when not on a TTY.
- Logs appear on USB-C and the UART header; muted on USB while an app sends protocol data.
- Linux: install the ModemManager-ignore udev rule (see README) or it grabs the port.

## Crypto (fixed 2026-07-12)

The hand-rolled curve25519 shipped **broken**. The RFC vectors were sitting right there in
`src/crypto/{ed25519,x25519}.rs` as `#[cfg(test)]` tests, but the firmware crate only builds
for `xtensa-esp32s3-espidf`, so `cargo test` could never run them — and they went unnoticed.
Three correctness bugs plus one performance bug, all now fixed:

1. **x25519 ladder mixed two formulations** (`x25519.rs`). RFC 7748 computes
   `z2 = E*(AA + 121665*E)`; ref10 computes the algebraically-equal `z2 = E*(BB + 121666*E)`.
   The code used `AA + 121666*E` — the `AA` from one and the constant from the other, which
   is neither. Every DH result was wrong.
2. **x25519 `Fe::from_bytes` dropped byte 31** — it used `load_3(bytes[28..31])` where
   ed25519 correctly uses `load_4(bytes[28..32])`. Limb 9 covers bits 230–254, so the top of
   the u-coordinate was silently discarded. The basepoint (u=9) has zeros in those bytes,
   which is exactly why base-point mults *looked* fine while every real peer key failed.
3. **ed25519 scalar reduction was incoherent** (`sc_reduce_limbs`). The byte packing used
   ref10's 21-bit limbs, but it reduced against an `L` constant in a 29-bit representation.
   Replaced with a faithful ref10 fold/carry (`MU = [666643, 470296, 654183, -997805,
   136657, -683901]`). `public_key` is the one function that never calls it — which is why
   node identity worked while `sign`/`verify` were broken.
4. **Field arithmetic used `i128` accumulators.** This is ref10's 10-limb / 26-25-bit
   representation, which is *designed* for `i64` (limbs ≤ 2^26 ⇒ products ≤ 2^57, sums of ten
   ≤ 2^61). On 32-bit Xtensa every `i128` product became a `__multi3` software-multiply
   libcall. Switching to `i64` (what ref10 actually specifies) gave ~40× and shrank the
   binary by ~96 KB. Note `opt-level`/LTO do *not* help here — the libcall is the cost.

Impact: x25519 is used by `meshtastic/encryption.rs` (**PKC encrypted DMs**), `session.rs`
(Double Ratchet) and `onion.rs` — so this was a live break, not just dead code. ed25519
`sign`/`verify` is only reached from `ota.rs` / `identity.rs` / `contact.rs`, which are dead
files, so that one was latent.

**Regression guard:** `crypto-kat/` compiles the real `src/crypto/*.rs` for the host via
`#[path]` (not copies, so they cannot drift) and runs the vectors:

```bash
cd crypto-kat && cargo test     # 19 tests: RFC 8032 + RFC 7748 + tamper rejection
```

Boot went **30.7 s → 8.0 s** (crypto: 23.3 s → 0.58 s). Also deleted a dead `x25519_base()`
in `encrypt_for_tx` whose result was computed and never used — a whole extra scalar mult on
every new-peer session setup.

## Not yet verified / TODO

- **Over-the-air mesh messaging** between real nodes — needs a second radio to test.
  Meshtastic radio config is correct by spec (US LongFast 906.875 MHz / 250 kHz / SF11 / CR4/5).
- **MeshCore messaging** to another MeshCore node — companion link works; on-air
  send/receive path not exercised.
- **Meshtastic PKC DMs** — the x25519 fix should make these work for the first time, but
  confirming needs a second node.
- **Battery %** — only meaningful with a battery on the JST connector.
- MeshCore companion: `GET_CHANNEL` / `GET_CUSTOM_VARS` currently reply `OK` instead of
  full data — fine for connecting, revisit if channel/custom-var UI misbehaves.
- Region is hardcoded to US-style defaults; no region selection yet.
- Remaining boot time is ~2.5 s of deliberate USB-enumeration delay plus a ~3.6 s OLED boot
  animation; trim those if 8 s still feels slow.
- Dead files not in the module tree: `wifi.rs`, `power.rs`, `ota.rs`, `contact.rs`,
  `identity.rs`, `packet_id.rs`.

## Key source map

- `src/main.rs` — init, main loop, transport routing (UART / USB / BLE-NUS / BLE-Meshtastic).
- `src/ble.rs` — NimBLE glue: NUS + Meshtastic GATT services, advertising, notify.
- `src/serialio.rs` — UART + native USB-Serial-JTAG (EP1 register I/O) + BLE-NUS TX buffer + log muting.
- `src/meshtastic/` — Meshtastic protocol (mod.rs = handler, packet.rs = LoRa frame, channel.rs = crypto/hash).
- `src/meshcore_companion.rs` — MeshCore BLE companion protocol.
- `src/sx1262.rs` — LoRa radio driver (incl. V4.3 FEM CTX pin switching).
- `src/crypto/` — curve25519 + AES/ChaCha/SHA. Tested from `crypto-kat/`.
- `sdkconfig.defaults` — ESP-IDF config (NimBLE, USB console, 1 kHz tick).
