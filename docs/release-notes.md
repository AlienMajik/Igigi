**Security update. Please install it.** A single radio packet could restart a board in Meshtastic mode, anyone in Bluetooth range could use a board, and random numbers were not random.

**Only for the Heltec WiFi LoRa 32 V4.** Attach the antenna first. New boards start on US frequencies.

| File | Use it for | Address |
|---|---|---|
| `igigi-v1.7.1-heltec-v4-update.bin` | a board already running Igigi (keeps settings) | `0x10000` |
| `igigi-v1.7.1-heltec-v4-install.bin` | first install (erases settings) | `0x0` |

Update:

```bash
esptool --chip esp32s3 --port PORT write-flash 0x10000 igigi-v1.7.1-heltec-v4-update.bin
```

Then press RST. For a first install, browser instructions and troubleshooting see the [README](https://github.com/AlienMajik/Igigi#install).

**After updating:** connect from the Meshtastic or MeshCore app and type the six-digit PIN the board shows. Once per phone. If no PIN is asked, forget the board in the phone's Bluetooth settings first. Reticulum pairings stay.

**Fixed**
- Anyone in Bluetooth range could connect in Meshtastic and MeshCore mode, read messages, send as you and change settings. A PIN is now required
- The random number generator returned repeating values. The first messages after a restart could be ignored by neighbours as duplicates, and encryption on Meshtastic channels was weaker than it should be. Your private keys were made with a different, correct generator and do not need replacing
- A crafted packet could restart the board, in Meshtastic mode with any settings
- Someone could pass off their encryption key as that of a node you know and read direct messages meant for it
- MeshCore: strangers could fill the memory or push out your contacts. A full contact list now stays as it is unless you turn on overwriting in the app
- A hung board did not restart by itself
- Pairing another phone could silently remove an older pairing. The board now remembers six

**New**
- The Bluetooth PIN settings of the Meshtastic app (random, fixed, none) and the device PIN of the MeshCore app work. Random is safest
- *Pair Bluetooth* in the menu shows a PIN in every mode

**Changed:** a Meshtastic node that was reinstalled has a new key; remove it in the app so that the board accepts it. Phones and computers need Bluetooth 4.2 security.

The full list of the security review is in [STATUS.md](https://github.com/AlienMajik/Igigi/blob/main/STATUS.md).

**Not tested yet:** the phone apps with PIN pairing, battery life, measured range, V4.3 boards on the air, and regions other than the US.
