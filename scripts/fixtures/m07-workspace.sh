select_payment_customer() {
  expect_window 'combo box \[focused\] Payment customer'
  type_keys s y n t h e t i c Return
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 0 6
  expect_window 'NPR 10,000.00|NPR 5,000.00|NPR 0.00'
}

review_payment() {
  focus_review_control 'Review entry'
  type_keys Return
  expect_window 'Review before posting'
}

post_payment() {
  focus_review_control 'I confirm this backdated entry.'
  type_keys space
  focus_review_control 'Confirm and post'
  type_keys Return
}

check_payment_workspace() {
  launch "$release" payments
  expect_window '^heading Overview$'
  "$xapp" activate
  "$xapp" resize 1360 860
  click_named Payments
  if [[ $(read_app) == *"Switch to light theme"* ]]; then
    click_named 'Switch to light theme'
  fi
  expect_window 'Switch to dark theme'
  click_named 'New payment'
  select_payment_customer
  m04_replace 'Actual cash received (NPR)' 5 0 0 0
  click_named 'Payment method'
  type_keys Home Down Return
  review_payment
  expect_window 'NPR 1,000.00 known'
  "$xapp" side 8 600 380
  expect_window '^dialog New payment$'
  "$xapp" key Escape
  expect_window 'Discard unsaved changes'
  click_named 'Keep editing'
  post_payment
  expect_window 'button P-83/0004'
  click_named 'New payment'
  select_payment_customer
  m04_replace 'Actual cash received (NPR)' 1 0 0 0 0
  click_named 'Payment method'
  type_keys Home Down Down Return
  click_named Allocation
  type_keys End Return
  m04_replace 'Allocate cash to D-83/0002' 5 0 0 0
  review_payment
  expect_window 'description value NPR 5,000.00'
  post_payment
  expect_window 'P-83/0005'
  m04_replace 'Search payments' p minus 8 3 slash 0 0 0 4
  click_named 'P-83/0004'
  expect_window '^heading P-83/0004$'
  expect_window '^heading Receipt at posting$'
  "$xapp" side 8 600 380
  selected Payments
  click_named 'Switch to dark theme'
  expect_window 'Switch to light theme'
  "$xapp" side 9 600 380
  selected 'P-83/0004'
  test "$(sqlite3 -readonly "$accounting_db" '
    PRAGMA integrity_check;
    PRAGMA foreign_key_check;
    SELECT mode, cash_paisa FROM customer_receipts ORDER BY revision DESC LIMIT 2;
    SELECT sum(cash_paisa) FROM customer_allocations;
  ')" = $'ok\nmanual|1000000\nfifo|500000\n12000000'
  "$xapp" close
  wait "$app_pid"
  printf 'M07b Linux FIFO, manual allocation, advance, draft protection, searchable history and read-only receipt passed.\n'
}

check_settlement_workspace() {
  launch "$release" settlement
  expect_window '^heading Overview$'
  "$xapp" activate
  "$xapp" resize 1360 860
  click_named Payments
  click_named 'New settlement'
  expect_window 'combo box \[focused\] Settlement customer'
  type_keys s y n t h e t i c Return
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 0 6
  expect_window 'NPR 10,000.00'
  m04_replace 'Actual cash received (NPR)' 7 0 0 0
  focus_review_control 'Payment method$' 50
  type_keys space Home Down Return
  m04_replace 'Allocate cash to D-83/0002' 7 0 0 0
  m04_replace 'Waive debt on D-83/0002' 3 0 0 0
  review_payment
  expect_window 'NPR -2,400.00'
  expect_window 'NPR -1,000.00 known'
  post_payment
  expect_window 'Confirm the amount to waive before posting the settlement.'
  test "$(sqlite3 -readonly "$accounting_db" 'SELECT revision FROM data_state;')" = 10
  focus_review_control 'I confirm waiving NPR 3,000.00'
  type_keys space
  focus_review_control 'Confirm and post'
  type_keys Return
  expect_window 'button P-83/0004'
  focus_review_control 'P-83/0004'
  type_keys Return
  expect_window '^heading Settlement at posting$'
  test "$(sqlite3 -readonly "$accounting_db" '
    PRAGMA integrity_check;
    PRAGMA foreign_key_check;
    SELECT mode, cash_paisa FROM customer_receipts ORDER BY revision DESC LIMIT 1;
    SELECT cash_paisa, waiver_paisa, realised_margin_paisa FROM customer_allocations ORDER BY revision DESC LIMIT 1;
  ')" = $'ok\nsettlement|700000\n700000|300000|-100000'
  "$xapp" close
  wait "$app_pid"
  printf 'M07c Linux settlement separated cash and waiver, protected consent and preserved the posted negative margin.\n'
}

check_customer_ledger() {
  launch "$release" customer-ledger
  expect_window '^heading Overview$'
  "$xapp" activate
  "$xapp" resize 1360 860
  click_named Customers
  click_named 'Synthetic M07 buyer'
  click_named 'View account'
  expect_window '^heading Combined account ledger$'
  expect_window 'NPR 19,000.00 known'
  expect_window 'Advance applied NPR 20,000.00'
  click_named Payments
  click_named 'New settlement'
  expect_window 'combo box \[focused\] Settlement customer'
  type_keys s y n t h e t i c Return
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 0 6
  expect_window 'NPR 10,000.00'
  m04_replace 'Actual cash received (NPR)' 7 0 0 0
  click_named 'Payment method'
  type_keys Home Down Return
  m04_replace 'Allocate cash to D-83/0002' 7 0 0 0
  m04_replace 'Waive debt on D-83/0002' 3 0 0 0
  review_payment
  focus_review_control 'I confirm this backdated entry.'
  type_keys space
  focus_review_control 'I confirm waiving NPR 3,000.00'
  type_keys space
  focus_review_control 'Confirm and post'
  type_keys Return
  expect_window 'button P-83/0004'
  click_named 'Synthetic M07 buyer'
  expect_window 'NPR 18,000.00 known'
  click_named Payments
  click_named 'New payment'
  select_payment_customer
  m04_replace 'Actual cash received (NPR)' 5 0 0 0
  click_named 'Payment method'
  type_keys Home Down Return
  review_payment
  expect_window 'NPR 5,000.00'
  post_payment
  expect_window 'button P-83/0005'
  click_named 'Synthetic M07 buyer'
  expect_window 'Advance received NPR 5,000.00'

  click_named Dispatches
  click_named 'New dispatch'
  expect_window 'combo box \[focused\] Dispatch customer'
  type_keys s y n t h e t i c Return
  expect_window 'entry Advance to apply'
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 0 6
  click_named 'Article 1'
  type_keys m 0 7 Return Tab
  type_keys w h i t e Return
  m04_replace 'Additional pairs 1' 1
  m04_replace 'Advance to apply (NPR, optional)' 0
  focus_review_control 'Review entry'
  type_keys Return
  expect_window 'Review before posting'
  expect_window 'description value NPR 5,000.00'
  test "$(sqlite3 -readonly "$accounting_db" 'SELECT revision FROM data_state;')" = 12
  focus_review_control 'Edit entry'
  type_keys Return
  m04_replace 'Advance to apply (NPR, optional)' BackSpace
  focus_review_control 'Review entry'
  type_keys Return
  expect_window 'NPR 4,050.00'
  focus_review_control 'I confirm this backdated entry.'
  type_keys space
  focus_review_control 'I confirm the stock shortage'
  type_keys space
  focus_review_control 'Confirm and post'
  type_keys Return
  expect_window 'button D-83/0003'
  click_named 'Synthetic M07 buyer'
  expect_window 'NPR 18,200.00 known'
  expect_window 'Advance applied NPR 950.00'

  click_named 'Account period'
  type_keys End Return
  m04_replace 'From date' 2 0 8 3 minus 0 4 minus 0 6
  m04_replace 'Through date' 2 0 8 3 minus 0 4 minus 0 6
  click_named 'Apply dates'
  expect_window '^heading Selected period totals$'
  expect_window 'description value NPR 20,000.00'
  expect_window 'description value NPR 12,000.00'
  expect_window 'NPR 3,200.00 known'
  focus_review_control 'Customer payments'
  type_keys Return
  expect_window '^heading Customer payment history$'
  expect_window 'cell Settlement'
  "$xapp" key Shift_L Tab
  expect_window '\[focused\] Customer dispatches'
  type_keys Return
  expect_window '^heading Customer dispatch history$'
  focus_review_control 'D-83/0003'
  type_keys Return
  selected 'D-83/0003'
  expect_window '^heading Receivable$'
  expect_window 'button P-83/0005'
  "$xapp" close
  wait "$app_pid"
  launch "$release" customer-ledger-restart
  selected 'D-83/0003'
  "$xapp" activate
  expect_window 'button P-83/0005'
  test "$(sqlite3 -readonly "$accounting_db" '
    PRAGMA integrity_check;
    PRAGMA foreign_key_check;
    SELECT revision FROM data_state;
    SELECT sum(cash_paisa) FROM customer_receipts;
    SELECT sum(cash_paisa), sum(waiver_paisa), sum(realised_margin_paisa) FROM customer_allocations;
  ')" = $'ok\n13\n12200000\n11795000|800000|1820000'
  "$xapp" close
  wait "$app_pid"
  printf 'M07d Linux ledger refresh, filtered brought-forward balances, linked histories, dispatch advance and restart passed.\n'
}
