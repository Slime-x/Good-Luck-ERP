open_wages() {
  m04_open_module w a g e s
  selected Wages
  expect_window '^heading Wages$'
}

check_production_wages() {
  launch "$release" wages-workspace
  expect_window '^heading Overview$'
  "$xapp" activate
  "$xapp" resize 1360 860
  open_wages
  click_named Uppers
  expect_window 'heading Uppers wages'
  click_named 'Select all unpaid'
  click_named 'Record wage payment'
  expect_window 'dialog Record payment · Uppers'
  m04_replace 'Actual amount paid (NPR)' 1 2 3 period 0 1
  click_named 'Review entry'
  expect_window 'NPR 123[.]01'
  focus_review_control 'Confirm and post'
  type_keys Return
  expect_window 'button Open WAGE-'
  local reference
  reference=$(sqlite3 -readonly "$ipc_db" 'SELECT e.reference FROM posted_events AS e JOIN current_wage_payments AS p USING (event_id);')
  click_named "Review selected coverage for $reference"
  expect_window 'dialog Settle production · Uppers'
  click_named 'Review entry'
  expect_window '10 pairs to settle'
  focus_review_control 'I confirm settlement of these production records'
  type_keys space
  focus_review_control 'Confirm and post'
  type_keys Return
  expect_window '^table cell Paid$'
  test "$(sqlite3 -readonly "$ipc_db" '
    PRAGMA integrity_check;
    PRAGMA foreign_key_check;
    SELECT amount_paisa FROM current_wage_payments;
    SELECT p.total_pairs FROM wage_settlement_coverage AS c
    JOIN production_writes AS p ON p.revision = c.production_revision;
  ')" = $'ok\n12301\n10'
  printf 'M09b native upper payment, separate linked production review, exact cash and coverage passed.\n'
}

check_packing_wages() {
  click_named Packing
  expect_window 'heading Packing wages'
  click_named 'Record packing payment'
  expect_window 'dialog Record payment · Packing'
  m04_replace 'Actual amount paid (NPR)' 5 5 period 0 1
  m04_replace 'Covered from' 2 0 8 3 minus 0 4 minus 0 1
  m04_replace 'Covered through' 2 0 8 3 minus 0 4 minus 3 0
  click_named 'Review entry'
  expect_window 'Covered period \(AD\) 2026-07-17 to 2026-08-15'
  focus_review_control 'Confirm and post'
  type_keys Return
  expect_window 'description value NPR 55[.]01'
  local reference
  reference=$(sqlite3 -readonly "$ipc_db" "SELECT e.reference FROM posted_events AS e JOIN current_wage_payments AS p USING (event_id) WHERE p.department = 'packing';")
  click_named "Open $reference"
  selected "$reference"
  click_named 'Correct wage payment'
  expect_window 'dialog Correct wage payment'
  m04_replace 'Actual amount paid (NPR)' 6 0 period 0 2
  click_named 'Correction reason' entry
  type_keys r e c o u n t
  click_named 'Review entry'
  expect_window 'description value NPR 60[.]02'
  focus_review_control 'Confirm and post'
  type_keys Return
  expect_window 'heading Payment audit'
  test "$(sqlite3 -readonly "$ipc_db" "
    PRAGMA integrity_check;
    PRAGMA foreign_key_check;
    SELECT p.amount_paisa, p.covered_from, p.covered_through, a.action
    FROM wage_payments AS p JOIN audit_log AS a USING (revision)
    WHERE department = 'packing' ORDER BY revision;
  ")" = $'ok\n5501|2026-07-17|2026-08-15|post\n6002|2026-07-17|2026-08-15|edit'
  printf 'M09c native packing amount, covered dates, original cash and audited correction reconcile.\n'
}

check_wage_integration() {
  m04_open_module p r o d u c t i o n
  selected Production
  click_named Uppers
  expect_window '^table cell Paid$'
  expect_window 'Unpaid production · 0 pairs'
  local reference
  reference=$(sqlite3 -readonly "$ipc_db" "SELECT reference FROM posted_events WHERE prefix = 'WSET';")
  click_named "$reference" button
  selected "$reference"
  expect_window 'heading Confirmed production coverage'
  click_named Overview button
  selected Overview
  expect_window 'heading Period activity'
  expect_window 'button Upper wage payments NPR 123[.]01'
  expect_window 'button Known realised estimate less packing NPR -60[.]02'
  test "$(read_app | rg -c '^button .* NPR 0[.]00$')" -ge 3
  "$xapp" close
  wait "$app_pid"
  launch "$release" wages-integrated-reopen
  expect_window 'heading Period activity'
  expect_window 'button Known realised estimate less packing NPR -60[.]02'
  "$xapp" activate
  printf 'M09d native production coverage link, separate wage cash, packing-adjusted result and restart passed.\n'
}
