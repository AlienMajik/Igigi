MeshCore fixes: contacts are kept, and nearby boards find each other. Update recommended if you use MeshCore.

**Only for the Heltec WiFi LoRa 32 V4.** Attach the antenna first. New boards start on US frequencies.

| File | Use it for | Address |
|---|---|---|
| `igigi-v1.6.1-heltec-v4-update.bin` | a board already running Igigi (keeps settings) | `0x10000` |
| `igigi-v1.6.1-heltec-v4-install.bin` | first install (erases settings) | `0x0` |

Update:

```bash
esptool --chip esp32s3 --port PORT write-flash 0x10000 igigi-v1.6.1-heltec-v4-update.bin
```

Then press RST. For a first install, browser instructions and troubleshooting see the [README](https://github.com/AlienMajik/Igigi#install).

**Changes**
- Fixed: with roughly 50 or more MeshCore contacts, changes to the list were lost at the next restart. Up to 160 contacts are now kept. Existing contacts carry over; going back to v1.6.0 afterwards loses them
- New: a board sends a short-range MeshCore advert when it switches to MeshCore or starts up in it, and answers once when it hears a new board directly. Two boards in range can message each other without pressing *Send advert*. Repeaters do not pass these adverts on
- Igigi is now licensed under GPL-3.0

**Not tested yet:** battery life, range, V4.3 boards on the air, and regions other than the US.
