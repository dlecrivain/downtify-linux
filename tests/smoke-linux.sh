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
fail() {
    cat "$base/server.log" "$base/app.log" >&2
    # Shown on the page of the GitHub run.
    echo "::error title=Start test::$1. App: $(tail -c 500 "$base/app.log" | tr '\n' ' ')"
    exit 1
}
# seen <seconds> <pattern>: has the server been asked for this?
seen() {
    for _ in $(seq 1 "$1"); do
        if grep -q "$2" "$base/server.log"; then return 0; fi
        sleep 1
    done
    return 1
}
launch() {
    "$binary" >"$base/app.log" 2>&1 & app_pid=$!
    # xdotool gives up when another window closes while it looks: ask again.
    for _ in $(seq 1 45); do
        window=$(xdotool search --onlyvisible --name '^Downtify$' 2>/dev/null | awk 'NR == 1 {print; exit}')
        [ -z "$window" ] || break
        sleep 1
    done
    [ -n "$window" ] || fail 'No window'
    xdotool windowfocus --sync "$window"
}
stop() {
    kill "$app_pid"
    wait "$app_pid" || true
    app_pid=
}
library='GET /api/v1/library?[^ ]* HTTP/.* 200'
# The window shows before its page is ready, and keys typed meanwhile are lost.
# The first screen focuses the server field: type the address until it is asked.
check_server() {
    for _ in $(seq 1 10); do
        xdotool key ctrl+a
        xdotool type 'http://127.0.0.1:18453'
        xdotool key Return
        if seen 5 'GET /api/server/info HTTP/.* 200'; then return 0; fi
    done
    fail 'The server address was never asked for'
}
# The code field comes once the keyring has answered. After Check, Tab goes
# over the Check button to that field; too early, start again more slowly.
paired=
for pause in 2 5 12; do
    launch
    check_server
    sleep "$pause"
    xdotool key Tab Tab
    xdotool type 'TEST-1234'
    xdotool key Return
    if seen 10 'POST /api/auth/pair HTTP/.* 200'; then paired=1; break; fi
    stop
    : >"$base/server.log"
done
[ -n "$paired" ] || fail 'The pairing code was never sent'
seen 45 "$library" || fail 'No synchronisation after pairing'
settings="$XDG_CONFIG_HOME/dev.george.downtify/settings.json"
grep -q 'fixture-desktop' "$settings"
! grep -q 'fixture-device-token' "$settings"
stop
# Force only the second launch's library response to satisfy this assertion.
: >"$base/server.log"
launch
seen 45 "$library" || fail 'No synchronisation after a restart'
! grep -q 'POST /api/auth/pair' "$base/server.log"
printf '%s\n' 'PASS: GUI launch, Linux pairing, authenticated sync, and device credential persistence across restart'
