#!/usr/bin/env python3
"""Smoke-test LunarCore over native USB after the crypto change.

Exercises the protocol auto-detect + AT handler. The board must already be
booted (give it ~8s after reset).
"""
import sys, time, serial

PORT = "/dev/ttyACM0"

s = serial.Serial()
s.port = PORT
s.baudrate = 115200
s.timeout = 1.0
s.dtr = True
s.rts = True
s.open()
time.sleep(0.3)
s.reset_input_buffer()

def probe(name, payload, wait=1.5):
    s.reset_input_buffer()
    s.write(payload)
    s.flush()
    time.sleep(wait)
    data = s.read(4096)
    print("--- %s ---" % name)
    print("  tx: %r" % payload)
    print("  rx: %r" % data)
    return data

results = {}
for cmd in [b"ATI\r\n", b"AT+NODEID\r\n", b"AT+STATUS\r\n", b"AT+MAC\r\n", b"AT+RSSI\r\n"]:
    r = probe(cmd.decode().strip(), cmd)
    results[cmd.decode().strip()] = r

s.close()

ok = sum(1 for v in results.values() if v)
print("\n== %d/%d AT commands answered ==" % (ok, len(results)))
sys.exit(0 if ok == len(results) else 1)
