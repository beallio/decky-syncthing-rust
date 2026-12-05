# Watchdog & Frontend Performance Optimization Plan

## Problem Definition

Live profiling of `v0.2.7-rust.1-rc.2` on `steamdeck-vm` identified significant resource overhead in `backend/decky-syncthing-watchdog` and redundant rendering/fetching in `src/components/QuickAccess.tsx`:

1. `sysinfo` 0.29 spawns a `rayon` thread pool (4 threads on VM, 8 on Steam Deck) and holds 32 permanently open `/proc/<pid>/stat` FDs + a full process table in memory just to check one PID and scan for `/usr/bin/gamescope-session`.
2. `zbus` + `systemd-zbus` default features pull in `async-io`/`async-executor`/`polling` alongside `tokio` (two async runtimes, two `epoll` FDs), and `service.rs` creates a brand-new D-Bus connection + SASL handshake on every `get_state`/`start`/`stop`/`init` call.
3. Startup uses an unconditional 150 ms sleep for PID-file race detection instead of `flock`.
4. `Cargo.toml` pulls heavy transitive crates (`log4rs`/`serde_yaml`/`unsafe-libyaml`/`chrono`, `backtrace`/`gimli`/`addr2line`, `sxd-document`/`sxd-xpath`, `hyper/http2`, `hyper-rustls/native-tokio`, `tokio/rt-multi-thread`, `homedir`, `which`) for narrow localhost functionality.
5. `watch_gamescope.rs` caches `autostart` once before the loop (ignoring live setting changes) and has an inverted `is_not_setup()` check on initial autostart.
6. `QuickAccess.tsx` recreates `new SyncthingApi(...)` on every render (triggering child hook refetches), fetches state + settings sequentially instead of in parallel, and can spin in a render retry loop when `settings == null`.

## Architecture Overview

- **Watchdog process management**: Replace `sysinfo` with direct `/proc/<pid>/cmdline` scanning and atomic `flock(LOCK_EX | LOCK_NB)` on `watchdog.pid` (via `libc`), eliminating `rayon`, 32 open FDs, and the 150 ms startup sleep.
- **D-Bus client**: Configure `zbus` with `default-features = false, features = ["tokio"]` and `systemd-zbus` with `default-features = false`; cache persistent `Session` and `System` `zbus::Connection` handles in `tokio::sync::Mutex<Option<Connection>>` with automatic reconnect on transport error.
- **Lean dependencies**:
  - Replace `log4rs` with a ~80-line rolling file `log::Log` (512 KB roll limit, 3-file window).
  - Replace `backtrace` with `std::backtrace::Backtrace::force_capture()`.
  - Replace `sxd-document` + `sxd-xpath` with a focused `<gui>` XML extractor for Syncthing's `config.xml`.
  - Replace `homedir` and `which` with tiny `std`/`libc` helpers.
  - Trim `hyper` (`client`, `server`, `http1`, `tcp`, `runtime`), `hyper-rustls` (`tokio-runtime`, `http1`, `tls12`), and `tokio` (`rt`, `macros`, `fs`, `net`, `sync`, `time`).
- **Frontend (`QuickAccess.tsx`)**: Parallelize `reloadState()` with `Promise.all`, memoize `SyncthingApi` via `useMemo`, and guard the `settings == null` render path against infinite retries when `error != null`.

## Core Data Structures & Public Interfaces

- `pid_lock::PidLock::acquire(path: &Path) -> io::Result<Option<PidLock>>`: holds an exclusive non-blocking `flock` FD on `watchdog.pid` for the lifetime of the watchdog process and writes the current PID.
- `watch_gamescope::cmdline_is_gamescope(raw: &[u8]) -> bool`: matches NUL-delimited `/proc/<pid>/cmdline` args for `/usr/bin/gamescope-session`.
- `logging::RollingFileLogger`: implements `log::Log` with 512 KB size threshold and 3-file fixed-window rotation (`watchdog.log`, `watchdog.0.log`..`watchdog.2.log`).
- `checks::extract_gui_config(xml: &str) -> GuiConfig`: extracts `port`, `api_key`, and `user` strictly from `<gui>...</gui>` inside Syncthing's `config.xml`.
- `service::systemctl::Systemctl`: reuses cached `zbus::Connection` per `SessionType` on the single `tokio` runtime.

## Dependency Requirements

`backend/decky-syncthing-watchdog/Cargo.toml`: `hyper` (http1 only), `rustls` (0.21, `dangerous_configuration`), `hyper-rustls` (no native-certs/acceptor), `hyper-reverse-proxy`, `tokio` (no `rt-multi-thread`), `log`, `thiserror`, `serde`, `serde_json`, `base64`, `anyhow`, `zbus` (`tokio` only), `systemd-zbus` (no default features), `libc`.

## Testing Strategy

1. Unit tests (`backend/decky-syncthing-watchdog/tests/watchdog_tests.rs`):
   - `PidLock`: exclusive lock prevents duplicate instance immediately, writes PID, releases on drop.
   - `cmdline_is_gamescope`: NUL-delimited `/proc` cmdline matching and negative cases.
   - `RollingFileLogger`: writes formatted log records and rotates files at size threshold with fixed window cap.
   - `extract_gui_config`: parses real Syncthing `config.xml` `<gui>` fields (port, IPv6/IPv4 address, apikey, user, XML entities, ignores `<device><address>` outside `<gui>`).
2. `scripts/quality-gates` extended to also run `cargo clippy` and `cargo test` on `backend/decky-syncthing-watchdog`.
3. Live A/B benchmark on `steamdeck-vm` comparing published `v0.2.7-rust.1-rc.2` vs the optimized build: threads, open FDs, `PSS`/`RSS`/`Private_Dirty`, binary & ZIP sizes, startup time, and `GET /__decky-watchdog/state` latency (200 calls).
