# Igigi debug tooling

Host-side scripts for driving and inspecting the Heltec V4 over native USB
(`/dev/ttyACM0`). Everything here talks to a **running** board — nothing needs the ESP
toolchain.

## Board quirks these scripts encode

Two things cost real time to discover; both are baked into the scripts:

- **Reset only with `--after watchdog-reset`.** A plain RTS reset (and a raw `cat`/`stty`
  open) latches the ESP32-S3 into ROM download mode instead of booting the app.
- **`espflash reset` / `espflash monitor` need an explicit `--port`.** Without it they try
  to prompt for a port and die with `IO error: not a terminal` when not on a TTY.
  `espflash monitor` needs a real TTY regardless — that's why `monitor.py` exists.
- **pyserial: `dtr`/`rts` are properties, not `Serial()` kwargs.** They must be set to
  `True` *before* `.open()` to match the kernel's own open state, or the open glitches the
  chip. `serial.Serial(port, dtr=True)` raises `unexpected keyword arguments`.

## Scripts

| Script | What it does |
|---|---|
| `monitor.py [seconds]` | Reads the USB CDC log, surviving the USB re-enumeration a reset causes. ESP-IDF lines carry `(ms)` uptime stamps, so boot stages can be timed even if the first lines are missed. |
| `probe.py` | Smoke test: sends `ATI`, `AT+NODEID`, `AT+STATUS`, `AT+MAC`, `AT+RSSI` and prints replies. Quick "is the firmware alive" check. |
| `kissprobe.py` | Sends exactly what Reticulum's `RNodeInterface.detect()` sends and dumps the raw replies. This is how the RNode identity bugs were found. |
| `rnstest.py` | Brings up a real Reticulum `RNodeInterface` against the board and prints `online` / `detected` / firmware / platform. |
| `rnsannounce.py` | Same, then sends 3 Reticulum announces over LoRa and prints interface TX/RX byte counters. |

## Typical boot-timing capture

```bash
espflash reset -a watchdog-reset --port /dev/ttyACM0
python3 monitor.py 30
```
(Reset first, *then* monitor — `monitor.py` retries the open while the device
re-enumerates. Don't hold the port open across the reset or espflash can't grab it.)

## Reticulum test

Needs a venv with `rns` (it is not vendored here):

```bash
cd tools
python3 -m venv rnsenv && ./rnsenv/bin/pip install rns
./rnsenv/bin/python -u rnstest.py       # expect online: True, detected: True
./rnsenv/bin/python -u rnsannounce.py   # expect TX bytes > 0
```
`rnsconfig/config` points an `RNodeInterface` at `/dev/ttyACM0` on 914.875 MHz / 250 kHz /
SF8 / CR5. Success in the log is `is configured and powered up`.

To confirm the radio actually keyed up (rather than the KISS layer merely accepting the
bytes), run `probe.py` after RNS exits and read the `TX:` counter from `AT+STATUS`.

## Notes

- **No more protocol latch (v1.3.0).** Scripts that speak different protocols can run
  back to back; the firmware switches on each app's hello. `AT` commands work between
  sessions after a ~1 s pause.
- Give the board ~4 s after a reset before probing, or boot-log text gets interleaved into
  the replies.
- **ModemManager** is active on this box and probes `ttyACM` devices with AT commands,
  which Igigi answers. Install the udev ignore rule from the README if it interferes.
- Firmware logs are muted on USB while an app is sending protocol data, so you cannot watch
  logs and run RNS on the same port at the same time. The UART header (GPIO43/44) always
  has the full log.

## v1.3.0 additions

- `boot_gif.sh` — renders the boot animation into `docs/boot.gif` from the firmware's drawing code.
- `apptest.sh` — the regression test. Drives the board with the Meshtastic CLI, the
  MeshCore Python library and a real Reticulum instance in sequence with no reset and
  checks the radio follows. Creates `testenv/` on first run. Expect `ALL PASS`.
- `mcprobe.py` — raw MeshCore companion-protocol probe (no MeshCore software needed);
  `--send "text"` posts to the Public channel.
- `mclibtest.py` — the same through the official `meshcore` Python library.
- `upstream_check.py` + `upstream.json` — reports when MeshCore, Meshtastic, RNode
  firmware or Reticulum have a release newer than Igigi was checked against.
- The old `mtenv/` and `rnsenv/` were built for Python 3.13 and stopped working when
  the system moved to 3.14; `testenv/` replaces them.

## v1.5.1 additions

- `at.py <port> AT+CMD ...` — send AT commands to a given port and print the replies
  (`probe.py` is fixed to `/dev/ttyACM0` and its own command list).
- `onair/` — the two-board tests that proved Igigi against stock firmware. They need
  `testenv/` and a second board running the stock firmware named:
  - `mc_stock_setup.py <stock-port>` — put a freshly flashed stock MeshCore companion on
    the US preset (910.525 MHz, 62.5 kHz, SF7, CR5). Do this before anything transmits:
    its default is the EU channel. Its first boot formats storage for ~100 s.
  - `mc_pair.py <lunarcore-port> <stock-port>` — zero-hop adverts, direct messages with
    acks both ways, a private channel both ways. Nothing goes to the public channel.
  - `mc_wide.py <port>` — wide companion-command pass on one board; restores what it sets.
  - `rns_pair.sh <lunarcore-port> <rnode-port>` — Reticulum announces, link, packets with
    proofs, 3000-byte transfer against a real RNode.
  - `rns_reconnect.sh <lunarcore-port> <rnode-port> [rounds]` — reconnect after a host
    vanished with the radio on.
  - `rnode_rawpair.py <port-a> <port-b> <txpower> <sizes>` — raw KISS frames each way,
    e.g. `2 100,254,255,400,508` (255 and up exercise split packets).
  - `ble_pairing.py <igigi-port> <probe-port> <mode> [test]` — tries to get in over Bluetooth
    without the PIN. The second board runs `examples/ble_probe.rs`. Save both boards' settings
    first (`espflash read-flash 0x9000 0x6000`) and write them back afterwards.
  - `ble_pc.py pair|reconnect|forget <igigi-port> <mode>` — this computer's adapter as the phone.
    Then `rns_pair.sh "ble://RNode XXXX" <port>` runs Reticulum over Bluetooth.
  - `ble_app.py <sender-usb-port> <igigi-bluetooth-address>` — the Meshtastic app over Bluetooth: setup after a
    pause, long messages, several messages in a row. Pair first with `ble_pc.py pair`.
  Make sure no earlier test process still holds either port (`pgrep -af rns_`): two
  readers on one port look exactly like radio failures.
