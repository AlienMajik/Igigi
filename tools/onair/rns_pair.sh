#!/bin/bash
# Two-node Reticulum test over the air: Igigi (client) against a second
# RNode (server). Announces both ways, a link, 20/200/380-byte packets with
# proofs and echoes, and a 3000-byte resource transfer. Expect all PASS.
#   tools/onair/rns_pair.sh <lunarcore-port> <second-rnode-port>
# At SF11/125 kHz:  SF=11 CR=8 PWAIT=60 RES=1000 ANN=40 SRV=200 tools/onair/rns_pair.sh ...
A=${1:?Igigi port}; B=${2:?second RNode port}
HERE=$(cd "$(dirname "$0")" && pwd); PY=$HERE/../testenv/bin/python
. "$HERE/rnscfg.sh"
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
mkcfg "$T/a" "$A"; mkcfg "$T/b" "$B"
timeout $((${SRV:-110} + 90)) "$PY" "$HERE/rns_server.py" "$T/b" ${SRV:-110} > "$T/server.log" 2>&1 & SP=$!
sleep 8
timeout ${SRV:-180} "$PY" -u "$HERE/rns_client.py" "$T/a" 2>&1 | grep -a "PASS\|FAIL\|CLIENT\|link RTT\|transfer\|rror"
wait $SP   # the server must be gone before anything else opens its port
grep -a "SERVER" "$T/server.log" | sort | uniq -c
