# Development Notes

Technical details for **Syncthing (Rust)**. The user guide is the [README](../README.md).

## Project History

Syncthing (Rust) started as a fork of [theCapypara/steamdeck-decky-syncthing](https://github.com/theCapypara/steamdeck-decky-syncthing) at version 0.2.7. Releases `0.2.7-rust.1` to `0.2.7-rust.4` rewrote the backend and watchdog in Rust and moved the UI into Steam's Settings.

From version 0.3.0, this project is a hard fork. Development and releases are independent, and changes from the original project are not tracked or merged. The original copyright and the GPLv3 license stay in effect (see `LICENSE`), and `plugin.json` and `package.json` keep the credit "original by Capypara".

## How It Works

- **Plugin UI**: A React page added to Steam's own Settings at `/settings/syncthing`, below **Developer** (or at the end of the list when Developer Mode is off). The setup wizard is the Decky route `/decky-syncthing-rust/native-setup`.
- **No Quick Access entry**: The plugin definition has no `content`, so Decky does not list it in the Quick Access menu. If Steam or Decky Loader changes and the Settings row cannot be added, the plugin logs an error. Syncthing and the watchdog keep running, but the plugin has no UI until it is updated.
- **Backend**: A static native Rust binary (`backend-rust/`, built for `x86_64-unknown-linux-musl`). [beallio's Decky Loader fork](https://github.com/beallio/decky-loader) runs it directly. The standard Decky Loader starts it through `main.py`, a small Python shim included in the package.
- **Watchdog**: A separate static Rust program (`backend/decky-syncthing-watchdog/`), run as a systemd user service. It starts and stops Syncthing when Gaming Mode starts and stops, and proxies the Syncthing web UI on `http://127.0.0.1:58384/`, so the web UI opens in Steam's browser even when Syncthing uses self-signed HTTPS or basic auth.
- **Settings migration**: On first start, if Syncthing (Rust) is not set up yet, the backend copies settings from the original **Syncthing** plugin (`decky-syncthing`) and stops that plugin's leftover watchdog.

## Changes From the Original Plugin

Compared with the standard Syncthing plugin `v0.2.7`:

- **Native backend**: The Python plugin process is replaced by a native Rust program that has no idle wakeups (the Python version polled every second).
- **Leaner watchdog**: One thread instead of 6–8, fewer open files, a reused connection to systemd, and a startup time of a few milliseconds with no startup delay.
- **Self-contained package**: Both programs are statically linked, so SteamOS library updates cannot break them. The ZIP is about 40% smaller.
- **Native Settings page**: One page in Steam's Settings replaces the Quick Access panel. Status and settings load in parallel, folder and device lists are not fetched again without need, and errors show a Try Again button instead of a retry loop.
- **Reliability fixes**: Concurrent settings updates cannot corrupt the settings file. Log rotation keeps the active log if archiving fails. Gaming Mode autostart and stop actions retry after a failed systemd call, and when the autostart setting changes while Gaming Mode is open.

## Performance

Measured on a SteamOS virtual machine (`steamdeck-vm`) that runs beallio's Decky Loader fork. The comparison is between the official Decky Store `v0.2.7` package and Syncthing (Rust) `v0.2.7-rust.1`:

| What we measured | Official `v0.2.7` | Syncthing (Rust) |
| --- | ---: | ---: |
| Total memory use (plugin + watchdog) | ~22.5 MiB | **~4–6 MiB** |
| Plugin wakeups while idle (per 30 s) | 30 | **0** |
| Plugin reload time | ~21 ms | **~4.5 ms** |
| Watchdog startup time | ~160 ms | **~6.6 ms** |
| Status check response time | ~0.46 ms | **~0.21 ms** |
| Watchdog background threads | 6–7 (8+ on Deck) | **1** |
| Watchdog open file handles | 46 | **13** |
| Download size (ZIP) | 4.1 MiB | **2.4 MiB** |

Other Python plugins still share some of Python's memory. If Syncthing is the last Python plugin, Decky Loader does not start its shared Python helper (about 35–40 MiB less).

These numbers come from a virtual machine with no active file syncing. Results on a real Steam Deck will be different.

## Advanced Syncthing Installs

### Syncthing Installed With Pacman (systemd)

SteamOS updates replace system files, so you must do this again after each SteamOS update.

1. Install Syncthing with pacman. Follow the [Arch Wiki](https://wiki.archlinux.org/title/Syncthing) for the first setup.
2. Stop the Syncthing process.
3. In Gaming Mode, open **Settings > Syncthing > Run Setup** and select `Installed directly on the System via user service`.

The wizard also has options for another Flatpak, another systemd user service, and systemd system services. The **Launch** section of the Settings page holds the same values (launch method, Flatpak ID, binary name and service name).

### Web UI Port

The plugin connects to Syncthing on port `8384` by default. If Syncthing uses a different GUI port, set **Syncthing port** in the **Connection** section.

## Build, Test, and Package

Prerequisites:

- Rust with the `x86_64-unknown-linux-musl` target (`rustup target add x86_64-unknown-linux-musl`)
- Node.js >= 24 and `pnpm` (10.33.0)

Run commands through `./run.sh` so caches and Cargo build output stay outside the repository:

```sh
./run.sh pnpm install
./run.sh scripts/quality-gates
```

The packaged plugin ZIP is written to `out/decky-syncthing-rust.zip`.

## Plugin Identity

Decky identifies an installed plugin, and matches store updates to it, by `plugin.json` `name`. This port is named `Syncthing (Rust)`, with the package and folder slug `decky-syncthing-rust`. This keeps it separate from the upstream `Syncthing` plugin (`decky-syncthing`) on disk and in merged store catalogs such as `decky-plugins-extended`. Do not change `plugin.json` `name` after publication. Decky would treat the plugin as a different one and stop offering updates to existing installs.

## Versioning and Releases

Versions use plain [Semantic Versioning](https://semver.org/): `X.Y.Z` for stable releases and `X.Y.Z-rc.N` for test builds. `scripts/quality-gates` and the GitHub Actions workflow reject other formats. Releases up to `0.2.7-rust.4` used the old `X.Y.Z-rust.N` format.

| Tag | Channel | GitHub release |
| --- | --- | --- |
| `vX.Y.Z-rc.N` | Pre-release (RC) | Prerelease |
| `vX.Y.Z` | Stable | Release |

To make a release:

1. Update `version` in `package.json`, `backend-rust/Cargo.toml`, and `backend/decky-syncthing-watchdog/Cargo.toml`. Then refresh both lockfiles:
   - `./run.sh cargo update -p decky-syncthing-backend --offline --manifest-path backend-rust/Cargo.toml`
   - `./run.sh cargo update -p decky-syncthing-watchdog --offline --manifest-path backend/decky-syncthing-watchdog/Cargo.toml`
2. Run `./run.sh scripts/quality-gates` and commit the version change.
3. Push `main`. Create an annotated tag with the release notes (`git tag -a --cleanup=verbatim v<version>`) and push it (`git push origin v<version>`). GitHub Actions builds the binaries, packages the ZIP, and publishes the release.

## Pull Request Test Builds

Users of [beallio's Decky Loader fork](https://github.com/beallio/decky-loader) can install a build of an open pull request from **Settings > Testing**.

- `push.yml` gives each pull request build the version `X.Y.Z-dev.pr<number>.g<commit>`. `publish-pr-build.yml` then puts it in the `pr-builds` prerelease and removes it when the pull request closes.
- A pull request from a fork needs approval of its exact commit: review the full change, then run **Publish PR Build** by hand with the number and the commit.
- `.github/scripts/publish_pr_build.py` is an unchanged copy of the Decky Loader template. See the [setup guide](https://github.com/beallio/decky-loader/blob/main/docs/guides/plugin-pr-builds.md) for updates and problems.

## README Screenshots

The images in `docs/images/` are 1280×800 Gaming Mode captures (`gamescopectl screenshot`). They must show Steam Deck button icons (STEAM, A, B), not Xbox icons, and must not show the **Devices** section.

- `steam-menu.png`, `settings-syncthing.png` and `setup-wizard.png` come from `steamdeck-vm`. Steam draws Xbox icons there while the VM's virtual Xbox pad is connected. Stop `steamdeck-vm-gamepad.service` during the capture, turn off **Accessibility > Enable Screen Reader** (it adds a footer badge), then restore both.
- `settings-status.png` comes from a real Steam Deck, cropped above the **Devices** header.
