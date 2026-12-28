First public release of Igigi: Meshtastic, MeshCore and Reticulum (RNode) in one firmware.

**Only for the Heltec WiFi LoRa 32 V4.** Attach the antenna first. New boards start on US frequencies.

| File | Use it for | Address |
|---|---|---|
| `igigi-v1.6.0-heltec-v4-install.bin` | first install (erases settings) | `0x0` |
| `igigi-v1.6.0-heltec-v4-update.bin` | a board already running Igigi or LunarCore 1.5 (keeps settings) | `0x10000` |

```bash
pip install --upgrade esptool
esptool --chip esp32s3 --port PORT erase-flash
esptool --chip esp32s3 --port PORT write-flash 0x0 igigi-v1.6.0-heltec-v4-install.bin
```

Then press RST. The [README](https://github.com/AlienMajik/Igigi#install) has browser instructions, first steps and troubleshooting.

**New since LunarCore 1.5.1**
- Reticulum works at SF11/125 kHz and similar slow settings, where every packet used to fail
- The board no longer transmits over a long packet it is still receiving
- Reticulum page shows radio status next to the app's logo
- Correct battery reading, shown as a percentage on every page
- Power off from the menu; RST turns it on
- LED stays dark except for a short blip per packet
- New name and boot animation; Bluetooth names include the node ID

**Not tested yet:** battery life, range, the phone apps with this version, V4.3 boards on the air, and regions other than the US.
