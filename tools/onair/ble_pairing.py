#!/usr/bin/env python3
"""Can a stranger use an Igigi board over Bluetooth? Needs two boards:
one running Igigi, one running examples/ble_probe.rs.

  ble_pairing.py IGIGI_PORT PROBE_PORT MODE [bond|idle|both|open|steal|fixed]    (MODE as in AT+MODE=)

bond: a paired device comes back without a PIN. idle: one that never pairs
is disconnected after 20 s, or a minute with a PIN on the screen. both: one phone paired with the Igigi and the
RNode identity keeps both pairings. open: with NO_PIN set, only the Meshtastic service is open.
steal: a failed new pairing under a paired device's address leaves its keys alone.
fixed: with a fixed PIN set, it is not offered more than three times.
"""
import re, sys, time
import serial


def port(p):
    s = serial.Serial()
    s.port, s.baudrate, s.timeout, s.write_timeout = p, 115200, 0.1, 3
    s.dtr = s.rts = True
    s.open()
    return s


board, probe = port(sys.argv[1]), port(sys.argv[2])
fails = 0


def at(cmd, wait=1.0):
    board.reset_input_buffer()
    board.write((cmd + "\r\n").encode())
    time.sleep(wait)
    return board.read(8000).decode(errors="replace")


def tell(cmd):
    probe.write((cmd + "\n").encode())


def until(pat, secs):
    """Probe output up to a line matching pat."""
    out, end = "", time.time() + secs
    while time.time() < end:
        line = probe.readline().decode(errors="replace")
        if "NimBLE: " not in line and len(line) > 8:
            out += line
        if re.search(pat, out):
            return out
    return out + "\n(timeout)"


def check(name, ok, info=""):
    global fails
    fails += not ok
    print(("PASS " if ok else "FAIL ") + name, flush=True)
    if not ok:
        print(info, flush=True)


def connect():
    tell("d")
    time.sleep(1)
    probe.reset_input_buffer()
    tell("c" + name)
    out = until(r"@discovered", 25)
    check("connects and finds the services", "@discovered true" in out, out)


def attempt():
    tell("t")
    out = until(r"@tried", 12)
    ops = dict(re.findall(r"@op ([wruq]) status (0x\w+)", out))
    return out, ops, "@notified" in out


def refused(what):
    out, ops, notified = attempt()
    ok = len(ops) == 4 and all(v != "0x000" for v in ops.values()) and not notified
    ok = ok and not re.search(r"@op r status \w+ bytes [1-9]", out)
    check(what + ": everything refused, nothing sent", ok, out)


def leave():
    tell("d")
    until(r"@disconnected", 5)
    time.sleep(1.5)


at("AT+MODE=" + sys.argv[3], 3)
info = at("AT+BT")
name = re.search(r"Bluetooth name: (\w+ \w{4})", info).group(1)
bonds = re.search(r"Paired devices: (\d+)", info).group(1)
print("target:", name, "| bonds:", bonds)

extra = sys.argv[4] if len(sys.argv) > 4 else ""


def pair():
    pin = int(re.search(r"PIN: (\d{6})", at("AT+BTPAIR")).group(1))
    connect()
    tell("p")
    until(r"@pin wanted", 10)
    tell("%06d" % pin)
    out = until(r"@encryption|@disconnected", 10)
    check("right PIN is accepted", re.search(r"@encryption status 0\b", out) is not None, out)


def count():
    return int(re.search(r"Paired devices: (\d+)", at("AT+BT")).group(1))


def finish():
    print("bonds after:", count())
    print("RESULT:", "FAILED %d" % fails if fails else "ALL PASS")
    sys.exit(bool(fails))


tell("o")
if extra == "idle":
    tell("k")
    connect()
    t0 = time.time()
    tell("n")  # never answer the PIN question
    out = until(r"@disconnected", 80)
    check("dropped after %d s" % (time.time() - t0), "@disconnected" in out and 10 < time.time() - t0 < 75, out)
    finish()

def returning(mode):
    global name
    at("AT+MODE=" + mode, 3)
    name = re.search(r"Bluetooth name: (\w+ \w{4})", at("AT+BT")).group(1)
    connect()
    out = until(r"@encryption|@pin wanted", 6)
    check(name + " comes back without a PIN", "@encryption status 0" in out and "@pin wanted" not in out, out)


def wrong_pin(pin="654321"):
    connect()
    tell("p")
    until(r"@pin wanted", 6)
    tell(pin)
    return until(r"@encryption|@disconnected", 8)


if extra == "steal":
    tell("k")
    tell("b")
    pair()
    tell("o")  # the probe forgets, the board does not
    until(r"@forgot", 3)
    leave()
    check("paired", count() == int(bonds) + 1)
    out = wrong_pin()
    check("wrong PIN is rejected", "@encryption status 0" not in out, out)
    leave()
    check("the old pairing is still there", count() == int(bonds) + 1)
    pair()  # with the right PIN it is replaced (no bonding: removed)
    leave()
    check("the right PIN replaces it", count() == int(bonds))
    finish()

if extra == "fixed":  # FIXED_PIN 482913 must be set
    tell("k")
    at("AT+BTPAIR")
    for i in range(3):
        wrong_pin()
        leave()
    connect()
    tell("p")
    until(r"@pin wanted", 6)
    tell("482913")
    out = until(r"@encryption|@disconnected", 8)
    check("after three failures the fixed PIN no longer works", "@encryption status 0" not in out, out)
    leave()
    check("Pair Bluetooth brings it back", "482913" in at("AT+BTPAIR"))
    pair()
    leave()
    finish()

if extra == "open":
    tell("k")
    connect()
    out, ops, _ = attempt()
    ok = ops.get("w") == ops.get("r") == "0x000" and ops.get("u") == ops.get("q") == "0x105"
    check("NO_PIN: Meshtastic open, console still closed", ok, out)
    leave()
    finish()

if extra == "both":
    tell("k")
    tell("b")
    for m in "13":
        at("AT+MODE=" + m, 3)
        name = re.search(r"Bluetooth name: (\w+ \w{4})", at("AT+BT")).group(1)
        pair()
        leave()
    check("two pairings stored", count() == int(bonds) + 2)
    for m in "13":
        returning(m)
        leave()
    for m in "13":  # clean up
        returning(m)
        tell("o")
        until(r"@forgot", 3)
        leave()
        pair()
        leave()
        tell("b")
    check("test keys removed again", count() == int(bonds))
    at("AT+MODE=1", 3)
    finish()

if extra == "bond":
    if count() > 5:
        sys.exit("bond table full: this would push out one of your phones")
    tell("k")
    tell("b")
    pair()
    leave()
    check("remembered", count() == int(bonds) + 1)
    connect()
    out = until(r"@encryption|@pin wanted", 6)
    check("comes back without a PIN", "@encryption status 0" in out and "@pin wanted" not in out, out)
    out, ops, notified = attempt()
    check("and can use the board", set(ops.values()) == {"0x000"} and notified, out)
    tell("o")
    until(r"@forgot", 3)
    leave()
    pair()  # without bonding: the board drops the old keys first
    leave()
    check("test keys removed again", count() == int(bonds))
    finish()

# 1. not paired: the board asks for pairing, the probe does not answer
tell("k")
connect()
refused("not paired")
leave()

# 2. pairing that skips the PIN
tell("b")
tell("n")
connect()
tell("p")
out = until(r"@encryption|@disconnected", 6)
print("     pairing without a PIN gave:", re.findall(r"@(?:enc|disc|pair).*", out) or "nothing")
if "@disconnected" not in out:
    refused("asking to pair without a PIN")
    tell("o")
    leave()
check("and it is not remembered", count() == int(bonds))
tell("k")

# 3. wrong PIN
pin = int(re.search(r"PIN: (\d{6})", at("AT+BTPAIR")).group(1))
connect()
tell("p")
until(r"@pin wanted", 10)
tell("%06d" % (100000 + (pin - 100000 + 1) % 900000))
out = until(r"@encryption|@disconnected", 10)
check("wrong PIN is rejected", "@encryption status 0" not in out, out)
if "@disconnected" not in out:
    refused("after a wrong PIN")
    leave()

# 4. right PIN
new = int(re.search(r"PIN: (\d{6})", at("AT+BTPAIR")).group(1))
check("a new PIN every time", new != pin)
connect()
tell("p")
until(r"@pin wanted", 10)
tell("%06d" % new)
out = until(r"@encryption|@disconnected", 10)
check("right PIN is accepted", re.search(r"@encryption status 0\b", out) is not None, out)
out, ops, notified = attempt()
check("paired: reads and writes work", len(ops) == 4 and set(ops.values()) == {"0x000"}, out)
check("paired: the board answers", notified, out)
leave()

after = re.search(r"Paired devices: (\d+)", at("AT+BT")).group(1)
print("bonds after:", after)
print("RESULT:", "FAILED %d" % fails if fails else "ALL PASS")
sys.exit(bool(fails))
