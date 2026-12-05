#!/usr/bin/env bash
# Packages the built frontend, static musl native backend, and static musl watchdog
# into out/steamdeck-decky-syncthing-<version>.zip.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

name="steamdeck-decky-syncthing"
plugin_dir="decky-syncthing"
version="$(node -p 'require("./package.json").version')"

target_dir_for() {
  cargo metadata --manifest-path "$1" --format-version 1 --no-deps |
    node -p 'JSON.parse(require("fs").readFileSync(0)).target_directory'
}

backend_target="${CARGO_TARGET_DIR:-$(target_dir_for backend-rust/Cargo.toml)}"
watchdog_target="${WATCHDOG_CARGO_TARGET_DIR:-${CARGO_TARGET_DIR:-$(target_dir_for backend/decky-syncthing-watchdog/Cargo.toml)}}"

backend="$backend_target/x86_64-unknown-linux-musl/release/backend"
watchdog="$watchdog_target/x86_64-unknown-linux-musl/release/decky-syncthing-watchdog"

for bin in "$backend" "$watchdog"; do
  if [[ ! -x "$bin" ]]; then
    echo "package: missing binary $bin" >&2
    exit 1
  fi
  if readelf -l "$bin" | grep -q INTERP; then
    echo "package: $bin is dynamically linked" >&2
    exit 1
  fi
done

stage="$(mktemp -d "${TMPDIR:-/var/tmp}/$name.XXXXXX")"
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/$plugin_dir/bin" "$stage/$plugin_dir/dist" out
cp plugin.json package.json main.py LICENSE README.md "$stage/$plugin_dir/"
cp dist/index.js "$stage/$plugin_dir/dist/"
install -m 0755 "$backend" "$stage/$plugin_dir/bin/backend"
install -m 0755 "$watchdog" "$stage/$plugin_dir/bin/decky-syncthing-watchdog"

zip_path="out/${name}-${version}.zip"
rm -f "$zip_path"
(cd "$stage" && zip -qrX "$OLDPWD/$zip_path" "$plugin_dir")
echo "package: $zip_path"
