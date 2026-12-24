# Downtify Desktop on Linux

Linux preview based on the `mrcool5556/downtify-windows` desktop client (base release 0.6.7, `2cdf220`, AGPL-3.0). This is a Tauri/Rust **client** for an existing Downtify server, not a new server. No Electron, no server-side changes, and no server address or pairing data baked in. The main test system is ZorinOS 18 (Ubuntu 24.04 base, GNOME on Wayland). Fresh Linux installs use Downtify’s black-and-green theme. Saved theme choices are preserved; select **Settings → Theme → Downtify** to switch back.

## Install and pair

On Debian-family systems, download the Intel/AMD `.deb` from [Releases](https://github.com/dlecrivain/downtify-linux/releases/latest) and run `sudo apt install ./Downtify_*_amd64.deb` from its download folder. Include `./` so APT reads the local file. Launch Downtify from the app menu, enter your server URL, select **Check**, then enter the one-time code from the server’s **Settings → Apps → Pair a phone**. Linux stores credentials in the system Secret Service. If pairing reports a keyring error, unlock or enable that service in your desktop session before requesting a new code. Uninstall with `sudo apt remove downtify`; this does not remove your library or app data.

## Build and test

Use an environment with Rust stable, Node 24+, pnpm 10, and `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libdbus-1-dev`. From the repo root:

```sh
pnpm install --frozen-lockfile
node --test tests/*.test.mjs
pnpm tauri build --ci --bundles deb -- --locked
```

This builds for the machine’s native architecture. Output: `src-tauri/target/release/bundle/deb/`. `.github/workflows/linux.yml` runs the tests and the same amd64 build for every pull request, and publishes the package in Releases for every `v*` tag. To exercise the GUI and credential round-trip with an isolated loopback fixture, run `xvfb-run -a dbus-run-session -- sh tests/smoke-linux.sh /absolute/path/to/downtify-desktop` with `xvfb`, `xdotool`, `dbus-x11`, `gnome-keyring`, and Python installed. The smoke test uses a throwaway desktop profile. It is not a test of live audio or of the user’s production library.

## Snap package

`snap/snapcraft.yaml` repacks the Debian package for the Snap Store, so both ship the same program. `.github/workflows/linux.yml` builds it, installs it with its confinement and runs `tests/smoke-snap.sh`. To build it locally, copy the `.deb` to `snap/local/downtify.deb` and run `snapcraft`.

Reading the access key from the desktop keyring needs a permission: `sudo snap connect downtify-desktop:password-manager-service`.

## Downloaded songs

WebKitGTK plays sound from ordinary web addresses only, so `src-tauri/src/sound.rs` serves the downloaded songs to the player over HTTP. It listens on `127.0.0.1` alone, on a free port, under an address with a random part that changes at every start.

## System media controls

WebKitGTK publishes the browser's Media Session over MPRIS, so `src/mediaSession.ts` only describes the song and answers the buttons; there is no native code. The desktop loads the cover itself, from an address signed by the server. To see what is published while a song plays: `busctl --user list | grep mpris`.

## Troubleshooting: the window stays empty

If the window opens but shows nothing and `WebKitWebProcess` uses a full CPU core, look for a font without a family name. WebKitGTK 2.52 never finishes reading such a font, in any application. This was seen on ZorinOS 18, which installs the OpenDyslexic fonts by default:

```sh
fc-list --format '%{file}|%{family}\n' | awk -F'|' '$2 == ""'
```

The file itself can be fine: a program with a newer fontconfig can write incomplete entries for WOFF files to `~/.cache/fontconfig`. Exclude the listed files with a rule in `~/.config/fontconfig/conf.d/10-reject-fonts.conf`, then start Downtify again:

```xml
<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <selectfont>
    <rejectfont><glob>/usr/share/fonts/woff/opendyslexic/*</glob></rejectfont>
  </selectfont>
</fontconfig>
```

## Out of scope for this preview

Installing updates from inside the app, taskbar preview buttons, full browser-player feature parity, and a macOS installer. Windows integration and installer are unchanged. The app announces new versions and opens the download page; the distro package installer installs them.
