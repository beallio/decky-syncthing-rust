#!/usr/bin/env bash
# Packages the built frontend, static musl native backend, and static musl watchdog
# into out/steamdeck-decky-syncthing.zip.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

name="steamdeck-decky-syncthing"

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
mkdir -p "$stage/$name/bin" "$stage/$name/dist" out
cp plugin.json package.json main.py LICENSE README.md "$stage/$name/"
cp dist/index.js "$stage/$name/dist/"
install -m 0755 "$backend" "$stage/$name/bin/backend"
install -m 0755 "$watchdog" "$stage/$name/bin/decky-syncthing-watchdog"

rm -f "out/$name.zip"
(cd "$stage" && zip -qrX "$OLDPWD/out/$name.zip" "$name")
echo "package: out/$name.zip"
