#!/bin/bash
# Pair the installed snap with a local test server, under its real confinement.
# Needs an X display, a user session bus, an unlocked keyring and a snap that
# is not allowed to use it yet.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
log=$(mktemp -d)
trap 'kill $(jobs -p) 2>/dev/null || true; tail -n 40 "$log"/*.log' EXIT
python3 "$here/pairing_fixture.py" >"$log/server.log" 2>&1 &
wait_for() { for _ in $(seq 1 45); do grep -q "$1" "$log/server.log" && return; sleep 1; done; echo "missing: $1"; return 1; }
start() {
  snap run downtify-desktop >"$log/app.log" 2>&1 &
  # xdotool gives up when another window closes while it looks: ask again.
  for _ in $(seq 1 60); do
    window=$(xdotool search --onlyvisible --name '^Downtify$' 2>/dev/null | head -n 1)
    [ -z "$window" ] || break
    sleep 1
  done
  xdotool windowfocus --sync "$window"
  sleep 3
}
# The first start of a snap is slow: type again until the page answers.
until_seen() {
  local pattern=$1 text=$2
  for _ in 1 2 3 4 5 6; do
    xdotool key ctrl+a
    xdotool type --delay 40 "$text"
    xdotool key Return
    for _ in $(seq 1 8); do grep -q "$pattern" "$log/server.log" && return; sleep 1; done
  done
  echo "missing: $pattern"; return 1
}
start
until_seen 'GET /api/server/info HTTP/.* 200' 'http://127.0.0.1:18453'
# The code field comes once the keyring has answered.
sleep 6
xdotool key Tab Tab
# The code works once: without access to the keyring it must stay unused.
asked() { grep -c 'GET /api/server/info' "$log/server.log"; }
before=$(asked)
xdotool type --delay 40 'TEST-1234'
xdotool key Return
sleep 8
[ "$(asked)" -gt "$before" ] || { echo 'Pair was not pressed'; exit 1; }
if grep -q 'POST /api/auth/pair' "$log/server.log"; then echo 'the code was used without a keyring'; exit 1; fi
sudo snap connect downtify-desktop:password-manager-service
until_seen 'POST /api/auth/pair HTTP/.* 200' 'TEST-1234'
wait_for 'GET /api/v1/library?[^ ]* HTTP/.* 200'
pkill -f usr/bin/downtify-desktop
sleep 2
: >"$log/server.log"
start
wait_for 'GET /api/v1/library?[^ ]* HTTP/.* 200'
echo 'PASS: the snap starts, pairs and finds its access key again after a restart'
