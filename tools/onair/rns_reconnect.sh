#!/bin/bash
# A host that vanishes with the radio left on, traffic arriving meanwhile,
# then a fresh Reticulum start: must come online first time, every round
# ("ONLINE True after ~2.8 s", no "Could not detect device").
#   tools/onair/rns_reconnect.sh <lunarcore-port> <second-rnode-port> [rounds]
A=${1:?LunarCore port}; B=${2:?second RNode port}; N=${3:-4}
HERE=$(cd "$(dirname "$0")" && pwd); PY=$HERE/../testenv/bin/python
. "$HERE/rnscfg.sh"
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
mkcfg "$T/a" "$A"; mkcfg "$T/b" "$B"
for i in $(seq "$N"); do
    timeout 120 "$PY" "$HERE/rns_server.py" "$T/b" 40 > "$T/server.log" 2>&1 & SP=$!
    python3 "$HERE/rnode_abandon.py" "$A"
    sleep 30
    timeout 60 "$PY" "$HERE/rns_up.py" "$T/a" 2>&1 | grep -a "ONLINE\|rror" | tr '\n' ' '; echo
    wait $SP
done
