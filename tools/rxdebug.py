#!/usr/bin/env python3
"""Orchestrate the RX-debug capture: watch LunarCore's logs on ttyACM0 while
the real RNode on ttyACM1 transmits known payloads. Assumes LunarCore's radio
was previously left on the RNode test params and logs are unmuted."""
import subprocess, sys, time, os

here = os.path.dirname(os.path.abspath(__file__))
py = sys.executable

mon = subprocess.Popen(
    [py, "-u", os.path.join(here, "monitor.py"), "35"],
    stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)

time.sleep(4)
print("== monitor running, transmitting from real RNode ==", flush=True)
tx = subprocess.run(
    [os.path.join(here, "rnsenv/bin/python"), "-u",
     os.path.join(here, "rawkiss.py"), "send", "/dev/ttyACM1", "seq"],
    capture_output=True, text=True, timeout=40)
print("TX side: %s" % [l for l in tx.stdout.splitlines() if l.startswith("send")], flush=True)

out, _ = mon.communicate(timeout=60)
print("== LunarCore log lines during TX ==")
interesting = [l for l in out.splitlines()
               if any(k in l for k in ("RADIO", "RNODE", "rnode", "CRC", "Protocol", "MT", "IRQ"))]
print("\n".join(interesting) if interesting else "(no radio/protocol lines at all)")
print("== total log lines captured: %d ==" % len(out.splitlines()))
