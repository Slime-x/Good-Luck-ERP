check_m14e_transfer() {
  local source=$1 root live started status_ms published checkpoint attempt
  local -a snapshot
  test "$(sqlite3 -readonly "$source" 'PRAGMA user_version; SELECT revision FROM data_state;')" = $'22\n6736'
  profile transfer
  root="$XDG_DATA_HOME/com.goodluckfootwear.erp/database"
  live="$root/erp.sqlite3"
  mkdir -p "$root"
  cp "$source" "$live"

  started=$(date +%s%N)
  sqlite3 -readonly "$source" ".backup '$probe/physical-copy.sqlite3'"
  printf 'SQLite CLI equivalent physical copy: %s ms\n' "$(( ($(date +%s%N) - started) / 1000000 ))"
  started=$(date +%s%N)
  test "$(sqlite3 -readonly "$probe/physical-copy.sqlite3" 'PRAGMA integrity_check; PRAGMA foreign_key_check;')" = ok
  printf 'SQLite structural and foreign-key checks: %s ms\n' "$(( ($(date +%s%N) - started) / 1000000 ))"

  launch "$release" transfer-gui
  expect_window '^heading Overview$'
  "$xapp" activate
  "$xapp" resize 1360 860
  m04_open_module d a t a
  focus_review_control 'Create SQLite transfer snapshot' 70
  started=$(date +%s%N)
  type_keys Return
  expect_window 'Creating and verifying the SQLite transfer snapshot'
  status_ms=$(( ($(date +%s%N) - started) / 1000000 ))
  printf 'Preparing status visible after %s ms\n' "$status_ms"
  # The private staging file appears before the online copy completes.
  for attempt in {1..30}; do
    find "$root/backups" -maxdepth 1 -name '.tmp*' -size +1M | rg -q . && break
    sleep .1
  done
  m04_open_module w a g e s
  selected Wages
  click_named Packing
  click_named 'Record packing payment'
  expect_window 'dialog Record payment · Packing'
  m04_replace 'Actual amount paid (NPR)' 5 5 period 0 1
  m04_replace 'Covered from' 2 0 8 3 minus 0 4 minus 0 1
  m04_replace 'Covered through' 2 0 8 3 minus 0 4 minus 3 0
  click_named 'Review entry'
  expect_window 'Covered period \(AD\) 2026-07-17 to 2026-08-15'
  focus_review_control 'Confirm and post' 50
  type_keys Return
  expect_window 'description value NPR 55[.]01'
  test "$(sqlite3 -readonly "$live" "SELECT revision FROM data_state; SELECT amount_paisa FROM wage_payments WHERE department='packing';")" = $'6737\n5501'
  test -z "$(find "$root/backups" -name 'erp-v0022-r6736-*.sqlite3' -print -quit)"
  checkpoint=$(sqlite3 "$live" 'PRAGMA busy_timeout=0; PRAGMA wal_checkpoint(TRUNCATE);')
  printf 'Packing payment committed before transfer publication at %s ms. WAL checkpoint while automatic recovery can run: %s\n' \
    "$(( ($(date +%s%N) - started) / 1000000 ))" "${checkpoint##*$'\n'}"

  m04_open_module d a t a
  GLF_M02_WINDOW_ATTEMPTS=1600 expect_window 'SQLite transfer snapshot saved · revision 6736'
  printf 'Desktop transfer published at %s ms after click\n' "$(( ($(date +%s%N) - started) / 1000000 ))"
  snapshot=("$root"/backups/erp-v0022-r6736-*.sqlite3)
  test "${#snapshot[@]}" -eq 1
  published=${snapshot[0]}
  test "$(sqlite3 -readonly "$published" 'PRAGMA journal_mode; PRAGMA integrity_check; PRAGMA foreign_key_check; SELECT revision FROM data_state; SELECT count(*) FROM wage_payments;')" = $'delete\nok\n6736\n0'

  check_transfer_failure "$root" 6737
}

check_transfer_failure() {
  local root=$1 revision=$2 result=0
  chmod u-w "$root/backups"
  click_named 'Create SQLite transfer snapshot' button
  if ! GLF_M02_WINDOW_ATTEMPTS=8 expect_window 'The database operation could not be completed' > "$probe/transfer-alert-tree.log" 2>&1; then
    # WebKitGTK omits the text of this unnamed alert from the AT-SPI tree.
    command -v tesseract >/dev/null
    magick import -window root "$probe/transfer-alert.png"
    OMP_THREAD_LIMIT=1 tesseract "$probe/transfer-alert.png" stdout 2>/dev/null | rg -q 'The database operation could not be completed' || result=1
  fi
  chmod u+w "$root/backups"
  test "$result" = 0
  test "$(sqlite3 -readonly "$root/erp.sqlite3" 'SELECT revision FROM data_state;')" = "$revision"
  printf 'Storage failure surfaced in the desktop and left revision %s intact.\n' "$revision"
}

check_m14e_transfer_failure() {
  profile transfer-failure
  launch "$release" transfer-failure
  expect_window '^heading Overview$'
  "$xapp" activate
  "$xapp" resize 1360 860
  m04_open_module d a t a
  selected 'Data & backups'
  expect_window 'button Create SQLite transfer snapshot'
  check_transfer_failure "$XDG_DATA_HOME/com.goodluckfootwear.erp/database" 0
}
