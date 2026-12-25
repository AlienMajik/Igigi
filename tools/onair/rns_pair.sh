#!/bin/bash
# Two-node Reticulum test over the air: LunarCore (client) against a second
# RNode (server). Announces both ways, a link, 20/200/380-byte packets with
# proofs and echoes, and a 3000-byte resource transfer. Expect all PASS.
#   tools/onair/rns_pair.sh <lunarcore-port> <second-rnode-port>
A=${1:?LunarCore port}; B=${2:?second RNode port}
HERE=$(cd "$(dirname "$0")" && pwd); PY=$HERE/../testenv/bin/python
. "$HERE/rnscfg.sh"
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
mkcfg "$T/a" "$A"; mkcfg "$T/b" "$B"
timeout 200 "$PY" "$HERE/rns_server.py" "$T/b" 110 > "$T/server.log" 2>&1 & SP=$!
sleep 8
timeout 180 "$PY" "$HERE/rns_client.py" "$T/a" 2>&1 | grep -a "PASS\|FAIL\|CLIENT\|link RTT\|transfer\|rror"
wait $SP   # the server must be gone before anything else opens its port
grep -a "SERVER" "$T/server.log" | sort | uniq -c
