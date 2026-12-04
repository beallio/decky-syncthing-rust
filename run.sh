#!/usr/bin/env bash
set -euo pipefail

PROJECT_DIR="steamdeck-decky-syncthing"
CACHE_ROOT="/tmp/${PROJECT_DIR}"

export TMPDIR="${CACHE_ROOT}"
export XDG_CACHE_HOME="${CACHE_ROOT}/.cache"
export PYTHONPYCACHEPREFIX="${CACHE_ROOT}/__pycache__"
export UV_PROJECT_ENVIRONMENT="${CACHE_ROOT}/.venv"
export UV_CACHE_DIR="${CACHE_ROOT}/.uv_cache"
export RUFF_CACHE_DIR="${CACHE_ROOT}/.ruff_cache"
export PYTEST_CACHE_DIR="${CACHE_ROOT}/.pytest_cache"
export COVERAGE_FILE="${CACHE_ROOT}/.coverage"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/var/tmp/${PROJECT_DIR}/cargo-target}"
export npm_config_cache="${CACHE_ROOT}/.npm"
export PNPM_STORE_DIR="${CACHE_ROOT}/.pnpm-store"

mkdir -p \
  "${CACHE_ROOT}" \
  "${XDG_CACHE_HOME}" \
  "${PYTHONPYCACHEPREFIX}" \
  "${UV_CACHE_DIR}" \
  "${CARGO_TARGET_DIR}" \
  "${npm_config_cache}" \
  "${PNPM_STORE_DIR}"

exec "$@"
