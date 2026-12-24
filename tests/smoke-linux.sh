#!/bin/sh
# Run under an isolated Xvfb and D-Bus session, against a disposable HOME.
set -eu
binary=$1
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
base=$(mktemp -d)
export HOME="$base/home" XDG_RUNTIME_DIR="$base/run" XDG_CONFIG_HOME="$base/config" XDG_DATA_HOME="$base/data" XDG_CACHE_HOME="$base/cache"
mkdir -m 700 "$HOME" "$XDG_RUNTIME_DIR" "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME"
app_pid=
server_pid=
cleanup() {
    [ -z "$app_pid" ] || kill "$app_pid" 2>/dev/null || true
    [ -z "$server_pid" ] || kill "$server_pid" 2>/dev/null || true
    rm -rf -- "$base"
}
trap cleanup EXIT
trap 'cat "$base/server.log" "$base/app.log" >&2' HUP INT TERM
printf 'fixture-keyring-password' | gnome-keyring-daemon --unlock --components=secrets
python3 "$here/pairing_fixture.py" >"$base/server.log" 2>&1 & server_pid=$!
wait_for() {
    for i in $(seq 1 45); do
        if "$@"; then return; fi
        sleep 1
    done
    cat "$base/server.log" "$base/app.log" >&2
    return 1
}
launch() {
    "$binary" >"$base/app.log" 2>&1 & app_pid=$!
    # xdotool gives up when another window closes while it looks: ask again.
    for i in $(seq 1 20); do
        window=$(xdotool search --onlyvisible --name '^Downtify$' 2>/dev/null | awk 'NR == 1 {print; exit}')
        [ -z "$window" ] || break
        sleep 1
    done
    if [ -z "$window" ]; then
        echo 'FAIL: no window' >&2
        cat "$base/app.log" >&2
        return 1
    fi
    xdotool windowfocus --sync "$window"
}
# The first screen focuses the server field. After Check, Tab traverses
# the Check button and lands in the pairing code field.
launch
sleep 2
xdotool type 'http://127.0.0.1:18453'
xdotool key Return
wait_for grep -q 'GET /api/server/info HTTP/.* 200' "$base/server.log"
sleep 1
xdotool key Tab Tab
xdotool type 'TEST-1234'
xdotool key Return
wait_for grep -q 'POST /api/auth/pair HTTP/.* 200' "$base/server.log"
wait_for grep -q 'GET /api/v1/library?[^ ]* HTTP/.* 200' "$base/server.log"
settings="$XDG_CONFIG_HOME/dev.george.downtify/settings.json"
grep -q 'fixture-desktop' "$settings"
! grep -q 'fixture-device-token' "$settings"
kill "$app_pid"
wait "$app_pid" || true
app_pid=
# Force only the second launch's library response to satisfy this assertion.
: >"$base/server.log"
launch
wait_for grep -q 'GET /api/v1/library?[^ ]* HTTP/.* 200' "$base/server.log"
! grep -q 'POST /api/auth/pair' "$base/server.log"
printf '%s\n' 'PASS: GUI launch, Linux pairing, authenticated sync, and device credential persistence across restart'
