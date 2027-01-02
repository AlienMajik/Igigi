<p align="center">
  <img src="docs/boot.gif" width="512" alt="Igigi boot animation: the name, then a small dog trots up to a pyramid">
</p>

# Igigi

**One Heltec V4. Three mesh networks. No reflashing.**

Igigi runs **Meshtastic**, **MeshCore** and **Reticulum (RNode)** on the Heltec WiFi LoRa 32 **V4**.
Open the app you want and connect: the board notices which one it is and switches to that network
by itself.

- **Your usual apps:** Meshtastic, MeshCore, and Reticulum apps such as Columba, over USB or Bluetooth
- **No phone needed afterwards:** it remembers the last network and keeps running it
- **PIN pairing:** nobody gets in over Bluetooth without the PIN on the screen, unless you turn it off
- **Meshtastic 2.8 settings and modules:** store & forward, range test, neighbour info, remote
  administration, MQTT through the phone and [more](#meshtastic-features)
- **Free and open source**

**[Install it from your browser](#install)** (Chrome or Edge on a computer). This erases what is on the
board, so read [Before you start](#before-you-start) first.

**It runs one network at a time.** It does not bridge them, and while it is on
one network it does not hear the other two. Igigi is young, independent software, not made or
endorsed by the Meshtastic, MeshCore or Reticulum projects. See [what is tested](#what-is-tested-and-what-is-not).

[Build the same board](#build-the-same-board) · [Install](#install) · [First start](#first-start) · [Connect an app](#connect-an-app) ·
[Screen and button](#screen-and-button) · [Updating](#updating) ·
[Problems](#troubleshooting) · [Limits](#what-is-tested-and-what-is-not) ·
[Build](#build-from-source)

## Before you start

- **Board: Heltec WiFi LoRa 32 V4 only** (V4.2 and V4.3, 863-928 MHz). Do not flash a V3, a
  T3-S3 or any other board: the pins, flash size and radio amplifier differ.
- **Attach the LoRa antenna before powering the board.** Transmitting without one
  can damage the radio.
- **Outside the US, set your region before you use it.** A new board starts on US
  frequencies, and in Meshtastic and MeshCore mode it transmits by itself. See [First start](#first-start).
- **Installing erases the firmware and settings already on the board**, including a
  Meshtastic or MeshCore identity. Export what you want to keep from its app first.
- You need a USB-C cable that carries data, not a charge-only one.

## Build the same board

This is how the boards Igigi is developed on were put together. You need no soldering
iron if your battery already has the right plug.

**The kit used:** a "Heltec V4 Meshtastic LoRa Kit" (2-pack, the version without GPS), assembly
required. Each board comes with:

- Heltec WiFi LoRa 32 V4: ESP32-S3R2, SX1262, up to 28 ± 1 dBm, 2 MB PSRAM, 16 MB flash
- LoRa antenna
- 3000 mAh rechargeable battery
- protective case

Two boards are what you want for testing. Before ordering, check that the kit is the version for
your region's band.

**Or buy the parts separately**

| Part | What to get |
|---|---|
| Board | Heltec WiFi LoRa 32 **V4**, the 863-928 MHz version. The development boards are V4.2; the version is printed on the board |
| LoRa antenna | made for your region's band (902-928 MHz in the US, 863-870 MHz in Europe), with a plug that fits the board's LoRa socket |
| Battery (optional) | one 3.7 V lithium cell (the kit's is 3000 mAh) **with a protection circuit** and a plug that fits the battery socket on the back |
| Cable | USB-C, able to carry data |

**Steps**

1. **Antenna first.** With the board unpowered, press the antenna plug straight onto the
   socket marked for LoRa, not the one for WiFi/Bluetooth. It clicks. Never power the
   board without it.
2. **Check the battery's polarity.** Hold its plug next to the socket and compare red and
   black with the `+` and `-` marks on the board. Plugs of the same shape are sold wired
   both ways round, and a reversed cell destroys the board. If they do not match, swap the
   wires in the plug; do not let them touch.
3. **Flash over USB, before connecting the battery:** follow [Install](#install).
   Press **RST**. The animation above plays on the screen.
4. **Connect the battery.** The percentage appears at the top right within ten seconds;
   `PWR` means the board sees no cell. It charges whenever USB is plugged in.
5. **Set your region** in the app ([First start](#first-start)) and give the board a name.
6. **Check it.** *Radio* page: the frequency should match your region. Send a
   direct message to a second board; the app shows it as delivered.
7. **Case.** Keep the antenna outside any metal and leave PRG, RST and USB reachable.
   Do not pinch the battery or its wires.

A second board built the same way gives you something to test with. Set the same region,
preset and channel on both.

## Install

Download `igigi-vX.Y.Z-heltec-v4-install.bin` from the
[latest release](https://github.com/AlienMajik/Igigi/releases/latest).

| File | Use it for | Address |
|---|---|---|
| `...-install.bin` | first install, or starting over | `0x0` |
| `...-update.bin` | updating a board that already runs Igigi; keeps settings | `0x10000` |

### In the browser (Chrome or Edge on a computer)

1. Plug the board in and open <https://espressif.github.io/esptool-js/>.
2. Click **Connect** and pick the *USB JTAG/serial debug unit* port.
3. Click **Erase Flash** and wait for it to finish.
4. Set the flash address to `0x0`, choose the `install.bin` file, click **Program**.
5. When it is done, press **RST** on the board.

### On the command line

```bash
pip install --upgrade esptool
esptool --chip esp32s3 --port PORT erase-flash
esptool --chip esp32s3 --port PORT write-flash 0x0 igigi-vX.Y.Z-heltec-v4-install.bin
```

Then press **RST**. `PORT` is `/dev/ttyACM0` on Linux, `/dev/cu.usbmodem...` on macOS, or
`COM3` or similar on Windows (see Device Manager). These are esptool 5 commands;
version 4 is called `esptool.py` and spells them `erase_flash` and `write_flash`.

**Board not found, or it will not connect?** Hold **PRG**, tap **RST**, release
**PRG**, and try again. That starts the board's built-in loader.

To check a download, compare it with `SHA256SUMS.txt` from the same release.

## First start

The name and a short animation play, then the Home page appears after about 8 seconds.
A new board starts in Meshtastic mode with the US region.

- **Meshtastic:** set the region in the app under *LoRa*. Supported: US, EU_868, JP,
  ANZ, KR, TW, RU, IN, NZ_865, TH, UA_868, MY_919, SG_923, PH_868, PH_915, KZ_863,
  NP_865, BR_902, EU_866, EU_N_868. 433 MHz regions are not possible on this hardware.
- **MeshCore:** starts on 910.525 MHz, SF7, 62.5 kHz. Set the radio preset your local
  network uses in the app.
  The board sends a short-range advert when it enters MeshCore mode, so set your region's
  frequency before leaving it running there.
- **Reticulum:** the app sets the radio. Every node must use the same frequency,
  bandwidth, spreading factor and coding rate.

The amplifier can put out about 28 dBm (0.6 W). You are responsible for
staying within your country's frequency, power and duty-cycle rules.

## Connect an app

| Network | Bluetooth name | USB |
|---|---|---|
| Meshtastic | `Igigi XXXX`, pairing with PIN | yes |
| MeshCore | `Igigi XXXX`, pairing with PIN | yes |
| Reticulum | `RNode XXXX`, pairing with PIN | yes |

`XXXX` is the end of the board's node ID, so two boards are easy to tell apart.

**Pairing over Bluetooth.** The first time a phone connects, the board shows a six-digit PIN
on its screen; type it on the phone. After that the phone reconnects by itself. Without the PIN
nobody can read your messages, send as you or change settings. The board remembers six pairings
and then forgets the oldest; `Igigi XXXX` and `RNode XXXX` count as two. A device that connects
but does not pair is disconnected after 20 seconds, or a minute if a PIN is on the screen. The
phone or computer needs Bluetooth 4.2 security (LE Secure Connections).

**Leave the PIN on random.** You can set a fixed one in the Bluetooth settings of the Meshtastic
app or as the device PIN in the MeshCore app, but a PIN that never changes can be worked out bit
by bit. The board therefore stops using it after three failed tries and shows random ones. After
ten failed tries nobody can pair until you choose *Pair Bluetooth* in the menu.

**Meshtastic and MeshCore:** search for the board in the app and connect. The board
switches network when the app starts talking to it. If your phone still shows an older
name, forget the device in its Bluetooth settings and search again.

| | Meshtastic | MeshCore | Reticulum |
|---|---|---|---|
| Default radio | 906.875 MHz, LongFast (SF11/250 kHz) | 910.525 MHz, SF7/62.5 kHz | set by the app |
| Identity | node number and keys on the board, name set in the app | its own identity, contacts and channels | held by the app |
| Repeats others' packets | yes (`AT+REPEATER=0` stops it) | only with "client repeat" on in the app | never |

### Meshtastic features

Igigi follows Meshtastic 2.8.4. Everything the app writes is stored and read back; what
the board acts on:

| | |
|---|---|
| Radio | all presets for 863-928 MHz including Lite, Narrow and Medium Turbo; frequency slot, offset and override; hop limit; power; receive boost; ignore MQTT, ignored nodes |
| Roles and relaying | Client, Client Mute, Router, Router Late, Client Base; every rebroadcast mode; duty-cycle limits; traffic management |
| Messages | channels, public-key direct messages, canned messages from the PRG menu |
| Position | fixed, or from the phone, blurred to the precision set for the channel |
| Modules | store & forward server, range test, neighbour info, telemetry, status message, mesh beacon (on the current radio settings), MQTT through the phone |
| Pins | external notification, detection sensor, remote hardware. Only free header pins work: 4, 6, 15, 16, 33, 34, 38-42, 47, 48 |
| Administration | remote administration with admin keys, managed mode, settings backup on the board, favourites, ignore and mute, reboot, shut down, factory reset |
| Screen and power | screen timeout, page carousel, flip, inverted colours, LED off, battery calibration, shut down when off USB power (a plain charger does not count as USB) |

Not possible or left out:

- **WiFi, web client, Ethernet:** not in this firmware. MQTT works only through a
  phone app that is connected and has "proxy to client" on.
- **GPS, audio, ambient light, people counter, serial module, sensors:** no hardware or no
  driver. Set a fixed position, or let the phone supply it.
- **Power-saving sleep:** the setting is stored but does nothing.
- **Bluetooth** follows the app's PIN setting: random, fixed or none. With *No PIN* **anyone in
  Bluetooth range can use the board** in Meshtastic mode. It cannot be switched off.
- **The private key is never sent to an app.** You can import one.
- **433 MHz, 2.4 GHz, and the Tiny presets** are beyond the radio or its settings.

**Position is private until you share it.** As in current Meshtastic, a channel only carries
your position once its position precision is set, and a channel with a public key gets an
approximate one at best.

### Reticulum (Columba, MeshChatX, Sideband, `rnsd`)

In Reticulum mode Igigi presents itself as a **Heltec LoRa32 V4 RNode,
firmware 1.86**: `rnodeconf --info` identifies it, and the host gets the same
channel statistics, airtime limits, CSMA and battery reports a real RNode sends.

- **USB:** add an `RNodeInterface` with the board's serial port (in MeshChatX:
  Interfaces → RNode, pick the port). The board switches to Reticulum mode by
  itself when the app opens the port.
- **Bluetooth:** in every mode the board can also be found as **`RNode XXXX`**. It must be
  **paired** before an app will use it, because Reticulum and Columba only talk to bonded devices.
  Opening the app then switches the board to Reticulum mode by itself:
  1. Phone or computer Bluetooth settings (or Columba's RNode wizard) → pair
     with `RNode XXXX`.
  2. Type the six-digit PIN the OLED shows.
  3. In the app choose the paired device (RNS config: `port = ble://RNode XXXX`).
- `AT+BT` shows the Bluetooth name and paired count, `AT+BTPAIR` shows a PIN,
  `AT+BTUNPAIR` forgets all paired devices. `rnodeconf -p` also starts pairing.
- The Meshtastic and MeshCore apps use `Igigi XXXX`, which has a different Bluetooth
  address, so a phone keeps the two apart and pairs with each once.
- There is one radio. Within two minutes of sending from a Meshtastic or MeshCore app, packets
  that Reticulum sends by itself in the background do not take the radio away. Connecting does.

A host can store radio settings on the board (`rnodeconf --tnc ...`); they are
restored at boot. Igigi's identity and firmware cannot be rewritten by
RNode tools: `rnodeconf --autoinstall`/`--update` must not be used (see [Updating](#updating)),
and the "device signature unverified" notice is expected for any RNode not
signed by its vendor.

## Screen and button

- **Short press PRG:** next page (Home, Radio, Mesh, Last message, System).
- **Hold PRG** (about a second): menu with Meshtastic, MeshCore, Reticulum, Send advert,
  Quick message (Meshtastic), Pair Bluetooth, Power off and Back. Short press moves down, hold selects.
- New messages pop up for a few seconds. The screen sleeps after 5 minutes
  (Meshtastic app: *Display*); any press wakes it.

### Power and battery

- **Off:** menu → *Power off*. **On:** press **RST**.
- The percentage is at the top right of every page. A bolt means a computer is connected
  by USB; a plain charger is not detected. `PWR` means no battery was found.
- The percentage is estimated from voltage and reads high while charging.
- The LED blinks briefly for each packet, and every 30 seconds when the battery is
  nearly empty. Otherwise it stays dark.

## Updating

Download the `update.bin` file from the new release and write it to `0x10000`,
**without erasing**. Name, identity, contacts, channels and pairings stay.

```bash
esptool --chip esp32s3 --port PORT write-flash 0x10000 igigi-vX.Y.Z-heltec-v4-update.bin
```

In the browser flasher: address `0x10000`, choose the file, **Program**, and skip *Erase
Flash*. Then press **RST**. Writing `install.bin` instead gives the board a new identity and
default settings.

**Do not use the firmware updaters in the Meshtastic, MeshCore or RNode tools.** Igigi is its
own firmware that speaks those protocols, and they would replace it. When one of
those projects changes something that matters, it arrives in a new Igigi release.

**Going back to stock firmware:** flash it with that project's own flasher and choose
a full erase.

## Troubleshooting

| Problem | Try |
|---|---|
| Computer does not see the board | Another cable (many only charge); hold PRG, tap RST, release PRG |
| Blank screen after flashing | Press RST. If still blank, erase and install again |
| Blank screen in use | It sleeps after 5 minutes: press PRG. If it was powered off: press RST |
| Columba receives but does not send | In Columba: Settings → Message Delivery & Retrieval → Default Delivery Method → **Direct (Link-based)**. *Propagated* needs a relay you can reach. Also check that the contact has the address the other phone announces now; it changes with a new identity |
| App cannot find it over Bluetooth | Close other apps that may hold the connection; look for the name in the table above; forget the old entry on the phone |
| Reticulum app does not list it | Switch the board to Reticulum mode and pair first |
| A device paired before v1.7.1 no longer gets in, or keeps dropping | That pairing had no PIN. Forget the board (`RNode XXXX` too) in the device's Bluetooth settings and pair again |
| Meshtastic: messages to a node fail after it was reinstalled | It has a new key, and the board does not accept a new key for a node it knows. Remove the node in the app; it comes back with the new key |
| It connects, then drops, or no PIN is asked | Forget the board in the phone's Bluetooth settings, then connect again and enter the PIN on the board's screen. *Pair Bluetooth* in the menu shows a new PIN. To start over, send `AT+BTUNPAIR` over USB and forget the board on every phone |
| No other nodes | Same region and preset as your neighbours? Is the right network on screen? |
| Screen or app says *Transmit is OFF* | The board only listens. Meshtastic app: *LoRa* → turn on *Transmit enabled* |
| MeshCore message fails | Both boards must have each other as a contact. Igigi boards in direct range do this by themselves within about 20 seconds. Otherwise send an advert from **both** (menu → *Send advert*, or in the app), then try again. If a stored route no longer works, the board sends the message again to everyone in range by itself, which takes a few seconds |
| Meshtastic message fails | Pick the right node: a reinstalled board gets a new ID and its old entry stays in the list. Check that both boards use the same region, preset and channel, then resend |
| Reticulum error count climbs | Settings differ from the other nodes, or there is interference |
| Linux: port busy or odd behaviour | ModemManager is probing it, see below |

**Linux:** ModemManager can mistake the board for a modem. Tell it to leave Espressif devices alone:

```bash
echo 'ACTION=="add|change", SUBSYSTEM=="usb", ATTR{idVendor}=="303a", ENV{ID_MM_DEVICE_IGNORE}="1"' \
  | sudo tee /etc/udev/rules.d/99-espressif-ignore-mm.rules
sudo udevadm control --reload-rules
```

If you get "permission denied" on the port, add yourself to the `dialout` group and log in again.

When reporting a problem, include the output of `ATI`, `AT+STATUS` and `AT+MODE`, what
you did, and the app and its version.

## AT console

Type these in a serial terminal over USB, over the header UART (GPIO43/44, 115200 baud)
or over Bluetooth UART. `AT+HELP` lists them all. After using an app, pause a second first.

| Command | |
|---|---|
| `ATI` | firmware version |
| `AT+STATUS` | radio, battery, packet and error counts |
| `AT+MODE`, `AT+MODE=1`/`2`/`3` | show, or select Meshtastic / MeshCore / Reticulum |
| `AT+MT`, `AT+MCINFO`, `AT+RN` | details for each network |
| `AT+NODES` | Meshtastic node list |
| `AT+RNG` | random number self-test: the numbers must differ every time |
| `AT+BT`, `AT+BTPAIR`, `AT+BTUNPAIR` | Bluetooth state, show a PIN, forget paired devices |
| `AT+REPEATER=0`/`1` | Meshtastic rebroadcasting off / on |
| `AT+POWEROFF` | switch off |

## What is tested, and what is not

Tested on real V4.2 boards:

- The Meshtastic CLI, the MeshCore Python library and Reticulum each connect,
  configure and transmit over USB, one after another without a reset.
- Over the air against stock Meshtastic 2.7.26, MeshCore companion 1.19.0 and RNode 1.86.
- Between two Igigi boards: encrypted Meshtastic direct messages, remote administration,
  range test and telemetry; MeshCore messages over a route that no longer exists.
- Columba on an Android tablet and ReticaMsgr on an iPhone, over Bluetooth: pairing with a PIN,
  reconnecting after a restart, messages both ways, and switching over from the other apps.
- Bluetooth access, with a second board playing the intruder: without the PIN, with a wrong one,
  or pairing in a way that skips it, nothing can be read, written or received, in all three modes.
- From a Linux computer over Bluetooth: Reticulum (link, packets and a transfer over the air), the
  Meshtastic CLI and the MeshCore library.

Checked only by automated tests, not on the air: store & forward, neighbour info, MQTT,
the pin modules, mesh beacon, the router roles and the European Lite and Narrow regions.

Not tested yet: battery life, measured range, long-term stability,
a V4.3 board on the air, and regions other than the US.

Not included: WiFi, GPS, updates over the air, and running two networks at once.
This is young software; do not rely on it for emergencies.

## Security

- **Over the radio:** private channels and direct messages are encrypted by the network you use.
  Everybody has the key of the default public channel. A node's name and position are only as
  true as its sender: compare keys with people who matter to you.
- **Over Bluetooth:** a PIN is required, see [Connect an app](#connect-an-app).
- **With the board in hand:** USB needs no PIN and the memory is not encrypted. Whoever has your
  board can use it and copy its keys. If you lose one, change your channel keys and make a new
  identity.
- **MeshCore** apps you have paired can export the private key, as with the original firmware.
- v1.7.1 went through a security review; `STATUS.md` lists what was found, fixed and left. Found
  a new problem? [Report it privately](https://github.com/AlienMajik/Igigi/security/advisories/new),
  not on the Issues page. See `SECURITY.md`.

## Hardware (Heltec WiFi LoRa 32 V4)

- LoRa SPI: SCK 9, MOSI 10, MISO 11, NSS 8, RST 12, BUSY 13, DIO1 14 (DIO2 = RF switch, DIO3 = 1.8 V TCXO)
- RF front end: VFEM GPIO7, CSD GPIO2, CPS GPIO46 (V4.2 GC1109), CTX GPIO5 (V4.3 KCT8103L, switched TX-PA/RX-LNA at runtime)
- OLED: SDA 17, SCL 18, RST 21, powered by Vext (GPIO36, active low)
- LED GPIO35, battery ADC GPIO1 behind ADC_CTRL GPIO37 (active high), 2.5 dB attenuation

## Build from source

On Linux with [Rust](https://rustup.rs), plus the
[ESP-IDF prerequisites](https://docs.espressif.com/projects/esp-idf/en/v5.2.8/esp32s3/get-started/linux-macos-setup.html):

```bash
git clone https://github.com/AlienMajik/Igigi.git && cd Igigi
tools/release_build.sh setup    # pinned toolchain, x86_64 Linux
tools/release_build.sh build    # writes dist/
```

The first build downloads ESP-IDF and takes a while. The script puts your checkout's path
into `sdkconfig.defaults`; leave that change out of commits. After that, for development:

```bash
. ~/export-esp.sh
cargo build --release
espflash flash --partition-table partitions.csv --after watchdog-reset \
  target/xtensa-esp32s3-espidf/release/igigi
```

Use `--after watchdog-reset`: a plain reset over native USB tends to land back in the loader.

- Tests that need no board: `cd crypto-kat && cargo test`
- App test on a connected board: `tools/apptest.sh PORT` (it transmits)
- `tools/upstream_check.py` reports new Meshtastic, MeshCore and RNode releases
- `tools/boot_gif.sh` renders the animation at the top from the firmware's own drawing code
- `STATUS.md` holds the engineering notes; `tools/README.md` describes the scripts

**Releasing:** set the version in `Cargo.toml` and `FIRMWARE_VERSION` in `src/main.rs`, rewrite
`docs/release-notes.md`, commit, then push a matching tag such as `v1.7.4`. GitHub tests,
builds and publishes it.

## Credits and license

Igigi is free software under the **GNU General Public License, version 3** (see
`LICENSE`). You may use, change, share and sell it, including on boards. If you pass it on,
in a download or on a device, you must offer the matching source code under the same license.
It comes with no warranty.

- Based on [LunarCore](https://github.com/STCisGOOD/lunarcore) (MIT, Copyright (c) 2026)
- The MeshCore node is a port of [MeshCore](https://github.com/meshcore-dev/MeshCore)
  (MIT, Copyright (c) 2025 Scott Powell / rippleradios.com)
- The Reticulum mode (`src/rnode.rs`) follows the
  [RNode firmware](https://github.com/markqvist/RNode_Firmware) by Mark Qvist
  (GPL-3.0, Copyright (C) 2024 Mark Qvist) and was developed with reference to its source
- The Meshtastic mode (`src/meshtastic/`) follows the
  [Meshtastic firmware](https://github.com/meshtastic/firmware) by the Meshtastic
  project and its contributors (GPL-3.0) and was developed with reference to its source
- [Reticulum](https://github.com/markqvist/Reticulum), also by Mark Qvist, is what the RNode mode is for.
  Igigi is only the radio: Reticulum itself runs in your app and is not part of Igigi.
  It has its own license

The notices are in `THIRD-PARTY-NOTICES.md`.

Igigi is developed with the help of an AI assistant (Claude) and tested on real hardware by its owner.

Not affiliated with or endorsed by Meshtastic, MeshCore or Reticulum.
Not connected with IGIGI, the clothing brand.
