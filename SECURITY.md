# Security

## Supported version

Only the [latest release](https://github.com/AlienMajik/Igigi/releases/latest) gets fixes.
v1.7.0 and older let anyone in Bluetooth range connect without a PIN: please update.

## Report a problem

[Report it privately](https://github.com/AlienMajik/Igigi/security/advisories/new) (you need a
GitHub account). Please don't open a public issue for a security hole.

Helpful to include:

- the Igigi version (`ATI`) and the mode: Meshtastic, MeshCore or Reticulum
- what an attacker can do, and whether they need the board in hand, Bluetooth range or only radio range
- the steps to reproduce it

Leave out private keys, channel keys and PINs.

Igigi is a free hobby project, so there is no bounty and no promised response time.

## Already known

- Whoever holds the board can use it over USB and copy its keys
- `STATUS.md` lists what the v1.7.1 security review found, fixed and left open

Problems in Meshtastic, MeshCore or Reticulum themselves belong with those projects.
