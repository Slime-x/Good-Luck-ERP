check_m14e_correction_dialogs() {
  local source=$1 root db
  test "$(sqlite3 -readonly "$source" 'PRAGMA user_version; SELECT revision FROM data_state;')" = $'22\n111'
  profile reviewed-dialogs
  root="$XDG_DATA_HOME/com.goodluckfootwear.erp/database"
  db="$root/erp.sqlite3"
  mkdir -p "$root"
  cp "$source" "$db"
  launch "$release" correction-dialogs
  expect_window '^heading Overview$'
  "$xapp" activate
  "$xapp" resize 1360 860
  click_named Payments
  focus_review_control 'REF-83/0001$' 75
  type_keys Return
  expect_window '^heading REF-83/0001$'
  click_named 'Correct mistaken refund entry'
  expect_window '^dialog Correct mistaken refund entry$'
  m04_replace 'Correction reason' b a n k space c o p y
  m04_replace 'Proof of actual cash paid' r e c e i p t space 4 5
  m04_replace 'Documented cash out (NPR)' 4 5
  expect_window 'Funding from P-83/0004'
  m04_replace 'Funding from P-83/0004 (originally NPR 60.00)' 4 5
  focus_review_control 'Review correction' 55
  type_keys Return
  expect_window 'Review historical correction'
  focus_review_control 'Confirm correction' 55
  type_keys Return
  expect_window 'Confirm each reviewed effect before posting'
  test "$(sqlite3 -readonly "$db" 'SELECT revision FROM data_state;')" = 111
  focus_review_control 'I verified this was an entry error' 55
  type_keys space
  focus_review_control 'Confirm correction' 55
  type_keys Return
  expect_window 'Corrected refund'
  test "$(sqlite3 -readonly "$db" 'SELECT cash_paisa FROM customer_refund_corrections ORDER BY revision;')" = $'5000\n4500'
  test "$(sqlite3 -readonly "$db" 'SELECT revision FROM data_state; PRAGMA integrity_check; PRAGMA foreign_key_check;')" = $'112\nok'
  printf 'Native refund proof, named funding, refusal, confirmation and preserved old refund amounts passed.\n'

  m04_open_module s u p p l i e r s
  click_named 'Evidence Supplies' button
  selected 'Evidence Supplies'
  focus_review_control 'Correct opening balance' 75
  type_keys Return
  expect_window '^dialog Correct opening balance$'
  m04_replace 'Correction reason' r e g i s t e r
  m04_replace 'Supplier payable (NPR)' 4 4 0
  focus_review_control 'Review correction' 55
  type_keys Return
  expect_window 'Review historical correction'
  focus_review_control 'Confirm correction' 55
  type_keys Return
  expect_window 'Opening balance saved'
  test "$(sqlite3 -readonly "$db" "SELECT amount_paisa FROM opening_accounts WHERE party_kind='supplier' ORDER BY revision;")" = $'50000\n45000\n44000'
  test "$(sqlite3 -readonly "$db" 'SELECT revision FROM data_state; PRAGMA integrity_check; PRAGMA foreign_key_check;')" = $'113\nok'
  printf 'Native supplier opening correction preserved the original and both audited effective versions.\n'
}
