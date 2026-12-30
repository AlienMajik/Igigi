Meshtastic 2.8 settings and modules, and fixes for messages that were not sent. Update recommended.

**Only for the Heltec WiFi LoRa 32 V4.** Attach the antenna first. New boards start on US frequencies.

| File | Use it for | Address |
|---|---|---|
| `igigi-v1.7.0-heltec-v4-update.bin` | a board already running Igigi (keeps settings) | `0x10000` |
| `igigi-v1.7.0-heltec-v4-install.bin` | first install (erases settings) | `0x0` |

Update:

```bash
esptool --chip esp32s3 --port PORT write-flash 0x10000 igigi-v1.7.0-heltec-v4-update.bin
```

Then press RST. For a first install, browser instructions and troubleshooting see the [README](https://github.com/AlienMajik/Igigi#install).

**Fixed**
- Meshtastic: direct messages could vanish when the app attached the recipient's public key
- Meshtastic: with transmit switched off, messages failed without a reason. The screen and the app now say so
- Meshtastic: a direct message whose acknowledgement got lost was not acknowledged again
- Meshtastic: the clock could jump 49.7 days ahead
- MeshCore: the first message after a route changed failed. The board now sends it again to everyone in range if the route gives no answer

**New**
- Meshtastic settings and modules up to 2.8.4: store & forward, range test, neighbour info, status message, MQTT through the phone, remote administration, router roles, detection sensor, external notification, remote hardware, traffic management, EU_866 and EU_N_868. The [README](https://github.com/AlienMajik/Igigi#meshtastic-features) lists what is included and what is not
- *Quick message* in the PRG menu sends a canned message
- Up to 350 MeshCore contacts and 250 Meshtastic nodes

**Changed:** your position is only sent on channels that have a position precision set, as in current Meshtastic. If yours stops appearing, set it in the channel's settings.

**Checked only by automated tests, not on the air:** store & forward, neighbour info, MQTT, the pin modules, mesh beacon, router roles, the new European regions.

**Not tested yet:** battery life, measured range, V4.3 boards on the air, and regions other than the US.
