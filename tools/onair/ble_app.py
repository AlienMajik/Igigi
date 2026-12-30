#!/usr/bin/env python3
"""Meshtastic over Bluetooth, the way the phone app does it.

    ble_app.py SENDER_USB_PORT RECEIVER_BLE_MAC

The PC must be paired with the receiver (ble_pc.py pair). Checks that an app
which was not reading for a while still gets a complete setup, that messages
which arrived meanwhile are kept, that long ones survive being read in
pieces, and that several messages in a row are each confirmed.
"""
import asyncio, sys, time
from bleak import BleakClient
import meshtastic.serial_interface
from meshtastic.protobuf import mesh_pb2 as m, portnums_pb2 as pn
TO = "f75c76d2-129e-4dad-a1dd-7866124401e7"
FR = "2c55e69e-4993-11ed-b878-0242ac120002"
NUM = "ed9da18c-a800-4f66-a670-aa7547e34453"
port, mac = sys.argv[1:3]
failed = 0
def check(name, ok, note=""):
    global failed
    failed += not ok
    print("PASS" if ok else "FAIL", name, note, flush=True)

async def main():
    loop = asyncio.get_running_loop()
    usb = await loop.run_in_executor(None, lambda: meshtastic.serial_interface.SerialInterface(port))
    peer = usb.myInfo.my_node_num
    async with BleakClient(mac, timeout=20) as c:
        wake = asyncio.Event()
        await c.start_notify(NUM, lambda *_: wake.set())
        got = []
        async def until(pred, secs):
            end = time.time() + secs
            while time.time() < end:
                while d := bytes(await asyncio.wait_for(c.read_gatt_char(FR), 6)):
                    got.append(m.FromRadio.FromString(d))
                hit = next((f for f in got if pred(f)), None)
                if hit: return hit
                wake.clear()
                try: await asyncio.wait_for(wake.wait(), 1)
                except asyncio.TimeoutError: pass
        async def setup(nonce):
            r = m.ToRadio(); r.want_config_id = nonce
            await c.write_gatt_char(TO, r.SerializeToString(), response=True)
            return await until(lambda f: f.config_complete_id == nonce, 12)
        await setup(69420)
        me = next(f.my_info.my_node_num for f in got if f.HasField("my_info"))
        got.clear()
        # Not reading, while an unread setup and new messages pile up.
        r = m.ToRadio(); r.want_config_id = 5
        await c.write_gatt_char(TO, r.SerializeToString(), response=True)
        tag = "%04x" % (int(time.time()) & 0xFFFF)
        texts = [tag + " short", tag + " long " + "x" * 205, tag + " after"]
        for t in texts:
            await loop.run_in_executor(None, lambda: usb.sendText(t, destinationId=me, wantAck=True))
            await asyncio.sleep(4)
        ok = await setup(69420)
        ch = [f.channel.index for f in got if f.HasField("channel")]
        check("setup after a pause", bool(ok) and ch == list(range(8)), f"channels {ch}")
        def text(f):
            d = f.packet.decoded
            return d.payload.decode(errors="replace") if d.portnum == pn.TEXT_MESSAGE_APP else ""
        await until(lambda f: text(f) == texts[-1], 6)
        seen = [t for t in map(text, got) if t.startswith(tag)]
        check("messages kept, long one intact", seen == texts, str([len(t) for t in seen]))
        good = 0
        for k in range(5):
            got.clear(); r = m.ToRadio(); p = r.packet
            p.to, p.id, p.want_ack, p.hop_limit = peer, int(time.time() * 1000) & 0x7FFFFFFF, True, 3
            p.decoded.portnum = pn.TEXT_MESSAGE_APP; p.decoded.payload = b"%s reply %d" % (tag.encode(), k)
            await asyncio.wait_for(c.write_gatt_char(TO, r.SerializeToString(), response=True), 8)
            q = await until(lambda f: f.HasField("queueStatus") and f.queueStatus.mesh_packet_id == p.id, 5)
            a = await until(lambda f: f.packet.decoded.request_id == p.id, 12)
            good += bool(q and a and not m.Routing.FromString(a.packet.decoded.payload).error_reason)
        check("five messages in a row", good == 5, f"{good}/5 confirmed")
    usb.close()
asyncio.run(main())
sys.exit(failed > 0)
