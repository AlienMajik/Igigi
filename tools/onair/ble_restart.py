#!/usr/bin/env python3
"""Does a phone get back in after the board restarts? The probe board
(examples/ble_probe.rs) plays a phone with a changing random address, pairs
with the RNode identity, restarts Igigi and connects again without a PIN.
Leaves a pairing on both boards: back up and restore their settings.
  ble_restart.py IGIGI_PORT PROBE_PORT [pairings before the restart, default 1]
"""
import re, subprocess, sys, time
import serial

ports, rounds = sys.argv[1:3], int(sys.argv[3]) if len(sys.argv) > 3 else 1


def port(p):
    for _ in range(40):
        try:
            s = serial.Serial()
            s.port, s.baudrate, s.timeout, s.write_timeout = p, 115200, 0.2, 3
            s.dtr = s.rts = True
            s.open()
            return s
        except OSError:
            time.sleep(0.25)
    sys.exit("no port " + p)


def at(cmd, wait=0.8):
    s = port(ports[0])
    s.reset_input_buffer()
    s.write((cmd + "\r\n").encode())
    time.sleep(wait)
    r = s.read(8000).decode(errors="replace")
    s.close()
    return r


probe = port(ports[1])
tell = lambda c: probe.write((c + "\n").encode())
probe.write(b"\n")  # ends whatever the flasher left


def until(pat, secs):
    out, end = "", time.time() + secs
    while time.time() < end and not re.search(pat, out):
        out += probe.readline().decode(errors="replace")
    return out


at("AT+MODE=3", 2)
name = "RNode " + re.search(r"Bluetooth name: \w+ (\w{4})", at("AT+BT")).group(1)
tell("r")
until("@phone-like", 3)


def connect():
    probe.reset_input_buffer()
    tell("c" + name)
    out = until(r"@discovered", 20)
    if "@address random true" not in out:
        print("FAIL the probe did not use a random address", out)
        return False
    return "@discovered true" in out


def paired():
    return re.search(r"Paired devices: (\d+)", at("AT+BT")).group(1)


fails = 0
for n in range(rounds):
    if n or connect():
        tell("o")  # the phone forgets the board; the board keeps its side
        until("@forgot", 3)
        tell("d")
        until("@disconnected", 5)
        tell("r")
        until("@phone-like", 3)
    pin = re.search(r"PIN: (\d{6})", at("AT+BTPAIR")).group(1)
    ok = connect()
    tell("p")
    until("@pin wanted", 8)
    tell(pin)
    ok = ok and "@encryption status 0" in until(r"@encryption|@disconnected", 8)
    print("PASS" if ok else "FAIL", "pairing", n + 1, "| board has", paired(), flush=True)
    fails += not ok
subprocess.run(["espflash", "reset", "--skip-update-check", "-a", "watchdog-reset", "--port", ports[0]], capture_output=True, timeout=30)
until("@disconnected", 8)
time.sleep(6)
t = time.time()
for tries in range(1, 4):  # phones try again too
    ok = connect()
    if ok:
        break
    tell("d")
    time.sleep(1)
tell("p")
out = until(r"@encryption|@disconnected|@pin", 10)
ok = ok and "@encryption status 0" in out
print("PASS" if ok else "FAIL", "after a restart: back in without a PIN (try %d, %.0f s) | board has" % (tries, time.time() - t), paired(), "" if ok else out, flush=True)
tell("d")
sys.exit(fails + (not ok) > 0)
