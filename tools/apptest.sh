#!/bin/sh
# Round-trip regression test: talk to the board with each project's own client
# software, back to back with no reset, and check the firmware follows.
# Run after any firmware change and after any upstream release
# (see upstream_check.py). Board on /dev/ttyACM0 (or pass the port), booted.
#
#     tools/apptest.sh [port]
PORT=${1:-/dev/ttyACM0}
cd "$(dirname "$0")" || exit 1
ENV=./testenv
if ! $ENV/bin/python -c "import meshtastic, RNS, meshcore" 2>/dev/null; then
    echo "-- creating $ENV (meshtastic, rns, meshcore)"
    rm -rf $ENV && python3 -m venv $ENV && $ENV/bin/pip install -q meshtastic rns meshcore || exit 1
fi
# The Reticulum config names its port: use a copy pointing at $PORT.
RNSCFG=$(mktemp -d) && sed "s#^\\( *port = \\).*#\\1$PORT#" rnsconfig/config > $RNSCFG/config
trap 'rm -rf "$RNSCFG"' EXIT
fail=0
check() { # name, expected text, command...
    name=$1; want=$2; shift 2
    out=$("$@" 2>&1)
    if printf '%s' "$out" | grep -q -- "$want"; then echo "PASS  $name"
    else echo "FAIL  $name"; printf '%s\n' "$out" | tail -5; fail=1; fi
}
mode() { python3 - "$PORT" <<'PY'
import serial, sys, time
s = serial.Serial(); s.port = sys.argv[1]; s.baudrate = 115200; s.timeout = 0.5
s.dtr = True; s.rts = True; s.open(); time.sleep(1.3); s.reset_input_buffer()
s.write(b"AT+MODE\r\n"); time.sleep(0.7); print(s.read(300).decode("utf-8", "replace"))
PY
}
check "Meshtastic CLI connects"        "Owner:"            timeout 90 $ENV/bin/meshtastic --port $PORT --info
check "Meshtastic CLI sends text"      "Sending text"      timeout 60 $ENV/bin/meshtastic --port $PORT --sendtext "apptest"
check "radio followed to Meshtastic"   "MESHTASTIC"        mode
check "MeshCore library connects"      "DEVICE_INFO"       timeout 60 $ENV/bin/python mclibtest.py $PORT
check "radio followed to MeshCore"     "MESHCORE"          mode
check "Reticulum brings RNode online"  "online : True"     timeout 90 $ENV/bin/python rnsannounce.py $RNSCFG
check "radio followed to Reticulum"    "RETICULUM"         mode
check "back to Meshtastic, no reset"   "Owner:"            timeout 90 $ENV/bin/meshtastic --port $PORT --info
check "back to MeshCore, no reset"     "SELF_INFO"         python3 mcprobe.py $PORT
[ $fail = 0 ] && echo "ALL PASS" || echo "FAILURES"
exit $fail
