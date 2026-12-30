#!/usr/bin/env python3
"""Pair this computer's Bluetooth adapter with an Igigi board, as a phone
would: BlueZ asks for the PIN, this script types it.

  ble_pc.py pair IGIGI_PORT MODE     (MODE as in AT+MODE=; PIN read over USB)
  ble_pc.py reconnect IGIGI_PORT MODE
  ble_pc.py upgrade IGIGI_PORT MODE  (paired, but the board asks for a PIN)
  ble_pc.py forget IGIGI_PORT MODE   (on this computer only)
"""
import asyncio, re, sys, time
import serial
from bleak import BleakClient, BleakScanner
from dbus_fast.aio import MessageBus
from dbus_fast import BusType
from dbus_fast.service import ServiceInterface, method

what, tty, mode = sys.argv[1:4]
s = serial.Serial()
s.port, s.baudrate, s.timeout, s.write_timeout = tty, 115200, 0.3, 3
s.dtr = s.rts = True
s.open()


def at(cmd, wait=1.0):
    s.reset_input_buffer()
    s.write((cmd + "\r\n").encode())
    time.sleep(wait)
    return s.read(8000).decode(errors="replace")


class Agent(ServiceInterface):
    pin = 0

    def __init__(self):
        super().__init__("org.bluez.Agent1")

    @method()
    def Release(self):
        pass

    @method()
    def RequestPasskey(self, device: "o") -> "u":
        print("     BlueZ asks for the PIN", flush=True)
        return self.pin

    @method()
    def RequestAuthorization(self, device: "o"):
        pass

    @method()
    def Cancel(self):
        pass


async def main():
    at("AT+MODE=" + mode, 3)
    name = re.search(r"Bluetooth name: (\w+ \w{4})", at("AT+BT")).group(1)
    dev = await BleakScanner.find_device_by_filter(lambda d, a: a.local_name == name, timeout=20)
    if what == "forget":
        if dev:
            await BleakClient(dev).unpair()
        print("forgotten", name)
        return 0
    if not dev:
        print("FAIL", name, "not found")
        return 1
    print("found", name, dev.address)
    bus = await MessageBus(bus_type=BusType.SYSTEM).connect()
    agent = Agent()
    bus.export("/igigi/agent", agent)
    obj = bus.get_proxy_object("org.bluez", "/org/bluez", await bus.introspect("org.bluez", "/org/bluez"))
    mgr = obj.get_interface("org.bluez.AgentManager1")
    await mgr.call_register_agent("/igigi/agent", "KeyboardOnly")
    await mgr.call_request_default_agent("/igigi/agent")
    if what in ("pair", "upgrade"):
        agent.pin = int(re.search(r"PIN: (\d{6})", at("AT+BTPAIR")).group(1))
    t0 = time.time()
    async with BleakClient(dev, timeout=30) as c:
        if what == "pair":
            await c.pair()
        uuid = "6e400002-b5a3-f393-e0a9-e50e24dcca9e"
        got = []
        await c.start_notify("6e400003-b5a3-f393-e0a9-e50e24dcca9e", lambda _, d: got.append(bytes(d)))
        await c.write_gatt_char(uuid, b"\xc0\x08\x73\xc0" if mode == "3" else b"\x16\x03", response=True)
        await asyncio.sleep(1.5)
        ok = bool(got)
        print("PASS" if ok else "FAIL", what, "%.1f s," % (time.time() - t0), "answer", b"".join(got)[:24])
    return not ok


sys.exit(asyncio.run(main()))
