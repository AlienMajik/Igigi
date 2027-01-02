#!/usr/bin/env python3
"""This computer as a phone with Columba: pairs with the RNode identity while
the board runs another mode, checks that the board switches by itself, that
AT commands over USB leave the session alone, and that the pairing survives
a restart of the board.   ble_switch.py IGIGI_PORT [keep]
"""
import asyncio, os, re, subprocess, sys, time
import serial
from bleak import BleakClient, BleakScanner
from dbus_fast.aio import MessageBus
from dbus_fast import BusType
from dbus_fast.service import ServiceInterface, method

tty = sys.argv[1]
RX, TX = "6e400002-b5a3-f393-e0a9-e50e24dcca9e", "6e400003-b5a3-f393-e0a9-e50e24dcca9e"
DETECT = b"\xc0\x08\x73\xc0"
fails = 0


def check(name, ok, extra=""):
    global fails
    fails += not ok
    print("PASS" if ok else "FAIL", name, extra, flush=True)


def at(cmd, wait=1.0):
    s = serial.Serial()
    s.port, s.baudrate, s.timeout, s.write_timeout = tty, 115200, 0.3, 3
    s.dtr = s.rts = True
    s.open()
    s.reset_input_buffer()
    s.write((cmd + "\r\n").encode())
    time.sleep(wait)
    r = s.read(8000).decode(errors="replace")
    s.close()
    return r


class Agent(ServiceInterface):
    pin, asked = 0, 0

    def __init__(self):
        super().__init__("org.bluez.Agent1")

    @method()
    def Release(self):
        pass

    @method()
    def RequestPasskey(self, device: "o") -> "u":
        self.asked += 1
        return self.pin

    @method()
    def RequestAuthorization(self, device: "o"):
        pass

    @method()
    def Cancel(self):
        pass


async def find(name):
    return await BleakScanner.find_device_by_filter(lambda d, a: a.local_name == name, timeout=15)


async def talk(c, got, data, wait=1.0):
    got.clear()
    await c.write_gatt_char(RX, data, response=True)
    await asyncio.sleep(wait)
    return b"".join(got)


async def main():
    at("AT+MODE=1", 2)
    name = "RNode " + re.search(r"Bluetooth name: \w+ (\w{4})", at("AT+BT")).group(1)
    dev = await find(name)
    check("RNode identity found in Meshtastic mode", dev is not None)
    if not dev:
        return
    bus = await MessageBus(bus_type=BusType.SYSTEM).connect()
    agent = Agent()
    bus.export("/igigi/agent", agent)
    mgr = bus.get_proxy_object("org.bluez", "/org/bluez", await bus.introspect("org.bluez", "/org/bluez")).get_interface("org.bluez.AgentManager1")
    await mgr.call_register_agent("/igigi/agent", "KeyboardOnly")
    await mgr.call_request_default_agent("/igigi/agent")
    agent.pin = int(re.search(r"PIN: (\d{6})", at("AT+BTPAIR")).group(1))
    got = []
    note = lambda _, d: got.append(bytes(d))
    async with BleakClient(dev, timeout=25) as c:
        await c.pair()
        await c.start_notify(TX, note)
        r = await talk(c, got, DETECT, 1.5)
        check("paired, RNode answers", b"\x08\x46" in r, r.hex())
        m = at("AT+MODE")
        check("board switched to Reticulum by itself", "RETICULUM" in m)
        r = await talk(c, got, DETECT)
        check("session survives AT over USB", b"\x08\x46" in r, r.hex())
    asked = agent.asked
    for n in (1, 2):
        at("AT+MODE=%d" % n)
        subprocess.run(["espflash", "reset", "--skip-update-check", "-a", "watchdog-reset", "--port", tty], capture_output=True, timeout=30)
        await asyncio.sleep(7)
        t = time.time()
        try:
            dev = await find(name)
            async with BleakClient(dev, timeout=25) as c:
                await c.start_notify(TX, note)
                r = await talk(c, got, DETECT)
            check("restart %d: reconnects without a PIN" % n, b"\x08\x46" in r and agent.asked == asked, "%.1f s" % (time.time() - t))
        except Exception as e:
            check("restart %d: reconnects without a PIN" % n, False, repr(e))
    if "keep" not in sys.argv:
        await BleakClient(await find(name)).unpair()


asyncio.run(main())
sys.exit(fails > 0)
