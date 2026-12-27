check_m14c() {
  local baseline=$1 db
  profile historical
  local artifacts="$XDG_DATA_HOME/com.goodluckfootwear.erp/database"
  db="$artifacts/erp.sqlite3"
  # The input is the synthetic M12e oracle at revision 101.
  test "$(sqlite3 -readonly "$baseline" 'PRAGMA user_version; SELECT revision FROM data_state; SELECT count(*) FROM customers WHERE name LIKE '\''Evidence %'\'';')" = $'12\n101\n2'
  mkdir -p "$artifacts" "$probe/www"
  cp "$baseline" "$db"
  cp -r dist/. "$probe/www/"
  python3 -m http.server 1420 --bind 127.0.0.1 --directory "$probe/www" >"$probe/server.log" 2>&1 &
  pids+=("$!")
  for attempt in {1..30}; do
    if curl -fsS http://127.0.0.1:1420/ >/dev/null 2>&1; then break; fi
    sleep .1
  done
  launch "$release" historical-gui
  expect_window '^heading Overview$'
  test "$(sqlite3 -readonly "$db" 'PRAGMA user_version; SELECT revision FROM data_state;')" = $'22\n101'
  "$xapp" activate
  "$xapp" resize 1360 860
  click_named Dispatches
  m04_replace 'Search dispatches' d minus 8 3 slash 0 0 0 4
  expect_window 'button D-83/0004'
  click_named 'D-83/0004' button
  click_named 'Correct dispatch'
  m04_replace 'Correction reason' c h e c k e d space s h o r t a g e space n o t e
  m04_replace 'Additional pairs' 2
  focus_review_control 'Review correction' 20
  type_keys Return
  expect_window 'Confirm the listed finished-stock shortages'
  focus_review_control 'Confirm correction' 28
  type_keys Return
  expect_window 'Confirm each reviewed effect before posting'
  test "$(sqlite3 -readonly "$db" 'SELECT revision FROM data_state;')" = 101
  "$xapp" key Escape
  expect_window 'Discard unsaved changes'
  click_named 'Discard changes'
  click_named Dispatches
  m04_replace 'Search dispatches' d minus 8 3 slash 0 0 0 5
  expect_window 'button D-83/0005'
  click_named 'D-83/0005' button
  expect_window 'button Correct dispatch'
  click_named 'Correct dispatch'
  m04_replace 'Correction reason' c h e c k e d space d i s p a t c h space n o t e
  m04_replace 'Additional pairs' 5
  "$xapp" side 8 600 380
  expect_window 'dialog Correct dispatch'
  "$xapp" key Escape
  expect_window 'Discard unsaved changes'
  click_named 'Discard changes'
  test "$(sqlite3 -readonly "$db" 'SELECT revision FROM data_state;')" = 101
  click_named 'Correct dispatch'
  m04_replace 'Correction reason' c h e c k e d space d i s p a t c h space n o t e
  m04_replace 'Additional pairs' 5
  focus_review_control 'Review correction' 20
  type_keys Return
  expect_window '^heading.*Review historical correction$'
  expect_window '4 → 5'
  focus_review_control 'Confirm correction' 28
  type_keys Return
  expect_window 'Dispatch version.*revision 39'
  test "$(sqlite3 -readonly "$db" 'SELECT revision FROM data_state; SELECT total_pairs FROM dispatches WHERE revision IN (39,102) ORDER BY revision;')" = $'102\n4\n5'
  "$xapp" side 8 600 380
  selected Dispatches
  "$xapp" side 9 600 380
  selected 'D-83/0005'
  if [[ $(read_app) == *'Switch to dark theme'* ]]; then
    click_named 'Switch to dark theme'
    expect_window 'Switch to light theme'
  else
    click_named 'Switch to light theme'
    expect_window 'Switch to dark theme'
  fi
  magick import -window root "$probe/corrected-dispatch.png"
  click_named Payments
  m04_replace 'Search payments' p minus 8 3 slash 0 0 0 5
  expect_window 'button P-83/0005'
  click_named 'P-83/0005' button
  expect_window 'button Correct receipt date'
  click_named 'Correct receipt date'
  m04_replace 'Correction reason' c h e c k e d space r e c e i p t space s t a m p
  click_named Calendar
  type_keys End Return
  m04_replace 'Business date' 2 0 2 6 minus 0 7 minus 2 3
  focus_review_control 'Review correction' 20
  type_keys Return
  expect_window 'description value 2026-07-23'
  focus_review_control 'Confirm correction' 24
  type_keys Return
  expect_window 'Receipt date corrected'
  test "$(sqlite3 -readonly "$db" 'SELECT revision FROM data_state; SELECT business_date FROM audit_log WHERE revision = 103;')" = $'103\n2026-07-23'
  magick import -window root "$probe/corrected-receipt.png"
  kill "$app_pid"
  wait "$app_pid" 2>/dev/null || true
  printf 'Native GUI shortage refusal, cancellation, dispatch and receipt corrections, original version, mouse history and theme switch passed.\n'

  python3 - "$db" "$probe/www/fixture.json" <<'PY'
import json, sqlite3, sys
db = sqlite3.connect(f"file:{sys.argv[1]}?mode=ro", uri=True)
rows = db.execute("""SELECT a.revision, e.event_id, e.reference, a.business_date FROM audit_log a
                    JOIN posted_events e USING(event_id) WHERE a.revision IN (19,32,34,35,37,38,42,87,88,92)""")
fixture = {row[0]: dict(eventId=row[1], reference=row[2], businessDate=row[3]) for row in rows}
fixture['parties'] = dict(db.execute("SELECT name,id FROM customers UNION ALL SELECT name,id FROM suppliers"))
fixture['materials'] = {name: {'materialId': id, 'unitId': unit} for name,id,unit in db.execute("SELECT name,id,unit_id FROM materials")}
fixture['line'] = dict(zip(('articleId','colourId'), db.execute("SELECT article_id,colour_id FROM dispatch_lines WHERE revision=32").fetchone()))
fixture['bulk'] = dict(zip(('articleId','colourId'), db.execute("SELECT article_id,colour_id FROM dispatch_lines WHERE revision=42").fetchone()))
with open(sys.argv[2], 'w') as out:
    json.dump(fixture, out)
PY
  node --input-type=module - "$probe/www" <<'JS'
import { resolve } from 'node:path'
import { build } from 'vite'
await build({
  configFile: false,
  build: {
    outDir: process.argv[2],
    emptyOutDir: false,
    rollupOptions: { input: resolve('scripts/fixtures/m14c-ipc.html') },
  },
})
JS
  cp "$probe/www/scripts/fixtures/m14c-ipc.html" "$probe/www/index.html"
  launch "$development" historical-ipc
  expect_window '^heading M14c synthetic corrections and recovery passed$'
  read_app | rg 'M14c fixture revision|Synthetic correction .* preview'
  test "$(sqlite3 -readonly "$db" 'PRAGMA integrity_check; PRAGMA foreign_key_check;')" = ok
  python3 - "$artifacts" <<'PY'
from contextlib import closing
from pathlib import Path
from runpy import run_path
import sqlite3
import sys

root = Path(sys.argv[1]).resolve()
checks = run_path('scripts/check-m12e-reconciliation.py')
book = checks['workbook'](root / 'exports/good-luck-footwear.xlsx')
assert len(book) == 72
snapshot, = (root / 'backups').glob('erp-v0022-r111-*.sqlite3')
bundle, = (root / 'recovery').glob('backup-????????-????-????-????-????????????/database.sqlite3')
for path in (root / 'erp.sqlite3', snapshot, bundle):
    with closing(sqlite3.connect(path.as_uri() + '?mode=ro', uri=True)) as db:
        assert db.execute('PRAGMA integrity_check').fetchall() == [('ok',)]
        assert db.execute('PRAGMA foreign_key_check').fetchall() == []
        assert db.execute('SELECT revision FROM data_state').fetchone() == (111,)
        count = checks['raw_reconciliation'](db, book, expected_sources=57)
print(f'{count} raw and audit rows match across 72 sheets, the live database, the transfer and the recovery bundle.')
PY
  printf 'M14c synthetic test artifacts %s\n' "$artifacts"
}
