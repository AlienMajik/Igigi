#!/usr/bin/env python3
"""Raw RNode/KISS driver for OTA debugging with known payloads.

Bypasses RNS entirely: configures the radio over KISS, then either listens
(printing every CMD_DATA frame's length + hex) or transmits deterministic
test payloads (including escape-heavy ones full of 0xC0/0xDB).

Usage:
  rawkiss.py listen <port> [seconds]
  rawkiss.py send   <port> [pattern]   pattern: seq | fend | fesc | mixed
  rawkiss.py stats  <port>             read STAT_RX/STAT_TX/last RSSI
"""
import sys, time, serial

FEND, FESC, TFEND, TFESC = 0xC0, 0xDB, 0xDC, 0xDD
CMD_DATA, CMD_FREQ, CMD_BW, CMD_TXP, CMD_SF, CMD_CR = 0x00, 0x01, 0x02, 0x03, 0x04, 0x05
CMD_RADIO_STATE, CMD_DETECT = 0x06, 0x08
CMD_STAT_RX, CMD_STAT_TX, CMD_STAT_RSSI, CMD_STAT_SNR = 0x21, 0x22, 0x23, 0x24

import os
FREQ = int(os.environ.get("FREQ", "914875000"))
BW = int(os.environ.get("BW", "250000"))
SF = int(os.environ.get("SF", "8"))
CR = 5
TXP = int(os.environ.get("TXP", "14"))


def esc(data):
    out = bytearray()
    for b in data:
        if b == FEND:
            out += bytes([FESC, TFEND])
        elif b == FESC:
            out += bytes([FESC, TFESC])
        else:
            out.append(b)
    return bytes(out)


def frame(cmd, data=b""):
    return bytes([FEND, cmd]) + esc(bytes(data)) + bytes([FEND])


def open_port(port):
    s = serial.Serial()
    s.port = port
    s.baudrate = 115200
    s.timeout = 0.2
    s.dtr = True
    s.rts = True
    s.open()
    return s


def read_frames(ser, duration, on_frame):
    buf, in_frame, escd = bytearray(), False, False
    text = bytearray()  # bytes outside KISS frames = firmware log output

    def flush_text():
        if text:
            for line in text.decode("utf-8", "replace").splitlines():
                line = line.strip()
                if line:
                    print("  log| %s" % line)
            text.clear()

    end = time.time() + duration
    while time.time() < end:
        chunk = ser.read(256)
        for b in chunk:
            if b == FEND:
                flush_text()
                if in_frame and len(buf) >= 1:
                    on_frame(buf[0], bytes(buf[1:]))
                buf, in_frame, escd = bytearray(), True, False
            elif in_frame:
                if escd:
                    buf.append(FEND if b == TFEND else FESC if b == TFESC else b)
                    escd = False
                elif b == FESC:
                    escd = True
                else:
                    buf.append(b)
            else:
                text.append(b)
    flush_text()


def configure(ser):
    ser.write(frame(CMD_DETECT, [0x08]))
    ser.write(frame(CMD_FREQ, FREQ.to_bytes(4, "big")))
    ser.write(frame(CMD_BW, BW.to_bytes(4, "big")))
    ser.write(frame(CMD_TXP, [TXP]))
    ser.write(frame(CMD_SF, [SF]))
    ser.write(frame(CMD_CR, [CR]))
    ser.write(frame(CMD_RADIO_STATE, [0x01]))
    time.sleep(0.5)
    # drain config echoes
    got = []
    read_frames(ser, 1.0, lambda c, d: got.append((c, d.hex())))
    print("config echoes: %s" % got)


def payload(pattern):
    if pattern == "seq":
        return bytes(range(167))
    if pattern == "fend":
        return bytes([FEND] * 167)
    if pattern == "fesc":
        return bytes([FESC] * 167)
    if pattern == "mixed":
        return (bytes([FEND, FESC, 0x41]) * 56)[:167]
    raise SystemExit("unknown pattern %r" % pattern)


def burst(ser, count=8, size=24, gap=1.2):
    """Send `count` indexed frames; frame i's payload is [i]*size. Lets the
    OTA listener and STAT_TX show exactly which frames survive."""
    for i in range(count):
        p = bytes([i] * size)
        ser.write(frame(CMD_DATA, p))
        print("burst frame %d sent (len=%d)" % (i, size), flush=True)
        time.sleep(gap)
    time.sleep(1)


def main():
    mode, port = sys.argv[1], sys.argv[2]
    ser = open_port(port)
    if mode == "listen":
        duration = float(sys.argv[3]) if len(sys.argv) > 3 else 60.0
        configure(ser)
        print("listening %.0fs on %s ..." % (duration, port))
        n = [0]

        def on_frame(cmd, data):
            if cmd == CMD_DATA:
                n[0] += 1
                print("DATA #%d len=%d head=%s tail=%s" % (
                    n[0], len(data), data[:8].hex(), data[-8:].hex()))
            elif cmd == CMD_STAT_RSSI and len(data) == 1:
                print("  rssi=%d dBm" % (data[0] - 157))
            elif cmd == CMD_STAT_SNR and len(data) == 1:
                snr = data[0] if data[0] < 128 else data[0] - 256
                print("  snr=%.1f dB" % (snr * 0.25))
            elif cmd in (CMD_STAT_RX, CMD_STAT_TX) and len(data) == 4:
                # Stock RNode reply: one 4-byte big-endian counter.
                # (v1.2.5 firmware sent 17/8-byte debug payloads instead;
                # those fall through to the hex dump below.)
                which = "rx" if cmd == CMD_STAT_RX else "tx"
                print("  stat_%s=%d" % (which, int.from_bytes(data, "big")))
            else:
                print("cmd=0x%02X len=%d %s" % (cmd, len(data), data[:24].hex()))

        # Poll STAT_RX every 5s as a keepalive/progress counter.
        end = time.time() + duration
        while time.time() < end:
            ser.write(frame(CMD_STAT_RX))
            read_frames(ser, min(5.0, max(0.1, end - time.time())), on_frame)
        print("total DATA frames: %d" % n[0])
    elif mode == "send":
        pattern = sys.argv[3] if len(sys.argv) > 3 else "seq"
        configure(ser)
        if pattern == "burst":
            burst(ser)
        else:
            p = payload(pattern)
            for i in range(3):
                print("send #%d pattern=%s len=%d" % (i + 1, pattern, len(p)))
                ser.write(frame(CMD_DATA, p))
                time.sleep(3)
            time.sleep(1)
    elif mode == "stats":
        ser.write(frame(CMD_STAT_RX))
        ser.write(frame(CMD_STAT_TX))
        ser.write(frame(CMD_STAT_RSSI))
        read_frames(ser, 1.5, lambda c, d: print("stat 0x%02X = %s" % (c, d.hex())))
    ser.close()


if __name__ == "__main__":
    main()
