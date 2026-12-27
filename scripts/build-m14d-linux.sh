#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

# rustc embeds source paths in panic locations. Keep local account and checkout
# paths out of the packaged executable while retaining useful source locations.
registry_root=$(realpath "${CARGO_HOME:-$HOME/.cargo}")
export CARGO_ENCODED_RUSTFLAGS
CARGO_ENCODED_RUSTFLAGS=$(printf '%s\037%s' \
  "--remap-path-prefix=$PWD=/build/erp" \
  "--remap-path-prefix=$registry_root=/build/cargo")
CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2} CARGO_NET_OFFLINE=${CARGO_NET_OFFLINE:-true} \
  npm run tauri -- build --no-bundle -- --locked
