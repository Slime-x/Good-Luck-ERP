check_dispatch_entry() {
  if [[ ${1:-} != reuse ]]; then
    launch "$release" dispatch-entry
    expect_window '^heading Overview$'
    "$xapp" activate
    "$xapp" resize 1360 860
  fi
  click_named Dispatches
  selected Dispatches
  click_named 'New dispatch'
  expect_window 'dialog New dispatch'
  expect_window 'combo box \[focused\] Dispatch customer'
  type_keys s y n t h e t i c Return
  expect_window 'Delivery branch'
  click_named 'Delivery branch'
  type_keys End Return
  click_named 'Article 1'
  type_keys m 0 6 Return Tab
  type_keys w h i t e Return Tab
  type_keys 1 2
  expect_window '11 packed cartons'
  expect_window 'Catalogue default NPR 950.00'
  click_named 'Review entry'
  expect_window 'I confirm the stock shortage'
  expect_window 'Shortage · 20 new pairs'
  "$xapp" side 8 600 380
  expect_window 'dialog New dispatch'
  "$xapp" key Escape
  expect_window 'Discard unsaved changes'
  click_named 'Keep editing'
  local db="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
  test "$(sqlite3 -readonly "$db" 'SELECT count(*) FROM dispatches;')" = 1
  click_named 'Edit entry'
  m04_replace 'Full cartons 1 · 20 pairs each' 1
  click_named 'Add dispatch line'
  expect_window 'combo box \[focused\] Article 2'
  type_keys m 0 6 Return Tab
  type_keys w h i t e Return
  m04_replace 'Additional pairs 2' 1
  m04_replace 'Selling price override 2 (NPR per pair)' 8 0 0
  focus_review_control 'Review entry'
  type_keys Return
  expect_window 'Review before posting'
  expect_window 'NPR 19,800.00'
  expect_window 'Synthetic delivery'
  expect_window 'One-time override'
  expect_window 'NPR 79,300.00'
  focus_review_control 'Confirm and post'
  type_keys Return
  expect_window 'button \[focused\] New dispatch'
  test "$(sqlite3 -readonly "$db" '
    SELECT total_pairs, line_count, revenue_paisa FROM dispatches ORDER BY revision DESC LIMIT 1;
    SELECT count(*) FROM dispatches;
    PRAGMA integrity_check;
    PRAGMA foreign_key_check;
  ')" = $'21|2|1980000\n2\nok'
  printf 'M06b Linux dispatch entry, keyboard selection and add, shortage review and cancellation, draft protection, exact preview and single posting passed.\n'
}

check_dispatch_history() {
  click_named Dispatches
  selected Dispatches
  expect_window '^heading Dispatch history$'
  local db="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
  local latest
  latest=$(sqlite3 -readonly "$db" '
    SELECT reference FROM dispatches JOIN audit_log USING (revision)
    JOIN posted_events USING (event_id) ORDER BY revision DESC LIMIT 1;')
  expect_window "button $latest"
  m04_replace 'Search dispatches' d minus 8 3 slash 0 0 0 1
  expect_window 'button D-83/0001'
  [[ $(read_app) != *"button $latest"* ]]
  click_named 'D-83/0001'
  selected 'D-83/0001'
  expect_window '^heading Posted line snapshots$'
  expect_window '^heading Internal cost and margin$'
  expect_window 'NPR 950.00'
  expect_window 'NPR 750.00'
  [[ $(read_app) != *"button Edit dispatch"* ]]
  "$xapp" side 8 600 380
  selected Dispatches
  "$xapp" side 9 600 380
  selected 'D-83/0001'
  "$xapp" close
  wait "$app_pid"
  launch "$release" dispatch-history-restart
  selected 'D-83/0001'
  "$xapp" activate
  expect_window '^heading Posted line snapshots$'
  expect_window 'NPR 750.00'
  printf 'M06c Linux dispatch search, immutable snapshots, read-only detail tabs, workspace history and restart passed.\n'
}

check_dispatch_integration() {
  launch "$release" dispatch-integration
  expect_window '^heading Overview$'
  "$xapp" activate
  "$xapp" resize 1360 860
  if [[ $(read_app) == *"Switch to light theme"* ]]; then
    click_named 'Switch to light theme'
  fi
  click_named Customers
  expect_window 'button Synthetic dispatch customer'
  click_named 'Synthetic dispatch customer'
  selected 'Synthetic dispatch customer'
  click_named 'View account'
  expect_window '^heading Customer account$'
  expect_window 'NPR 59,500.00'
  click_named Inventory
  expect_window 'button Open stock for article M06 synthetic'
  click_named 'Open stock for article M06 synthetic'
  selected 'Article M06 synthetic stock'
  expect_window 'All dispatched · 10 pairs'
  check_dispatch_entry reuse

  click_named 'Article M06 synthetic stock'
  selected 'Article M06 synthetic stock'
  expect_window 'All dispatched · 31 pairs'
  expect_window 'cell 199'
  expect_window 'cell 19'
  expect_window 'cell 9 cartons'
  expect_window 'Synthetic white · 21 pairs'
  click_named 'Switch to dark theme'
  expect_window 'Switch to light theme'

  click_named 'Synthetic dispatch customer'
  selected 'Synthetic dispatch customer'
  expect_window 'NPR 79,300.00'
  expect_window 'NPR 29,300.00'
  expect_window 'NPR 50,000.00'
  local db="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
  local latest
  latest=$(sqlite3 -readonly "$db" '
    SELECT reference FROM dispatches JOIN audit_log USING (revision)
    JOIN posted_events USING (event_id) ORDER BY revision DESC LIMIT 1;')
  expect_window "button $latest"
  click_named 'Combined ledger'
  focus_review_control "$latest\$"
  click_named "$latest" button
  selected "$latest"
  expect_window 'NPR 19,800.00'
  "$xapp" close
  wait "$app_pid"
  launch "$release" dispatch-integration-restart
  selected "$latest"
  "$xapp" activate
  expect_window 'Switch to light theme'
  click_named 'Synthetic dispatch customer'
  click_named 'View account'
  expect_window 'NPR 79,300.00'
  click_named 'Article M06 synthetic stock'
  expect_window 'All dispatched · 31 pairs'
  expect_window 'cell 199'
  printf 'M06d Linux shared customer account and article stock refreshed after posting and restart, with linked records and dark theme retained.\n'
}

check_dispatch_shortage_review() {
  click_named 'Synthetic dispatch customer'
  selected 'Synthetic dispatch customer'
  expect_window 'button New article price'
  click_named 'New article price'
  expect_window 'dialog New article price'
  click_named Article
  type_keys m 0 6 Return Tab 9 0 0
  click_named Save
  expect_window 'Edit price for article M06 synthetic'
  click_named Dispatches
  selected Dispatches
  click_named 'New dispatch'
  expect_window 'combo box \[focused\] Dispatch customer'
  type_keys s y n t h e t i c Return
  click_named 'Article 1'
  type_keys m 0 6 Return Tab
  type_keys w h i t e Return
  expect_window 'Customer default NPR 900.00'
  click_named 'Review entry'
  expect_window 'Enter a positive quantity on every dispatch line'
  m04_replace 'Additional pairs 1' 2 0 5
  focus_review_control 'Review entry'
  type_keys Return
  expect_window 'M06 synthetic · Synthetic white'
  expect_window 'Shortage · 6 new pairs, 6 total'
  expect_window 'NPR 1,84,500.00'
  expect_window 'NPR 2,63,800.00'

  local db="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
  local before
  before=$(sqlite3 -readonly "$db" 'SELECT revision FROM data_state;')
  "$xapp" resize 480 420
  test "$("$xapp" size)" = 480x420
  expect_window 'dialog New dispatch'
  focus_review_control 'Confirm and post'
  type_keys Return
  expect_window 'Confirm the dispatch stock warnings'
  test "$(sqlite3 -readonly "$db" 'SELECT revision FROM data_state;')" = "$before"
  focus_review_control 'I confirm the stock shortage'
  type_keys space
  focus_review_control 'Confirm and post'
  type_keys Return
  expect_window 'button \[focused\] New dispatch'
  "$xapp" resize 1360 860

  test "$(sqlite3 -readonly "$db" "
    SELECT d.total_pairs, d.shortage_confirmed, l.price_source, l.selling_price_paisa, o.face_paisa
      FROM dispatches d JOIN dispatch_lines l USING (revision)
      JOIN dispatch_obligations o ON o.dispatch_revision = d.revision
      ORDER BY d.revision DESC LIMIT 1;
    SELECT packed_pairs, unpacked_pairs, shortage_pairs
      FROM dispatch_stock_movements ORDER BY revision DESC LIMIT 1;
    SELECT coalesce(sum(material_millionths), 0) FROM production_stock_movements;
    SELECT count(*) FROM posted_events WHERE prefix NOT IN ('D', 'OPEN', 'SHOE');
    PRAGMA integrity_check;
    PRAGMA foreign_key_check;
  ")" = $'205|1|customer|90000|18450000\n-180|-19|6\n-11000000\n0\nok'

  click_named 'Article M06 synthetic stock'
  selected 'Article M06 synthetic stock'
  expect_window 'cell -6'
  expect_window 'All dispatched · 236 pairs'
  click_named 'Synthetic dispatch customer'
  click_named 'View account'
  expect_window 'NPR 2,63,800.00'
  click_named 'D-83/0001'
  selected 'D-83/0001'
  expect_window 'NPR 950.00'
  expect_window 'NPR 750.00'
  printf 'M06e Linux negotiated default, original unit snapshots, invalid quantity, compact dark review, blocked and confirmed shortage, exact receivable and unchanged carton usage passed.\n'
}
