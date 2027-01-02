# Igigi (formerly LunarCore) — Working State & TODO

Snapshot: 2027-01-02. Firmware **v1.7.4**, runs on Heltec WiFi LoRa 32 **V4**.

## v1.7.4 — Columba over Bluetooth: switching, restarts (2027-01-02)

Reported: Columba does not get the board out of Meshtastic/MeshCore mode; after a restart it cannot
reconnect until the board is forgotten and paired again; it receives but does not send.

- **Pairings lost (reproduced with v1.7.3).** NimBLE stores one `rpa_rec` per random address a phone
  paired with and never removes them. With six, it makes room by unpairing devices until none is
  left: two rounds of `ble_restart.py` on top of a used table took C6EF from 3 pairings to 0. These
  records are no longer written, and old ones are erased at start.
- **New keys not saved.** NimBLE writes keys to flash only when their number changes. A replaced key
  was gone after a restart. `store_write` deletes first. Found by reading the code.
- **Changed identity key.** The tablet's IRK differed between two backups (Android seems to make a new
  one after forgetting its last device). The old one is now removed from the store and the controller.
- **Both identities take turns** in the advertisement, 1.5 s each, in every mode. Keys go by the
  identity a device connected to, not by the mode.
- **One session per port.** AT on USB (also ModemManager's probes) ended a Bluetooth session, and the
  app's data went to the AT console. Other ports are now listened to on the side.
- **No silent loss.** App data has its own 48 KB queue (was 24 events shared with everything, oldest
  dropped); NUS writes are always answered and, like notifications, need the paired link, as in RNode
  firmware.

Confirmed with Columba on the user's Android tablet and ReticaMsgr on an iPhone (2027-01-02): both came back by themselves after each
restart, without a PIN, within about 1.5 minutes. Messages were confirmed by the receiver both ways,
a transfer of several KB one way.

The sending failure was seen live and was not in the radio path: the sending phone only asked for the
path to an address nobody answers for, so no message packet ever reached the board. Once it wrote to
the address the other phone announces, it was delivered. Such an address can be an outdated contact
or an unreachable relay. The user fixed it in Columba under Message Delivery & Retrieval (Direct
instead of Propagated, no retry via relay) and by checking the contact's address, all in one go. To
tell: log the first 36 bytes of RNode packets; a path request (`x0 08 00 6B9F66014D98...`) carries
the wanted address right after byte 20.

Tests: `tools/onair/ble_switch.py`, `ble_restart.py` (probe board as a phone with changing address),
`ble_burst.py`. Known: the probe's first connect after a restart sometimes times out, with v1.7.3 too;
nothing arrives at the board then.

## v1.7.3 — Meshtastic over Bluetooth: lost confirmations (2026-12-30)

Reported: an Android tablet on one board receives, sent one message, then nothing more goes out.
Reproduced from the PC while a second device was connected to the same board: setup often never
completed, the first message was confirmed, the second was not. The Android app sends only after a
complete setup, and waits for the board's confirmation before the next message.

- **One outgoing queue for all Bluetooth apps.** Whoever read first took the frame, so two apps on
  one board each got about half. Now each connection has its own (`src/phoneq.rs`); replies go only to
  the app that asked, mesh packets to all, and two setups can run at the same time.
- **Overflow without a word.** The queue held 40 frames and a full setup is about that long, so with
  unread leftovers parts of it were dropped. A new setup now clears old replies, and mesh packets
  wait until it is complete, as in stock firmware.
- **Long frames.** Over 254 bytes (long texts) an app reads in pieces, and each piece took the next
  frame from the queue. Found by reading the code.
- **Missed wake-ups** (`fromNum`) are repeated up to five times.

The user's tablet sends normally with v1.7.3. Only the tablet was connected to that board, so its failure
was not the two-app case itself; which of the other fixes cured it was not measured.

`tools/onair/ble_app.py` tests it. Known flaw in `examples/ble_probe.rs`: the attacking board
sometimes freezes in the no-PIN step of `ble_pairing.py` (shows as FAIL with an empty log, or a write
timeout) and can leave a key in its own NVS. The Igigi side refused everything (0x105).

## v1.7.2 — ESP-IDF 5.2.8 (2026-12-30)

ESP-IDF 5.2.1 -> 5.2.8, the last release of the 5.2 line. NimBLE moves by 231 commits, with fixes for
CVE-2024-47248/47249/47250/51569, CVE-2025-62235 and CVE-2026-45811/45815/45816/46452. Of the
others open in the v1.7.1 review, CVE-2025-52435 is in NimBLE's own controller (the ESP32-S3 uses
Espressif's), -53470 in a UART driver Igigi does not use, and -53477 needs a faulty controller.

What the update would have broken:
- **Saved pairings.** `ble_store_value_sec` has a new field in the middle and the same size, so
  NimBLE reads old records wrongly without noticing. `src/bonds.rs` rewrites them at start.
  Going back to v1.7.1 or older needs new pairing.
- **Our key store functions** (`store_init`) were replaced when NimBLE set up its store a second
  time. `CONFIG_BT_NIMBLE_STATIC_TO_DYNAMIC=n` prevents that.
- **Connections were ignored now and then.** The connect event now waits for the other side's
  feature list and carries its status; Bluetooth 4.0 devices give 0x1A although connected. Seen in
  2 of 4 reconnects; `note_connection` asks NimBLE instead. 8 of 8 after.

Correction to v1.7.1: pairings made before it have no PIN, those for Reticulum included, and are
not accepted any more. The board asks such a device to pair again with a PIN. With BlueZ that worked,
but its next write hung until the board was removed there and paired again.

After changing the ESP-IDF version, delete `target/xtensa-esp32s3-espidf/release/build/esp-idf-sys-*`.
Otherwise the build can finish with the old version and say nothing.

Tested on both boards (scripts: `tools/README.md`). Pairings made with v1.7.1 come back without a PIN after the update (both identities), all
`ble_pairing.py` tests, app tests over USB, messages both ways in Meshtastic and MeshCore,
Reticulum over USB and Bluetooth. Host tests 198 + 7 + 5 + 10.

## v1.7.1 — PIN pairing in every mode, random numbers (2026-12-29)

- **Bluetooth was open** in Meshtastic and MeshCore mode. Every read, write and
  notification now needs `BleConnection::trusted`: encrypted *and* authenticated.
  "Just works" pairing encrypts without a PIN, so it is refused (0x105). Only
  exception: Meshtastic's own NO_PIN setting, for the Meshtastic service only.
- **Random numbers were not random.** `rng.rs` read 0x60035110; WDEV_RND_REG is
  0x6003507C. Values repeated. Affected: first Meshtastic packet id after a
  restart (repeats look like duplicates to neighbours and reuse the AES-CTR nonce),
  remote-admin session key, all timing jitter. Not affected: node, Meshtastic and
  MeshCore private keys (made with `esp_fill_random`). Now always
  `esp_fill_random`; `AT+RNG` shows it.
- **Bond table.** 8 CCCD slots for 4 bonds: the third or fourth phone silently
  pushed out the oldest. Now 6 bonds, 24 CCCDs. PIN-less pairings are not stored.
- NimBLE keeps one key set per phone; `store_read/write/delete` in `ble.rs`
  keep separate ones for "Igigi" (address type | 0x80) and "RNode" (plain, as
  before v1.7.1).
- Test: `examples/ble_probe.rs` on a spare board plus `tools/onair/ble_pairing.py`.
  Back up the probe board's NVS first and write it back afterwards.
- Verified: no pairing, PIN-less pairing and wrong PIN get nothing in all three
  modes; right PIN, returning device, both identities, fixed PIN, NO_PIN and the
  60 s limit work. DMs 4 of 4, MeshCore dead route, `apptest.sh` ALL PASS on
  both boards. Host tests 196 + 7 + 5 + 10.
- With a USB Bluetooth adapter (CSR, Bluetooth 4.0) as the phone, `tools/onair/ble_pc.py`:
  pairs, reconnects, Meshtastic CLI, MeshCore library, and `rns_pair.sh "ble://RNode 5651" PORT`
  9 of 9.
- Reticulum over USB: SF8 and SF11/CR8 (1000-byte transfer) 9 of 9 each, reconnect after a vanished host.
- Not tested: phone apps with PIN pairing.

### Security review (2026-12-29)

Fixed, radio:
- **One Meshtastic packet restarted the board** (`read_bytes`: `pos + len` wrapped on 32 bits).
  No key needed on a private channel either: channel encryption has no integrity check.
  Host tests are 64-bit and cannot show it; it was reproduced and rechecked on a 32-bit target.
- A NodeInfo could replace or erase a known public key, so direct messages went to a stranger's key.
  `learn_user` keeps the first; the app can remove the node.
- Predictable packet ids let anyone suppress the board's own packets.
- A message for a channel that does not exist went out on the primary one.
- A direct message too long for the recipient's key could go out under the channel key; now refused.
- Answers to strangers are limited (6, then one per 10 s). Senders 0 and 0xFFFFFFFF are dropped.
- Node list over 64 KB was saved but not read back. Ignored and verified nodes are never pushed out.
- MeshCore: type 0 adverts filled the memory; "overwrite oldest contact" was on by default (now off,
  once, also on existing boards); an oversized ACK crashed a repeater with multi-ACK; eight contacts
  with a friend's first key byte hid the friend; every repeated advert rewrote the list to flash;
  keys giving an all-zero shared secret; damaged private keys on import; queue 32 -> 256.

Fixed, Bluetooth: fixed PIN readable in about 20 tries; a stalled pairing blocked everyone
(`components/ble_limits` raises NimBLE's limit); three strangers could hold all connections; claiming
a phone's address deleted its pairing; legacy pairing off; no events or notifications for unpaired
devices; PIN no longer in the log.

Fixed, other: watchdog did not restart a hung board; second wrong register address (hardware serial);
entropy source on while the identity is made; CI actions pinned, tool downloads checked.

Known and left:
- No flash encryption or secure boot: the board in hand gives up its keys. Both are permanent and
  would stop people from flashing their own build.
- MeshCore: 2-byte MAC, ECB, no replay window for plain messages, key export to paired apps; no
  airtime budget. The first four are the protocol or stock behaviour.
- Meshtastic: ACKs can be forged, the clock can be set by others until an app sets it, stored MQTT
  password is readable by an authorised remote admin, XEdDSA signatures are not checked.
- A stranger can still get in the way of Bluetooth by reconnecting all the time.
- ESP-IDF was 5.2.1: done in v1.7.2. 5.2.8 is the last 5.2 release, so a move to 5.4 or 5.5 comes next.
- `session.rs`, `onion.rs` and friends from LunarCore are compiled but nothing calls them.

## v1.7.0 — Meshtastic 2.8.4 settings and modules, lost messages (2026-12-29)

Causes found for "cannot send to the other board":

- **Transmit was off** on board 5651 (102 of 102 sends blocked). How it got
  switched off is unknown; an app writing the LoRa section without field 9
  would do it. Now shown on the screen, as a client notification and as
  NO_INTERFACE.
- **`parse_toradio_meshpacket` read one-byte tags.** Fields 16 (public_key)
  and 17 (pki_encrypted) have two-byte tags, so a DM with the recipient's key
  attached was misparsed and usually dropped with no answer. It now uses
  `pb::R`. A DM asked to be public-key encrypted is never sent on the shared
  channel key instead: NAK 35.
- **MeshCore first message**: a stored route that no longer works got one try
  on that route. `FloodFallback` floods a copy (same ACK, other hash) when the
  route stays silent, and the app is given the longer timeout.
- Lost ACKs of DMs are repeated when the sender retries (`mt_acked`).
- Clock jumped 49.7 days when a timestamp was a few ms newer than the loop's
  `now` (`ms_since`).

Settings: `Settings::config` / `modules` hold every section as the app wrote it
(minus the typed fields), saved as `mt_ext` in the `mtnodes` partition; `mt_cfg`
is unchanged, so going back to v1.6.1 keeps the basics. Modules are in
`meshtastic/modules.rs`; pins are limited to `FREE_PINS`. README lists what is
acted on and what is only stored. The private key is accepted but never sent
to an app. Position follows the channel's precision setting (0 = not sent).

Verified on two V4.2 boards: DMs 4 of 4; MeshCore first message over a dead
route delivered every time in both directions (about 4 s, one 6-hop case 8 s);
remote admin (refused without key, read, write); telemetry request; range test;
transmit-off warning; settings round trip through the Python client;
`tools/apptest.sh` ALL PASS on both. Host tests 186 + 7 + 5 + 10.
Not verified on the air: store & forward, neighbour info, MQTT proxy, pin
modules, beacon, router roles, EU_866 / EU_N_868; the new screens; phone apps.

## v1.6.1 — MeshCore contacts and adverts (2026-12-28)

- **Contact list lost**: it was a blob in the 24 kB `nvs` partition, and NVS
  needs room for old and new copy together, so saving failed silently from
  about 50-70 contacts (reproduced: 92 before a restart, 71 after). Now in the
  `mtnodes` partition (`save_mc_contacts`), old copy migrated and erased; a
  failed save is logged. Verified on the board: 153 of 160 survive a restart.
- **Zero-hop advert** 3-6 s after entering MeshCore mode or booting in it, and
  one answer per new chat contact heard with no hops (`schedule_local_advert`),
  at least 10 s apart. Upstream does not do this. Without it, a board that
  missed the other's advert cannot read its messages: the sender sees "failed".
- **License** is GPL-3.0; upstream MIT notices in `THIRD-PARTY-NOTICES.md`.

## v1.6.0 — Igigi: battery, power off, LED, boot animation (2026-12-28)

- **Renamed to Igigi** wherever it is seen: screens, Bluetooth name, default
  node names (saved default names are converted, chosen names kept), version
  strings, binary (`igigi`). The NVS namespace and key-derivation labels still
  say `lunarcore` on purpose: changing them would give every board a new
  identity and lose its settings.
- **Battery**: the ADC driver returns millivolts and they were scaled a second
  time, so a 3.9 V cell read 1.1 V and counted as "no battery" everywhere,
  including in the apps. Now calibrated, averaged over 16 samples, and shown as
  a percentage on every page, with a bolt while a computer is on the USB port
  (a plain charger cannot be detected).
- **Power off** in the PRG menu, or `AT+POWEROFF`: saves pending data, switches
  the display, amplifier and radio off and enters deep sleep. RST turns it on.
  `AT+POWEROFF=n` wakes by itself after roughly n seconds (testing).
- **LED** was toggling every 2 s when idle. Now dark, with a 20 ms blip per
  packet and one every 30 s when the cell is under 3.2 V.
- **Bluetooth name** carries the end of the node ID (`Igigi 5651`).
- **Boot animation**: the name, then a maltipoo and a pyramid (`draw_boot_frame`).
- **Channel-busy time**: a packet being received blocked transmission for only
  120 symbols (2 s at SF11/125 kHz, where packets last up to 7 s), so replies
  went out on top of it. Now until the packet ends. The transmit timeout
  follows the packet length instead of a fixed 10 s, too short at SF12.

Verified: host tests 161 + 7 + 5 + 10; `tools/apptest.sh` ALL PASS; full
Reticulum session against RNode 1.86 at SF11/125 kHz 9 of 9; overlap test 3 of
3; `AT+POWEROFF=n` sleeps and boots cleanly; two Igigi boards exchange
encrypted Meshtastic DMs; both boards, each with a cell fitted, read 3.94 V
(not compared with a meter). Not verified: the physical OLED, RST after power
off, sleep current, the phone apps with the new Bluetooth name, and what is
shown with no cell fitted.

## v1.5.2 — Reticulum at SF11/125 kHz, RNode screen (2026-12-28)

From the first hands-on test with Columba over Bluetooth (pairing works):
about 52 receive errors, other nodes unreachable, screen stuck on Columba's
logo. The radio was at 908.3125 MHz SF11/125 kHz CR 4/8.

- **Low data rate optimisation did not match RNode.** RNode decides with
  whole-number division, `(1<<sf)/(bw/1000) > 16`, so a 16.384 ms symbol
  (SF11/125, SF12/250, SF10/62.5) leaves it off. LunarCore turned it on, as
  RadioLib does, and packets failed their CRC in both directions. v1.5.1 was
  only tested at SF8, where both rules agree. `RadioConfig::ldro` is now
  `None` (RadioLib rule: Meshtastic, MeshCore) or `Some` (exactly as given:
  RNode).
- **Reticulum Home page laid out like an RNode.** The host's picture takes the
  left half only; link, frequency, SF/BW, RX/TX/errors and signal history stay
  on the right. Without a picture the left half shows bit rate, airtime and
  channel load. The picture is dropped when the host's session ends.
- Signal levels reported to Reticulum hosts have the front-end gain taken off
  (17 dB on V4.2, 21 dB on V4.3), as RNode does.
- `AT+STATUS` shows the error count, `AT+RN` the low-data-rate setting.

Verified against a real RNode 1.86 at SF11/125 kHz CR 4/8: 6 of 6 raw packets
each way; with the old setting forced (`LDRO=1 rnode_rawpair.py`) 0 of 3 each
way and one error counted per packet. Not verified: Columba with this version,
and the new screen on the physical OLED (host renders only).

## v1.5.1 — on-air proof against stock MeshCore and a real RNode (2026-12-24)

The second V4 was flashed in turn with stock MeshCore companion 1.19.0 and
stock RNode firmware 1.86 (provisioned with `rnodeconf -r`), then restored to
stock Meshtastic 2.7.26.

**MeshCore vs stock 1.19.0 — all pass, no changes needed:** zero-hop adverts
create the contact on both sides; four direct messages (two each way)
delivered and acked, path learned after the first; private-channel message
each way.

**Reticulum vs RNode 1.86 — three bugs found and fixed:**
- *Split packets.* RNode puts the same header (sequence + split flag) on both
  halves of a packet over 254 bytes. LunarCore set the flag only on the first
  and expected the same when receiving, so anything over 254 bytes was lost in
  both directions (links came up, then larger packets and transfers failed).
- *Signal reports.* RSSI and SNR go to the host before the packet, not after
  (Reticulum attaches them to the packet that follows).
- *First handshake after a detached host.* A packet received while nobody was
  reading the USB port was cut off in the 64-byte FIFO; the next host got that
  half frame in front of its detect reply and RNS reported "Could not detect
  device" (it retried 5 s later). Now: nothing is delivered while the host has
  the radio off; the short RSSI/SNR frames double as a check that the host is
  reading before a packet is written (`serialio::usb_write_probe`); a write
  to a host that just spoke waits for FIFO space; a frame delimiter precedes
  every detect reply.

After the fixes, LunarCore (RNS client) against the real RNode (RNS server),
914.875 MHz SF8/125 kHz: announces heard both ways, link established, 20 /
200 / 380-byte packets proven and echoed intact, 3000-byte resource transfer
completed; raw frames of 100-508 bytes 3/3 each way; six of six reconnects
after an abandoned session.

Still not verified: all Bluetooth; range/radiated power (boards were inches
apart, RSSI around -10 dBm).

## v1.5.0 — Reticulum as a full RNode, Bluetooth pairing, MeshCore parity (2026-12-24)

Checked against RNode_Firmware 1.86, RNS 1.6.2, Columba and MeshChatX sources,
and MeshCore 1.19.0 `MyMesh.cpp` (its command list already matched one-for-one).

**Reticulum (`rnode.rs`, `process_reference`)**
- Reports as Heltec LoRa32 V4 (product C3, model C8, board 3F), firmware 1.86,
  with an EEPROM image (`CMD_ROM_READ`, MD5 checksum, info lock) that
  `rnodeconf --info` accepts. Device hash, firmware hashes, config read.
- Command codes that clashed with RNode's (0x56, 0x57, 0x60, 0x53, 0x54...)
  now mean what RNode means. Unknown commands are ignored: the old
  `CMD_ERROR 0xFF` reply made RNS declare a hardware failure.
- Reply layouts RNS parses: channel stats 11 bytes (airtime and channel load
  short/long, current RSSI, noise floor, interference), PHY stats 12 bytes,
  CSMA 3 bytes, battery, 1-byte random, 2-byte airtime limits. Pushed
  unsolicited on RNode's schedule (stats 7.5 s, battery 15 s, PHY on retune).
- TX power to 28 dBm at the antenna (was capped at 22). 0xFF queries no longer
  change SF/CR. Preamble as RNode: >= 18 symbols and >= 24 ms (was 8).
- **Listen before talk**: host frames are queued (16) and sent after DIFS + a
  random 0-14 slots of clear channel, instead of immediately and blocking.
  Short/long airtime limits set by the host are enforced.
- `CONF_SAVE` / `CONF_DELETE` (TNC mode) keep radio settings in NVS `rn_cfg`;
  `CMD_RESET`; external framebuffer (the host's 64x64 picture replaces the
  Home page); ROM write / firmware update / signature commands are accepted
  and ignored, so RNode tools cannot rewrite this firmware.

**Bluetooth for Reticulum apps (`ble.rs`)** — NOT tested, no adapter here
- Reticulum mode advertises as `RNode XXXX` with the Nordic UART UUID in the
  advertisement (name + Meshtastic UUID in the scan response), on its own
  static random address. Other modes: `LunarCore`, unchanged.
- PIN pairing with bonding (LE Secure Connections, MITM, display-only), bonds
  in NVS (`CONFIG_BT_NIMBLE_NVS_PERSIST`). PIN on the OLED for 60 s and sent
  to a USB host as `CMD_BT_PIN`. Menu entry "Pair Bluetooth", `AT+BTPAIR`,
  `AT+BTUNPAIR`, `AT+BT`, `rnodeconf -p`. Security settings in the other two
  modes are the stack defaults as before.
- KISS stream notifications wait out a full buffer instead of dropping bytes.

**MeshCore**
- TX power is now the SX1262 level, as upstream on this board: default 10
  (~22 dBm out), max 22 (~28 dBm; the old scale topped out ~6 dB lower). Stored
  value converted once (prefs magic 0xC2 -> 0xC3), so output is unchanged.
- Noise floor in radio stats (was always 0).
- Advert cache saved to the bulk NVS partition (`mc_adverts`, at most every
  30 min) so "share contact" works after a reboot.

**Verified on the board over USB:** host tests 157 + 7 + 5 + 9; `tools/apptest.sh`
ALL PASS; `rnodeconf --info` (Heltec LoRa32 v4, 1.86, 28 dBm), `--tnc` save
survives reboot, `--normal` deletes, `-p` returns a PIN; RNS 1.6.2 session
parses every statistic with no hardware errors and 3 announces went out;
MeshCore library pass (stats, tuning, power set/limit/restore, channels, sign,
export, CLI).

**Not verified:** all Bluetooth (pairing, Columba, MeshChatX `ble://`,
Meshtastic/MeshCore apps still connecting); airtime-limit and queue behaviour
under real load. (On-air checks followed in v1.5.1, above.)
`AT+BT` reports 1 paired device on a board that was never paired with this
firmware — probably a bond left in NVS by an earlier firmware; unexplained.

## v1.4.0 — Meshtastic overhaul (2026-12-24)

Why the node list stayed nearly empty: only nodes that had sent a NodeInfo
were kept (23 packets received, 0 nodes shown), the list lived in RAM, hop
counts and last-heard were never passed to the app, and transmit power was
about 6 dB under stock so far nodes never heard our name requests.

- **Node database** (`meshtastic/nodedb.rs`): every decoded sender gets an
  entry (120 max) with SNR, RSSI, hops away, last heard, position, telemetry,
  public key, favourite/ignored. Saved to a second NVS partition `mtnodes`
  (soon after a new node, hourly otherwise, on app-requested reboot).
- **Settings from the app** (`meshtastic/settings.rs`): region (18 regions),
  modem preset or custom SF/BW/CR, frequency slot (same hash as stock), hop
  limit, TX power, TX enable, role, rebroadcast mode, 8 channels with their
  keys, fixed position, broadcast intervals. Radio retunes on change; saved in
  NVS `mt_cfg`. Admin messages: get/set config, channels, owner, favourite,
  ignore, remove node, node DB reset, fixed position, set time, reboot.
- **Public-key direct messages** (`meshtastic/pkc.rs`): X25519 + AES-256-CCM
  as stock 2.5+. Our public key is in NodeInfo.
- **TX power as stock**: FEM gain table from `LoRaFEMInterface`; US default
  drives the SX1262 at 22 dBm (~28 dBm at the antenna) instead of 11 dBm.
- **Mesh behaviour as stock**: SNR-weighted rebroadcast delay after the
  router window (was fixed 120-600 ms, pre-empting routers); relay_node /
  next_hop bytes; traceroute (answer, and add ourselves when relaying);
  position and telemetry request answers; device telemetry to app (1 min)
  and mesh (1 h); fixed-position broadcast; 3-attempt retransmission of
  want_ack packets with a failure report to the app; duty-cycle limit in
  duty-limited regions; channel utilisation and air-time figures.
- One step past stock: a name request to a node 4-5 hops out is sent with
  enough hops to reach it (stock uses the default 3 and the request dies).
- Main task stack 64 -> 96 KB (the larger handlers overflowed it at boot).
- New AT commands: `AT+MT`, `AT+NODES`, `AT+NODESAVE`, `AT+NODESCLEAR`.
- **Flash with `--partition-table partitions.csv`** (adds `mtnodes`; nvs and
  app stay at espflash's default offsets, so identity and settings survive).
- `tools/apptest.sh` now honours its port argument in every check.

Verified on the board: host tests 148 + 21 pass; `tools/apptest.sh` ALL PASS
(MeshCore and Reticulum unaffected); official Meshtastic CLI shows nodes with
hops/SNR/position; node list survives reboot and reflash; `--set
lora.hop_limit`, `--ch-add`, `--ch-del` round-trip.

Verified on air against stock Meshtastic 2.7.26 on the second V4 (wiped and
reinstalled the same day): public-key DMs both ways with ACK (stock log:
"PKI Decryption worked"), key still usable after a LunarCore reboot,
traceroute both ways with SNR, stock reading LunarCore's device telemetry,
and the PKI_UNKNOWN_PUBKEY answer plus key request when the key is missing.

Found during that test and fixed:
- The app's "delivered" notice for an implicit ack had an empty Routing
  payload; the Python client crashes on that. Now `error_reason: NONE`.
- Stock 2.7 rejects channel-encrypted DMs ("Rejecting legacy DM", NAK
  NO_CHANNEL) and answers NodeInfo requests only once per 5 minutes, so a
  lost key costs minutes. New nodes/keys are now saved within 60 s, and an
  undecryptable DM triggers an immediate NodeInfo exchange.

**Not verified:** retransmission give-up reporting, the duty-cycle limit,
radiated power (needs distance or an instrument; at inches apart the
receiver saturates), and the phone app over Bluetooth with this version.

## v1.3.1 — receive sensitivity fix (2026-12-19)

Side by side with a stock Meshtastic 2.8.3 Heltec V4, LunarCore read the same
packet up to 13 dB worse. Cause: two things stock does to the SX1262 that
LunarCore did not.

- Register 0x08B5 bit 0 (undocumented RX sensitivity patch from Heltec/Semtech).
  Without it the chip spent ~35% of the time (100% at 868 MHz) in a state with
  the noise reading ~18 dB higher (-71 instead of -89 dBm). With it: ~1%.
  Applied in `configure()` and re-applied after every calibration.
- AGC reset (`Sx1262::reset_agc`: warm sleep + Calibrate 0x7F + image cal),
  run from the main loop when nothing has been decoded for 60 s, and at least
  once a day. Same policy as stock `periodicRadioMaintenance()`.

Measured: same LunarCore build on two V4.2 boards (both GC1109) showed the same
noisy state, so it was firmware, not hardware. After the fix, a 20 min
side-by-side listen: LunarCore decoded 17 packets from 9 nodes, stock reported
3 of those and none LunarCore missed; all LunarCore receptions were at the
quiet noise level. Noise floor at the bench is still high (~-88 dBm with the
LNA, -112 with the FEM off).

New AT commands: `AT+NOISE`, `AT+FEM`, `AT+LNA=0|1` (LNA bypass, V4.3 FEM
only), `AT+AGC`, `AT+PATCH`, `AT+IRQ`.

## v1.3.0 (2026-12-19): real MeshCore, sticky modes, app-driven switching, new UI

**Mode manager.** One radio personality at a time (`Mode` in `src/ui.rs`:
Meshtastic / MeshCore / Reticulum), saved in NVS and restored at boot. The old
"latch for 30 s, then forget" behaviour is gone: a session lasts until a
different app says hello. `src/sniff.rs` watches the byte stream *between
frames* of the current protocol for another app's opening signature, so a
switch needs no timeout and no reset. The radio only retunes on a hello or a
real send, never on a stray byte.

**MeshCore is now a real node** (`src/meshcore/`, ported from upstream
companion v1.19.0, protocol code 14): Ed25519 identity, signed adverts,
contacts with auto-add, direct messages with ACK and path return, group
channels (Public preloaded), flood/direct routing, client-repeat, offline
message queue, and the full companion command set over USB (`<`/`>` framing)
and BLE NUS. Prefs, channels, contacts and an imported identity persist in NVS.
The previous `meshcore_companion.rs` only answered a handful of commands and
never put a valid MeshCore packet on the air.

**Meshtastic fixes.**
- Packets from the app keep the app's packet id and Data fields. Before, the
  firmware re-numbered them, so delivery acks could never match in the app.
- Direct messages addressed to the node are acknowledged over the air.
- Hearing a neighbour rebroadcast our packet is reported to the app as the
  implicit ack.
- Node info is broadcast 20-25 s after entering the mode, every 3 h, and on
  request. Owner name from the app is applied (admin field 32 was being
  mis-decoded as field 16) and saved.
- Rebroadcast is now proper managed flooding: hop limit decremented, relay
  byte set, (sender, id) de-duplicated, cancelled when someone else relays
  first. It used to re-air every frame unchanged.

**Radio.** TX power is now specified at the antenna; the SX1262 is driven
11 dB lower to account for the V4 front-end amplifier (it was being overdriven
at "22"). SF5-SF12 and all bandwidths accepted; per-band image calibration;
packets are held back while a frame is being received.

**UI.** `src/ui.rs`: five pages, mode menu on the PRG button, message pop-ups,
screen sleep. Lowercase glyphs added to the font (they rendered blank).
The real UI code is rendered on the host by `crypto-kat` (`ui_render` tests).

**Also fixed.** Poly1305 clamp bug (RFC 8439 vector now passes); AT console
usable between app sessions.

### Verified (2026-12-19, board on USB)

- `tools/apptest.sh`: 9/9. Meshtastic CLI 2.7.11, MeshCore Python library
  2.3.25, Reticulum 1.6.2 each connect, configure and transmit, back to back,
  and the radio follows each time. Mode survives reboot.
- Host tests: 116 unit + 21 integration, all pass (`cd crypto-kat && cargo test`).
- LunarCore-generated MeshCore adverts, channel and direct messages decode in
  the independent `meshcoredecoder` package, advert signatures valid.
- Upstream versions checked: MeshCore 1.19.0, Meshtastic 2.8.3, RNode 1.86,
  Reticulum 1.6.2 (`tools/upstream_check.py`).

### Node discovery (added later the same day, after a user report)

User report: both phone apps connect but show no nodes. The radio was fine
(MeshCore had already stored a repeater, `KPY4-Meshcore`). Meshtastic had three
real gaps, all fixed and confirmed live against a stranger's node in range
(`AllPlanets`, Heltec T114, SNR about -8 dB):

- No node list: nodes heard while no app was attached were forgotten. Now up to
  40 are kept in RAM and replayed to an app after its config download.
- Our NodeInfo broadcast never asked for replies. The first one after entering
  the mode / an app connecting now does (at most every 5 min).
- A packet from a node we have no name for now triggers a direct NodeInfo
  request to it (stock behaviour), once per node per 10 min.
- `rx_rssi` was zig-zag encoded; it is a plain int32. Apps showed e.g. 167
  instead of -84.

The node list is not saved across reboots yet. MeshCore has no equivalent of
"ask who is there" except the app's own Discover/advert tools: nodes appear
when their adverts are heard, which can take hours.

Open RF question: packets from that node read RSSI -84 dBm with SNR -8 dB,
i.e. a noise floor near -76 dBm in 250 kHz as seen by the chip (after the
front-end LNA). That is high; could be local interference at the bench or LNA
gain. Not investigated.

### NOT verified yet

- **MeshCore over the air against a stock MeshCore node.** Needs the second
  board flashed with stock MeshCore companion/repeater firmware.
- **Bluetooth with v1.3.0**: MeshCore phone app over NUS (new code path) and
  Meshtastic phone app (path unchanged, but worth a re-check). No BT adapter
  on the dev box; needs a phone.
- **Meshtastic over-the-air ack/node-info additions** against a stock node.
- The OLED on the physical board (layouts were checked from host renders).
- TX power at the antenna has not been measured.

## v1.2.7 (2026-08-19): Meshtastic TX PROVEN end-to-end (two-node session)

First two-node Meshtastic session: the second Heltec V4 was flashed with stock
Meshtastic **2.7.26** (`RefNode`, region US, LongFast) and driven with the
official `meshtastic` Python CLI/library. Results, all verified live:

- **RX → app**: RefNode's broadcast text arrives over the air, decodes, and is
  delivered through LunarCore's serial API to the official Meshtastic Python
  client (stand-in for the phone app). Real neighbourhood nodes decode too.
- **Node list populates** (the project's original complaint): the client's
  node DB fills with RefNode and real neighbour nodes from packets LunarCore
  forwards.
- **TX end-to-end**: `Received text msg from=0xdb845651 ... msg=tx probe 1`
  in stock firmware's log; RefNode delivers the text, adds LunarCore to its
  node DB (`!db845651`), and relays the packet onward with HopLim-1.

Two real TX-path bugs had to be fixed to get there — every LunarCore
transmission was being **silently discarded by real nodes**:

1. **Protobuf wire-type mismatch (the big one).** `Data.dest/source/
   request_id/reply_id/emoji` are **fixed32** in mesh.proto; we encoded them
   as varints. Desktop protobuf shelves a wrong-wire-type field as "unknown"
   (which is why host-side checks passed), but **nanopb on real nodes rejects
   the whole message** — stock log: `Invalid protobufs in received mesh
   packet (bad psk?)`. Same class of bug in `Position`: `latitude_i/
   longitude_i` are sfixed32, `time/timestamp` fixed32, `altitude` plain
   int32 (was zigzag). Encoders fixed; decoders now accept the real fixed32
   forms too (previously real ACK `request_id`s were silently skipped, so
   ACK correlation never worked). The inner `Data` no longer carries
   dest/source at all (stock sends them zeroed; addressing lives in the LoRa
   header).
2. **Packet ids restarted at 1 every boot.** Neighbours remember (from, id)
   pairs — even from packets they *failed* to decode — so post-reboot
   transmissions were dropped as duplicates (`Ignore dupe incoming msg`).
   `seed_packet_id()` now starts the sequence at a random u32, like stock.

**Regression guard:** `crypto-kat` now compiles the whole `src/meshtastic/`
tree for the host (same `#[path]` trick). New `tests/meshtastic_wire.rs`
walks encoder output and asserts every tag's wire type against mesh.proto —
the nanopb-strictness check desktop protobuf can't give you. A host example
(`cargo run --example mt_tx_packet`) emits a firmware-built OTA packet that
was cross-validated against the official Meshtastic Python decoder.
90 tests, 89 pass. Two stale channel tests (pre-v1.2.2 LongFast params, old
hash formula) were corrected against on-air-verified values.

**Found, not yet fixed:**

- **`poly1305` fails its own RFC 8439 known-answer test** (first time it ever
  ran — same "tests that could never execute" trap as the curve25519). The
  AEAD roundtrip test passes, meaning it is only self-consistent. Affects
  `session.rs`/`onion.rs` (LunarCore↔LunarCore crypto), not Meshtastic
  interop. Needs the same treatment the crypto got in v1.2.1.
- **PKC encrypted DMs remain unverified and currently impossible**: LunarCore
  never broadcasts a NodeInfo with `User.public_key` (encode_user stops at
  field 7), so real nodes have no key to encrypt to. Add public_key +
  periodic NodeInfo broadcast, then retest DMs.
- LunarCore shows as "Meshtastic 5651" on other nodes (no NodeInfo broadcast
  with its name) — same fix as above.
- Stock Meshtastic on a battery-less bench V4 **shuts itself down** after a
  few minutes (floating ADC reads ~1 V → low-voltage counter hits 10/10 →
  deep sleep, USB drops). Worked around on RefNode with
  `power.adc_multiplier_override 20`; attach a battery for long sessions.
- A serial protocol latch (e.g. a KISS probe) retunes the radio to that
  protocol's channel and **nothing restores the boot-default LongFast when
  the client goes away** — the 30 s idle reset clears `serial_protocol` but
  leaves the radio and `lora_protocol` on, say, RNode 868.1 MHz defaults
  until reboot or an app connects. Deliberate for quiet-but-attached RNS
  sessions; surprising on a bench. Revisit (restore boot default only when
  nothing was ever configured online?).

Test rig: `tools/mtenv/` venv (`meshtastic` CLI + library, gitignored),
scratchpad scripts `app_path_test.py` (config handshake + RX-to-app + node
list + TX via the official library) and `tx_probe.py` (watch RefNode's debug
serial while LunarCore transmits).

## v1.2.6 (2026-08-19): repeater/relay fixes, dead radio-event code removed

Cleanup pass over the loose ends the v1.2.5 two-node test exposed. Flashed and
verified on hardware: boots, all 5 AT commands answer, RNode detect sequence
replies correctly, and the board received + relayed real LongFast traffic
through the new relay path within seconds of boot (`TX: 2 RX: 2`, RSSI −87).

1. **The repeater no longer relays RNode/Reticulum packets.** Reticulum has its
   own transport layer; blindly re-airing its frames made the real RNode hear
   duplicates of everything (seen in the v1.2.5 announce test — the relay
   became active when the 30 s serial-idle reset cleared `serial_protocol`
   while the radio stayed tuned to the RNode channel). `maybe_relay_packet()`
   now refuses when the LoRa protocol is RNode.
2. **Relay jitter no longer blocks the main loop.** The 20–100 ms pre-TX
   jitter was a `delay_ms(1)` busy-wait inside the RX path — nothing serviced
   serial/BLE/radio while it spun, the same frame-eating pattern v1.2.5 fixed
   elsewhere. The relay is now queued (`pending_relay` + due time, signed
   wraparound compare) and transmitted from the main loop by
   `service_pending_relay()`. Queued relays are dropped on protocol reset and
   radio retune (they'd air on the wrong channel).
3. **The dead DIO1-interrupt machinery is gone.** The GPIO ISR was one-shot
   (never re-enabled) *and* its consumer (`handle_dio1_interrupt`) was never
   called, so `process_radio_events`/`LunarCore::check_rx`/`Sx1262::check_rx`
   were all unreachable — the 1 ms `get_irq_status()` poll in the main loop
   has always been the only live RX path. All of it is deleted
   (`dio1_isr`, four statics, three functions); DIO1 is now a plain polled
   input. One code path, no ghost ISR to mislead the next debugging session.
4. **STAT_RX / STAT_TX / STAT_RSSI replies are stock-sized.** The 17/8-byte
   debug payloads from the RX bring-up are gone: STAT_RX and STAT_TX return
   one 4-byte big-endian counter, and a STAT_RSSI/STAT_SNR *query* now gets
   the same 1-byte encodings the RX path pushes (rssi+157 / quarter-dB) —
   previously a query got a 2-byte raw i16, which is not what RNS parses.
   `tools/rawkiss.py` updated to decode the stock replies.
5. The OLED debug line's `D1:` (DIO1 IRQ count — meaningless with the ISR
   gone) is now `RE:` — cumulative RX/CRC errors, which is the number that
   actually matters for the open RF investigation.

**Bogus RSSI ≈ 0 on RNode RX: no code bug found.** `read_packet()`'s
GetPacketStatus parsing matches the SX1262 datasheet (RssiPkt at byte 2,
`-RssiPkt/2`), and the same read produces sane values for Meshtastic traffic
(−70…−87 dBm verified again after this flash). RssiPkt → 0 with sane SNR is
what LNA saturation looks like with boards inches apart — retest at a few
meters before touching the driver.

## v1.2.5 (2026-07-31): Reticulum RX PROVEN over the air (two-node test)

First true two-node test (LunarCore vs a second Heltec V4 running real RNode
firmware `heltec32v4pa`): **3/3 Reticulum announces sent by the real RNode were
received over the air, decoded, and cryptographically validated by RNS** via
LunarCore at 906.875 MHz / SF11 / 250 kHz. The reverse direction was verified
byte-perfect at the raw-KISS level (8/8 indexed frames). Four real bugs found
and fixed on the way — v1.2.3's "TX verified" was only the TX counter; the
radio had been transmitting on the wrong frequency all along:

1. **RNS config commands never reached the SX1262** (`rnode.rs`). Frequency/
   BW/SF/CR setters only stored values in RAM (getters echoed them back, so
   `validateRadioState()` passed) while the radio stayed on the 868.1 MHz
   defaults applied at KISS-detect. Fixed with a `config_dirty` flag: the main
   loop pushes the config into the radio when RADIO_STATE goes online and on
   any later change (`take_config_dirty()` + `configure_radio_for_protocol`).
2. **Missing RNode OTA header.** Real RNode firmware wraps every LoRa payload
   in a 1-byte header (high nibble = random sequence, low nibble = flags,
   FLAG_SPLIT 0x01; fragments share the sequence, last one has flag clear;
   254-byte fragment MTU). We sent bare payloads (so a real RNode stripped our
   first byte as "header") and passed the header up to RNS as data (so every
   received packet was one byte long-and-garbled). `make_ota_fragments()` /
   `process_lora_packet()` now implement the header + split reassembly.
3. **"Serial idle 30s" protocol reset fired on nearly every received frame**
   (`main.rs`). `last_serial_rx` is stamped *after* the loop captured `now`,
   so `now - last` underflowed u32 and the 30 s idle reset triggered
   constantly — each reset re-detected the protocol and reconfigured the
   radio (~40 ms of standby), aborting LoRa receptions in progress and eating
   host frames (the "2 of 3 frames lost" pattern). Fixed with signed
   comparisons here, in the BLE-disconnect path, and in `maybe_unmute`.
4. **KISS parser lost every other frame when frames share a FEND.** After a
   closing FEND the parser reset to WaitStart (requiring a second FEND);
   hosts that separate frames with a single FEND lost the next frame. The
   closing FEND now doubles as the next frame's opener.

**Regression guard:** `crypto-kat` now also compiles `rnode.rs` for the host
(`#[path]`, same trick as the crypto): 9 tests cover KISS parsing (167-byte
frames, escape-heavy payloads, shared-FEND streams) and the OTA header
(roundtrip, split reassembly, stale-fragment discard). `cd crypto-kat &&
cargo test` = 43 tests total. This closes the "rnode.rs has no runnable
tests" TODO — and yes, it caught exactly the class of bug it was built for.

**Debug rig:** `tools/rawkiss.py` (raw KISS driver: configure/listen/send/
stats with FREQ/SF/BW/TXP env overrides, indexed burst frames, and a
diagnostic STAT_RX reply `[rnode_rx, radio_rx, crc_errs, dio1, chip_mode]`),
`tools/rx_watch.py` + `tools/rnsannounce.py <configdir>` for the two-node RNS
test, `tools/rnsconfig-realrnode/` for the second board.

### Open RF questions (not protocol bugs)

- RX at 914.875 MHz / SF8 was erratic in bench tests (0–2 of 8 at point-blank
  range) while 906.875 / SF11 ran at 75–100%, and TX was 8/8 in every config.
  Successful receptions report RSSI ≈ 0 dBm (bogus) with sane SNR. Boards were
  ~inches apart — retest with a few meters of separation and check antenna
  seating before suspecting the FEM RX path. RNS configs in `tools/` pinned to
  906.875/SF11 for now. (v1.2.6 audited the RSSI read path — it matches the
  datasheet; ≈0 dBm at point-blank is consistent with LNA saturation.)
- ~~One-shot DIO1 ISR~~ — **removed in v1.2.6** (whole event path was dead code;
  the main-loop poll was always the real RX path).
- ~~Repeater relays RNode packets~~ — **fixed in v1.2.6** (relay refuses when
  the LoRa protocol is RNode).
- ~~Oversized STAT_RX/STAT_TX diagnostic payloads~~ — **stock sizes since
  v1.2.6**.

## v1.2.4 (2026-07-31): per-protocol display theming

The OLED now shows which firmware personality is active instead of one generic
debug screen:

- **Branded splash on protocol activation** — when a protocol latches (app
  connects over BLE, or serial detection fires), the display shows that
  protocol's 24x24 icon + name + tagline for ~1.8 s: Meshtastic (node-M),
  MeshCore (hexagon + core), RNode (Reticulum reticle), AT (terminal box).
  Logged as `[OLED] <NAME> screen active`.
- **Themed status screen** — inverted title banner with the active protocol's
  name, plus a live radio-tuning line (`906.875MHz SF11 250k`) that follows
  whatever the radio is actually configured for (companion/RNode params
  included). LINKED/WAITING/RLY:n status now also counts BLE clients (before,
  a BLE-connected phone still showed "WAITING").
- Screen selection: MeshCore companion session or BLE Meshtastic client claims
  the screen even though `serial_protocol` stays Unknown for those paths;
  otherwise the latched serial protocol; else the LunarCore default screen.
- Implementation: `display.rs` (`ProtocolScreen`, `show_protocol_splash`,
  inverted-text banner), `main.rs` (`display_screen()`,
  `display_radio_params()`, splash hold in the main loop).

Reference firmware images now live in-repo for the second Heltec V4 (interop
testing): `Meshcore firmware/` (v1.16.0 heltec_v4 — flashable on the V4),
`RNode firmware/` (heltec32v4pa — flashable on the V4), and
`Meshtastic firmware/` (**esp32c3/HT62 build — wrong chip for the V4**; fetch
`firmware-heltec-v4-*` from Meshtastic releases instead).

## What works (verified on hardware + phone)

- **Over-the-air RX works** — the node now receives and decodes real Meshtastic LongFast
  traffic from neighbouring nodes (verified: 38–101 byte packets at −70 to −85 dBm).

- **Meshtastic over BLE** — connects, stays connected, completes config handshake,
  shows as Heltec V4. (Empty node list is expected when no other Meshtastic nodes
  are in range.)
- **MeshCore over BLE** — connects, shows the device; companion protocol implemented
  in `src/meshcore_companion.rs`. No PIN pairing needed.
- **USB-C (native USB-Serial-JTAG)** — protocol auto-detection + AT commands +
  RNode/KISS + Meshtastic serial, all verified.
- **Header UART (GPIO43/44)** — same, plus firmware logs.
- Persistent node identity in NVS (survives reboots).
- **curve25519 is RFC-correct** — ed25519 (RFC 8032) and x25519 (RFC 7748) both pass
  known-answer vectors on-target. See "Crypto" below.

## Build / flash / monitor

```bash
. ~/export-esp.sh
cargo build --release --bin lunarcore
espflash flash --partition-table partitions.csv --after watchdog-reset target/xtensa-esp32s3-espidf/release/lunarcore
```
- Always reset with `--after watchdog-reset` (plain RTS reset drops this board into USB download mode).
- `espflash reset` / `espflash monitor` need an explicit `--port /dev/ttyACM0`, else they
  try to prompt for a port and fail when not on a TTY.
- Logs appear on USB-C and the UART header; muted on USB while an app sends protocol data.
- Linux: install the ModemManager-ignore udev rule (see README) or it grabs the port.

**Debug tooling lives in [`tools/`](tools/README.md)** — boot-log monitor, AT smoke test,
RNode KISS probe, and the Reticulum test rig. Start there; it encodes the board's quirks
(watchdog-reset, `--port`, pyserial dtr/rts-before-open, the 30 s protocol latch).

## Crypto (fixed 2026-07-12)

The hand-rolled curve25519 shipped **broken**. The RFC vectors were sitting right there in
`src/crypto/{ed25519,x25519}.rs` as `#[cfg(test)]` tests, but the firmware crate only builds
for `xtensa-esp32s3-espidf`, so `cargo test` could never run them — and they went unnoticed.
Three correctness bugs plus one performance bug, all now fixed:

1. **x25519 ladder mixed two formulations** (`x25519.rs`). RFC 7748 computes
   `z2 = E*(AA + 121665*E)`; ref10 computes the algebraically-equal `z2 = E*(BB + 121666*E)`.
   The code used `AA + 121666*E` — the `AA` from one and the constant from the other, which
   is neither. Every DH result was wrong.
2. **x25519 `Fe::from_bytes` dropped byte 31** — it used `load_3(bytes[28..31])` where
   ed25519 correctly uses `load_4(bytes[28..32])`. Limb 9 covers bits 230–254, so the top of
   the u-coordinate was silently discarded. The basepoint (u=9) has zeros in those bytes,
   which is exactly why base-point mults *looked* fine while every real peer key failed.
3. **ed25519 scalar reduction was incoherent** (`sc_reduce_limbs`). The byte packing used
   ref10's 21-bit limbs, but it reduced against an `L` constant in a 29-bit representation.
   Replaced with a faithful ref10 fold/carry (`MU = [666643, 470296, 654183, -997805,
   136657, -683901]`). `public_key` is the one function that never calls it — which is why
   node identity worked while `sign`/`verify` were broken.
4. **Field arithmetic used `i128` accumulators.** This is ref10's 10-limb / 26-25-bit
   representation, which is *designed* for `i64` (limbs ≤ 2^26 ⇒ products ≤ 2^57, sums of ten
   ≤ 2^61). On 32-bit Xtensa every `i128` product became a `__multi3` software-multiply
   libcall. Switching to `i64` (what ref10 actually specifies) gave ~40× and shrank the
   binary by ~96 KB. Note `opt-level`/LTO do *not* help here — the libcall is the cost.

Impact: x25519 is used by `meshtastic/encryption.rs` (**PKC encrypted DMs**), `session.rs`
(Double Ratchet) and `onion.rs` — so this was a live break, not just dead code. ed25519
`sign`/`verify` is only reached from `ota.rs` / `identity.rs` / `contact.rs`, which are dead
files, so that one was latent.

**Regression guard:** `crypto-kat/` compiles the real `src/crypto/*.rs` for the host via
`#[path]` (not copies, so they cannot drift) and runs the vectors:

```bash
cd crypto-kat && cargo test     # 19 tests: RFC 8032 + RFC 7748 + tamper rejection
```

Boot went **30.7 s → 8.0 s** (crypto: 23.3 s → 0.58 s). Also deleted a dead `x25519_base()`
in `encrypt_for_tx` whose result was computed and never used — a whole extra scalar mult on
every new-peer session setup.

## Radio / over-the-air RX (fixed 2026-07-12, v1.2.2)

The node heard nothing over the air (display stuck at RX 0 / RSSI 0). Three bugs, all in
the path between "pick a protocol" and "actually listen":

1. **`configure_radio_for_protocol()` never re-armed RX.** It called `radio.configure()`
   and returned, leaving the chip in standby while `rx_active` stayed `true` — so the
   `!rx_active && state==Standby` recovery in the main loop never fired either. The radio
   went deaf the instant an app selected a protocol. (The MeshCore companion path at
   `main.rs:1176` had always done the `start_rx()` correctly; this path just didn't.)
2. **`Sx1262::configure()` wrote modem params without dropping to standby.**
   SetRfFrequency / SetModulationParams / SetPacketParams are only honoured in STDBY, so
   reconfiguring a receiving chip silently kept the *old* parameters. `configure()` now
   calls `set_standby()` first (matching `start_rx()`/`transmit()`, which already did).
3. **LDRO was force-enabled for Meshtastic.** LDRO must *match* the sender or nothing
   decodes. RadioLib enables it only when symbol time ≥ 16 ms; LongFast (SF11 @ 250 kHz)
   is 2048/250 = 8.2 ms, so real Meshtastic runs LDRO **off**. We forced it on.

Also: the boot default was MeshCore at **SF7 / 62.5 kHz**, which is not MeshCore either
(real MeshCore US is SF11 / 250 kHz). The node now boots listening on Meshtastic LongFast
so it hears traffic before any app connects, and both presets are corrected.

Added logging for what was previously silent: `[RADIO] RX <n> bytes, RSSI …`,
`[RADIO] CRC error`, and `[MT] decoded -> app` / `dropped (parse/decrypt failed)`. A CRC
error means RF arrived but the modem params disagree with the sender — that's the signal
to check SF/BW/CR/LDRO/sync, not frequency.

Boot also trimmed **8.0 s → 3.4 s**: USB-enumeration wait 2500 ms → 500 ms, and the OLED
boot animation from 2 cycles + 1500 ms branding hold down to 1 cycle + 400 ms.

Note the OLED's `WAITING` just means "no app connected" (vs `CONNECTED` / `RELAY:n`) — it
was reporting the truth; RX/RSSI were 0 because the radio really was deaf.

## Reticulum / RNode: WORKS (fixed + verified 2026-07-12, v1.2.3)

Verified against real Reticulum (RNS 1.3.8). The interface comes up, validates, and
transmits on air:

```
Serial port /dev/ttyACM0 is now open
Radio reporting frequency is 914.875 MHz    bandwidth 250.0 KHz
Radio reporting TX power is 14 dBm          SF 8   CR 5
On-air bitrate is now 6.25 kbps
RNodeInterface[LunarCore RNode] is configured and powered up
    online: True   detected: True
```
Three Reticulum announces pushed 501 bytes through the interface and the board's own
counter went to `TX: 3` — i.e. the SX1262 really keyed up, not just the KISS layer.

**How to test it yourself:**

```bash
python3 -m venv rnsenv && ./rnsenv/bin/pip install rns
mkdir -p rnsconfig && cat > rnsconfig/config <<'EOF'
[reticulum]
  enable_transport = False
  share_instance = No
  panic_on_interface_error = No
[logging]
  loglevel = 6
[interfaces]
  [[LunarCore RNode]]
    type = RNodeInterface
    interface_enabled = True
    port = /dev/ttyACM0
    frequency = 914875000
    bandwidth = 250000
    txpower = 14
    spreadingfactor = 8
    codingrate = 5
EOF
./rnsenv/bin/rnsd --config ./rnsconfig -vvv     # expect "is configured and powered up"
```
Success looks like `Serial port /dev/ttyACM0 is now open` + `is configured and powered up`.

### What was wrong

The KISS *framing* was always fine — that's all v1.2.0's "RNode/KISS verified" ever meant.
The RNode *protocol* above it was bespoke, and Reticulum rejected it. Fixed in `rnode.rs`:

**Identity replies.** RNS's `detect()` expects *binary* answers; we sent ad-hoc values and
ASCII strings:

| RNS probe | RNS expects | was | now |
|---|---|---|---|
| `CMD_DETECT` (0x08) | payload `0x46` | `01 01` | `46` ✓ **(fatal — detect never fired)** |
| `CMD_FW_VERSION` (0x50) | `[maj, min]`, **>= 1.52** | ASCII `"1.0.0-lunarcore"` | `01 37` (1.55) ✓ |
| `CMD_PLATFORM` (0x48) | 1 byte (ESP32 = `0x80`) | ASCII `"ESP32-S3"` | `80` ✓ |
| `CMD_MCU` (0x49) | 1 byte | ASCII `"ESP32-S3"` | `81` ✓ |
| `CMD_BOARD` | 1 byte on **0x47** | mapped to 0x4A | `3a` on 0x47 ✓ |

**Received packets were thrown away.** `process_lora_packet()` emitted them as
`DataRssi = 0xFE` with RSSI/SNR appended to the payload — but **0xFE is `CMD_UNKNOWN` in
RNS**, so Reticulum discarded every packet. Now sent as `CMD_DATA` (0x00) with the raw
bytes, followed by `CMD_STAT_RSSI` (one byte, `rssi + 157`) and `CMD_STAT_SNR` (signed
byte, quarter-dB) — the way real RNode firmware reports them.

**Colliding opcodes.** 0x0B/0x0C were Save/ResetConfig but are `ST_ALOCK`/`LT_ALOCK` in
RNode — an RNS airtime-limit command was being read as *"reset the radio config"*.
0x25/0x26/0x27/0x28 were Battery/Channel/Airtime but are `STAT_CHTM`/`STAT_PHYPRM`/
`STAT_BAT`/`STAT_CSMA`. 0x55 was HardwareSerial but is `CMD_RESET`. All remapped
(Save/Reset moved to 0x53/0x54, serial to 0x57), and `STAT_PHYPRM`/`STAT_CHTM`/`STAT_BAT`
now return real values.

**`RADIO_STATE_ASK`.** RNS *queries* radio state with `0xFF`; we treated any nonzero as
"switch the radio on", so a query silently powered up the radio behind RNS's back.

The config getters (freq/bandwidth/txpower/SF/CR, big-endian) were already correct, which
is why `validateRadioState()` passed once detection worked.

## Not yet verified / TODO

- ~~Nodes appearing in the Meshtastic app node list~~ — **PROVEN 2026-08-19 (v1.2.7)**
  via the official Python client (phone-app stand-in): node DB populates with the
  second node and real neighbours. (Still worth one confirmation tap in the actual
  phone app over BLE.)
- ~~Transmit to another node~~ — **PROVEN 2026-08-19 (v1.2.7)**: stock 2.7.26 receives,
  delivers, and relays LunarCore's text (after the wire-type + packet-id fixes).
- **MeshCore messaging** to another MeshCore node — companion link works; on-air
  send/receive path not exercised. Note MeshCore (910.525 MHz) and Meshtastic
  (906.875 MHz) are different channels — the radio can only listen to one at a time, so a
  protocol has to be chosen; it can't bridge both simultaneously.
- **Meshtastic PKC DMs** — blocked on LunarCore broadcasting NodeInfo with
  `User.public_key` (see v1.2.7 notes); the x25519 side is ready.
- **Reticulum RX from another RNode** — TX on air is confirmed (`TX: 3` for 3 announces);
  receiving a Reticulum packet needs a second RNode-speaking radio to test. The RX path is
  now correct by construction (CMD_DATA + STAT_RSSI/STAT_SNR) but is unexercised.
- **Battery %** — only meaningful with a battery on the JST connector.
- MeshCore companion: `GET_CHANNEL` / `GET_CUSTOM_VARS` currently reply `OK` instead of
  full data — fine for connecting, revisit if channel/custom-var UI misbehaves.
- Region is hardcoded to US-style defaults; no region selection yet.
- `rnode.rs` still has no runnable tests (same trap that hid the crypto bugs) — it is only
  exercised by pointing real RNS at the board. Worth a host harness like `crypto-kat/`.
- Dead files not in the module tree: `wifi.rs`, `power.rs`, `ota.rs`, `contact.rs`,
  `identity.rs`, `packet_id.rs`.

## Key source map

- `src/main.rs` — init, main loop, transport routing (UART / USB / BLE-NUS / BLE-Meshtastic).
- `src/ble.rs` — NimBLE glue: NUS + Meshtastic GATT services, advertising, notify.
- `src/serialio.rs` — UART + native USB-Serial-JTAG (EP1 register I/O) + BLE-NUS TX buffer + log muting.
- `src/meshtastic/` — Meshtastic protocol (mod.rs = handler, packet.rs = LoRa frame, channel.rs = crypto/hash).
- `src/meshcore_companion.rs` — MeshCore BLE companion protocol.
- `src/sx1262.rs` — LoRa radio driver (incl. V4.3 FEM CTX pin switching).
- `src/crypto/` — curve25519 + AES/ChaCha/SHA. Tested from `crypto-kat/`.
- `sdkconfig.defaults` — ESP-IDF config (NimBLE, USB console, 1 kHz tick).
