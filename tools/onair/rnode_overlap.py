"""Listen-before-talk with long packets. The second RNode sends 250 bytes and
Igigi is handed a packet 3 s into it (a 250-byte packet lasts ~6.5 s at
SF11/125 kHz CR 4/8): it must wait, and both packets must arrive.
  SF=11 CR=8 tools/testenv/bin/python tools/onair/rnode_overlap.py <lunarcore-port> <rnode-port> [rounds]"""
import os, sys, time
rounds = int(sys.argv[3]) if len(sys.argv) > 3 else 3
sys.argv = [sys.argv[0], sys.argv[1], sys.argv[2], "2", ""]
src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "rnode_rawpair.py")).read()
exec(src.split("for size in")[0])  # its framing and radio setup
for i in range(rounds):
    a, b = os.urandom(20), os.urandom(250)
    for r in (A, B): r.pump(); r.frames.clear()
    t = time.time(); B.s.write(enc(0, b)); sent = False
    while time.time() - t < 16:
        if not sent and time.time() - t > 3: A.s.write(enc(0, a)); sent = True
        A.pump(); B.pump()
    print("round %d: long packet %s, waiting packet %s" % (i + 1,
        "PASS" if (0, b) in A.frames else "FAIL", "PASS" if (0, a) in B.frames else "FAIL"), flush=True)
for r in (A, B): r.s.write(enc(0x06, [0])); r.s.write(enc(0x0A, [0xFF]))
