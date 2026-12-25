"""On-air MeshCore interop: A = LunarCore, B = stock. Zero-hop adverts and a private channel keep it local."""
import asyncio, sys, time, hashlib
from meshcore import MeshCore, EventType
async def connect(port):
    for i in range(6):
        mc = await MeshCore.create_serial(port, 115200)
        if mc: return mc
        await asyncio.sleep(3)
    raise SystemExit("no connection " + port)
async def main():
    A = await connect(sys.argv[1]); B = await connect(sys.argv[2])
    for m in (A, B):
        await m.commands.set_time(int(time.time()))
        await m.start_auto_message_fetching()
    ka, kb = A.self_info["public_key"], B.self_info["public_key"]
    inbox = {"A": [], "B": []}
    for tag, m in (("A", A), ("B", B)):
        m.subscribe(EventType.CONTACT_MSG_RECV, lambda e, tag=tag: inbox[tag].append(("dm", e.payload)))
        m.subscribe(EventType.CHANNEL_MSG_RECV, lambda e, tag=tag: inbox[tag].append(("ch", e.payload)))
    res = {}
    async def has_contact(m, key):
        r = await m.commands.get_contacts()
        return r.payload.get(key) if hasattr(r.payload, "get") else None
    # 1. adverts
    for rnd in range(3):
        await A.commands.send_advert(flood=False); await asyncio.sleep(3)
        await B.commands.send_advert(flood=False); await asyncio.sleep(4)
        ca, cb = await has_contact(A, kb), await has_contact(B, ka)
        if ca and cb: break
    res["A (LunarCore) learned stock from its advert"] = bool(ca)
    res["B (stock) learned LunarCore from its advert"] = bool(cb)
    if ca: print("A sees:", ca.get("adv_name"), "type", ca.get("type"), "path_len", ca.get("out_path_len"))
    if cb: print("B sees:", cb.get("adv_name"), "type", cb.get("type"), "path_len", cb.get("out_path_len"))
    async def dm(src, dst_contact, text, tag_dst):
        n0 = len(inbox[tag_dst])
        r = await src.commands.send_msg(dst_contact, text)
        if r.type == EventType.ERROR: return False, False
        exp = r.payload["expected_ack"].hex()
        ack = await src.wait_for_event(EventType.ACK, attribute_filters={"code": exp}, timeout=12)
        await asyncio.sleep(1.5)
        got = any(k == "dm" and p.get("text") == text for k, p in inbox[tag_dst][n0:])
        return bool(ack), got
    if ca and cb:
        for i in (1, 2):
            a, g = await dm(A, ca, "lunar->stock %d" % i, "B")
            res["DM %d LunarCore->stock delivered" % i] = g; res["DM %d LunarCore->stock acked" % i] = a
            a, g = await dm(B, cb, "stock->lunar %d" % i, "A")
            res["DM %d stock->LunarCore delivered" % i] = g; res["DM %d stock->LunarCore acked" % i] = a
        ca2, cb2 = await has_contact(A, kb), await has_contact(B, ka)
        print("paths after DMs: A->B", ca2.get("out_path_len"), " B->A", cb2.get("out_path_len"))
    # 2. private channel
    secret = hashlib.sha256(b"lunarcore interop bench").digest()[:16]
    for m in (A, B):
        await m.commands.set_channel(3, "bench", secret)
    for src, tag_dst, text in ((A, "B", "chan lunar->stock"), (B, "A", "chan stock->lunar")):
        n0 = len(inbox[tag_dst])
        await src.commands.send_chan_msg(3, text); await asyncio.sleep(5)
        res[text + " received"] = any(k == "ch" and text in p.get("text", "") for k, p in inbox[tag_dst][n0:])
    for m in (A, B):
        await m.commands.set_channel(3, "", bytes(16))
    # 3. stats
    for tag, m in (("A", A), ("B", B)):
        r = await m.commands.get_stats_radio(); print(tag, "radio:", r.payload)
        r = await m.commands.get_stats_packets(); print(tag, "packets:", r.payload)
    print()
    for k, v in res.items(): print(("PASS  " if v else "FAIL  ") + k)
    for m in (A, B): await m.disconnect()
asyncio.run(main())
