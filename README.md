# Igigi

Multi-protocol mesh firmware for the Heltec WiFi LoRa 32 **V4** (ESP32-S3 + SX1262 + RF front-end module).


## Power

- **Off:** hold PRG for the menu, short-press down to *Power off*, hold to
  select. **On:** press RST.
- The battery percentage is at the top right of every page; a bolt means a
  computer is connected on USB. `PWR` means no battery is fitted.
- The LED stays dark apart from a short blip per packet.

## Protocols

- MeshCore
- Meshtastic
- RNode/KISS (Reticulum)

The board runs **one mesh at a time** and remembers which. It boots straight
back into the last one used, already listening, with no app attached.

**Switching is automatic.** Open an app and connect — the firmware recognises
which app is talking and retunes the radio for it at once. There is no timeout
to wait for and no reset: close Meshtastic, open MeshCore, and it follows.

| Transport | How the app is recognised |
|---|---|
| USB-C (native USB-Serial-JTAG) | The app's opening bytes: Meshtastic `94 C3`, MeshCore companion `<` + length, RNode KISS detect `C0 08 73 C0`, or `AT` |
| Header UART (GPIO43/44, 115200) | Same as USB |
| BLE — Meshtastic service | Meshtastic phone apps (toRadio/fromRadio/fromNum) |
| BLE — Nordic UART Service | MeshCore app (one companion frame per write) or Reticulum/Sideband (KISS stream) |

The device advertises as **Igigi** with both BLE services, so all three
apps find it.

| | Meshtastic | MeshCore | Reticulum |
|---|---|---|---|
| Radio | 906.875 MHz, LongFast (SF11/250 kHz), sync 0x2B | set by the app; default 910.525 MHz SF7/62.5 kHz, sync 0x12 | set by the host (RNode interface config) |
| Identity | node number from the device key; owner name set in the app | its own Ed25519 identity, contacts, channels | none (the host owns identities) |
| Saved across reboot | mode, owner name | mode, name, radio settings, contacts, channels | mode |
| Repeats others' packets | yes (managed flooding, `AT+REPEATER=0` to stop) | only if "client repeat" is enabled in the app | never |

### On-device screen and button

The OLED shows which mesh is active and how an app is attached. The **PRG**
button drives it:

- **Short press** — next page: Home, Radio, Mesh, Last message, System.
- **Long press** — mode menu (Meshtastic / MeshCore / Reticulum / Send advert /
  Pair Bluetooth).
  Short press moves, long press selects. This switches mesh without any app.
- Incoming messages pop up for a few seconds. The screen sleeps after 5 minutes;
  any press wakes it.

### Reticulum apps (Columba, MeshChatX, Sideband, `rnsd`)

In Reticulum mode Igigi presents itself as a **Heltec LoRa32 V4 RNode,
firmware 1.86**: `rnodeconf --info` identifies it, and the host gets the same
channel statistics, airtime limits, CSMA and battery reports a real RNode sends.

- **USB:** add an `RNodeInterface` with the board's serial port (in MeshChatX:
  Interfaces → RNode, pick the port). The board switches to Reticulum mode by
  itself when the app opens the port.
- **Bluetooth:** put the board in Reticulum mode first (long press → Reticulum),
  or choose **Pair Bluetooth** in the menu, which does it for you. It then
  advertises as **`RNode XXXX`** and must be **paired** before an app will use
  it — Reticulum and Columba only talk to bonded devices:
  1. Phone or computer Bluetooth settings (or Columba's RNode wizard) → pair
     with `RNode XXXX`.
  2. Type the six-digit PIN the OLED shows.
  3. In the app choose the paired device (RNS config: `port = ble://RNode XXXX`).
- `AT+BT` shows the Bluetooth name and paired count, `AT+BTPAIR` shows a PIN,
  `AT+BTUNPAIR` forgets all paired devices. `rnodeconf -p` also starts pairing.
- In the other two modes the board advertises as `Igigi`, as before, on a
  different Bluetooth address — so a phone keeps the two apart.

A host can store radio settings on the board (`rnodeconf --tnc ...`); they are
restored at boot. Igigi's identity and firmware cannot be rewritten by
RNode tools: `rnodeconf --autoinstall`/`--update` must not be used (see below),
and the "device signature unverified" notice is expected for any RNode not
signed by its vendor.

### What has been verified

Checked on a real Heltec V4 with each project's own client software over USB
(`tools/apptest.sh`): the Meshtastic CLI, the MeshCore Python library, and a
real Reticulum instance each connect, configure and transmit, back to back with
no reset. MeshCore packets produced by Igigi are also decoded and
signature-checked by an independent MeshCore decoder. Meshtastic and Reticulum
were earlier proven over the air against stock firmware (see STATUS.md).

All three have also been proven over the air against stock firmware on a
second V4: Meshtastic 2.7.26, MeshCore companion 1.19.0 and RNode 1.86.

Not yet checked: anything over **Bluetooth** since v1.3.0 — including the new Reticulum pairing
(the dev machine has no Bluetooth adapter). See STATUS.md.

### Do not use the apps' firmware updaters

Igigi is its own firmware that speaks these protocols; it is not a build of
Meshtastic, MeshCore or RNode. If an app offers to "update firmware", decline —
that would replace Igigi with the stock firmware. Update by flashing a new
Igigi build. `tools/upstream_check.py` reports when one of the three
projects has released something newer than Igigi was last checked against.

## Hardware (Heltec WiFi LoRa 32 V4)

- LoRa SPI: SCK 9, MOSI 10, MISO 11, NSS 8, RST 12, BUSY 13, DIO1 14 (DIO2 = RF switch, DIO3 = 1.8 V TCXO)
- RF front end: VFEM GPIO7, CSD GPIO2, CPS GPIO46 (V4.2 GC1109), CTX GPIO5 (V4.3 KCT8103L, switched TX-PA/RX-LNA at runtime)
- OLED: SDA 17, SCL 18, RST 21, powered by Vext (GPIO36, active low)
- LED GPIO35, battery ADC GPIO1 behind ADC_CTRL GPIO37 (active high), 2.5 dB attenuation

## Flash (prebuilt)

Put the board in download mode if needed (hold PRG/BOOT while pressing RST), then:

```bash
pip install esptool
esptool.py --chip esp32s3 -p /dev/ttyACM0 write_flash 0x0 igigi-esp32s3.bin
```

## Build from source

```bash
espup install
. ~/export-esp.sh
# ESP-IDF wants an absolute path to the partition table; set it once per checkout
sed -i "s|FILENAME=.*|FILENAME=\"$PWD/partitions.csv\"|" sdkconfig.defaults
cargo build --release
espflash flash --partition-table partitions.csv --after watchdog-reset target/xtensa-esp32s3-espidf/release/igigi
```

Use `--after watchdog-reset`: on native-USB (USB-Serial-JTAG) boards a plain RTS
reset tends to land back in download mode.

Logs appear on both the header UART (GPIO43/44) and the USB-C port. As soon as an
app sends protocol data over USB, logging is muted so log text can never corrupt
protocol frames; it stays muted for as long as the app session lasts.

### Linux host note (important)

ModemManager probes new serial devices with AT commands — which Igigi answers,
so ModemManager may claim the board as a modem and interfere. Tell it to ignore
Espressif devices:

```bash
echo 'ACTION=="add|change", SUBSYSTEM=="usb", ATTR{idVendor}=="303a", ENV{ID_MM_DEVICE_IGNORE}="1"' \
  | sudo tee /etc/udev/rules.d/99-espressif-ignore-mm.rules
sudo udevadm control --reload-rules
```

### Known quirks

- Boot takes ~8 s (USB enumeration delay plus the boot animation).
- Battery percentage is only meaningful with a battery attached to the JST connector.

## Repeater

In Meshtastic mode the board rebroadcasts other nodes' packets like any Meshtastic client
(hop limit decremented, duplicates suppressed). Disable with `AT+REPEATER=0`.

## AT console

Type `AT` commands over USB, UART or BLE NUS (`AT+HELP` lists them). `AT+MODE` shows the
active mesh, `AT+MODE=1|2|3` selects Meshtastic / MeshCore / Reticulum, `AT+MCINFO` shows the
MeshCore identity, `AT+RN` the Reticulum radio, `AT+BT` the Bluetooth state. The console also works between app sessions: pause a second, then type.

## Credits and license

Igigi is MIT licensed (see `LICENSE`). It is based on
[LunarCore](https://github.com/STCisGOOD/lunarcore) (MIT, Copyright (c) 2026).
The MeshCore node is a port of
[MeshCore](https://github.com/meshcore-dev/MeshCore) (MIT, Copyright (c) 2025
Scott Powell / rippleradios.com). Behaviour of Meshtastic and RNode firmware
(both GPL-3.0) was matched by reading their sources.

Not affiliated with or endorsed by Meshtastic, MeshCore or Reticulum.
