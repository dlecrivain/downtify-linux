<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" alt="Downtify logo" width="112">
</p>

<h1 align="center">Downtify for Linux</h1>

<p align="center">
  A native Linux desktop app for your self-hosted <a href="https://github.com/henriquesebastiao/downtify">Downtify</a> music server.<br>
  Pair it once: your library stays browsable, and downloaded songs keep playing when the server is down.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Made_for-Linux-1ed760?logo=linux&logoColor=white" alt="Made for Linux">
  <img src="https://img.shields.io/badge/Tested_on-ZorinOS_18-15a6f0?logo=zorin&logoColor=white" alt="Tested on ZorinOS 18">
  <a href="https://github.com/dlecrivain/downtify-linux/releases/latest"><img src="https://img.shields.io/github/v/release/dlecrivain/downtify-linux?label=Download&color=a81d33&logo=debian&logoColor=white" alt="Download the latest Debian package"></a>
  <a href="https://snapcraft.io/downtify-desktop"><img src="https://img.shields.io/badge/Snap_Store-edge-e95420?logo=snapcraft&logoColor=white" alt="Downtify Desktop in the Snap Store, edge channel"></a>
  <img src="https://img.shields.io/badge/Built_with-Tauri_2-24c8db?logo=tauri&logoColor=white" alt="Built with Tauri 2">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-AGPL--3.0-blue" alt="License: AGPL-3.0"></a>
</p>

<p align="center">
  <img src="docs/screenshots/linux-home.png" alt="Downtify on ZorinOS: Home with recently added albums and songs, playlists in the sidebar and the player bar" width="860">
</p>
<p align="center">
  <img src="docs/screenshots/linux-downloads.png" alt="The Downloads page: songs in progress, waiting and finished, on the server and on this PC" width="860">
</p>
<p align="center"><sub>Home and Downloads, with a demo library.</sub></p>

> [!NOTE]
> This is an unofficial Linux version of [Downtify for Windows](https://github.com/mrcool5556/downtify-windows), based on its release 0.6.7. From 0.6.8 on, the Linux version has its own version numbers. It is a client only: you need a running Downtify server.

## Compatibility

| System | State |
|--------|-------|
| **ZorinOS 18** (GNOME, Wayland) | ✅ Main test system: installation, pairing and playback |
| Ubuntu 24.04 and other systems based on it | 🟡 Same base as ZorinOS 18, should work, not tested |
| Other distributions | 🟡 The [snap](#snap), where snapd is available, not tested; or [build it yourself](#build-it-yourself) with WebKitGTK 4.1 |

## Features

- 🎵 **Play** your music from a local file when there is one, otherwise streamed from the server, with queue, shuffle, repeat and likes
- 📥 **Download** songs or whole playlists as ordinary tagged files that other players can use
- 📊 **See where downloads stand**, on the server and on this PC: in progress, waiting, finished or failed, and since when
- 📂 **Import** songs you already have on this PC: they play next to your library and stay where they are
- ✈️ **Offline mode**: browse your library and play downloaded songs without the server
- 🔎 **Discover** artists, albums and playlists, with *Like this* and *Start radio*
- 📝 **Lyrics**, synced with the song when available
- 🗂️ **Playlists**: create, reorder, share and follow
- 🎨 **Themes**: a black-and-green look made for Linux by default, nine more to choose from
- 🔐 **Safe pairing**: a one-time code, and the access key stays in your desktop keyring

## Install

There are two packages of the same program. Choose one: they share the music folder and the access key, so having both only causes confusion.

| | Debian package | Snap |
|---|---|---|
| Systems | ZorinOS, Ubuntu and others based on them | Any distribution with [snapd](https://snapcraft.io/docs/installing-snapd) |
| State | Published in Releases | Preview, in the `edge` channel |
| New versions | One click in the app and your password | Installed by themselves |
| Keyring | Nothing to do | Allowed once, with a command |
| Music folder | Anywhere | Inside your home folder |

### Debian package

1. Download the `.deb` file from the [latest release](https://github.com/dlecrivain/downtify-linux/releases/latest).
2. Install it, from the folder where you saved it:

   ```bash
   sudo apt install ./Downtify_*_amd64.deb
   ```

To update, open **Settings → About** and press **Update**: the app downloads the new version, checks it, asks for your password and restarts. Versions before 0.6.7-8 open the download page instead: install the new file like the first one.

To remove the app: `sudo apt remove downtify`. Your music and settings stay.

### Snap

1. Install it from the [Snap Store](https://snapcraft.io/downtify-desktop):

   ```bash
   sudo snap install downtify-desktop --edge
   ```

2. Allow it to keep its access key in your keyring, once:

   ```bash
   sudo snap connect downtify-desktop:password-manager-service
   ```

There is nothing to do for updates: snapd looks for a new version four times a day and installs it when Downtify is closed. To have it at once, close Downtify and run `sudo snap refresh downtify-desktop`.

To remove the app: `sudo snap remove downtify-desktop`. Your music stays, the settings go.

What the snap may and may not do is in [docs/linux.md](docs/linux.md#snap-package).

### Windows

On Windows? Take the [original app](https://github.com/mrcool5556/downtify-windows/releases/latest).

## Connect to your server

1. Open **Downtify** from the applications menu.
2. Type the address of your server and press **Check**.
3. On the server's web page, open **Settings → Apps → Pair a phone** to get a code.
4. Enter the code in the app.

## Differences from the Windows version

| | Windows | Linux |
|---|:---:|:---:|
| Library, player, downloads, offline mode, playlists, lyrics, themes | ✅ | ✅ |
| Media keys and system media controls, with title and cover | ✅ | ✅ |
| Mini player opacity | ✅ | ✅ |
| New versions are announced in the app | ✅ | ✅ |
| Installing a new version | In one click | In one click and your password; the snap updates by itself |
| Mini player always on top | ✅ | On Wayland, use the window menu (Alt+Space) |
| Taskbar preview buttons | ✅ | ❌ no equivalent |
| Importing songs from this PC | ❌ | ✅ |
| Menus (File, Downloads, Settings, Help) | ❌ | ✅ |
| State of the server's downloads | On its web page | In the app |
| Closing the window | Hides to the tray | Quits (can be changed in Settings) |

## The window stays empty?

If the window shows nothing and `WebKitWebProcess` uses a full CPU core, a font on your system is likely the cause, not Downtify. This was seen on ZorinOS 18, and one small file fixes it: see [Troubleshooting](docs/linux.md#troubleshooting-the-window-stays-empty).

## Where files are kept

| Content | Debian package | Snap |
|---------|----------------|------|
| Settings | `~/.config/dev.george.downtify/settings.json` | The same path under `~/snap/downtify-desktop/current/` |
| Library index | `~/.local/share/dev.george.downtify/library.sqlite` | The same path under `~/snap/downtify-desktop/current/` |
| Covers | `~/.cache/dev.george.downtify/` | The same path under `~/snap/downtify-desktop/common/` |
| Downloaded music | `Downtify` inside your Music folder (can be changed) | The same folder |
| Imported songs | Where they were | Where they were |
| Access key | Your desktop keyring | Your desktop keyring |

## Build it yourself

You need [Rust](https://rustup.rs) (stable), [Node.js](https://nodejs.org) 24+ and [pnpm](https://pnpm.io/installation) 10, plus these libraries:

```bash
sudo apt install git build-essential pkg-config libssl-dev libwebkit2gtk-4.1-dev \
  libayatana-appindicator3-dev librsvg2-dev libxdo-dev libdbus-1-dev

git clone https://github.com/dlecrivain/downtify-linux.git
cd downtify-linux
pnpm install --frozen-lockfile
pnpm tauri build --bundles deb
```

The package is then in `src-tauri/target/release/bundle/deb/`. `pnpm tauri dev` starts the app with live reload instead.

## Contributing

Bug reports, ideas and pull requests are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md). The interface is in `src/` (React), the native part in `src-tauri/src/` (Rust), and the Linux details in [docs/linux.md](docs/linux.md).

## Credits

- [mrcool5556/downtify-windows](https://github.com/mrcool5556/downtify-windows): the original desktop app, with the full description of every feature
- [slogiker/downtify-linux](https://github.com/slogiker/downtify-linux): the first Linux port, reused here
- [henriquesebastiao/downtify](https://github.com/henriquesebastiao/downtify): the Downtify server

## License

AGPL-3.0, like the original project. See [LICENSE](LICENSE).
