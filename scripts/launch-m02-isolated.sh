#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

app=./src-tauri/target/release/good-luck-footwear-erp
if [[ ! -x $app ]]; then
  printf 'Build the release with npm run tauri -- build --no-bundle first.\n' >&2
  exit 1
fi

profile=$(mktemp -d /tmp/glf-m02-review.XXXXXXXX)
export XDG_DATA_HOME="$profile/data"
export XDG_CONFIG_HOME="$profile/config"
export XDG_CACHE_HOME="$profile/cache"
mkdir -p "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME"
printf 'Isolated profile %s\n' "$profile"
printf 'Close the first window, then press Enter to reopen and verify persistence.\n'
"$app"
if [[ -t 0 ]] && read -r; then
  "$app"
fi
