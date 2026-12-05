# Decky Syncthing plugin.
A [Decky](https://decky.xyz/) plugin to manage [Syncthing](https://syncthing.net/) from your Steam Deck.

This fork replaces the plugin's Python backend with a native Rust executable (`bin/backend`), upgrades the frontend to Decky API v1 (ESM), and strips down the `decky-syncthing-watchdog` daemon. It works with both [beallio's Decky Loader fork](https://github.com/beallio/decky-loader) (which launches `bin/backend` directly with no Python worker) and the standard Python Decky Loader (via the included `main.py` shim).

## Install (Fork Releases)

1. Download `steamdeck-decky-syncthing-<version>.zip` from [GitHub Releases](https://github.com/beallio/steamdeck-decky-syncthing/releases). Do not use GitHub's source-code ZIP.
2. In Decky, open **Settings > Developer > Install Plugin from ZIP File** and select the ZIP. Your existing `decky-syncthing.json` settings stay in place.

## What's Changed Compared to Upstream v0.2.7

- **Native Rust plugin backend**: Replaces `main.py` with a ~900 KB static musl executable (`bin/backend`) that sleeps silently in `epoll_wait` instead of waking up every second in a Python `while True: await asyncio.sleep(1)` loop.
- **Lean, single-runtime watchdog**: Dropped `sysinfo`/`rayon` (eliminating 4–8 background threads and 32 permanently open `/proc/*/stat` FDs), switched `zbus` to `tokio`-only (removing the duplicate `async-io` runtime), cached persistent D-Bus connections, replaced the 150 ms startup sleep with atomic `flock`, and replaced `log4rs`/`backtrace`/`sxd-*` with minimal native equivalents + `roxmltree`.
- **Fully static musl binaries**: Both `bin/backend` and `bin/decky-syncthing-watchdog` are statically linked (`x86_64-unknown-linux-musl`) so SteamOS library updates cannot break them.
- **Frontend optimizations**: Migrated to `@decky/api` + `@decky/ui` (ESM), parallelized state + settings loading with `Promise.all`, memoized `SyncthingApi` to avoid redundant refetches on re-render, and fixed the error-state render retry loop.
- **Reliability fixes**: Atomic writes for `decky-syncthing.json`, fail-safe log rotation, Gamescope autostart/stop error retries, and live `autostart` setting transitions.

## Performance

Measured in alternating A/B runs on a SteamOS virtual machine (`steamdeck-vm`, 4 vCPUs, 8 GB RAM) running [beallio/decky-loader](https://github.com/beallio/decky-loader) with 7 active plugins, comparing the official Decky Store `v0.2.7` package (Python backend + dynamic glibc watchdog) against this fork (`v0.2.7-rust.1-rc.3`):

| Metric | Upstream `v0.2.7` | This Fork (`v0.2.7-rust.1-rc.3`) | Improvement |
| --- | ---: | ---: | --- |
| Backend `RSS` (idle) | ~38.5 MiB | **~0.95 MiB** | **~40× smaller** |
| Backend `PSS` (idle) | ~15.2 MiB | **~0.95 MiB** | **~16× smaller** |
| Backend `Private_Dirty` (idle) | ~7.6 MiB | **~0.15 MiB** | **~50× smaller** |
| Combined `PSS` (backend + watchdog) | ~22.5 MiB | **~4.0–6.2 MiB** | **~72–82% less** |
| Backend idle wakeups (per 30 s) | 30 (1.0 / s) | **0** | **100% eliminated** |
| Backend idle CPU (per 30 s) | 10 ms | **0.0 ms** | **100% eliminated** |
| Plugin reload (`loader/reload_plugin`, median) | ~21.1 ms | **~4.5 ms** | **4.7× faster** |
| Watchdog cold start to HTTP ready (median) | ~160 ms | **~6.6 ms** | **24× faster** |
| Watchdog `GET /state` via D-Bus (median) | ~0.46 ms | **~0.21 ms** | **2.2× faster** |
| Watchdog idle threads | 6–7 (8+ on Deck) | **1** | **−5 to −7+ threads** |
| Watchdog open file descriptors | 46 | **13** | **−72% FDs** |
| Watchdog binary size | 11.2 MB (glibc) | **4.3 MB** (static musl) | **−61%** |
| Release ZIP size | 4.1 MiB | **2.43 MiB** | **−41%** |

*Notes:*
- On a system with other Python plugins still installed, removing one Python plugin shifts its share of read-only CPython pages in `PSS` onto the remaining Python workers; `Private_Dirty` reflects real unshared RAM saved immediately, and if Syncthing is the last Python plugin removed, `beallio/decky-loader` skips starting the shared Python launcher altogether (saving an additional ~35–40 MiB).
- These measurements come from a SteamOS virtual machine without live Syncthing sync load; absolute numbers on a physical Steam Deck will differ.

## Overview

This plugin allows you to start and stop Syncthing from the Quick Access panel of your Steam Deck.

The plugin supports controlling an existing Syncthing Systemd service, but it can also create and manage a service
for any Syncthing Flatpak, such as the 'Syncthing GTK' flatpak, which you can install from Discover. 

An installation wizard guides you through the setup.

The plugin provides some basic stats and allows you to access the web UI. It can also be configured to automatically 
start Syncthing with Gamescope (the Steam Deck main UI) or boot.

The plugin works no matter if you have HTTPS enabled or not and also no matter if you have basic auth enabled.

There is a background process `decky-syncthing-watchdog` started by this plugin, which runs all the time if Gamescope
and the plugin is active and acts as a backend for controlling the main Syncthing service and.
Since the Steam Deck UI has no support for self-signed HTTPS certificates or Basic Auth, it also acts as a
proxy server on port 58384 (HTTP, localhost only) that forwards requests to the Syncthing Web UI and API.

## Setup instructions

### Using Syncthing GTK Flatpak (Recommended)

- Install the Syncthing GTK Flatpak: https://flathub.org/apps/me.kozec.syncthingtk
- Launch the Syncthing GTK
- **(Very important)** Stop syncthing and quit Syncthing GTK
  - Right click on the tray icon and hit "Stop Syncthing"
  - Hit "Quit" on the "Syncthing has been shut down" popup
- Switch back to Gamescope and open the Decky syncthing
- In the setup, select `Installed via the "Syncthing GTK" Flatpak`
- This should auto-populate everything and just follow the setup process

**Note:** If the web interface fails to load, try setting the Port to `8081`

### Installing Syncthing as Systemd (via Pacman)

**IMPORTANT**: You will have redo this process every time SteamOS updates, as it replaces all the systemd files

- Install syncthing via pacman: https://wiki.archlinux.org/title/Syncthing
- Follow the arch wiki above to do the initial setup
- Stop the syncthing process
- Now switch back to Gamescope and open the Decky syncthing
- In the setup, select `Installed directly on the System`
- This should auto-populate everything and just follow the setup process

## Development & Native Rust Backend

This fork migrates the plugin backend from Python to a native Rust executable (`bin/backend`) built on the `decky-plugin` SDK from [beallio/decky-loader](https://github.com/beallio/decky-loader), paired with a Decky API v1 (`@decky/api` + `@decky/ui`) ESM frontend:

- On [beallio/decky-loader](https://github.com/beallio/decky-loader), `plugin.json` (`"api_version": 1`, `"backend": "bin/backend"`) launches `bin/backend` directly with no Python worker process (`main.py` is ignored).
- On upstream Python Decky Loader, `main.py` is kept as a byte-identical copy of `decky-plugin/shim/main.py` so the same native `bin/backend` executable still runs there.
- Both `bin/backend` (`backend-rust/`) and `bin/decky-syncthing-watchdog` (`backend/decky-syncthing-watchdog/`) are built as fully static `x86_64-unknown-linux-musl` binaries.

### Prerequisites

- Rust with the `x86_64-unknown-linux-musl` target (`rustup target add x86_64-unknown-linux-musl`)
- Node.js >= 24 and `pnpm` (10.33.0)

### Build, Test, and Package

Run commands through `./run.sh` so tool caches and Cargo target directories stay outside the repository:

```sh
./run.sh pnpm install
./run.sh scripts/quality-gates   # fmt, clippy, unit/protocol tests, version & shim parity, typecheck, static musl build, package
```

The packaged plugin ZIP is written to `out/steamdeck-decky-syncthing-<version>.zip`.

### Fork Versioning & Releases

Fork versions track the upstream version (`X.Y.Z`) with a `-rust.<N>` suffix, plus `-rc.<M>` for pre-release testing builds:

| Tag | Channel | GitHub release |
| --- | --- | --- |
| `vX.Y.Z-rust.N-rc.M` | Pre-release (RC) | Prerelease |
| `vX.Y.Z-rust.N` | Stable | Release |

To cut a release:

1. Set `version` to `X.Y.Z-rust.N` (or `X.Y.Z-rust.N-rc.M`) in `package.json` and `backend-rust/Cargo.toml`, and update `backend-rust/Cargo.lock` (`./run.sh cargo update -p decky-syncthing-backend --offline --manifest-path backend-rust/Cargo.toml`).
2. Run `./run.sh scripts/quality-gates` and commit the version bump.
3. Push `main`, create an annotated tag (`git tag -a --cleanup=verbatim v<version>`) whose message holds the release notes, and push the tag (`git push origin v<version>`). The GitHub Actions `Builder` workflow builds the static musl binaries, validates tag/version parity, packages `steamdeck-decky-syncthing-<version>.zip`, and publishes the GitHub Release (marked pre-release automatically for `*-rc.*`).


