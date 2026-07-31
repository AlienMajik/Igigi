#!/usr/bin/env python3
"""Receiver side of the two-node Reticulum test.

Brings up an RNS instance (default: the LunarCore board via ./rnsconfig),
registers an announce handler, and prints every announce heard OVER THE AIR.
Run tx_announce on the other instance; each line printed here is a packet
that made it radio -> RNode protocol -> RNS.

Usage: rx_watch.py [configdir] [seconds]
"""
import sys, time, RNS

configdir = sys.argv[1] if len(sys.argv) > 1 else "./rnsconfig"
duration = float(sys.argv[2]) if len(sys.argv) > 2 else 60.0


class AnnounceCatcher:
    aspect_filter = None
    receive_path_responses = False

    def __init__(self):
        self.count = 0

    def received_announce(self, destination_hash, announced_identity, app_data):
        self.count += 1
        print(">>> ANNOUNCE RECEIVED #%d  dest=%s" % (
            self.count, RNS.prettyhexrep(destination_hash)))


r = RNS.Reticulum(configdir)
time.sleep(6)

for i in RNS.Transport.interfaces:
    print("interface: %s  online=%s  detected=%s" % (
        i, i.online, getattr(i, "detected", "?")))

catcher = AnnounceCatcher()
RNS.Transport.register_announce_handler(catcher)

print("listening %.0fs for over-the-air announces (config: %s)..." % (
    duration, configdir))
end = time.time() + duration
while time.time() < end:
    time.sleep(1)

print("\n===== RESULT =====")
print("announces received: %d" % catcher.count)
for i in RNS.Transport.interfaces:
    print("  %s: online=%s RX bytes=%s TX bytes=%s" % (i, i.online, i.rxb, i.txb))
sys.exit(0 if catcher.count > 0 else 1)
