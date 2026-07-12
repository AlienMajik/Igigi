#!/usr/bin/env python3
"""Read Heltec V4 native-USB CDC across a reset/re-enumeration.

Opens with dtr=True, rts=True (matches the kernel's own open state so we don't
glitch the chip into download mode). Retries the open while the device
re-enumerates after the watchdog reset. Prints host arrival time alongside each
line; the firmware's own ESP-IDF "(ms)" timestamps are what actually matter.
"""
import sys, time, serial

PORT = "/dev/ttyACM0"
DURATION = float(sys.argv[1]) if len(sys.argv) > 1 else 45.0

t_start = time.time()
ser = None
# Retry the open until the device comes back from re-enumeration.
while time.time() - t_start < 20:
    try:
        s = serial.Serial()
        s.port = PORT
        s.baudrate = 115200
        s.timeout = 0.2
        # Set the control lines *before* open so we don't toggle them on open.
        s.dtr = True
        s.rts = True
        s.open()
        ser = s
        break
    except (serial.SerialException, OSError):
        time.sleep(0.05)

if ser is None:
    print("!! could not open %s" % PORT)
    sys.exit(1)

t_open = time.time()
print("== opened %s after %.2fs ==" % (PORT, t_open - t_start))

buf = b""
end = time.time() + DURATION
while time.time() < end:
    try:
        chunk = ser.read(4096)
    except (serial.SerialException, OSError) as e:
        print("!! read error: %s" % e)
        break
    if not chunk:
        continue
    buf += chunk
    while b"\n" in buf:
        line, buf = buf.split(b"\n", 1)
        txt = line.decode("utf-8", "replace").rstrip("\r")
        print("[host +%7.3f] %s" % (time.time() - t_open, txt), flush=True)

if buf:
    print("[host tail] %s" % buf.decode("utf-8", "replace"))
ser.close()
