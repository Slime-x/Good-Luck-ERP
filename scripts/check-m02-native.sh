#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

release=${GLF_M02_RELEASE_BINARY:-"$PWD/src-tauri/target/release/good-luck-footwear-erp"}
development="$PWD/src-tauri/target/debug/good-luck-footwear-erp"
xvfb=${GLF_M02_XVFB:-Xvfb}
registry=${GLF_M02_ATSPI_REGISTRY:-/usr/lib/at-spi2-registryd}
executables=("$development" "$xvfb" "$registry" cc pkg-config python3 sqlite3 curl rg dbus-daemon magick)
if [[ ${1:-} != --m10a-ipc && ${1:-} != --m10e-seed && ${1:-} != --m11a-ipc && ${1:-} != --m11d-ipc && ${1:-} != --m12a-ipc && ${1:-} != --m12c-ipc && ${1:-} != --m12d-ipc ]]; then executables+=("$release"); fi
for executable in "${executables[@]}"; do
  command -v "$executable" >/dev/null || { printf 'Missing %s\n' "$executable" >&2; exit 1; }
done

probe=$(mktemp -d /tmp/glf-m02-native.XXXXXXXX)
pids=()
cleanup() {
  for pid in "${pids[@]}"; do kill "$pid" 2>/dev/null || true; done
}
trap cleanup EXIT
printf 'Isolated native test files in %s\n' "$probe"

read -ra atspi_flags <<< "$(pkg-config --cflags --libs atspi-2 gobject-2.0)"
cc -Wall -Wextra -Werror scripts/fixtures/window-tree.c -o "$probe/window-tree" "${atspi_flags[@]}"
read -ra xtest_flags <<< "$(pkg-config --cflags --libs xtst x11)"
cc -Wall -Wextra -Werror scripts/fixtures/x11-input.c -o "$probe/x11-input" "${xtest_flags[@]}"
unset WAYLAND_DISPLAY XAUTHORITY NO_AT_BRIDGE
export GDK_BACKEND=x11 WEBKIT_DISABLE_DMABUF_RENDERER=1 GTK_USE_PORTAL=0 GIO_USE_VFS=local
"$xvfb" -displayfd 3 -screen 0 1400x900x24 -nolisten tcp 3>"$probe/display" >"$probe/xvfb.log" 2>&1 &
pids+=("$!")
for attempt in {1..50}; do
  [[ -s $probe/display ]] && break
  sleep .1
done
if [[ ! -s $probe/display ]]; then
  tail -n 10 "$probe/xvfb.log" >&2
  exit 1
fi
export DISPLAY=":$(cat "$probe/display")"
export AT_SPI_BUS_ADDRESS="unix:path=$probe/a11y.sock"
pids+=("$(dbus-daemon --session --address="$AT_SPI_BUS_ADDRESS" --fork --print-pid)")
"$registry" >"$probe/registry.log" 2>&1 &
pids+=("$!")

profile() {
  export XDG_DATA_HOME="$probe/$1/data" XDG_CONFIG_HOME="$probe/$1/config" XDG_CACHE_HOME="$probe/$1/cache"
  mkdir -p "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME"
}
launch() {
  "$1" >"$probe/$2.log" 2>&1 &
  app_pid=$!
  pids+=("$app_pid")
}
expect_window() {
  local expected=$1 current= attempt
  for ((attempt = 0; attempt < ${GLF_M02_WINDOW_ATTEMPTS:-50}; attempt++)); do
    current=$("$probe/window-tree" "$app_pid" 2>/dev/null || true)
    if rg -q "$expected" <<<"$current"; then return; fi
    if rg -q '^heading M14c synthetic corrections and recovery failed$' <<<"$current"; then break; fi
    if rg -q 'heading (Database|Dispatch|Accounting( review)?|Returns and corrections|Wage and settlement|M09 review|Supplier and material|M10 review|M11 reporting|M11 document|M11 independent|M11 performance|M12 artifact|M12 independent|M12 performance|M12 fault) IPC check failed' <<<"$current"; then break; fi
    sleep .2
  done
  magick import -window root "$probe/failure.png" 2>/dev/null || true
  printf 'Expected %s in the window tree. Observed\n%s\n' "$expected" "$current" >&2
  return 1
}

xapp="$probe/x11-input"
read_app() { "$probe/window-tree" "$app_pid" "$@"; }
selected() { expect_window "page tab \[selected\]( \[focused\])? $1\$"; }
click_named() {
  local geometry x y
  geometry=$(read_app "$@")
  read -r x y <<<"$geometry"
  test -n "$x" && test -n "$y"
  "$xapp" click "$x" "$y"
}

source scripts/fixtures/m03-workspace.sh
source scripts/fixtures/m03-review.sh
source scripts/fixtures/m04-workspace.sh
source scripts/fixtures/m05-workspace.sh
source scripts/fixtures/m06-workspace.sh
source scripts/fixtures/m07-workspace.sh
source scripts/fixtures/m08-workspace.sh
source scripts/fixtures/m09-workspace.sh
source scripts/fixtures/m09e-workspace.sh
source scripts/fixtures/m10-workspace.sh
source scripts/fixtures/m10e-workspace.sh

if [[ ${1:-} == --m14c ]]; then
  source scripts/fixtures/m14c-workspace.sh
  check_m14c "$2"
  exit
fi

if [[ ${1:-} == --m14d-install ]]; then
  source scripts/fixtures/m14d-install.sh
  check_m14d_install "$2" "$3" "$4"
  exit
fi

if [[ ${1:-} == --m14d-documents ]]; then
  source scripts/fixtures/m14d-install.sh
  check_m14d_documents "$2"
  exit
fi

if [[ ${1:-} == --m14e-transfer ]]; then
  source scripts/fixtures/m14e-transfer.sh
  check_m14e_transfer "$2"
  exit
fi

if [[ ${1:-} == --m14e-transfer-failure ]]; then
  source scripts/fixtures/m14e-transfer.sh
  check_m14e_transfer_failure
  exit
fi

if [[ ${1:-} == --m14e-correction-dialogs ]]; then
  source scripts/fixtures/m14e-correction-dialogs.sh
  check_m14e_correction_dialogs "$2"
  exit
fi

seed_native_ipc() {
  if [[ -z ${server_pid:-} ]]; then
    mkdir "$probe/www"
    cp scripts/fixtures/m02-ipc.html "$probe/www/index.html"
    cp scripts/fixtures/{m02-ipc,m03a-ipc,m04a-ipc,m05a-ipc}.js "$probe/www/"
    python3 -m http.server 1420 --bind 127.0.0.1 --directory "$probe/www" >"$probe/server.log" 2>&1 &
    server_pid=$!
    pids+=("$server_pid")
    for attempt in {1..30}; do
      kill -0 "$server_pid"
      if curl -fsS http://127.0.0.1:1420/ 2>/dev/null | rg -q 'M02 IPC check'; then break; fi
      sleep .1
    done
    kill -0 "$server_pid"
  fi
  cp scripts/fixtures/m02-ipc.html "$probe/www/index.html"
  profile "${1:-development}"
  launch "$development" ipc
  expect_window '^heading Database IPC checks passed$'
  backup_dir="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/backups"
  mapfile -t backups < <(find "$backup_dir" -maxdepth 1 -type f -name '*.sqlite3')
  test "${#backups[@]}" -eq 1
  test "$(sqlite3 -readonly "${backups[0]}" 'PRAGMA integrity_check; PRAGMA foreign_key_check; SELECT revision FROM data_state;')" = $'ok\n1'
  ipc_db="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
  test "$(sqlite3 -readonly "$ipc_db" 'PRAGMA integrity_check; PRAGMA foreign_key_check; SELECT revision FROM data_state; SELECT count(*) FROM master_photos; SELECT count(*) FROM opening_accounts; SELECT count(*) FROM inventory_movements; SELECT count(*) FROM production_writes; SELECT count(*) FROM production_stock_movements;')" = $'ok\n17\n1\n3\n2\n4\n10'
  printf 'M02 through M05a IPC passed in the native development WebView. SQLite verified the isolated records and production movement revisions.\n'

  kill "$app_pid"
  wait "$app_pid" 2>/dev/null || true
}

seed_dispatch_ipc() {
  cp scripts/fixtures/m06a-ipc.js "$probe/www/"
  sed -e 's/m02-ipc\.js/m06a-ipc.js/' -e 's/M02 IPC/Dispatch IPC/g' \
    scripts/fixtures/m02-ipc.html > "$probe/www/index.html"
  profile dispatch-ipc
  launch "$development" dispatch-ipc
  expect_window '^heading Dispatch IPC checks passed$'
  dispatch_db="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
  test "$(sqlite3 -readonly "$dispatch_db" '
    PRAGMA integrity_check;
    PRAGMA foreign_key_check;
    SELECT revision FROM data_state;
    SELECT amount_paisa FROM opening_accounts;
    SELECT face_paisa FROM dispatch_obligations;
    SELECT packed_pairs, unpacked_pairs, shortage_pairs FROM dispatch_stock_movements;
    SELECT count(*) FROM production_writes;
  ')" = $'ok\n10\n5000000\n950000\n0|-10|0\n3'
  printf 'M06a dispatch IPC, stock source history, shared due, carton sequence and snapshot passed.\n'
  kill "$app_pid"
  wait "$app_pid" 2>/dev/null || true
}
seed_accounting_ipc() {
  cp scripts/fixtures/m07a-ipc.js "$probe/www/"
  sed -e 's/m02-ipc\.js/m07a-ipc.js/' -e 's/M02 IPC/Accounting IPC/g' \
    scripts/fixtures/m02-ipc.html > "$probe/www/index.html"
  profile "${1:-accounting-ipc}"
  launch "$development" accounting-ipc
  expect_window '^heading Accounting IPC checks passed$'
  accounting_db="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
  test "$(sqlite3 -readonly "$accounting_db" '
    PRAGMA integrity_check;
    PRAGMA foreign_key_check;
    SELECT revision FROM data_state;
    SELECT count(*), sum(cash_paisa) FROM customer_receipts;
    SELECT sum(cash_paisa), sum(waiver_paisa), sum(realised_margin_paisa) FROM customer_allocations;
    SELECT sum(face_paisa) FROM dispatch_obligations;
  ')" = $'ok\n10\n3|11000000\n11000000|500000|1900000\n12500000'
  kill "$app_pid"
  wait "$app_pid" 2>/dev/null || true
  launch "$release" accounting-reopen
  expect_window '^heading Overview$'
  test "$(sqlite3 -readonly "$accounting_db" 'PRAGMA integrity_check; PRAGMA foreign_key_check; SELECT revision FROM data_state;')" = $'ok\n10'
  kill "$app_pid"
  wait "$app_pid" 2>/dev/null || true
  printf 'M07a receipt, settlement, advance, dispatch and snapshot IPC passed. SQLite reconciled the isolated accounts after the release reopened them.\n'
}

seed_accounting_review() {
  cp scripts/fixtures/m07e-ipc.js "$probe/www/"
  sed -e 's/m02-ipc\.js/m07e-ipc.js/' -e 's/M02 IPC/Accounting review IPC/g' \
    scripts/fixtures/m02-ipc.html > "$probe/www/index.html"
  profile accounting-review
  launch "$development" accounting-review
  expect_window '^heading Accounting review IPC checks passed$'
  kill "$app_pid"
  wait "$app_pid" 2>/dev/null || true
  local review_dir="$XDG_DATA_HOME/com.goodluckfootwear.erp/database"
  python3 scripts/check-m07-reconciliation.py "$review_dir/erp.sqlite3"
  local -a snapshots=("$review_dir"/backups/erp-v0022-*.sqlite3)
  test "${#snapshots[@]}" -eq 1
  python3 scripts/check-m07-reconciliation.py "${snapshots[0]}"
}

check_m08a_ipc() {
  seed_accounting_ipc m08a-ipc
  cp scripts/fixtures/m08a-ipc.js "$probe/www/"
  sed -e 's/m02-ipc\.js/m08a-ipc.js/' -e 's/M02 IPC/Returns and corrections IPC/g' \
    scripts/fixtures/m02-ipc.html > "$probe/www/index.html"
  launch "$development" m08a-ipc
  expect_window '^heading Returns and corrections IPC checks passed$'
  kill "$app_pid"
  wait "$app_pid" 2>/dev/null || true
  launch "$release" m08a-reopen
  expect_window '^heading Overview$'
  test "$(sqlite3 -readonly "$accounting_db" '
    PRAGMA integrity_check;
    PRAGMA foreign_key_check;
    SELECT revision FROM data_state;
    SELECT count(*), sum(cash_paisa) FROM customer_receipts;
    SELECT count(*), sum(cash_paisa), sum(waiver_paisa) FROM customer_allocations;
    SELECT count(*) FROM customer_receipt_audit;
    SELECT original.method || char(32,8594,32) || edit.method
      FROM customer_receipt_metadata_corrections AS edit
      JOIN customer_receipts AS original ON original.revision = edit.receipt_revision;
    SELECT sum(damaged_pairs) FROM customer_return_lines;
    SELECT sum(cash_paisa) FROM customer_refunds;
    SELECT sum(cash_paisa) FROM customer_receipt_financial_corrections;
    SELECT count(*) FROM dispatch_cancellations;
    SELECT count(*) FROM customer_return_voids;
  ')" = $'ok\n21\n4|11001000\n3|11000000|500000\n4\nSynthetic transfer → Synthetic cash\n1\n2000000\n600\n1\n1'
  if [[ ${1:-} == --m08d ]]; then check_corrected_receipt_ledger; fi
  kill "$app_pid"
  wait "$app_pid" 2>/dev/null || true
  printf 'M08a return quote and posting, cash refund, receipt corrections, dispatch reversal, return void and release reopen passed.\n'
}

if [[ ${1:-} == --m09e ]]; then
  seed_native_ipc
  profile m09e-review
  ipc_db="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
  cp scripts/fixtures/m09e-ipc.js "$probe/www/"
  sed -e 's/m02-ipc\.js/m09e-ipc.js/' -e 's/M02 IPC/M09 review IPC/g' \
    scripts/fixtures/m02-ipc.html > "$probe/www/index.html"
  launch "$development" m09e-seed
  expect_window '^heading M09 review IPC seed checks passed$'
  kill "$app_pid"
  wait "$app_pid" 2>/dev/null || true
  check_m09e_workspaces

  sed -i 's/<body>/<body data-snapshot>/' "$probe/www/index.html"
  launch "$development" m09e-snapshot
  expect_window '^heading M09 review IPC snapshot checks passed$'
  kill "$app_pid"
  wait "$app_pid" 2>/dev/null || true
  snapshots=("$(dirname "$ipc_db")"/backups/erp-v0022-*.sqlite3)
  test "${#snapshots[@]}" -eq 1
  python3 scripts/check-m09-reconciliation.py "${snapshots[0]}" final
  exit
fi

if [[ ${1:-} == --m09b || ${1:-} == --m09c || ${1:-} == --m09d ]]; then
  seed_native_ipc "${1#--}"
  if [[ $1 == --m09c ]]; then
    launch "$release" packing-workspace
    expect_window '^heading Overview$'
    "$xapp" activate
    "$xapp" resize 1360 860
    open_wages
    check_packing_wages
  else
    check_production_wages
    if [[ $1 == --m09d ]]; then
      check_packing_wages
      check_wage_integration
    fi
  fi
  "$xapp" close
  wait "$app_pid"
  exit
fi

if [[ ${1:-} == --m11d-ipc || ${1:-} == --m11-workspace || ${1:-} == --m11e || ${1:-} == --m11e-ipc || ${1:-} == --m11e-perf || ${1:-} == --m12e || ${1:-} == --m12e-perf ]]; then
  seed_native_ipc
  fixture=m11d
  heading='M11 document'
  if [[ $1 == --m11e || $1 == --m11e-ipc ]]; then
    fixture=m11e
    heading='M11 independent'
  fi
  if [[ $1 == --m12e ]]; then
    fixture=m11e
    heading='M12 independent'
  fi
  if [[ $1 == --m11e-perf || $1 == --m12e-perf ]]; then
    fixture=m11e-perf
    heading='M11 performance'
    test -f "${GLF_M11E_PERF_PROFILE:?Set the synthetic performance profile path}/M11E-SYNTHETIC"
  fi
  profile "$fixture"
  node --input-type=module - "$probe/www" "$fixture" <<'JS'
import { resolve } from 'node:path'
import { build } from 'vite'
await build({
  configFile: false,
  build: {
    outDir: process.argv[2],
    emptyOutDir: false,
    rollupOptions: { input: resolve('scripts/fixtures', process.argv[3] + '-ipc.html') },
  },
})
JS
  cp "$probe/www/scripts/fixtures/$fixture-ipc.html" "$probe/www/index.html"
  if [[ $1 == --m12e ]]; then
    mkdir "$probe/external"
    sed -i "s|<body>|<body data-m12-review data-external-folder=\"$probe/external\">|" "$probe/www/index.html"
  fi
  if [[ $1 == --m11e-perf || $1 == --m12e-perf ]]; then
    if [[ $1 == --m12e-perf ]]; then
      heading='M12 performance'
      sed -i 's|<body>|<body data-m12-perf>|' "$probe/www/index.html"
    fi
    target="$XDG_DATA_HOME/com.goodluckfootwear.erp/database"
    mkdir -p "$target"
    source_db="$GLF_M11E_PERF_PROFILE/data/com.goodluckfootwear.erp/database/erp.sqlite3"
    sqlite3 -readonly "$source_db" ".backup '$target/erp.sqlite3'"
  fi
  launch "$development" "$fixture-ipc"
  expect_window "^heading $heading IPC checks passed$"
  if [[ $1 == --m12e ]]; then
    artifact_dir="$XDG_DATA_HOME/com.goodluckfootwear.erp/database"
    test "$(sqlite3 -readonly "$artifact_dir/erp.sqlite3" 'PRAGMA journal_mode;')" = wal
    read_app | rg 'M12 synthetic baseline|Fiscal reference'
    python3 scripts/check-m12e-reconciliation.py "$artifact_dir" "$probe/external/Good Luck Footwear Recovery" 22
    python3 scripts/check-m12e-office.py "$artifact_dir" "$probe/office" 22
    exit
  fi
  if [[ $1 == --m12e-perf ]]; then
    read_app | rg 'Full workbook|Workload'
    stat -c 'Workbook bytes %s' "$target/exports/good-luck-footwear.xlsx"
    exit
  fi
  if [[ $1 == --m11e-perf ]]; then
    read_app | rg 'Overview IPC|activity IPC|Format and sort|Full layout|PDF encoding|PNG encoding'
    exit
  fi
  printf 'Generated PDF and PNG pages under %s.\n' "$XDG_DATA_HOME/com.goodluckfootwear.erp/reports"
  if [[ $1 == --m11e ]]; then
    kill "$app_pid"
    wait "$app_pid" 2>/dev/null || true
    launch "$release" m11e-workspace
    source scripts/fixtures/m11e-workspace.sh
    check_m11e_workspace
  fi
  if [[ $1 == --m11-workspace ]]; then
    kill "$app_pid"
    wait "$app_pid" 2>/dev/null || true
    launch "$release" m11-workspace
    expect_window '^heading Overview$'
    "$xapp" activate
    "$xapp" resize 1360 860
    expect_window 'button Customer outstanding.*5204[.]48'
    click_named 'Customer outstanding NPR 5204.48' button
    selected Reports
    expect_window 'table cell 5204[.]48'
    click_named 'Synthetic Statement Customer' button
    selected 'Synthetic Statement Customer'
    "$xapp" key Alt_L Left
    selected Reports
    click_named 'Report' 'combo box'
    type_keys Home Down Down Down Down Return
    expect_window 'check box To current'
    click_named 'Customer' 'combo box'
    type_keys Home Down Return
    if ! rg -q '^menu item \[selected\] Synthetic Statement Customer$' <<<"$(read_app)"; then
      click_named 'Customer' 'combo box'
      type_keys End Return
    fi
    expect_window '^menu item \[selected\] Synthetic Statement Customer$'
    expect_window 'button Preview customer statement'
    click_named 'Preview customer statement' button
    expect_window 'dialog A4 report preview'
    expect_window 'image Report preview page 1'
    click_named 'Next preview page' button
    expect_window 'image Report preview page 2'
    "$xapp" key Escape
    "$xapp" close
    wait "$app_pid"
    printf '%s\n' 'M11 dashboard, ledger link, keyboard history and customer preview passed on Linux.'
  fi
  exit
fi

if [[ ${1:-} == --m12a-ipc || ${1:-} == --m12c-ipc || ${1:-} == --m12d-ipc || ${1:-} == --m12d-workspace || ${1:-} == --m12e-faults || ${1:-} == --m12e-workspace ]]; then
  seed_native_ipc
  profile m12a
  cp scripts/fixtures/m12a-ipc.js "$probe/www/"
  sed -e 's/m02-ipc\.js/m12a-ipc.js/' -e 's/M02 IPC/M12 artifact IPC/g' \
    scripts/fixtures/m02-ipc.html > "$probe/www/index.html"
  mkdir "$probe/selected-export"
  sed -i "s|<body>|<body data-export-folder=\"$probe/selected-export\">|" "$probe/www/index.html"
  if [[ $1 == --m12c-ipc ]]; then
    mkdir "$probe/external-backup"
    sed -i "s|<body |<body data-external-folder=$probe/external-backup |" "$probe/www/index.html"
  fi
  if [[ $1 == --m12d-ipc || $1 == --m12d-workspace || $1 == --m12e-workspace ]]; then
    sed -i 's|<body |<body data-restore=yes |' "$probe/www/index.html"
  fi
  launch "$development" m12a-ipc
  expect_window '^heading M12 artifact IPC checks passed$'
  artifact_dir="$XDG_DATA_HOME/com.goodluckfootwear.erp/database"
  images=("$artifact_dir"/backups/erp-v0022-*.sqlite3 "$artifact_dir"/recovery/backup-????????-????-????-????-????????????/database.sqlite3)
  test "${#images[@]}" -eq 2
  test "$(sqlite3 -readonly "$artifact_dir/erp.sqlite3" 'PRAGMA journal_mode;')" = wal
  for image in "${images[@]}"; do
    test "$(sqlite3 -readonly "$image" "
      PRAGMA journal_mode;
      PRAGMA integrity_check;
      SELECT count(*) FROM pragma_foreign_key_check;
      SELECT revision FROM data_state;
      SELECT pan FROM customers;
    ")" = $'delete\nok\n0\n3\n000000012'
  done
  test -s "$artifact_dir/exports/good-luck-footwear.xlsx"
  python3 scripts/check-m12-workbook.py "$probe/selected-export/good-luck-footwear.xlsx" "$artifact_dir/erp.sqlite3"
  if [[ $1 == --m12c-ipc ]]; then
    delivered=("$probe/external-backup/Good Luck Footwear Recovery"/backup-????????-????-????-????-????????????/database.sqlite3)
    test "${#delivered[@]}" -eq 1
    cmp "${images[1]}" "${delivered[0]}"
    sqlite3 -readonly "${delivered[0]}" 'SELECT revision FROM data_state;'
  fi
  if [[ $1 == --m12e-faults ]]; then
    source scripts/fixtures/m12e-faults.sh
    check_m12e_faults
  fi
  if [[ $1 == --m12d-workspace || $1 == --m12e-workspace ]]; then
    backup_dir=$(dirname "${images[1]}")
    backup_id=${backup_dir##*/backup-}
    kill "$app_pid"
    wait "$app_pid" 2>/dev/null || true
    launch "$release" m12d-workspace
    expect_window '^heading Overview$'
    "$xapp" activate
    "$xapp" resize 1360 860
    themes=(current)
    if [[ $1 == --m12e-workspace ]]; then themes=(light dark); fi
    generation=1
    for theme in "${themes[@]}"; do
      if [[ $theme != current ]]; then
        if rg -q "button( \\[focused\\])? Switch to $theme theme" <<<"$(read_app)"; then
          click_named "Switch to $theme theme" button
        fi
        opposite=dark
        if [[ $theme == dark ]]; then opposite=light; fi
        expect_window "button( \\[focused\\])? Switch to $opposite theme"
      fi
      m04_open_module d a t a
      selected 'Data & backups'
      if [[ $theme != current ]]; then
        primary="$probe/selected-export/good-luck-footwear.xlsx"
        for ((attempt = 0; attempt < 150; attempt++)); do
          if python3 scripts/check-m12-workbook.py "$primary" "$artifact_dir/erp.sqlite3" "$generation" > /dev/null 2>&1; then break; fi
          sleep .2
        done
        python3 scripts/check-m12-workbook.py "$primary" "$artifact_dir/erp.sqlite3" "$generation" > /dev/null
        touch "$probe/manual-export-$theme"
        focus_review_control 'Export now$' 70
        type_keys Return
        for ((attempt = 0; attempt < 150; attempt++)); do
          [[ $primary -nt "$probe/manual-export-$theme" ]] && break
          sleep .2
        done
        test "$primary" -nt "$probe/manual-export-$theme"
        python3 scripts/check-m12-workbook.py "$primary" "$artifact_dir/erp.sqlite3" "$generation"
        touch "$probe/manual-backup-$theme"
        focus_review_control 'Backup now$' 70
        type_keys Return
        for ((attempt = 0; attempt < 150; attempt++)); do
          manual_manifest=$(find "$artifact_dir/recovery" -mindepth 2 -maxdepth 2 -path '*/backup-????????-????-????-????-????????????/manifest.json' -newer "$probe/manual-backup-$theme" -print -quit)
          [[ -n $manual_manifest ]] && break
          sleep .2
        done
        test -n "$manual_manifest"
        test "$(sqlite3 -readonly "$(dirname "$manual_manifest")/database.sqlite3" 'PRAGMA integrity_check; PRAGMA foreign_key_check; SELECT revision FROM data_state;')" = $'ok\n3'
      fi
      expect_window "button Review restore of backup $backup_id"
      for ((attempt = 0; attempt < 70; attempt++)); do
        if rg -q "button \[focused\] Review restore of backup $backup_id" <<<"$(read_app)"; then break; fi
        type_keys Tab
      done
      expect_window "button \[focused\] Review restore of backup $backup_id"
      type_keys Return
      expect_window 'dialog Review database restore'
      if [[ $theme != current ]]; then
        magick import -window root "$probe/restore-$theme.png"
      fi
      expect_window 'description value Compatible'
      safety_dir=$(python3 - "$artifact_dir/recovery" <<'PYFIX'
from pathlib import Path
import sys

paths = Path(sys.argv[1]).glob("backup-safety-*")
print(max(paths, key=lambda path: (path / "manifest.json").stat().st_mtime_ns))
PYFIX
)
      safety_id=${safety_dir##*/backup-safety-}
      expect_window "description value $safety_id"
      test "$(sqlite3 -readonly "$safety_dir/database.sqlite3" '
        PRAGMA integrity_check;
        SELECT count(*) FROM pragma_foreign_key_check;
        SELECT revision FROM data_state;
      ')" = $'ok\n0\n3'
      click_named 'Type RESTORE to confirm'
      "$xapp" type RESTORE
      click_named 'Restore database'
      expect_window 'Database restored to revision 3'
      selected Overview
      ((generation += 1))
      test "$(sqlite3 -readonly "$artifact_dir/erp.sqlite3" 'SELECT revision FROM data_state;')" = 3
      python3 - "$artifact_dir/database-origin.json" "$generation" <<'PYFIX'
import json
import sys
from pathlib import Path

assert json.loads(Path(sys.argv[1]).read_text())["restoreGeneration"] == int(sys.argv[2])
PYFIX
      if [[ $theme != current ]]; then
        magick import -window root "$probe/overview-$theme.png"
        printf 'Manual export, backup and guided restore passed in the %s theme at generation %s.\n' "$theme" "$generation"
      fi
    done
    printf '%s\n' 'M12d desktop confirmation, an actual database restore and Overview reload passed.'
  fi
  printf 'M12 native IPC and independent SQLite checks passed in %s.\n' "$artifact_dir"
  exit
fi

if [[ ${1:-} == --m11a-ipc ]]; then
  seed_native_ipc
  profile m11a
  cp scripts/fixtures/m11a-ipc.js "$probe/www/"
  sed -e 's/m02-ipc\.js/m11a-ipc.js/' -e 's/M02 IPC/M11 reporting IPC/g' \
    scripts/fixtures/m02-ipc.html > "$probe/www/index.html"
  launch "$development" m11a-ipc
  expect_window '^heading M11 reporting IPC checks passed$'
  printf '%s\n' 'M11a reporting IPC passed in the native development WebView.'
  exit
fi

if [[ ${1:-} == --m10e || ${1:-} == --m10e-seed ]]; then
  seed_native_ipc
  profile m10e-review
  ipc_db="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
  cp scripts/fixtures/m10e-ipc.js "$probe/www/"
  sed -e 's/m02-ipc\.js/m10e-ipc.js/' -e 's/M02 IPC/M10 review IPC/g' \
    scripts/fixtures/m02-ipc.html > "$probe/www/index.html"
  launch "$development" m10e-seed
  expect_window '^heading M10 review IPC seed checks passed$'
  kill "$app_pid"
  wait "$app_pid" 2>/dev/null || true
  python3 scripts/check-m10-reconciliation.py "$ipc_db" seed
  if [[ $1 == --m10e-seed ]]; then exit; fi
  check_m10e_workspace
  python3 scripts/check-m10-reconciliation.py "$ipc_db" final

  sed -i 's/<body>/<body data-snapshot>/' "$probe/www/index.html"
  launch "$development" m10e-snapshot
  expect_window '^heading M10 review IPC snapshot checks passed$'
  kill "$app_pid"
  wait "$app_pid" 2>/dev/null || true
  snapshots=("$(dirname "$ipc_db")"/backups/erp-v0022-*.sqlite3)
  test "${#snapshots[@]}" -eq 1
  python3 scripts/check-m10-reconciliation.py "${snapshots[0]}" final --same-records-as "$ipc_db"
  exit
fi

if [[ ${1:-} == --m10a || ${1:-} == --m10a-ipc || ${1:-} == --m10b || ${1:-} == --m10c || ${1:-} == --m10d ]]; then
  seed_native_ipc m10a
  cp scripts/fixtures/m10a-ipc.js "$probe/www/"
  sed -e 's/m02-ipc\.js/m10a-ipc.js/' -e 's/M02 IPC/Supplier and material IPC/g' \
    scripts/fixtures/m02-ipc.html > "$probe/www/index.html"
  launch "$development" supplier-material-ipc
  expect_window '^heading Supplier and material IPC checks passed$'
  kill "$app_pid"
  wait "$app_pid" 2>/dev/null || true
  ipc_db="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
  test "$(sqlite3 -readonly "$ipc_db" "
    PRAGMA integrity_check;
    SELECT count(*) FROM pragma_foreign_key_check;
    SELECT sum(amount_paisa) FROM supplier_material_writes WHERE kind = 'payment';
    SELECT sum(quantity_millionths) FROM material_transaction_lines;
    SELECT count(*) FROM supplier_allocations;
  ")" = $'ok\n0\n2000\n-1\n2'
  printf 'M10a IPC and SQLite reconciliation passed.\n'
  if [[ $1 == --m10a-ipc ]]; then exit; fi
  if [[ $1 == --m10b || $1 == --m10c || $1 == --m10d ]]; then
    if [[ $1 == --m10d ]]; then
      launch "$release" supplier-material-workspace
    else
      cp -r dist/. "$probe/www/"
      launch "$development" supplier-material-workspace
    fi
    expect_window '^heading Overview$'
    "$xapp" activate
    "$xapp" resize 1360 860
    check_material_purchases
    if [[ $1 == --m10c || $1 == --m10d ]]; then check_supplier_account; fi
    if [[ $1 == --m10d ]]; then check_material_stock_integration; fi
    "$xapp" close
    wait "$app_pid"
    if [[ $1 == --m10d ]]; then
      launch "$release" m10d-workspace-restart
      expect_window '^heading Current balances$'
      expect_window 'button Synthetic manual material.*1[.]250000 ?Fixture custom unit'
      "$xapp" activate
      "$xapp" resize 1040 740
      click_named 'Switch to light theme' button
      expect_window 'Switch to dark theme'
      "$xapp" close
      wait "$app_pid"
      printf 'M10d release restart, compact resize and light theme passed.\n'
    fi
    exit
  fi
  launch "$release" supplier-material-restart
  expect_window '^heading Overview$'
  "$xapp" activate
  "$xapp" close
  wait "$app_pid"
  exit
fi

if [[ ${1:-} == --m09a ]]; then
  seed_native_ipc m09a
  cp scripts/fixtures/m09a-ipc.js "$probe/www/"
  sed -e 's/m02-ipc\.js/m09a-ipc.js/' -e 's/M02 IPC/Wage and settlement IPC/g' \
    scripts/fixtures/m02-ipc.html > "$probe/www/index.html"
  launch "$development" wages-ipc
  expect_window '^heading Wage and settlement IPC checks passed$'
  kill "$app_pid"
  wait "$app_pid" 2>/dev/null || true

  launch "$release" settled-production
  expect_window '^heading Overview$'
  "$xapp" activate
  "$xapp" resize 1360 860
  m04_open_module p r o d u c t i o n
  selected Production
  click_named Uppers
  expect_window 'Period total · 10 pairs'

  click_named Void
  expect_window 'dialog Void upper production'
  click_named 'Correction reason'
  type_keys a u d i t
  click_named 'Review entry'
  expect_window 'WSET-82/0001 covers 10 pairs'
  expect_window 'Voiding removes this record from current production totals'
  click_named Cancel
  expect_window 'Discard unsaved changes'
  click_named 'Discard changes'
  expect_window 'Period total · 10 pairs'

  click_named Edit
  expect_window 'dialog Edit upper production'
  m04_replace 'Pairs 1' 2 0
  click_named 'Correction reason'
  type_keys r e c o u n t
  click_named 'Review entry'
  expect_window 'WSET-82/0001 covers 10 pairs'
  expect_window 'The edited record will require explicit settlement coverage'
  focus_review_control 'I confirm this backdated entry'
  type_keys space
  focus_review_control 'I confirm the change to settlement coverage'
  type_keys space
  focus_review_control 'Confirm and post'
  type_keys Return
  expect_window 'Period total · 20 pairs'
  test "$(sqlite3 -readonly "$ipc_db" "
    PRAGMA integrity_check;
    PRAGMA foreign_key_check;
    SELECT department, amount_paisa FROM current_wage_payments ORDER BY revision;
    SELECT p.total_pairs, a.action FROM wage_settlement_coverage AS c
      JOIN production_writes AS p ON p.revision = c.production_revision
      JOIN audit_log AS a ON a.revision = p.revision;
    SELECT p.total_pairs, a.action FROM production_writes AS p JOIN audit_log AS a USING (revision)
      WHERE p.department = 'upper' ORDER BY revision DESC LIMIT 1;
  ")" = $'ok\nshoe|3002\nupper|2003\npacking|1501\n10|post\n20|edit'
  "$xapp" close
  wait "$app_pid"
  printf 'M09a wage IPC, settled-production edit and void warnings, draft cancellation, and cash and coverage reconciliation passed.\n'
  exit
fi

if [[ ${1:-} == --m08b || ${1:-} == --m08c || ${1:-} == --m08d ]]; then
  seed_native_ipc
  seed_accounting_ipc m08b-workspace
  check_return_workspace "${1:-}"
  if [[ ${1:-} != --m08b ]]; then
    check_refund_workspace "${1:-}"
    seed_dispatch_ipc
    check_dispatch_reversal_workspace "${1:-}"
    if [[ ${1:-} == --m08d ]]; then check_m08a_ipc --m08d; fi
  fi
  exit
fi

if [[ ${1:-} == --m08a-ipc ]]; then
  seed_native_ipc
  check_m08a_ipc
  exit
fi

if [[ ${1:-} == --m08e-receipt ]]; then
  if [[ ${2:-} ]]; then
    test "$(sqlite3 -readonly "$2" "PRAGMA user_version; SELECT revision FROM data_state; SELECT name FROM customers;")" = $'22\n10\nSynthetic M07 buyer'
    profile m08e-receipt-review
    accounting_db="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
    mkdir -p "$(dirname "$accounting_db")"
    cp "$2" "$accounting_db"
  else
    seed_native_ipc
    seed_accounting_ipc m08e-receipt-review
  fi
  check_manual_receipt_correction
  exit
fi

if [[ ${1:-} == --m07e-oracle ]]; then
  seed_native_ipc
  seed_accounting_review
  exit
fi

if [[ ${1:-} == --m07d-only ]]; then
  seed_native_ipc
  seed_accounting_ipc
  check_customer_ledger
  exit
fi

if [[ ${1:-} == --m07c-only ]]; then
  seed_native_ipc
  seed_accounting_ipc
  check_settlement_workspace
  exit
fi

if [[ ${1:-} == --m07b-only ]]; then
  seed_native_ipc
  seed_accounting_ipc
  check_payment_workspace
  exit
fi

if [[ ${1:-} == --m07a-only ]]; then
  seed_native_ipc
  seed_accounting_ipc
  exit
fi

if [[ ${1:-} == --m06b-only || ${1:-} == --m06c-only ]]; then
  seed_native_ipc
  seed_dispatch_ipc
  check_dispatch_entry
  if [[ ${1:-} == --m06c-only ]]; then check_dispatch_history; fi
  exit
fi

if [[ ${1:-} == --m06d-only || ${1:-} == --m06e-only ]]; then
  seed_native_ipc
  seed_dispatch_ipc
  check_dispatch_integration
  if [[ ${1:-} == --m06e-only ]]; then
    check_dispatch_history
    check_dispatch_shortage_review
  fi
  exit
fi

if [[ ${1:-} == --m05b-only ]]; then
  seed_native_ipc
  check_shoe_production
  exit
fi

if [[ ${1:-} == --m05c-only ]]; then
  seed_native_ipc
  check_upper_production
  exit
fi

if [[ ${1:-} == --m05d-only ]]; then
  seed_native_ipc
  check_inventory_production_integration
  exit
fi

if [[ ${1:-} == --review-only ]]; then
  check_m03_review
  exit
fi

if [[ ${1:-} == --history-only ]]; then
  check_workspace_history
  exit
fi

if [[ ${1:-} == --m07e ]]; then
  seed_native_ipc accounting-review-base
  seed_accounting_review
  seed_accounting_ipc payments-review
  check_payment_workspace
  seed_accounting_ipc settlements-review
  check_settlement_workspace
  seed_accounting_ipc ledger-review
  check_customer_ledger
fi

check_workspace_history

profile release
launch "$release" release
first_pid=$app_pid
expect_window '^heading Overview$'
release_db="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
test "$(sqlite3 -readonly "$release_db" 'PRAGMA user_version; SELECT revision FROM data_state;')" = $'22\n0'
launch "$release" locked
expect_window '^heading Unable to open the ERP database$'
expect_window 'database is in use'
kill "$app_pid" "$first_pid"
wait "$app_pid" "$first_pid" 2>/dev/null || true
launch "$release" reopen
expect_window '^heading Overview$'
kill "$app_pid"
wait "$app_pid" 2>/dev/null || true
test "$(sqlite3 -readonly "$release_db" 'PRAGMA integrity_check; PRAGMA foreign_key_check;')" = ok
printf 'Release opened SQLite, reported the second-instance lock and reopened the same isolated database.\n'

profile workspace
launch "$release" workspace
expect_window '^heading Overview$'
"$xapp" activate
selected Overview
printf 'Native release opened at %s\n' "$("$xapp" size)"
if [[ $(read_app) == *"Switch to light theme"* ]]; then
  click_named 'Switch to light theme'
fi
expect_window 'Switch to dark theme'
"$xapp" key Control_L k
expect_window 'dialog Go to module'
expect_window 'list item \[selected\] \[focused\] Overview'
type_keys c a t a l o g u e
"$xapp" key Return
expect_window 'page tab \[selected\] \[focused\] Catalogue'
"$xapp" key Control_L w
selected Overview
printf 'Obsidian Light keyboard focus reached the picker and the selected tab\n'
click_named 'Switch to dark theme'
expect_window 'Switch to light theme'
"$xapp" key Control_L Shift_L l
expect_window 'Switch to dark theme'
printf 'Mouse and keyboard changed theme in both directions\n'

click_named Catalogue
selected Catalogue
expect_window 'button New article'
click_named Inventory
selected Inventory
expect_window 'heading Finished stock'
click_named Catalogue
selected Catalogue
read -r tab_x tab_y <<<"$(read_app Inventory | awk '$1 > 228 && $2 < 55 { print }')"
"$xapp" click "$tab_x" "$tab_y"
selected Inventory
read -r tab_x tab_y <<<"$(read_app Catalogue | awk '$1 > 228 && $2 < 55 { print }')"
"$xapp" click "$tab_x" "$tab_y"
selected Catalogue
test "$(read_app | rg -c 'page tab( \[[^]]+\])* (Overview|Catalogue|Inventory)$')" -eq 3
test "$(read_app | rg -c 'page tab( \[[^]]+\])* Catalogue$')" -eq 1
click_named 'Close Catalogue tab'
selected Inventory
"$xapp" key Control_L Tab
selected Overview
"$xapp" key Control_L Shift_L Tab
selected Inventory
"$xapp" key Left
selected Overview
"$xapp" key Right
selected Inventory
"$xapp" key Delete
selected Overview
printf 'Sidebar, tab reuse, click-to-switch, click-to-close, Ctrl+Tab, reverse cycling, arrows and Delete verified\n'

"$xapp" key Control_L k
expect_window 'dialog Go to module'
expect_window 'combo box Find a module'
expect_window 'list item \[selected\] \[focused\] Overview'
type_keys b a c k u p s
"$xapp" key Return
selected 'Data & backups'
"$xapp" key Control_L k
expect_window 'dialog Go to module'
"$xapp" key Escape
selected 'Data & backups'
[[ $(read_app) != *"dialog Go to module"* ]]
"$xapp" key Control_L w
selected Overview
printf 'Ctrl+K picker, text search, Enter, Escape and Ctrl+W verified\n'

# Reach the Inventory action through keyboard focus before opening it.
focus_review_control 'Open inventory$' 75
click_named 'Open inventory' button
selected Inventory
click_named 'Production'
selected Production
expect_window '^heading Shoe production$'
click_named 'Reports'
selected Reports
expect_window '^heading Reports$'
expect_window '^combo box Report$'
"$xapp" resize 480 420
test "$("$xapp" size)" = 480x420
[[ $(read_app) != *"landmark Modules"* ]]
expect_window 'button Go to module'
expect_window 'button Keyboard shortcuts'
selected Reports
click_named 'Keyboard shortcuts'
expect_window 'dialog Keyboard shortcuts'
"$xapp" key Escape
"$xapp" resize 1200 800
test "$("$xapp" size)" = 1200x800
expect_window 'landmark Modules'
selected Reports
printf 'Resized 1200×800 → 480×420 → 1200×800, with compact module access and selected tab intact\n'

click_named 'Data & backups'
selected 'Data & backups'
click_named 'Switch to dark theme'
expect_window 'Switch to light theme'
"$xapp" close
wait "$app_pid"
launch "$release" workspace-reopen
expect_window "^heading Data & backups$"
"$xapp" activate
selected 'Data & backups'
expect_window 'Switch to light theme'
expect_window 'page tab Inventory'
expect_window 'page tab Production'
expect_window 'page tab Reports'
"$xapp" close
wait "$app_pid"
printf 'Native close/reopen restored dark theme, active tab and background tabs.\n'

profile master_workspace
launch "$release" master-workspace
expect_window '^heading Overview$'
"$xapp" activate
check_catalogue_and_materials
check_customers_and_locations
check_suppliers_and_workspace
check_opening_workflows
check_m04_review
"$xapp" close
wait "$app_pid"

check_m03_review

seed_native_ipc
check_inventory_production_integration

if [[ ${1:-} == --m05e || ${1:-} == --m06a || ${1:-} == --m06e || ${1:-} == --m07a || ${1:-} == --m07e ]]; then
  seed_native_ipc shoe-review
  check_shoe_production
  seed_native_ipc upper-review
  check_upper_production
fi

if [[ ${1:-} == --m06a || ${1:-} == --m06e || ${1:-} == --m07a || ${1:-} == --m07e ]]; then
  seed_dispatch_ipc
fi

if [[ ${1:-} == --m06e || ${1:-} == --m07a || ${1:-} == --m07e ]]; then
  check_dispatch_integration
  check_dispatch_history
  check_dispatch_shortage_review
fi

if [[ ${1:-} == --m07a ]]; then
  seed_accounting_ipc
fi
