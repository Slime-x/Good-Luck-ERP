focus_review_control() {
  local name=$1 limit=${2:-10} attempt
  for ((attempt = 0; attempt < limit; attempt++)); do
    if rg -q "\[focused\] $name" <<<"$(read_app)"; then return; fi
    type_keys Tab
  done
  expect_window "\[focused\] $name"
}

production_post_review() {
  focus_review_control 'I confirm this backdated entry'
  type_keys space
  if [[ ${1:-} == shortage ]]; then
    focus_review_control 'I confirm posting with negative carton stock'
    type_keys space
  fi
  focus_review_control 'Confirm and post'
  type_keys Return
}

fill_production_line() {
  local number=$1
  shift
  click_named "Article $number"
  type_keys 9 0 5 Return Tab
  type_keys t e s t w h i t e Return Tab "$@"
}

check_shoe_production() {
  launch "$release" m05b
  expect_window '^heading Overview$'
  "$xapp" activate
  "$xapp" resize 1360 860
  m04_open_module p r o d u c t i o n
  selected Production
  expect_window '^heading Shoe production$'
  local db="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
  click_named 'Record shoe production'
  expect_window 'dialog Record shoe production'
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 0 4
  fill_production_line 1 2 0
  click_named 'Review entry'
  expect_window 'I confirm posting with negative carton stock'
  "$xapp" key Escape
  expect_window 'Discard unsaved changes'
  click_named 'Discard changes'
  expect_window 'Period total · 210 pairs'
  test "$(sqlite3 -readonly "$db" 'SELECT revision FROM data_state; SELECT count(*) FROM production_stock_movements;')" = $'17\n10'

  click_named 'Record shoe production'
  expect_window 'dialog Record shoe production'
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 0 4
  fill_production_line 1 1 2
  click_named 'Add production line'
  fill_production_line 2 5
  click_named 'Add production line'
  fill_production_line 3 3
  "$xapp" side 8 600 380
  expect_window 'dialog Record shoe production'
  focus_review_control 'Review entry'
  type_keys Return
  expect_window 'Article 905 · TestWhite · 3 pairs'
  expect_window 'I confirm posting with negative carton stock'
  production_post_review shortage
  expect_window 'Period total · 230 pairs'
  click_named '+1 lines'
  expect_window 'TestWhite · 3 pairs'

  click_named 'Search production'
  type_keys 0 0 0 3
  click_named Edit
  expect_window 'dialog Edit shoe production'
  m04_replace 'Pairs 1' 2
  click_named 'Correction reason'
  type_keys r e c o u n t
  focus_review_control 'Review entry'
  type_keys Return
  expect_window 'Review before posting'
  production_post_review
  expect_window 'Period total · 220 pairs'
  click_named History
  expect_window 'dialog History.*SHOE-82/0003'
  expect_window 'recount'
  "$xapp" key Escape
  click_named 'Production period'
  type_keys End Return
  click_named 'From date'
  type_keys 2 0 8 3 minus 0 4 minus 0 4
  click_named 'Through date'
  type_keys 2 0 8 3 minus 0 4 minus 0 4
  click_named 'Apply dates'
  expect_window 'Period total · 10 pairs'
  test "$(sqlite3 -readonly "$db" "
    SELECT a.action, p.total_pairs, p.line_count, p.shortage_confirmed FROM production_writes p
      JOIN audit_log a USING (revision) JOIN posted_events e USING (event_id)
      WHERE e.reference = 'SHOE-82/0003' ORDER BY a.revision;
    PRAGMA integrity_check;
    PRAGMA foreign_key_check;
  ")" = $'post|20|3|1\nedit|10|3|0\nok'
  "$xapp" close
  wait "$app_pid"
  launch "$release" m05b-restart
  selected Production
  "$xapp" activate
  expect_window 'Period total · 220 pairs'
  expect_window 'SHOE-82/0003'
  "$xapp" close
  wait "$app_pid"
  printf 'M05b native multiline entry, shortage cancellation and confirmation, draft protection, date filtering, correction, audit and restart passed.\n'
}

check_upper_production() {
  launch "$release" m05c
  expect_window '^heading Overview$'
  "$xapp" activate
  "$xapp" resize 1360 860
  m04_open_module p r o d u c t i o n
  selected Production
  click_named Uppers
  expect_window '^heading Upper production$'
  expect_window 'Period total · 10 pairs'
  click_named 'Record upper production'
  expect_window 'dialog Record upper production'
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 0 4
  click_named 'Article 1'
  type_keys 9 0 5 Return Tab
  type_keys t e s t w h i t e Return Tab 3 0
  click_named 'Add production line'
  click_named 'Article 2'
  type_keys 9 0 5 Return Tab
  type_keys t e s t w h i t e Return Tab 1 0
  click_named 'Review entry'
  expect_window 'Daily production · 40 pairs'
  if rg -q 'confirm posting with negative carton' <<<"$(read_app)"; then
    printf 'Upper production showed a carton shortage.\n' >&2
    exit 1
  fi
  production_post_review
  expect_window 'Period total · 50 pairs'
  click_named 'Search production'
  type_keys 0 0 0 2
  click_named Edit
  expect_window 'dialog Edit upper production'
  m04_replace 'Pairs 2' 1 5
  click_named 'Correction reason'
  type_keys r e c o u n t
  click_named 'Review entry'
  expect_window 'Daily production · 45 pairs'
  production_post_review
  expect_window 'Period total · 55 pairs'
  click_named Shoes
  expect_window 'Period total · 210 pairs'
  local db="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
  test "$(sqlite3 -readonly "$db" "
    SELECT a.action, p.total_pairs, p.line_count FROM production_writes p
      JOIN audit_log a USING (revision) JOIN posted_events e USING (event_id)
      WHERE e.reference = 'UPPER-82/0002' ORDER BY a.revision;
    SELECT count(*) FROM production_stock_movements;
    PRAGMA integrity_check;
    PRAGMA foreign_key_check;
  ")" = $'post|40|2\nedit|45|2\n10\nok'
  "$xapp" close
  wait "$app_pid"
  printf 'M05c native multiline upper entry, correction and independent shoe totals passed. SQLite confirmed unchanged stock movements.\n'
}

check_inventory_production_integration() {
  launch "$release" m05d-reopen
  expect_window '^heading Overview$'
  "$xapp" activate
  "$xapp" resize 1360 860
  m04_open_module i n v e n t o r y
  selected Inventory
  expect_window '^description value 10 cartons$'
  expect_window '^image Article 905$'
  open_stock_article 905
  selected 'Article 905 stock'
  expect_window '^table cell 10 cartons$'
  expect_window 'All recorded production · 210 pairs'
  click_named Colour
  type_keys t e s t w h i t e Return
  expect_window 'Shoe production'
  expect_window 'SHOE-82/0002'
  if rg -q 'Correct opening stock' <<<"$(read_app)"; then
    printf 'Production was offered as an opening stock correction.\n' >&2
    exit 1
  fi
  m04_open_module m a t e r i a l s
  selected Materials
  click_named 'Stock levels'
  expect_window 'heading Material stock'
  click_named Material
  type_keys b o x e d Return
  expect_window '^description value Below recommended minimum$'
  expect_window '^description value -10[.]000000 carton$'

  m04_open_module p r o d u c t i o n
  selected Production
  expect_window 'Period total · 210 pairs'
  click_named 'Search production'
  type_keys 0 0 0 1
  click_named Edit
  expect_window 'dialog Edit shoe production'
  m04_replace 'Pairs 1' 1
  type_keys 8
  type_keys 0
  click_named 'Correction reason'
  type_keys r e c o u n t
  click_named 'Review entry'
  expect_window 'Daily production · 180 pairs'
  production_post_review
  expect_window 'Period total · 190 pairs'
  click_named 'Article 905 stock'
  expect_window '^table cell 9 cartons$'
  expect_window 'All recorded production · 190 pairs'
  m04_open_module m a t e r i a l s
  expect_window '^description value -9[.]000000 carton$'

  m04_open_module p r o d u c t i o n
  click_named Void
  expect_window 'dialog Void shoe production'
  click_named 'Correction reason'
  type_keys a u d i t
  click_named 'Review entry'
  expect_window 'Void this daily production record'
  production_post_review
  expect_window 'Period total · 10 pairs'
  click_named 'Show voided records'
  expect_window '^table cell Voided$'
  click_named History
  expect_window 'dialog History.*SHOE-82/0001'
  expect_window 'table cell void'
  "$xapp" key Escape
  click_named 'Article 905 stock'
  expect_window '^table cell 0 cartons$'
  expect_window 'All recorded production · 10 pairs'
  m04_open_module m a t e r i a l s
  expect_window '^description value At or above recommended minimum$'
  expect_window '^description value 0[.]000000 carton$'

  local db="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
  test "$(sqlite3 -readonly "$db" "
    SELECT a.action, p.total_pairs FROM production_writes p JOIN audit_log a USING (revision)
      JOIN posted_events e USING (event_id) WHERE e.reference = 'SHOE-82/0001' ORDER BY a.revision;
    PRAGMA integrity_check;
    PRAGMA foreign_key_check;
  ")" = $'post|210\nedit|200\nedit|180\nvoid|0\nok'
  "$xapp" close
  wait "$app_pid"
  printf 'M05d native catalogue and article tabs, restored stock, and stock/material refresh after correction and void passed.\n'
}
