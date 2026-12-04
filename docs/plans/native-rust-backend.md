# Native Rust Backend Migration Plan

## Problem Definition

`steamdeck-decky-syncthing` currently pairs a Rust daemon (`backend/decky-syncthing-watchdog`) with a legacy Python Decky plugin entrypoint (`main.py`) and a legacy `decky-frontend-lib` (API v0) frontend.

On the Rust Decky Loader fork (`beallio/decky-loader`), running this plugin currently requires spawning the loader's Python worker process because:

1. `plugin.json` does not declare a native `"backend"` executable.
2. `plugin.json` omits `"api_version": 1` and the frontend calls legacy `serverApi.callPluginMethod` (`loader/call_legacy_plugin_method`), which both `beallio/decky-loader` (`workers.rs`) and the `decky-plugin` Rust SDK (`lib.rs`) reject for native backends.

Goal: Replace `main.py`'s Python logic with a native Rust backend binary (`bin/backend`) built with `decky-plugin`, migrate the frontend to Decky API v1 (`@decky/api` + `@decky/ui` ESM), build both `bin/backend` and `bin/decky-syncthing-watchdog` as static `x86_64-unknown-linux-musl` binaries, keep `main.py` solely as the 0BSD upstream-compatibility shim (ignored completely by `beallio/decky-loader`), and verify end-to-end on `steamdeck-vm`.

## Architecture Overview

```
Decky Loader (beallio/decky-loader, Rust)
  ├─ reads plugin.json ("api_version": 1, "backend": "bin/backend")
  ├─ ignores main.py (no Python worker spawned)
  └─ spawns bin/backend directly (Unix socket DECKY_PLUGIN_SOCKET)
        ├─ on_migration: loads / initializes / migrates decky-syncthing.json (V1 -> V2)
        ├─ on_main: spawns bin/decky-syncthing-watchdog detached (setsid)
        └─ RPC methods (positional JSON args over loader/call_plugin_method):
              ├─ get_settings_json() -> String
              ├─ set_setting(setting: String, value: Value) -> ()
              └─ restart_watchdog() -> ()
                    └─ resets syncthing/watchdog processes, waits 2s, respawns watchdog

bin/decky-syncthing-watchdog (detached session, static musl)
  ├─ HTTP reverse proxy + /__decky-watchdog/* API on 127.0.0.1:58384
  ├─ systemd D-Bus service controller (zbus)
  └─ Gamescope process watchdog loop

Frontend (dist/index.js, ESM)
  ├─ @decky/api (definePlugin, callable, routerHook)
  ├─ @decky/ui (Steam UI components via window.DFL)
  └─ Talks to bin/backend via callable() and watchdog via HTTP 127.0.0.1:58384
```

Keeping `bin/decky-syncthing-watchdog` as its own detached binary preserves:
- Continuity across Decky plugin reloads and Desktop Mode transitions (`setsid` isolates it from Decky's process-group SIGTERM/SIGKILL).
- Upgrade safety when an older `decky-syncthing-watchdog` is already running (`other_process_already_running` matches `decky-syncthing-watchdog` via PID file).
- Clean separation from upstream `backend/decky-syncthing-watchdog` source for easy future rebases.

## Core Data Structures

- `SettingsV2` (serialized to `DECKY_PLUGIN_SETTINGS_DIR/decky-syncthing.json`):
  - `config_version: u32` (`2`)
  - `mode: String` (`"systemd" | "systemd_system" | "flatpak"`)
  - `service_name: String`
  - `flatpak_name: String`
  - `flatpak_binary: String`
  - `autostart: String` (`"no" | "boot" | "gamescope"`)
  - `keep_running_on_desktop: bool`
  - `port: u32`
  - `api_key: String`
  - `basic_auth_user: String`
  - `basic_auth_pass: String`
  - `is_setup: serde_json::Value` (`bool` or `"migratingV2"`)
  - `_wizard_force_flatpak_config_for: Option<String>` (omitted when absent, nullable when set to `null`)
- `SettingsV1` (legacy input for automatic V1 -> V2 migration)
- `PluginState` (`Arc<tokio::sync::Mutex<Option<SettingsV2>>>`) shared between lifecycle hooks and RPC handlers to serialize concurrent `set_setting` calls and write `decky-syncthing.json` atomically (temp file + rename).

## Public Interfaces

### Native Backend RPC Methods (`api_version: 1`, positional args)

| Method | Args | Return | Behavior |
| --- | --- | --- | --- |
| `get_settings_json` | `[]` | `string` (JSON) | Serializes current `SettingsV2` |
| `set_setting` | `[setting: string, value: any]` | `null` | Validates key (`SettingsV2` field or `_wizard_force_flatpak_config_for`), coerces `port` string->int and `"true"`/`"false"`->bool, updates state and writes `decky-syncthing.json` atomically |
| `restart_watchdog` | `[]` | `null` | Kills syncthing/watchdog processes (`pkill syncthing` or fallback `killall -r '.*syncthing.*'`), sleeps 2s, spawns `bin/decky-syncthing-watchdog` detached |

### Manifest (`plugin.json`)

- Add `"api_version": 1`
- Add `"backend": "bin/backend"`

### Frontend (`src/api/PluginApi.ts`)

- `getSettingsJson = callable<[], string>("get_settings_json")`
- `setSetting = callable<[setting: string, value: unknown], void>("set_setting")`
- `restartWatchdog = callable<[], void>("restart_watchdog")`

## Dependency Requirements

### Rust (`backend-rust/Cargo.toml`)
- `decky-plugin` pinned to `beallio/decky-loader` rev `58072a72566942368897f88485f0c61cf4afd213`
- `tokio` (`macros`, `rt`, `sync`, `time`, `process`)
- `serde`, `serde_json`
- `log`
- `libc` (for `setsid` and `getuid`)
- `which` (for locating `pkill` / `killall`)
- Target: `x86_64-unknown-linux-musl` (static ELF executable)

### Frontend (`package.json`)
- Replace `decky-frontend-lib` with `@decky/api` + `@decky/ui`
- Replace legacy Rollup 2 toolchain with `esbuild` + `scripts/build-frontend.mjs` (ESM bundle, CSS loaded as text)
- Update `tsconfig.json` and `@types/react` for TypeScript 5 / React 18 compatibility

## Testing Strategy

1. **Unit tests (TDD Red -> Green -> Refactor)** in `backend-rust/`:
   - Default settings creation when file missing, invalid JSON, or unsupported `config_version`
   - V1 -> V2 migration (both `autostart: true` -> `"gamescope"` and `autostart: false` -> `"no"`, `is_setup: "migratingV2"`, persistence, process reset hook invocation)
   - `set_setting`: valid keys, `_wizard_force_flatpak_config_for` (`string` and `null`), unknown key rejection, `port` string/int coercion, `"true"`/`"false"` bool coercion, concurrent updates without lost writes
   - Watchdog spawn environment patching (`LD_LIBRARY_PATH=""`, `DBUS_SESSION_BUS_ADDRESS` default vs preserved, detached session `setsid`)
2. **Protocol integration test** in `backend-rust/`:
   - Spawn compiled `bin/backend` with a temporary `DECKY_PLUGIN_SOCKET` and fake `bin/decky-syncthing-watchdog` executable
   - Verify watchdog auto-start with expected CLI args and env
   - Exercise real newline-delimited JSON RPC (`get_settings_json`, `set_setting`, `restart_watchdog`, and rejection of `legacy: true`)
   - Verify clean shutdown on `SIGTERM` while detached watchdog survives
3. **Static linking verification**:
   - `readelf -l` on both `bin/backend` and `bin/decky-syncthing-watchdog` confirms no `INTERP`
4. **Frontend build & typecheck**:
   - `pnpm typecheck`, `pnpm build`, `pnpm package`
5. **Live VM verification on `steamdeck-vm`**:
   - Install built plugin into `~/homebrew/plugins/` on `steamdeck-vm` running `beallio/decky-loader`
   - Verify zero Python worker process for Syncthing; native `bin/backend` runs directly
   - Verify `decky-syncthing-watchdog` starts and answers `http://127.0.0.1:58384/__decky-watchdog/state`
   - Call `get_settings_json`, `set_setting`, and `restart_watchdog` through live Decky Loader WebSocket API
   - Verify frontend renders cleanly in Gaming Mode (`steamos-ui up`, inspect, `steamos-ui down`)
