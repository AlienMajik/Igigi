import time, RNS
r = RNS.Reticulum("./rnsconfig")
time.sleep(6)
ident = RNS.Identity()
dest = RNS.Destination(ident, RNS.Destination.IN, RNS.Destination.SINGLE,
                       "lunarcore", "probe")
print("\n>>> announcing over LoRa via LunarCore RNode ...")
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
