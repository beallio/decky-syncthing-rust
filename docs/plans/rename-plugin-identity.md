# Plan: Rename Plugin Identity to Syncthing (Rust) / `decky-syncthing-rust`

## Problem Definition

This fork currently shares both its Decky plugin identity (`plugin.json` `name`: `"Syncthing"`) and its packaged installation directory (`decky-syncthing/`) with the upstream plugin (`theCapypara/steamdeck-decky-syncthing`). As a result:

- Merged store catalogs such as `decky-plugins-extended` merge this fork's releases into the upstream `"Syncthing"` store card instead of listing it as a separate plugin.
- Decky Loader matches installed plugins and updates by `plugin.json` `name`, creating update conflicts with upstream.
- Installing the packaged ZIP extracts into `~/homebrew/plugins/decky-syncthing/`, overwriting upstream files on disk.
- `plugin.json` `publish.image` still references `theCapypara/steamdeck-decky-syncthing`, and `package.json` `author` does not credit the fork maintainer for store cards.

## Architecture Overview

Mirror the naming and packaging convention established in `beallio/decky-storage-cleaner-rust`:

- **Decky plugin identity (`plugin.json` `name`)**: `"Syncthing (Rust)"`
- **Package / repo / ZIP root folder / ZIP asset**: `decky-syncthing-rust` (`decky-syncthing-rust/` inside `out/decky-syncthing-rust.zip`, plus `.sha256` in CI releases)
- **Author attribution**: `"beallio (original by Capypara)"` in both `plugin.json` and `package.json`
- **Coexistence policy**: Instruct users in `plugin.json` `publish.description` and `README.md` to uninstall the original `Syncthing` plugin first, rather than reaching into sibling plugin settings directories via `..`.
- **Internal Rust crates & binaries**: Keep `decky-syncthing-backend` (`bin/backend`) and `decky-syncthing-watchdog` (`bin/decky-syncthing-watchdog`) unchanged to avoid unnecessary churn.

## Core Data Structures

- `plugin.json`: Decky manifest (`name`, `author`, `publish.description`, `publish.image`)
- `package.json`: npm/Decky metadata (`name`, `author`, `repository`, `bugs`, `homepage`)
- Release ZIP archive: `decky-syncthing-rust.zip` containing `decky-syncthing-rust/{plugin.json,package.json,main.py,LICENSE,README.md,dist/index.js,bin/backend,bin/decky-syncthing-watchdog}`

## Public Interfaces

- Decky Store / Loader identity: `"Syncthing (Rust)"`
- Installed plugin paths: `~/homebrew/{plugins,settings,data,logs}/decky-syncthing-rust/`
- Frontend `definePlugin()` export in `src/index.tsx`: removes redundant `name: "Syncthing"` so Decky Loader's `plugin.json` `name` is the single source of truth; keeps clean panel header `title: Syncthing`.
- Packaging script (`scripts/package.sh`) and GitHub Actions workflow (`.github/workflows/push.yml`): produce `decky-syncthing-rust.zip` (and `decky-syncthing-rust.zip.sha256` in GitHub Releases) with GitHub Release title `"Syncthing (Rust) $GITHUB_REF_NAME"`.

## Dependency Requirements

No new dependencies are introduced. Existing Cargo (`backend-rust`, `backend/decky-syncthing-watchdog`) and pnpm dependencies remain unchanged.

## Testing Strategy

1. **Red**: Add integration tests in `backend-rust/tests/packaging_identity_tests.rs` asserting:
   - `plugin.json` has `name == "Syncthing (Rust)"`, fork author attribution, uninstall guidance in `publish.description`, and `beallio/decky-syncthing-rust` `publish.image`.
   - `package.json` has `name == "decky-syncthing-rust"`, fork author attribution, and `beallio/decky-syncthing-rust` URLs.
   - `scripts/package.sh` and `.github/workflows/push.yml` package into `decky-syncthing-rust/` and output `decky-syncthing-rust.zip` (with `.sha256` on release).
   - `src/index.tsx` does not hardcode `name: "Syncthing"`.
   Verify the new tests fail against the current repository state.
2. **Green**: Apply the metadata, frontend, packaging, CI, `run.sh`, and `README.md` updates.
3. **Validate**: Run `./run.sh scripts/quality-gates` (fmt, clippy, backend + watchdog tests, version/shim parity, `tsc --noEmit`, musl builds, packaging) and inspect the contents of `out/decky-syncthing-rust.zip`.
