import sys, time, os, RNS
r = RNS.Reticulum(sys.argv[1])
class Results(dict):
    def __setitem__(self, k, v):
        super().__setitem__(k, v); print("%s  %s  (%.0f s)" % ("PASS" if v else "FAIL", k, time.time() - T0), flush=True)
T0 = time.time(); res = Results()
ident = RNS.Identity()
mine = RNS.Destination(ident, RNS.Destination.IN, RNS.Destination.SINGLE, "lunarbench", "client")
found = {}
# Slow settings need more patience: PWAIT s per packet, RES bytes to transfer.
PWAIT = int(os.environ.get('PWAIT', 20)); RES = int(os.environ.get('RES', 3000))
class H:
    aspect_filter = "lunarbench.echo"
    def received_announce(self, destination_hash, announced_identity, app_data):
        found["hash"] = destination_hash; found["id"] = announced_identity
RNS.Transport.register_announce_handler(H())
time.sleep(4)
t0 = time.time()
while "hash" not in found and time.time() - t0 < 60:
    mine.announce(); time.sleep(PWAIT * 0.4)
res["heard stock RNode's announce"] = "hash" in found
if "hash" in found:
    sd = RNS.Destination(found["id"], RNS.Destination.OUT, RNS.Destination.SINGLE, "lunarbench", "echo")
    link = RNS.Link(sd); echoes = []
    link.set_packet_callback(lambda data, pkt: echoes.append(data))
    t0 = time.time()
    while link.status != RNS.Link.ACTIVE and time.time() - t0 < 30: time.sleep(0.2)
    res["link established"] = link.status == RNS.Link.ACTIVE
    if link.status == RNS.Link.ACTIVE:
        print("link RTT %.0f ms, rssi %s snr %s" % (link.rtt * 1000, link.get_rssi(), link.get_snr()))
        for size in (20, 200, 380):
            payload = os.urandom(size); n0 = len(echoes)
            rc = RNS.Packet(link, payload).send()
            t0 = time.time()
            while time.time() - t0 < PWAIT and not (rc.status == RNS.PacketReceipt.DELIVERED and len(echoes) > n0): time.sleep(0.1)
            res["%d-byte packet delivery proof" % size] = rc.status == RNS.PacketReceipt.DELIVERED
            res["%d-byte packet echoed intact" % size] = len(echoes) > n0 and echoes[-1] == b"echo:" + payload
        done = {}
        data = os.urandom(RES)
        rs = RNS.Resource(data, link, callback=lambda r_: done.update(ok=(r_.status == RNS.Resource.COMPLETE)))
        t0 = time.time()
        while "ok" not in done and time.time() - t0 < 120: time.sleep(0.3)
        res["%d-byte transfer completed" % RES] = done.get("ok", False)
        print("transfer took %.1f s" % (time.time() - t0))
        link.teardown(); time.sleep(2)
i = RNS.Transport.interfaces[0]
print("CLIENT iface online %s txb %d rxb %d airtime %s%% noise %s rssi %s" % (i.online, i.txb, i.rxb, i.r_airtime_short, i.r_noise_floor, i.r_stat_rssi))
print("CLIENT %d of %d passed" % (sum(map(bool, res.values())), len(res)))
