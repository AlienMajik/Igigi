# LunarCore

Multi-protocol mesh firmware for the Heltec WiFi LoRa 32 **V4** (ESP32-S3 + SX1262 + RF front-end module).

## Protocols

- MeshCore
- Meshtastic
- RNode/KISS (Reticulum)

The protocol is auto-detected from the first bytes an app sends, on every transport:

| Transport | How it works |
|---|---|
| USB-C (native USB-Serial-JTAG) | Byte stream fed through the protocol detector (MeshCore `AA 55`, Meshtastic `94 C3`, KISS `C0`, or `AT`) |
| Header UART (GPIO43/44, 115200) | Same detection as USB |
| BLE — Nordic UART Service | MeshCore / RNode clients; same byte-stream detection |
| BLE — Meshtastic service | Meshtastic phone apps (toRadio/fromRadio/fromNum); selected by the GATT service itself |

The device advertises as **LunarCore** with both the Meshtastic service UUID and the
Nordic UART Service UUID, so the Meshtastic app, MeshCore app, and Reticulum/Sideband
can all find and connect to it. Whichever app connects and talks first claims the radio;
the protocol resets after 30 s of serial silence or on BLE disconnect (`AT+SWITCH` forces it).

### App support status (hardware-verified over BLE)

- **Meshtastic** (iOS/Android): connects and stays connected; completes the config
  handshake; reports as Heltec V4. Node list is empty until other Meshtastic nodes
  are in range (US region / LongFast / default channel).
- **MeshCore**: connects and shows the device; responds to the companion protocol
  (device info, self info, set name/time/radio-params, contacts, messages). No BLE
  PIN pairing required.
- **Reticulum/RNode** (KISS): verified over USB (`DETECT`, firmware version); BLE NUS
  uses the same byte-stream detection.

Over-the-air mesh messaging between real nodes needs a second radio to test and was
not verifiable on the bench.

## Hardware (Heltec WiFi LoRa 32 V4)

- LoRa SPI: SCK 9, MOSI 10, MISO 11, NSS 8, RST 12, BUSY 13, DIO1 14 (DIO2 = RF switch, DIO3 = 1.8 V TCXO)
- RF front end: VFEM GPIO7, CSD GPIO2, CPS GPIO46 (V4.2 GC1109), CTX GPIO5 (V4.3 KCT8103L, switched TX-PA/RX-LNA at runtime)
- OLED: SDA 17, SCL 18, RST 21, powered by Vext (GPIO36, active low)
- LED GPIO35, battery ADC GPIO1 behind ADC_CTRL GPIO37 (active high), 2.5 dB attenuation

## Flash (prebuilt)

Put the board in download mode if needed (hold PRG/BOOT while pressing RST), then:

```bash
pip install esptool
esptool.py --chip esp32s3 -p /dev/ttyACM0 write_flash 0x0 lunarcore-esp32s3-v1.2.0.bin
```

## Build from source

```bash
espup install
. ~/export-esp.sh
cargo build --release
espflash flash --after watchdog-reset target/xtensa-esp32s3-espidf/release/lunarcore
```

Use `--after watchdog-reset`: on native-USB (USB-Serial-JTAG) boards a plain RTS
reset tends to land back in download mode.

Logs appear on both the header UART (GPIO43/44) and the USB-C port. As soon as an
app sends protocol data over USB, logging is muted so log text can never corrupt
protocol frames; it unmutes after 30 s of USB silence.

### Linux host note (important)

ModemManager probes new serial devices with AT commands — which LunarCore answers,
so ModemManager may claim the board as a modem and interfere. Tell it to ignore
Espressif devices:

```bash
echo 'ACTION=="add|change", SUBSYSTEM=="usb", ATTR{idVendor}=="303a", ENV{ID_MM_DEVICE_IGNORE}="1"' \
  | sudo tee /etc/udev/rules.d/99-espressif-ignore-mm.rules
sudo udevadm control --reload-rules
```

### Known quirks

- Boot takes ~30 s, most of it deriving the node identity with the (slow, software)
  ed25519/x25519 implementations. The OLED shows the boot animation meanwhile.
- Battery percentage is only meaningful with a battery attached to the JST connector.

## Repeater

Enabled by default. Relays MeshCore packets when no app is connected. Disable with `AT+REPEATER=0`
(AT commands work over USB, UART, or BLE NUS — type `AT+HELP` for the list).

## License

MIT
