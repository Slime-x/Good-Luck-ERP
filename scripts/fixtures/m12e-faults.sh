# Uses the isolated m12a IPC seed and its selected export folder.
check_m12e_faults() {
  local primary="$probe/selected-export/good-luck-footwear.xlsx"
  local database="$artifact_dir/erp.sqlite3"
  local stage alternate exit_code latest
  cc -Wall -Wextra -Werror -fPIC -shared scripts/fixtures/m12e-faults.c -o "$probe/faults.so" -ldl
  cp scripts/fixtures/m12e-faults.js "$probe/www/"
  mkdir "$probe/external-fault"
  kill "$app_pid"
  wait "$app_pid" 2>/dev/null || true

  fault_page() {
    sed -e 's/m02-ipc\.js/m12e-faults.js/' \
      -e "s|<body>|<body data-phase=\"$1\" data-external-folder=\"$probe/external-fault\">|" \
      scripts/fixtures/m02-ipc.html > "$probe/www/index.html"
  }

  launch_fault_app() {
    fault_page "$1"
    GLF_M12E_FAULT_ROOT="$probe" LD_PRELOAD="$probe/faults.so" "$development" >"$probe/$1.log" 2>&1 &
    app_pid=$!
    pids+=("$app_pid")
  }

  stop_fault_app() {
    kill "$app_pid"
    wait "$app_pid" 2>/dev/null || true
  }

  wait_for_interruption() {
    for ((attempt = 0; attempt < 220; attempt++)); do
      if ! kill -0 "$app_pid" 2>/dev/null; then break; fi
      sleep .1
    done
    if kill -0 "$app_pid" 2>/dev/null; then return 1; fi
    exit_code=0
    wait "$app_pid" || exit_code=$?
    test "$exit_code" -eq 137
    rg -qx "$1" "$probe/fault-hits"
  }

  workbook_at() {
    python3 - "$1" "$2" <<'PY'
from pathlib import Path
import runpy
import sys

read = runpy.run_path("scripts/check-m12e-reconciliation.py")["workbook"]
assert dict(read(Path(sys.argv[1]))["Metadata"][1:])["dataRevision"] == sys.argv[2]
PY
  }

  for stage in export-full export-locked; do
    cp "$primary" "$probe/prior-$stage.xlsx"
    if [[ $stage == export-full ]]; then
      printf '%s\n' "$stage" > "$probe/fault-mode"
    else
      mv "$primary" "$probe/preserved-primary.xlsx"
      mkdir "$primary"
    fi
    launch_fault_app "$stage"
    expect_window '^heading M12 fault observed$'
    latest=$(sqlite3 -readonly "$database" 'SELECT revision FROM data_state;')
    case "$stage" in
      export-full)
        rg -qx "$stage" "$probe/fault-hits"
        cmp "$primary" "$probe/prior-$stage.xlsx"
        test "$latest" = 4
        workbook_at "$primary" 3
        ;;
      export-locked)
        test "$latest" = 5
        cmp "$probe/preserved-primary.xlsx" "$probe/prior-$stage.xlsx"
        workbook_at "$probe/preserved-primary.xlsx" 4
        alternate=$(find "$probe/selected-export" -maxdepth 1 -name '*-r5-*.xlsx' -print)
        test -n "$alternate"
        workbook_at "$alternate" 5
        rmdir "$primary"
        mv "$probe/preserved-primary.xlsx" "$primary"
        ;;
    esac
    : > "$probe/fault-mode"
    expect_window '^heading M12 fault retry checks passed$'
    workbook_at "$primary" "$latest"
    stop_fault_app
    printf '%s preserved the primary and the commit, then recovered by automatic retry.\n' "$stage"
  done

  launch_fault_app export-crash
  expect_window '^heading M12 crash point ready$'
  cp "$primary" "$probe/prior-export-crash.xlsx"
  workbook_at "$probe/prior-export-crash.xlsx" 5
  printf '%s\n' export-crash > "$probe/fault-mode"
  wait_for_interruption export-crash
  cmp "$primary" "$probe/prior-export-crash.xlsx"
  workbook_at "$primary" 5
  test "$(sqlite3 -readonly "$database" 'SELECT revision FROM data_state;')" = 6
  candidate=$(find "$probe/selected-export" -maxdepth 1 -name '.tmp*' -type f -print)
  test -n "$candidate"
  workbook_at "$candidate" 6
  : > "$probe/fault-mode"
  launch_fault_app reopen
  expect_window '^heading M12 fault retry checks passed$'
  workbook_at "$primary" 6
  stop_fault_app
  printf '%s\n' 'SIGKILL left a private staged XLSX and preserved the prior primary. The restarted process published revision 6.'

  launch_fault_app restore-crash
  expect_window '^heading M12 crash point ready$'
  printf '%s\n' restore-crash > "$probe/fault-mode"
  wait_for_interruption restore-crash
  test "$(rg -cx restore-wal-write "$probe/fault-hits")" = 3
  test "$(sqlite3 -readonly "$database" 'PRAGMA integrity_check; PRAGMA foreign_key_check; SELECT revision FROM data_state;')" = $'ok\n6'
  safety=$(find "$artifact_dir/recovery" -maxdepth 1 -type d -name 'backup-safety-*')
  test "$(sqlite3 -readonly "$safety/database.sqlite3" 'PRAGMA integrity_check; SELECT revision FROM data_state;')" = $'ok\n6'
  : > "$probe/fault-mode"
  launch_fault_app reopen
  expect_window '^heading M12 fault retry checks passed$'
  workbook_at "$primary" 6
  stop_fault_app
  printf '%s\n' 'SIGKILL after three live WAL writes preserved revision 6, its safety image and a usable restarted application.'

  printf '%s\n' external-full > "$probe/fault-mode"
  launch_fault_app external-full
  expect_window '^heading M12 fault observed$'
  rg -qx external-full "$probe/fault-hits"
  test -z "$(find "$probe/external-fault" -type f -name database.sqlite3 -print -quit)"
  test "$(sqlite3 -readonly "$database" 'SELECT revision FROM data_state;')" = 6
  : > "$probe/fault-mode"
  expect_window '^heading M12 fault retry checks passed$'
  external=$(find "$probe/external-fault" -type f -name database.sqlite3 -print)
  test "$(sqlite3 -readonly "$external" 'PRAGMA integrity_check; PRAGMA foreign_key_check; SELECT revision FROM data_state;')" = $'ok\n6'
  cmp "$external" "$artifact_dir/recovery/$(basename "$(dirname "$external")")/database.sqlite3"
  stop_fault_app
  printf '%s\n' 'Injected external ENOSPC preserved the local image. Retrying delivered a byte-identical verified copy.'
}
