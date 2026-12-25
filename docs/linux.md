# Downtify Desktop on Linux

Linux preview based on the `mrcool5556/downtify-windows` desktop client (base release 0.6.7, `2cdf220`, AGPL-3.0). This is a Tauri/Rust **client** for an existing Downtify server, not a new server. No Electron, no server-side changes, and no server address or pairing data baked in. The main test system is ZorinOS 18 (Ubuntu 24.04 base, GNOME on Wayland). Fresh Linux installs use Downtify’s black-and-green theme. Saved theme choices are preserved; select **Settings → Theme → Downtify** to switch back.

## Install and pair

On Debian-family systems, download the Intel/AMD `.deb` from [Releases](https://github.com/dlecrivain/downtify-linux/releases/latest) and run `sudo apt install ./Downtify_*_amd64.deb` from its download folder. Include `./` so APT reads the local file. Launch Downtify from the app menu, enter your server URL, select **Check**, then enter the one-time code from the server’s **Settings → Apps → Pair a phone**. Linux stores credentials in the system Secret Service. The app tries that service before it asks for the code, and says so when it does not work: unlock or enable it in your desktop session, then try again. Uninstall with `sudo apt remove downtify`; this does not remove your library or app data.

## Build and test

Use an environment with Rust stable, Node 24+, pnpm 10, and `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libdbus-1-dev`. From the repo root:

```sh
pnpm install --frozen-lockfile
node --test tests/*.test.mjs
pnpm tauri build --ci --bundles deb -- --locked
```

This builds for the machine’s native architecture. Output: `src-tauri/target/release/bundle/deb/`. `.github/workflows/linux.yml` runs the tests and the same amd64 build for every pull request, and publishes the package in Releases for every `v*` tag. To exercise the GUI and credential round-trip with an isolated loopback fixture, run `xvfb-run -a -s '-screen 0 1280x1024x24 -noreset' dbus-run-session -- sh tests/smoke-linux.sh /absolute/path/to/downtify-desktop` with `xvfb`, `xdotool`, `dbus-x11`, `gnome-keyring`, and Python installed. `-noreset` matters: without it the virtual screen restarts when its last client leaves, which can stop the app while it starts. The smoke test uses a throwaway desktop profile. It is not a test of live audio or of the user’s production library.

## Snap package

`snap/snapcraft.yaml` repacks the Debian package for the Snap Store, so both ship the same program. `.github/workflows/linux.yml` builds it, installs it with its confinement and runs `tests/smoke-snap.sh`. To build it locally, copy the `.deb` to `snap/local/downtify.deb` and run `snapcraft`.

### Install and update

```sh
sudo snap install downtify-desktop --edge
sudo snap connect downtify-desktop:password-manager-service
```

The second command lets the app keep its access key in the desktop keyring. The Snap Store grants this permission by itself only after a review, so for now it has to be given once by hand. Until then the app does not use the pairing code and shows the command.

snapd looks for new versions four times a day (`snap refresh --time`). It does not replace a program that is running: it waits until Downtify is closed, for about two weeks at most. If **Closing the window keeps Downtify running in the tray** is on, choose **Quit** in the menu of the tray icon. `sudo snap refresh downtify-desktop` installs a new version at once. A snap may not update itself, so the About page has no button in the snap.

`sudo snap revert downtify-desktop` goes back to the previous version.

### Permissions

`snap connections downtify-desktop` lists them.

| Permission | Used for |
|---|---|
| `network` | The Downtify server |
| `network-bind` | Playing the downloaded songs, see below |
| `network-status` | The proxy settings of the desktop, which WebKitGTK needs to reach any server |
| `audio-playback` | Sound |
| `home` | The music folder |
| `password-manager-service` | The access key, in the desktop keyring |
| `mpris` | Media keys and the media controls of the desktop |
| `unity7` | The tray icon |

### Limits

- The music folder must be inside the home folder, and not in a hidden one. Other disks are not reachable. The same goes for songs to import.
- **Show in the file manager** opens the folder of the song without selecting the file.
- Settings and library index are the snap's own, in `~/snap/downtify-desktop/`: pair the app again when you change from the Debian package to the snap or back.
- In a terminal, messages such as `Could not open /sys/class/dmi/id/chassis_type: Permission denied` come from the confinement and are harmless.

### Channels

Every published version goes to `edge`. A version that has been tried moves to `stable`, see [CONTRIBUTING.md](../CONTRIBUTING.md#publishing-a-version-maintainer).

## Songs from this PC

**File → Import songs** (Ctrl+O) and **Import a folder** (Ctrl+Shift+O) add music that is already on the computer. The files are neither copied nor changed. Title, artist, album and cover come from their tags; without tags, from the file name (`Artist - Title`) and a picture such as `cover.jpg` in the same folder.

- When the library already has the song, with the same names and length, it plays from this file and is not listed twice.
- Other songs are marked **imported**. A Downtify server takes no songs from its clients, so they stay on this PC: they can be played and liked, but not put in a playlist or heard on a phone. When the server gets such a song later, it takes the place of the imported one and keeps the like.
- **Take out of the library** in the menu of a song leaves the file alone. A song whose file was deleted disappears at the next start; one on a disk that is not plugged in stays.
- Read are FLAC, MP3, M4A, Ogg, Opus and WAV files. Hidden files and folders are left out.

## Download states

The **Downloads** menu and page list two things: what the server downloads from the internet, and what is copied to this PC. The server does not tell when a song was finished. The app notes the time when it sees it happen; for older songs it shows when they joined the library. Taking a song off the server's list needs the sign-in with your Downtify account.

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

## Updates of the Debian package

`src-tauri/src/updater.rs` reads the releases of this repository, downloads the package to `~/.cache/dev.george.downtify/update/` and compares it with the SHA-256 digest GitHub publishes. `src-tauri/src/package.rs` then has the system install it with `pkexec apt-get install`, which shows the password window of the desktop, and starts the new version once the old one is gone. A copy that was not installed from the package opens the download page.

## Out of scope for this preview

Taskbar preview buttons, full browser-player feature parity, and a macOS installer. Windows integration and installer are unchanged.
