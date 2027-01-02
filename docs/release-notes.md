**Fixes Columba and other Reticulum apps over Bluetooth:** reconnecting after a restart, and switching over from Meshtastic or MeshCore. If you still run v1.7.0 or older, please install this: v1.7.1 closed serious holes.

**Only for the Heltec WiFi LoRa 32 V4.** Attach the antenna first. New boards start on US frequencies.

| File | Use it for | Address |
|---|---|---|
| `igigi-v1.7.4-heltec-v4-update.bin` | a board already running Igigi (keeps settings) | `0x10000` |
| `igigi-v1.7.4-heltec-v4-install.bin` | first install (erases settings) | `0x0` |

Update:

```bash
esptool --chip esp32s3 --port PORT write-flash 0x10000 igigi-v1.7.4-heltec-v4-update.bin
```

Then press RST. For a first install, browser instructions and troubleshooting see the [README](https://github.com/AlienMajik/Igigi#install).

**Bluetooth pairings**
- If a phone could not reconnect before, forget the board once in its Bluetooth settings and pair again
- Pairings made with v1.7.1 stay
- Older ones were made without a PIN and are no longer accepted. This includes `RNode XXXX` pairings; the v1.7.1 notes said otherwise, sorry. Forget the board in the phone's Bluetooth settings and pair again with the PIN on the screen
- If you go back to v1.7.1 or older, pair again

**Fixed**
- After forgetting and pairing again a few times, the board could lose all its pairings, or go back to an old key at the next restart
- `RNode XXXX` could only be found in Reticulum mode, so Columba could not switch the board over
- AT commands or other data on USB cut off an app connected over Bluetooth
- Data from an app could be lost while the radio was sending

**New in v1.7.2, if you skipped it**
- ESP-IDF 5.2.1 to 5.2.8, including nine numbered fixes in the Bluetooth software

**New in v1.7.1, if you skipped it**
- A PIN is needed to connect over Bluetooth, in every mode
- A crafted radio packet could restart the board in Meshtastic mode
- Someone could pass off their encryption key as that of a node you know. A node that was reinstalled has a new key: remove it in the app so that the board accepts it
- Random numbers were not random
- A full MeshCore contact list stays as it is unless you turn on overwriting in the app

Details are in [STATUS.md](https://github.com/AlienMajik/Igigi/blob/main/STATUS.md).

**Tested with Columba on two Android devices:** pairing with a PIN, reconnecting after a restart, messages both ways, and switching over from the other apps. **Not tested yet:** iPhone apps. Please report what you see.
