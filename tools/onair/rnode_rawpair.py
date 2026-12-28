import serial, sys, time, os
FEND, FESC = 0xC0, 0xDB
# Radio settings, overridable: FREQ BW SF CR, WAIT (seconds per packet),
# N (packets per size), LDRO=0/1 (forces it on Igigi only, as a control).
E = lambda k, v: int(os.environ.get(k, v))
def enc(cmd, data):
    out = bytearray([FEND, cmd])
    for b in data:
        if b == FEND: out += bytes([FESC, 0xDC])
        elif b == FESC: out += bytes([FESC, 0xDD])
        else: out.append(b)
    out.append(FEND); return bytes(out)
class R:
    def __init__(s, port, name):
        s.name = name; s.s = serial.Serial(); s.s.port = port; s.s.baudrate = 115200; s.s.timeout = 0.05; s.s.dtr = False; s.s.rts = False; s.s.open(); s.buf = bytearray(); s.frames = []
    def pump(s):
        s.buf += s.s.read(4096)
        while True:
            try: i = s.buf.index(FEND)
            except ValueError: s.buf.clear(); return
            try: j = s.buf.index(FEND, i + 1)
            except ValueError:
                del s.buf[:i]; return
            raw = s.buf[i + 1:j]; del s.buf[:j]
            if not raw: continue
            d = bytearray(); k = 1
            while k < len(raw):
                if raw[k] == FESC and k + 1 < len(raw): d.append(FEND if raw[k + 1] == 0xDC else FESC); k += 2
                else: d.append(raw[k]); k += 1
            s.frames.append((raw[0], bytes(d)))
    def cfg(s, txp):
        time.sleep(3); s.s.write(enc(0x08, [0x73])); time.sleep(0.5)
        for c, d in ((0x01, E('FREQ', 914875000).to_bytes(4, 'big')), (0x02, E('BW', 125000).to_bytes(4, 'big')), (0x03, [txp]), (0x04, [E('SF', 8)]), (0x05, [E('CR', 5)]), (0x06, [1])):
            s.s.write(enc(c, d)); time.sleep(0.25)
        time.sleep(1); s.pump()
        errs = [f for f in s.frames if f[0] == 0x90]; st = [f for f in s.frames if f[0] == 0x06]
        print(s.name, "radio state", st[-1][1].hex() if st else None, "errors", errs); s.frames.clear()
def trial(src, dst, size, n=E('N', 3)):
    ok = 0; info = ""
    for i in range(n):
        p = os.urandom(size); dst.pump(); dst.frames.clear(); src.pump(); src.frames.clear()
        src.s.write(enc(0x00, p)); t = time.time(); got = False
        while time.time() - t < E('WAIT', 4):
            dst.pump(); src.pump()
            for c, d in dst.frames:
                if c == 0x00:
                    got = True; info = "ok" if d == p else "DIFF len %d" % len(d)
            if got: break
        ok += got and info == "ok"
        e = [d.hex() for c, d in src.frames + dst.frames if c == 0x90]
        if e: info += " ERR " + ",".join(e)
        time.sleep(0.4)
    rs = [d[0] - 157 for c, d in dst.frames if c == 0x23]
    return ok, n, info, rs[-1] if rs else None
A = R(sys.argv[1], "Igigi"); B = R(sys.argv[2], "stock"); txp = int(sys.argv[3])
A.cfg(txp); B.cfg(txp)
if "LDRO" in os.environ: A.s.write(enc(0x15, [E("LDRO", 0)])); time.sleep(1)
for size in [int(x) for x in sys.argv[4].split(",")]:
    print("%4d bytes  Igigi->stock %s   stock->Igigi %s" % (size, trial(A, B, size), trial(B, A, size)), flush=True)
for r in (A, B): r.s.write(enc(0x06, [0])); r.s.write(enc(0x0A, [0xFF]))
