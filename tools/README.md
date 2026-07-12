# LunarCore debug tooling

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
bytes), wait ~35 s after RNS exits — the firmware resets its serial protocol after 30 s
idle — then run `probe.py` and read the `TX:` counter from `AT+STATUS`.

## Notes

- **The serial protocol latches.** Once the firmware auto-detects a protocol on the USB
  port (AT, KISS, Meshtastic) it stays in that mode until 30 s of serial idle. So running
  `probe.py` (AT) and then `kissprobe.py` (KISS) back-to-back makes the second one get
  **no replies** — the board is still in AT mode. Reset the board (or wait 30 s for
  `Serial idle 30s, resetting protocol`) between scripts that speak different protocols.
- Give the board ~4 s after a reset before probing, or boot-log text gets interleaved into
  the replies.
- **ModemManager** is active on this box and probes `ttyACM` devices with AT commands,
  which LunarCore answers. Install the udev ignore rule from the README if it interferes.
- Firmware logs are muted on USB while an app is sending protocol data, so you cannot watch
  logs and run RNS on the same port at the same time. The UART header (GPIO43/44) always
  has the full log.
