# Syncthing (Rust) (Decky Loader Plugin)

A [Decky](https://decky.xyz/) plugin to start, stop, and check [Syncthing](https://syncthing.net/) from the Steam Settings on your Steam Deck.

It can manage an existing Syncthing systemd service or set one up automatically for a Syncthing Flatpak (such as SyncThingy, Syncthing Tray, or Syncthing GTK from Discover). An installation wizard walks through setup, shows basic sync stats, lets you open the Syncthing web UI (even with self-signed HTTPS or basic auth enabled), and can start Syncthing automatically at boot or when entering Gaming Mode.

This is a native Rust port of Capypara's [Decky Syncthing](https://github.com/theCapypara/steamdeck-decky-syncthing) plugin. It replaces the plugin's Python backend with a static native Rust binary and streamlines its background watchdog service. It works with both [beallio's Decky Loader fork](https://github.com/beallio/decky-loader) and the standard Decky Loader. The fork runs the native program directly; the standard Decky Loader starts it through a small Python file (`main.py`) included in the package.

It is packaged as a separate plugin (`Syncthing (Rust)`) so it does not conflict with the official **Syncthing** plugin in Decky or merged store catalogs. If you have the original **Syncthing** plugin installed, uninstall it first so the two watchdogs do not compete over the same port and Syncthing service.

## Install

1. If the original **Syncthing** plugin is installed, uninstall it first: in Decky settings (gear icon), open **Plugins**, find **Syncthing**, and select **Uninstall**.
2. Download `decky-syncthing-rust.zip` from the [latest GitHub Release](https://github.com/beallio/decky-syncthing-rust/releases/latest). Do not use GitHub's source-code ZIP.
3. In Decky, open **Settings > Developer > Install Plugin from ZIP File** and select the file.
4. Open **Steam > Settings > Syncthing** and select **Run Setup** (the wizard auto-detects existing Flatpak or systemd Syncthing configurations).

When you first start **Syncthing (Rust)**, it copies your settings from the old **Syncthing** plugin if Syncthing (Rust) has not been set up yet, and stops the old plugin's leftover background helper.

## Everyday Use

Open **Steam > Settings > Syncthing**. The row sits just below **Developer**, or at the bottom of the list when Developer Mode is off. All options are on this one page: how Syncthing starts, the setup wizard, launch and connection details, and an **Advanced** section that shows whether the watchdog is running and lets you restart it. The Settings page also shows whether Syncthing is running, a Start/Stop button, a Web UI button, and your folders and devices, with coloured status icons. Syncthing (Rust) does not add an entry to the Quick Access menu.

If a Steam or Decky Loader update ever hides that row, Syncthing keeps running and syncing, but you cannot change its settings until the plugin is updated.

## What's Changed

Compared with the standard Syncthing plugin `v0.2.7`:

- **Uses far less memory and zero idle CPU**: The Python plugin process is replaced by a small native Rust program that stays completely asleep when idle instead of waking up every second.
- **Much leaner background watchdog**: The watchdog service that monitors Gaming Mode and proxies the Syncthing web UI now runs on a single thread instead of 6–8, keeps far fewer files open, reuses its connection to systemd, and starts in a few milliseconds instead of waiting on a startup delay.
- **Smaller, self-contained package**: Both background programs are statically built so SteamOS updates cannot break them, and the download is about 40% smaller than the original.
- **Native Settings page**: Everything is on one page in Steam's own Settings, styled like the rest of Steam, instead of a Quick Access panel. It loads status and settings at the same time, avoids re-fetching folders and devices unnecessarily, and shows a Try Again button if something goes wrong instead of retrying in a loop.
- **Reliability fixes**: Settings are saved safely without corrupting the file on concurrent updates, log rotation won't wipe the active log if archiving fails, and Gaming Mode autostart/stop actions now retry if a service call temporarily fails or if you change the autostart setting while Gaming Mode is open.

## Performance

Measured on a SteamOS virtual machine (`steamdeck-vm`) running [beallio's Decky Loader fork](https://github.com/beallio/decky-loader), comparing the official Decky Store `v0.2.7` package against this fork (`v0.2.7-rust.1`):

| What we measured | Official `v0.2.7` | This fork |
| --- | ---: | ---: |
| Total memory use (plugin + watchdog) | ~22.5 MiB | **~4–6 MiB** |
| Plugin wakeups while idle (per 30 s) | 30 | **0** |
| Plugin reload time | ~21 ms | **~4.5 ms** |
| Watchdog startup time | ~160 ms | **~6.6 ms** |
| Status check response time | ~0.46 ms | **~0.21 ms** |
| Watchdog background threads | 6–7 (8+ on Deck) | **1** |
| Watchdog open file handles | 46 | **13** |
| Download size (ZIP) | 4.1 MiB | **2.4 MiB** |

If you have other Python plugins installed, some of Python's shared memory is still used by those plugins; if Syncthing is the last Python plugin you replace, Decky Loader skips starting the shared Python helper altogether (saving an extra ~35–40 MiB).

These numbers come from a virtual machine without active file syncing. Results on a real Steam Deck will differ.

## Setup Instructions

### Using SyncThingy Flatpak (Recommended on SteamOS)

SyncThingy installs Syncthing as a Flatpak with its own systemd user service, which survives SteamOS updates cleanly.

- In Desktop Mode, install **SyncThingy** from Discover (https://flathub.org/apps/com.github.zocker_160.SyncThingy)
- Launch SyncThingy once and enable its background service (`syncthingy.service`)
- Switch back to Gaming Mode and open the Decky Syncthing plugin
- In the setup wizard, select `Installed via "SyncThingy" (Recommended on SteamOS)`
- Everything should auto-populate — follow the rest of the wizard

### Using Syncthing Tray Flatpak

- In Desktop Mode, install **Syncthing Tray** from Discover (https://flathub.org/apps/io.github.martchus.syncthingtray)
- Launch it once so Syncthing generates its initial config, then stop Syncthing and quit the tray app
- Switch back to Gaming Mode and open the Decky Syncthing plugin
- In the setup wizard, select `Installed via the "Syncthing Tray" Flatpak`
- Everything should auto-populate — follow the rest of the wizard

### Using Syncthing GTK Flatpak

- In Desktop Mode, install **Syncthing GTK** from Discover (https://flathub.org/apps/me.kozec.syncthingtk)
- Launch Syncthing GTK
- **(Very important)** Stop Syncthing and quit Syncthing GTK:
  - Right-click on the tray icon and hit "Stop Syncthing"
  - Hit "Quit" on the "Syncthing has been shut down" popup
- Switch back to Gaming Mode and open the Decky Syncthing plugin
- In the setup wizard, select `Installed via the "Syncthing GTK" Flatpak`
- Everything should auto-populate — follow the rest of the wizard

**Note:** If the web interface fails to load, check the port configured in Syncthing's web UI settings (default is `8384`).

### Installing Syncthing as Systemd (via Pacman)

**IMPORTANT**: You will have to redo this process after SteamOS updates, as updates replace system files.

- Install Syncthing via pacman: https://wiki.archlinux.org/title/Syncthing
- Follow the Arch Wiki above to do the initial setup
- Stop the Syncthing process
- Switch back to Gaming Mode and open the Decky Syncthing plugin
- In the setup wizard, select `Installed directly on the System via user service`
- Everything should auto-populate — follow the rest of the wizard

## Development & Releases

### Prerequisites

- Rust with the `x86_64-unknown-linux-musl` target (`rustup target add x86_64-unknown-linux-musl`)
- Node.js >= 24 and `pnpm` (10.33.0)

### Build, Test, and Package

Run commands through `./run.sh` so caches and Cargo build output stay outside the repository:

```sh
./run.sh pnpm install
./run.sh scripts/quality-gates
```

The packaged plugin ZIP is written to `out/decky-syncthing-rust.zip`.

### Plugin Identity

Decky identifies an installed plugin, and matches store updates to it, by `plugin.json` `name`. This port is named `Syncthing (Rust)` with package/folder slug `decky-syncthing-rust` so it stays separate from upstream `Syncthing` (`decky-syncthing`) on disk and in merged store catalogs such as `decky-plugins-extended`. Do not rename `plugin.json` `name` again once published, or Decky will treat it as a different plugin and stop offering updates to existing installs.

### Fork Versioning

Fork versions track the upstream version (`X.Y.Z`) with `-rust.<N>` for stable releases and `-rc.<M>` for test builds:

| Tag | Channel | GitHub release |
| --- | --- | --- |
| `vX.Y.Z-rust.N-rc.M` | Pre-release (RC) | Prerelease |
| `vX.Y.Z-rust.N` | Stable | Release |

To cut a release:

1. Update `version` in `package.json`, `backend-rust/Cargo.toml`, and `backend/decky-syncthing-watchdog/Cargo.toml`, then refresh both lockfiles (`./run.sh cargo update -p decky-syncthing-backend --offline --manifest-path backend-rust/Cargo.toml` and `./run.sh cargo update -p decky-syncthing-watchdog --offline --manifest-path backend/decky-syncthing-watchdog/Cargo.toml`).
2. Run `./run.sh scripts/quality-gates` and commit the version bump.
3. Push `main`, create an annotated tag (`git tag -a --cleanup=verbatim v<version>`) with the release notes, and push the tag (`git push origin v<version>`). GitHub Actions builds the binaries, packages the ZIP, and publishes the release.
