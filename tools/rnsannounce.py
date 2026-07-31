import sys, time, RNS
# Optional config dir: ./rnsconfig (LunarCore board) by default, or
# ./rnsconfig-realrnode to announce from the real RNode instead.
configdir = sys.argv[1] if len(sys.argv) > 1 else "./rnsconfig"
r = RNS.Reticulum(configdir)
time.sleep(6)
ident = RNS.Identity()
dest = RNS.Destination(ident, RNS.Destination.IN, RNS.Destination.SINGLE,
                       "lunarcore", "probe")
print("\n>>> announcing over LoRa via %s ..." % configdir)
for i in range(3):
    dest.announce()
    time.sleep(4)
time.sleep(3)
print("\n===== INTERFACE COUNTERS =====")
for i in RNS.Transport.interfaces:
    print("  %s" % i)
    print("    online : %s" % i.online)
    print("    TX bytes: %s" % i.txb)
    print("    RX bytes: %s" % i.rxb)
