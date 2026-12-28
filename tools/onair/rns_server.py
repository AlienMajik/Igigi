import sys, time, os, RNS
r = RNS.Reticulum(sys.argv[1])
ident = RNS.Identity()
dest = RNS.Destination(ident, RNS.Destination.IN, RNS.Destination.SINGLE, "lunarbench", "echo")
dest.set_proof_strategy(RNS.Destination.PROVE_ALL)
seen = set()
class H:
    aspect_filter = "lunarbench.client"
    def received_announce(self, destination_hash, announced_identity, app_data):
        if destination_hash not in seen:
            seen.add(destination_hash); print("SERVER heard client announce", RNS.prettyhexrep(destination_hash), flush=True)
RNS.Transport.register_announce_handler(H())
def on_packet(data, packet):
    print("SERVER got packet %d bytes" % len(data), flush=True)
    RNS.Packet(packet.link, b"echo:" + data).send()
def on_res(res):
    print("SERVER resource complete %d bytes status %s" % (res.total_size, res.status == RNS.Resource.COMPLETE), flush=True)
def on_link(link):
    print("SERVER link established", flush=True)
    link.set_packet_callback(on_packet)
    link.set_resource_strategy(RNS.Link.ACCEPT_ALL)
    link.set_resource_concluded_callback(on_res)
dest.set_link_established_callback(on_link)
t0 = time.time()
while time.time() - t0 < float(sys.argv[2]):
    dest.announce(); time.sleep(float(os.environ.get('ANN', 12)))
i = RNS.Transport.interfaces[0]
print("SERVER iface online %s txb %d rxb %d" % (i.online, i.txb, i.rxb), flush=True)
