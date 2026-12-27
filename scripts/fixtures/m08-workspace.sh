select_return_customer() {
  expect_window 'combo box Return customer'
  click_named 'Return customer'
  type_keys s y n t h e t i c Return
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 1 2
}

check_return_workspace() {
  launch "$release" return-workspace
  expect_window '^heading Overview$'
  "$xapp" activate
  "$xapp" resize 1360 860
  if [[ ${1:-} == --m08d ]]; then
    open_return_stock
    expect_window 'No returned stock recorded for this article\.$'
  fi
  click_named Returns
  click_named 'New customer return'
  select_return_customer
  click_named 'Original dispatch'
  type_keys d minus 8 3 slash 0 0 0 2 Return
  expect_window '1 original · 0 ?returned · 1 available'
  focus_review_control '.*1 original · 0 ?returned · 1 available'
  type_keys space
  m04_replace 'Damaged pairs' 1
  review_payment
  expect_window 'NPR 30,000.00'
  expect_window 'NPR 24,000.00'
  "$xapp" key Escape
  expect_window 'Discard unsaved changes'
  click_named 'Keep editing'
  focus_review_control 'I confirm this backdated entry'
  type_keys space
  focus_review_control 'Confirm and post'
  type_keys Return
  expect_window '^heading RET-83/0001$'
  expect_window 'Return at posting'
  click_named Returns
  click_named 'New customer return'
  select_return_customer
  click_named 'Return type'
  type_keys End Return
  m04_replace 'Reason for missing dispatch' p a p e r
  click_named 'Returned article and colour'
  type_keys 5 5 7 Return
  m04_replace 'Sellable unpacked pairs' 1
  m04_replace 'Line credit (NPR)' 0
  review_payment
  expect_window '^description value 1$'
  post_payment
  expect_window '^heading RET-83/0002$'
  expect_window 'Legacy return'
  if [[ ${1:-} == --m08d ]]; then
    open_return_stock
    expect_window '^heading Return intake history$'
    expect_window '^button RET-83/0002$'
    expect_window '^button RET-83/0001$'
    check_return_stock_totals 1 2
  fi
  click_named Returns
  expect_window 'button RET-83/0001'
  m04_replace 'Search returns' r e t minus 8 3 slash 0 0 0 1
  click_named 'RET-83/0001'
  expect_window '^heading RET-83/0001$'
  test "$(sqlite3 -readonly "$accounting_db" '
    PRAGMA integrity_check;
    PRAGMA foreign_key_check;
    SELECT packed_pairs, unpacked_pairs, damaged_pairs, credit_paisa FROM customer_return_lines ORDER BY revision;
    SELECT count(*) FROM customer_refunds;
  ')" = $'ok\n0|0|1|3000000\n0|1|0|0\n0'
  "$xapp" activate
  "$xapp" close
  wait "$app_pid"
  launch "$release" return-reopen
  expect_window '^heading RET-83/0001$'
  "$xapp" activate
  "$xapp" close
  wait "$app_pid"
  printf 'M08b Linux keyboard intake, original dispatch, damaged return review, draft protection, searchable detail and restart passed.\n'
}

check_refund_workspace() {
  launch "$release" refund-workspace
  expect_window '^heading RET-83/0001$'
  "$xapp" activate
  "$xapp" resize 1360 860
  if [[ ${1:-} == --m08d ]]; then
    open_return_account
    expect_window '^table cell Return credit'
    [[ $(read_app) != *'button REF-83/0001'* ]]
  fi
  click_named Returns
  expect_window 'button RET-83/0002'
  click_named 'RET-83/0002'
  expect_window '^heading RET-83/0002$'
  click_named 'Void return'
  m04_replace 'Correction reason' d u p l i c a t e
  click_named 'Review correction'
  expect_window 'Review historical correction'
  focus_review_control 'Confirm correction'
  type_keys Return
  expect_window '^heading Correction history$'
  click_named Payments
  click_named 'New cash refund'
  expect_window 'combo box Refund customer'
  click_named 'Refund customer'
  type_keys s y n t h e t i c Return
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 1 5
  click_named 'Refundable return advance'
  type_keys r e t Return
  m04_replace 'Actual cash refund (NPR)' 2 0 0 0 0
  m04_replace 'Refund method' t r a n s f e r
  review_payment
  focus_review_control 'I confirm this backdated entry'
  type_keys space
  focus_review_control 'I confirm this actual cash outflow'
  type_keys space
  focus_review_control 'Confirm and post'
  type_keys Return
  expect_window '^heading REF-83/0001$'
  expect_window 'button RET-83/0001'
  test "$(sqlite3 -readonly "$accounting_db" '
    PRAGMA integrity_check;
    PRAGMA foreign_key_check;
    SELECT count(*) FROM customer_return_voids;
    SELECT cash_paisa FROM customer_refunds;
    SELECT sum(cash_paisa) FROM customer_receipts;
  ')" = $'ok\n1\n2000000\n11000000'
  if [[ ${1:-} == --m08d ]]; then
    click_named 'Synthetic M07 buyer' button
    check_return_ledger
    open_return_stock
    expect_window '^table cell Voided$'
    check_return_stock_totals 0 1
    focus_review_control 'RET-83/0002$'
    type_keys Return
    expect_window '^heading Correction history$'
    expect_window '^table cell duplicate$'
    click_named 'RET-83/0002' 'page tab'
    type_keys End
    expect_window '^heading REF-83/0001$'
  fi
  "$xapp" activate
  "$xapp" close
  wait "$app_pid"
  launch "$release" refund-reopen
  expect_window '^heading REF-83/0001$'
  "$xapp" activate
  if [[ ${1:-} == --m08d ]]; then
    click_named 'RET-83/0001' button
    expect_window '^heading RET-83/0001$'
    click_named 'Void return'
    m04_replace 'Correction reason' c h e c k
    click_named 'Review correction'
    expect_window 'would invalidate the funding of a genuine refund'
    test "$(sqlite3 -readonly "$accounting_db" 'SELECT revision FROM data_state;')" = 14
    discard_review_form
    click_named 'Synthetic M07 buyer' button
    click_named 'View account'
    check_return_ledger
    printf 'M08d Linux stock intake and combined ledger refresh, audit navigation and persisted balances passed.\n'
  fi
  "$xapp" close
  wait "$app_pid"
  printf 'M08c Linux confirmed return void, audit history, eligible cash refund, original return link and restart passed.\n'
}

open_return_stock() {
  click_named Inventory
  expect_window '^button Open stock for article Synthetic M07 557$'
  click_named 'Open stock for article Synthetic M07 557'
  expect_window '^heading Article Synthetic M07 557 stock$'
}

check_return_stock_totals() {
  local cells
  cells=$(read_app | awk '
    /^heading Physical stock by colour$/ { stock = 1; next }
    /^landmark / { stock = 0 }
    stock && /^table cell / { sub(/^table cell /, ""); print }
  ')
  test "$cells" = "$(printf 'Synthetic white\n0 cartons\n%s\n%s\n1\n0\n101\n%s\n0' "$1" "$1" "$2")"
}

open_return_account() {
  click_named Customers
  click_named 'Synthetic M07 buyer'
  click_named 'View account'
  expect_window '^heading Combined account ledger$'
}

check_return_ledger() {
  expect_window '^heading Combined account ledger$'
  expect_window '^table cell Cash refund$'
  expect_window '^button REF-83/0001$'
  expect_window '^button RET-83/0001$'
  expect_window '^description value NPR 1,10,000\.00$'
  expect_window '^description value NPR 20,000\.00$'
  expect_window '^description value NPR 90,000\.00$'
  expect_window 'Return void'
}

check_corrected_receipt_ledger() {
  "$xapp" activate
  "$xapp" resize 1360 860
  click_named Customers
  expect_window '^button Synthetic cash correction buyer$'
  click_named 'Synthetic cash correction buyer'
  click_named 'View account'
  expect_window '^heading Combined account ledger$'
  expect_window 'COR-83/0001'
  expect_window 'Synthetic cash entry error'
  expect_window 'Effective receipt NPR 6\.00'
  expect_window 'button P-83/0004'
  click_named 'Customer payments'
  expect_window 'Amount corrected'
  expect_window 'Original NPR 10\.00'
  printf 'M08d Linux shows the corrected cash, original receipt and recorded reason in account history.\n'
}

check_manual_receipt_correction() {
  local audit_before
  audit_before=$(sqlite3 -readonly "$accounting_db" 'SELECT snapshot FROM customer_receipt_audit ORDER BY revision')
  launch "$release" receipt-manual-correction
  expect_window '^heading Overview$'
  "$xapp" activate
  "$xapp" resize 1360 860
  click_named Payments
  expect_window 'button P-83/0001'
  click_named 'P-83/0001'
  expect_window '^heading P-83/0001$'
  click_named 'Correct receipt amount'
  m04_replace 'Correction reason' c o u n t
  m04_replace 'Corrected actual cash (NPR)' 5 0 0 0 0
  click_named 'Review correction'
  expect_window 'manual or settlement allocation became ineligible'
  click_named 'Add manual allocation replacement'
  focus_review_control 'Receipt to reallocate$' 55
  type_keys space
  type_keys Home
  type_keys Down
  type_keys Down
  type_keys Return
  expect_window 'menu item \[selected\] P-83/0002'
  focus_review_control 'Replacement obligation$' 55
  type_keys space
  type_keys Home
  type_keys Down
  type_keys Return
  expect_window 'menu item \[selected\] D-83/0001'
  m04_replace 'Replacement cash (NPR)' 4 2 5 0 0
  m04_replace 'Replacement waiver (NPR)' 2 5 0 0
  click_named 'Review correction'
  expect_window 'Review historical correction'
  expect_window 'P-83/0002.*manual'
  expect_window 'NPR -2,500\.00'
  focus_review_control 'Confirm correction'
  type_keys Return
  expect_window 'I approve the listed changes to manual allocations'
  test "$(sqlite3 -readonly "$accounting_db" 'SELECT revision FROM data_state')" = 10
  focus_review_control 'I approve the listed changes to manual allocations'
  type_keys space
  focus_review_control 'Confirm correction'
  type_keys Return
  expect_window '^heading Correction history$'
  expect_window 'COR-83/0001'
  expect_window 'NPR 50,000\.00'
  test "$audit_before" = "$(sqlite3 -readonly "$accounting_db" 'SELECT snapshot FROM customer_receipt_audit ORDER BY revision')"
  test "$(sqlite3 -readonly "$accounting_db" '
    PRAGMA user_version;
    PRAGMA integrity_check;
    PRAGMA foreign_key_check;
    SELECT revision FROM data_state;
    SELECT sum(cash_paisa) FROM customer_receipts;
    SELECT cash_paisa FROM customer_receipt_financial_corrections;
    SELECT sum(cash_paisa), sum(waiver_paisa), sum(realised_margin_paisa) FROM effective_customer_allocations;
    SELECT count(*) FROM customer_refunds;
  ')" = $'22\nok\n11\n11000000\n5000000\n11250000|250000|2150000\n0'
  click_named 'Synthetic M07 buyer' button
  click_named 'View account'
  expect_window '^heading Combined account ledger$'
  expect_window 'NPR 1,12,500\.00'
  expect_window 'NPR 21,500\.00 known'
  "$xapp" close
  wait "$app_pid"
  launch "$release" receipt-manual-reopen
  expect_window '^heading Synthetic M07 buyer$'
  "$xapp" activate
  click_named 'View account'
  expect_window '^heading Combined account ledger$'
  expect_window 'NPR 21,500\.00 known'
  click_named Payments
  expect_window 'button P-83/0003'
  click_named 'P-83/0003' button
  expect_window '^heading P-83/0003$'
  click_named 'Correct receipt amount'
  m04_replace 'Correction reason' a d v a n c e
  m04_replace 'Corrected actual cash (NPR)' 1 9 0 0 0
  click_named 'Review correction'
  expect_window 'D-83/0002'
  focus_review_control 'Confirm correction'
  type_keys Return
  expect_window 'COR-83/0002'
  click_named Dispatches
  expect_window 'button D-83/0002'
  click_named 'D-83/0002' button
  expect_window '^heading Effective advance applied on dispatch date$'
  expect_window '^heading Advance application at posting$'
  expect_window '^table cell NPR 19,000\.00$'
  expect_window '^table cell NPR 20,000\.00$'
  expect_window '^table cell NPR 3,800\.00$'
  expect_window '^table cell NPR 4,000\.00$'
  test "$audit_before" = "$(sqlite3 -readonly "$accounting_db" 'SELECT snapshot FROM customer_receipt_audit ORDER BY revision')"
  "$xapp" close
  wait "$app_pid"
  printf 'M08e native manual replacement, separate consent, restart and original versus replayed advance passed.\n'
}

check_dispatch_reversal_workspace() {
  launch "$release" reversal-workspace
  expect_window '^heading Overview$'
  "$xapp" activate
  "$xapp" resize 1360 860
  click_named Dispatches
  expect_window 'button D-83/0001'
  click_named 'D-83/0001'
  expect_window '^heading D-83/0001$'
  click_named 'Reverse dispatch'
  m04_replace 'Correction reason' e r r o r
  click_named 'Review correction'
  expect_window 'Review historical correction'
  focus_review_control 'Confirm correction'
  type_keys Return
  expect_window '^heading Correction history$'
  expect_window 'D-83/0002'
  if [[ ${1:-} == --m08d ]]; then
    click_named 'Synthetic dispatch customer'
    click_named 'View account'
    expect_window '^heading Combined account ledger$'
    expect_window 'Dispatch reversal'
    expect_window 'D-83/0002'
    expect_window '^button D-83/0001$'
  fi
  local db="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
  test "$(sqlite3 -readonly "$db" '
    PRAGMA integrity_check;
    PRAGMA foreign_key_check;
    SELECT count(*) FROM dispatch_cancellations;
    SELECT count(*) FROM posted_events WHERE reverses_event_id IS NOT NULL;
  ')" = $'ok\n1\n1'
  "$xapp" activate
  "$xapp" close
  wait "$app_pid"
}
