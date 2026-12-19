#!/usr/bin/env python3
"""Raw MeshCore companion-protocol probe over USB serial.

Speaks the same framing the MeshCore apps use on a serial link
(app -> radio: '<' len16 frame, radio -> app: '>' len16 frame) and walks
through the commands an app sends when it connects. No MeshCore software is
needed on the host, so this shows exactly what the firmware answers.

    python3 tools/mcprobe.py [port] [--send "text for the Public channel"]
"""
import struct, sys, time, serial

PORT = next((a for a in sys.argv[1:] if a.startswith("/dev/")), "/dev/ttyACM0")
SEND = sys.argv[sys.argv.index("--send") + 1] if "--send" in sys.argv else None

s = serial.Serial()
s.port, s.baudrate, s.timeout = PORT, 115200, 0.05
s.dtr = True
s.rts = True
s.open()
time.sleep(0.3)
s.reset_input_buffer()

rxbuf = b""

def frames(wait):
    """Yield frames received within `wait` seconds."""
    global rxbuf
    end = time.time() + wait
    while time.time() < end:
        rxbuf += s.read(512)
        while True:
            i = rxbuf.find(b">")
            if i < 0:
                rxbuf = b""
                break
            if len(rxbuf) < i + 3:
                rxbuf = rxbuf[i:]
                break
            n = rxbuf[i + 1] | (rxbuf[i + 2] << 8)
            if n == 0 or n > 176:
                rxbuf = rxbuf[i + 1:]
                continue
            if len(rxbuf) < i + 3 + n:
                rxbuf = rxbuf[i:]
                break
            f = rxbuf[i + 3:i + 3 + n]
            rxbuf = rxbuf[i + 3 + n:]
            yield f

def cmd(data, wait=0.6, quiet=False):
    s.write(b"<" + struct.pack("<H", len(data)) + data)
    out = list(frames(wait))
    if not quiet:
        for f in out:
            print("   <- %02x %s" % (f[0], describe(f)))
    return out

def cstr(b):
    return b.split(b"\0")[0].decode("utf-8", "replace")

def describe(f):
    c = f[0]
    if c == 0: return "OK"
    if c == 1: return "ERR code %d" % f[1]
    if c == 13:
        return "DEVICE_INFO proto=%d max_contacts=%d channels=%d build=%r model=%r ver=%r" % (
            f[1], f[2] * 2, f[3], cstr(f[8:20]), cstr(f[20:60]), cstr(f[60:80]))
    if c == 5:
        freq, bw = struct.unpack_from("<II", f, 48)
        return "SELF_INFO txp=%d/%d key=%s.. freq=%.3fMHz bw=%.1fkHz sf=%d cr=%d name=%r" % (
            f[2], f[3], f[4:10].hex(), freq / 1000, bw / 1000, f[56], f[57], f[58:].decode("utf-8", "replace"))
    if c == 2: return "CONTACTS_START count=%d" % struct.unpack_from("<I", f, 1)
    if c == 3: return "CONTACT %s.. type=%d path_len=%d name=%r" % (f[1:7].hex(), f[33], f[35], cstr(f[100:132]))
    if c == 4: return "END_OF_CONTACTS"
    if c == 9: return "CURR_TIME %d" % struct.unpack_from("<I", f, 1)
    if c == 10: return "NO_MORE_MESSAGES"
    if c == 12: return "BATT %dmV" % struct.unpack_from("<H", f, 1)
    if c == 18: return "CHANNEL_INFO idx=%d name=%r key=%s" % (f[1], cstr(f[2:34]), f[34:50].hex())
    if c == 6: return "SENT flood=%d ack=%s timeout=%dms" % (f[1], f[2:6].hex(), struct.unpack_from("<I", f, 6)[0])
    if c == 16: return "CONTACT_MSG snr=%.2f from=%s text=%r" % (struct.unpack_from("b", f, 1)[0] / 4, f[4:10].hex(), f[16:].decode("utf-8", "replace"))
    if c == 17: return "CHANNEL_MSG snr=%.2f ch=%d text=%r" % (struct.unpack_from("b", f, 1)[0] / 4, f[4], f[11:].decode("utf-8", "replace"))
    if c == 24: return "STATS type=%d %s" % (f[1], f[2:].hex())
    if c == 11: return "EXPORT_CONTACT %d bytes" % (len(f) - 1)
    if c == 0x80: return "PUSH advert from %s.." % f[1:7].hex()
    if c == 0x82: return "PUSH send confirmed ack=%s trip=%dms" % (f[1:5].hex(), struct.unpack_from("<I", f, 5)[0])
    if c == 0x83: return "PUSH messages waiting"
    if c == 0x88: return "PUSH rx log snr=%.2f rssi=%d len=%d" % (struct.unpack_from("b", f, 1)[0] / 4, struct.unpack_from("b", f, 2)[0], len(f) - 3)
    if c == 0x8A: return "PUSH new advert %s.. name=%r" % (f[1:7].hex(), cstr(f[100:132]))
    return f[1:].hex()

print("-> DEVICE_QUERY");      cmd(bytes([22, 3]))
print("-> APP_START");         cmd(bytes([1, 3]) + b"      mcprobe")
print("-> SET_DEVICE_TIME");   cmd(bytes([6]) + struct.pack("<I", int(time.time())))
print("-> GET_DEVICE_TIME");   cmd(bytes([5]))
print("-> GET_CONTACTS");      cmd(bytes([4]), wait=1.5)
for i in range(2):
    print("-> GET_CHANNEL %d" % i); cmd(bytes([31, i]))
print("-> GET_BATT");          cmd(bytes([20]))
print("-> EXPORT_CONTACT (self)"); cmd(bytes([17]))
print("-> SEND_SELF_ADVERT (flood)"); cmd(bytes([7, 1]), wait=2.0)
if SEND:
    print("-> SEND_CHANNEL_TXT_MSG %r" % SEND)
    cmd(bytes([3, 0, 0]) + struct.pack("<I", int(time.time())) + SEND.encode(), wait=3.0)
print("-> SYNC_NEXT_MESSAGE"); cmd(bytes([10]))
for t in range(3):
    print("-> GET_STATS %d" % t); cmd(bytes([56, t]))
print("-- listening 5 s for pushes --")
for f in frames(5):
    print("   <- %02x %s" % (f[0], describe(f)))
s.close()
