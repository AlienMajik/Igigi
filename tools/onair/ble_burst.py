#!/usr/bin/env python3
"""What Columba does right after connecting: 64 display lines and several
packets with no pause, while the radio is busy sending. Every packet must
arrive whole at the second board (USB). This computer must be paired with the
first one (ble_switch.py ... keep).
  ble_burst.py "RNode XXXX" SECOND_PORT
"""
import asyncio, os, sys, time
import serial
from bleak import BleakClient, BleakScanner

RX, TX = "6e400002-b5a3-f393-e0a9-e50e24dcca9e", "6e400003-b5a3-f393-e0a9-e50e24dcca9e"


def kiss(cmd, data=b""):
    return b"\xc0" + bytes([cmd]) + data.replace(b"\xdb", b"\xdb\xdd").replace(b"\xc0", b"\xdb\xdc") + b"\xc0"


SETUP = (kiss(8, b"\x73") + kiss(1, (914875000).to_bytes(4, "big")) + kiss(2, (250000).to_bytes(4, "big"))
         + kiss(3, b"\x02") + kiss(4, b"\x09") + kiss(5, b"\x05") + kiss(6, b"\x01"))
s = serial.Serial()
s.port, s.baudrate, s.timeout = sys.argv[2], 115200, 0.05
s.dtr = s.rts = True
s.open()
s.write(SETUP)


async def main():
    dev = await BleakScanner.find_device_by_filter(lambda d, a: a.local_name == sys.argv[1], timeout=15)
    async with BleakClient(dev, timeout=25) as c:
        await c.start_notify(TX, lambda *_: None)
        await c.write_gatt_char(RX, SETUP, response=True)
        await asyncio.sleep(2)
        s.reset_input_buffer()
        sent = [os.urandom(n) for n in (180, 480, 20, 350, 500, 90, 300, 480)]
        n = 0

        async def put(b):
            for i in range(0, len(b), 240):
                await c.write_gatt_char(RX, b[i:i + 240], response=True)
        t = time.time()
        for i, p in enumerate(sent):
            await put(kiss(0, p))
            for line in range(8):
                await put(kiss(0x43, bytes([i * 8 + line]) + os.urandom(8)))
        print("written in %.1f s" % (time.time() - t))
        buf = b""
        end = time.time() + 20
        while time.time() < end and n < len(sent):
            buf += s.read(4096)
            n = sum(kiss(0, p) in buf for p in sent)
            await asyncio.sleep(0.05)
        await put(kiss(0x41, b"\x00"))
        print("PASS" if n == len(sent) else "FAIL", "%d of %d packets arrived whole" % (n, len(sent)))
        return n != len(sent)


sys.exit(asyncio.run(main()))
