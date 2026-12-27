compare_installed_database() {
  python3 - "$1" "$2" <<'PY'
from collections import Counter
from pathlib import Path
import sqlite3, sys

with sqlite3.connect(Path(sys.argv[1]).as_uri() + '?mode=ro', uri=True) as original, \
     sqlite3.connect(Path(sys.argv[2]).as_uri() + '?mode=ro', uri=True) as current:
    assert current.execute('PRAGMA integrity_check').fetchall() == [('ok',)]
    assert current.execute('PRAGMA foreign_key_check').fetchall() == []
    tables = [name for (name,) in original.execute("""SELECT name FROM sqlite_schema
        WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name""")]
    for table in tables:
        columns = [column[1] for column in original.execute(f'PRAGMA table_info("{table}")')]
        fields = ', '.join(f'"{name}"' for name in columns)
        query = f'SELECT {fields} FROM "{table}"'
        if table == 'schema_migrations':
            query += f' WHERE version <= {original.execute("PRAGMA user_version").fetchone()[0]}'
        assert Counter(original.execute(query)) == Counter(current.execute(query)), table
    assert current.execute('SELECT count(*) FROM master_photos').fetchone() == (1,)
    print(f'All {len(tables)} original tables including photo bytes, audit and request histories preserved.')
PY
}

check_m14d_install() {
  local old candidate snapshot installed db database_dir started
  old=$(realpath "$1")
  candidate=$(realpath "$2")
  snapshot=$(realpath "$3")
  test "$(sqlite3 -readonly "$snapshot" 'PRAGMA user_version; SELECT revision FROM data_state;')" = $'12\n101'
  mkdir -p "$probe"/{install-root,pacman-db,pacman-cache,pacman-hooks}
  printf '[options]\nArchitecture = x86_64\nSigLevel = Never\n' > "$probe/pacman.conf"
  local -a pkg=(fakeroot pacman --config "$probe/pacman.conf" --root "$probe/install-root"
    --dbpath "$probe/pacman-db" --cachedir "$probe/pacman-cache" --hookdir "$probe/pacman-hooks"
    --logfile "$probe/pacman.log" --noconfirm)
  # Keep package mutations inside the disposable root. Runtime libraries come from the CachyOS host.
  "${pkg[@]}" -Udd "$old"
  installed="$probe/install-root/usr/bin/good-luck-footwear-erp"
  profile upgrade
  database_dir="$XDG_DATA_HOME/com.goodluckfootwear.erp/database"
  db="$database_dir/erp.sqlite3"
  mkdir -p "$database_dir"
  cp "$snapshot" "$db"
  launch "$installed" published-installed
  expect_window '^heading Overview$'
  "$xapp" activate
  if rg -q 'Switch to light theme' <<<"$(read_app)"; then click_named 'Switch to light theme'; fi
  expect_window 'Switch to dark theme'
  kill "$app_pid"
  wait "$app_pid" 2>/dev/null || true

  "${pkg[@]}" -Udd "$candidate"
  "${pkg[@]}" -Q good-luck-footwear-erp | rg '0\.1\.0-2$'
  started=$(date +%s%N)
  launch "$installed" upgraded-installed
  expect_window '^heading Overview$'
  printf 'Startup with schema 12 migration to Overview: %s ms\n' "$(( ($(date +%s%N) - started) / 1000000 ))"
  expect_window 'Switch to dark theme'
  test "$(sqlite3 -readonly "$db" 'PRAGMA user_version; SELECT revision FROM data_state;')" = $'22\n101'
  compare_installed_database "$snapshot" "$db"
  "$xapp" activate
  "$xapp" resize 1360 860
  m04_open_module d a t a
  selected 'Data & backups'
  focus_review_control 'Backup now$' 70
  type_keys Return
  local manifest backup_id
  for attempt in {1..150}; do
    manifest=$(find "$database_dir/recovery" -mindepth 2 -maxdepth 2 -path '*/backup-????????-????-????-????-????????????/manifest.json' -print -quit)
    [[ -n $manifest ]] && break
    sleep .2
  done
  test -n "$manifest"
  backup_id=$(basename "$(dirname "$manifest")")
  backup_id=${backup_id#backup-}
  expect_window "button Review restore of backup $backup_id"
  focus_review_control "Review restore of backup $backup_id" 70
  type_keys Return
  expect_window '^dialog Review database restore$'
  click_named 'Type RESTORE to confirm'
  "$xapp" type RESTORE
  click_named 'Restore database'
  expect_window 'Database restored to revision 101'
  kill "$app_pid"
  wait "$app_pid" 2>/dev/null || true
  local before after
  before=$(sha256sum "$db" "$manifest")
  "${pkg[@]}" -Rdd good-luck-footwear-erp
  test ! -e "$installed"
  after=$(sha256sum "$db" "$manifest")
  test "$before" = "$after"
  printf 'Installed upgrade, schema 12 to 22, UI theme, photo, history, manual backup, actual restore and uninstall data preservation passed.\n'

  "${pkg[@]}" -Udd "$candidate"
  profile upgrade
  launch "$installed" reinstalled-existing-profile
  expect_window '^heading Overview$'
  expect_window 'Switch to dark theme'
  compare_installed_database "$snapshot" "$db"
  kill "$app_pid"
  wait "$app_pid" 2>/dev/null || true

  profile replacement
  launch "$installed" reinstall-recovery-profile
  expect_window '^heading Overview$'
  local replacement="$XDG_DATA_HOME/com.goodluckfootwear.erp/database"
  test "$(sqlite3 -readonly "$replacement/erp.sqlite3" 'SELECT revision FROM data_state;')" = 0
  cp -r "$(dirname "$manifest")" "$replacement/recovery/"
  "$xapp" activate
  "$xapp" resize 1360 860
  m04_open_module d a t a
  focus_review_control "Review restore of backup $backup_id" 70
  type_keys Return
  expect_window '^dialog Review database restore$'
  click_named 'Type RESTORE to confirm'
  "$xapp" type RESTORE
  click_named 'Restore database'
  expect_window 'Database restored to revision 101'
  expect_window 'Switch to dark theme'
  compare_installed_database "$(dirname "$manifest")/database.sqlite3" "$replacement/erp.sqlite3"
  kill "$app_pid"
  wait "$app_pid" 2>/dev/null || true
  printf 'Reinstalled package opened the unchanged profile and recovered records, photo and theme into a separate empty profile.\n'

  profile fresh
  for label in fresh restart; do
    started=$(date +%s%N)
    launch "$installed" "candidate-$label"
    python3 scripts/fixtures/process-memory.py "$app_pid" > "$probe/memory-$label.log" &
    local monitor=$!
    expect_window '^heading Overview$'
    printf 'Startup %s to Overview: %s ms\n' "$label" "$(( ($(date +%s%N) - started) / 1000000 ))"
    test "$(sqlite3 -readonly "$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3" 'PRAGMA user_version; SELECT revision FROM data_state;')" = $'22\n0'
    kill "$app_pid"
    wait "$app_pid" 2>/dev/null || true
    wait "$monitor"
    cat "$probe/memory-$label.log"
  done
  "${pkg[@]}" -Rdd good-luck-footwear-erp
  test ! -e "$installed"
  test -f "$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
  printf 'Clean candidate install, launch, restart and uninstall passed in %s\n' "$probe"
}

check_m14d_documents() {
  local snapshot=$1
  test "$(sqlite3 -readonly "$snapshot" 'PRAGMA user_version; SELECT revision FROM data_state;')" = $'22\n6736'
  profile documents
  local database_dir="$XDG_DATA_HOME/com.goodluckfootwear.erp/database"
  mkdir -p "$database_dir" "$probe/www"
  cp "$snapshot" "$database_dir/erp.sqlite3"
  node --input-type=module - "$probe/www" <<'JS'
import { resolve } from 'node:path'
import { build } from 'vite'
await build({
  configFile: false,
  build: {
    outDir: process.argv[2],
    rollupOptions: { input: resolve('scripts/fixtures/m11e-perf-ipc.html') },
  },
})
JS
  sed 's|<body>|<body data-m14d-perf>|' "$probe/www/scripts/fixtures/m11e-perf-ipc.html" > "$probe/www/index.html"
  python3 -m http.server 1420 --bind 127.0.0.1 --directory "$probe/www" > "$probe/server.log" 2>&1 &
  pids+=("$!")
  for attempt in {1..30}; do
    if curl -fsS http://127.0.0.1:1420/ >/dev/null 2>&1; then break; fi
    sleep .1
  done
  launch "$development" m14d-documents
  python3 scripts/fixtures/process-memory.py "$app_pid" > "$probe/document-memory.log" &
  local monitor=$!
  expect_window '^heading M11 performance IPC checks passed$'
  read_app | rg '^paragraph'
  kill "$app_pid"
  wait "$app_pid" 2>/dev/null || true
  wait "$monitor"
  cat "$probe/document-memory.log"
  printf 'M14d performance document profile %s\n' "$database_dir"
}
