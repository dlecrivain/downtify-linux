#!/bin/bash
# Pair the installed snap with a local test server, under its real confinement.
# Needs an X display, a user session bus and an unlocked keyring.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
log=$(mktemp -d)
trap 'kill $(jobs -p) 2>/dev/null || true; tail -n 40 "$log"/*.log' EXIT
python3 "$here/pairing_fixture.py" >"$log/server.log" 2>&1 &
wait_for() { for _ in $(seq 1 45); do grep -q "$1" "$log/server.log" && return; sleep 1; done; echo "missing: $1"; return 1; }
start() {
  snap run downtify-desktop >"$log/app.log" 2>&1 &
  window=$(timeout 60 xdotool search --sync --onlyvisible --name '^Downtify$' | head -n 1)
  xdotool windowfocus --sync "$window"
  sleep 3
}
start
xdotool type 'http://127.0.0.1:18453'
xdotool key Return
wait_for 'GET /api/server/info HTTP/.* 200'
sleep 1
xdotool key Tab Tab
xdotool type 'TEST-1234'
xdotool key Return
wait_for 'POST /api/auth/pair HTTP/.* 200'
wait_for 'GET /api/v1/library?[^ ]* HTTP/.* 200'
pkill -f usr/bin/downtify-desktop
sleep 2
: >"$log/server.log"
start
wait_for 'GET /api/v1/library?[^ ]* HTTP/.* 200'
echo 'PASS: the snap starts, pairs and finds its access key again after a restart'
