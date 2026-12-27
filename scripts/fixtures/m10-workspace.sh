check_material_purchases() {
  m04_open_module m a t e r i a l s
  selected Materials
  click_named Purchases button
  expect_window '^heading Material purchases$'
  click_named 'New purchase' button
  expect_window 'dialog New material purchase'
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 0 8
  click_named Supplier 'combo box'
  "$xapp" type 'material'
  type_keys Return
  click_named 'Material 1' 'combo box'
  "$xapp" type 'manual'
  type_keys Return
  m04_replace 'Quantity 1 (Fixture custom unit)' 1 period 0 0 5
  m04_replace 'Unit price 1 (NPR)' 1
  click_named 'Add material line' button
  click_named 'Material 2' 'combo box'
  "$xapp" type 'loose'
  type_keys Return
  m04_replace 'Quantity 2 (carton)' 2
  m04_replace 'Unit price 2 (NPR)' 2
  focus_review_control 'Review entry'
  type_keys Return
  expect_window 'Review before posting'
  expect_window 'description value NPR 5[.]01'
  production_post_review
  local reference
  reference=$(sqlite3 -readonly "$ipc_db" "SELECT reference FROM posted_events WHERE prefix = 'MPUR' ORDER BY sequence DESC LIMIT 1;")
  expect_window "heading Material purchase · $reference"
  selected "$reference"
  test "$(sqlite3 -readonly "$ipc_db" "
    SELECT amount_paisa || '|' || pricing FROM supplier_material_writes
      WHERE revision = (SELECT max(revision) FROM supplier_material_writes);
    SELECT group_concat(quantity_millionths || ':' || line_amount_paisa, '|') FROM (
      SELECT quantity_millionths, line_amount_paisa FROM material_transaction_lines
      WHERE revision = (SELECT max(revision) FROM supplier_material_writes) ORDER BY position
    );
  ")" = $'501|individual\n1005000:101|2000000:400'
  printf 'M10b purchase workspace, two keyboard-selected materials, exact review and record tab passed.\n'
}

m10_review_and_post() {
  focus_review_control 'Review entry'
  type_keys Return
  expect_window 'Review before posting'
  production_post_review
}

check_supplier_account() {
  click_named 'Synthetic material supplier' button
  expect_window '^heading Synthetic material supplier$'
  click_named 'Supplier account' 'toggle button'
  expect_window '^heading Supplier account$'
  click_named 'Edit supplier' button
  expect_window 'dialog Edit supplier'
  click_named Cancel button
  expect_window '^heading Supplier account$'
  click_named 'Record payment' button
  expect_window 'dialog Record supplier payment'
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 0 8
  m04_replace 'Actual cash paid (NPR)' 1 0
  click_named 'Payment method' entry
  "$xapp" type 'Cash'
  m10_review_and_post
  expect_window 'heading Supplier payment · SPAY-'
  expect_window 'description value NPR 10[.]00'

  click_named 'Synthetic material supplier' button
  expect_window '^heading Supplier account$'
  expect_window 'description value NPR 3[.]99'
  click_named 'New purchase' button
  expect_window 'dialog New material purchase'
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 0 8
  focus_review_control 'Purchase pricing'
  type_keys t
  click_named 'Material 1' 'combo box'
  "$xapp" type manual
  type_keys Return
  m04_replace 'Quantity 1 (Fixture custom unit)' 1
  m04_replace 'Purchase total (NPR)' 8
  m10_review_and_post
  expect_window 'heading Material purchase · MPUR-'
  expect_window '^table cell Unknown$'

  click_named 'Synthetic material supplier' button
  expect_window '^heading Supplier account$'
  click_named 'Apply advance' button
  expect_window 'dialog Apply supplier advance'
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 0 8
  m04_replace 'Amount to apply (NPR)' 3 period 9 9
  click_named 'Advance payment' 'combo box'
  "$xapp" type spay
  type_keys Return
  click_named 'Purchase to settle' 'combo box'
  "$xapp" type mpur
  type_keys Return
  m10_review_and_post
  expect_window 'heading Advance application · SADV-'
  expect_window 'description value NPR 3[.]99'
  test "$(sqlite3 -readonly "$ipc_db" "
    SELECT sum(amount_paisa) FROM supplier_material_writes WHERE kind = 'payment';
    SELECT amount_paisa FROM supplier_allocations WHERE revision = (SELECT max(revision) FROM supplier_material_writes);
    SELECT count(*) FROM pragma_foreign_key_check;
  ")" = $'3000\n399\n0'
  click_named 'Synthetic material supplier' button
  expect_window '^heading Supplier account$'
  expect_window 'description value NPR 4[.]01'
  expect_window 'description value NPR 30[.]00'
  local application_ref
  application_ref=$(sqlite3 -readonly "$ipc_db" "SELECT reference FROM posted_events WHERE prefix = 'SADV' ORDER BY sequence DESC LIMIT 1;")
  click_named "$application_ref" button
  expect_window "heading Advance application · $application_ref"
  click_named 'Correct transaction' button
  expect_window 'dialog Correct advance application'
  m04_replace 'Amount to apply (NPR)' 3
  click_named 'Correction reason' entry
  "$xapp" type adjust
  click_named 'Evidence reference' entry
  "$xapp" type 'synthetic payment register'
  m10_review_and_post
  expect_window 'heading Transaction audit'
  expect_window 'description value NPR 3[.]00'
  click_named 'Void transaction' button
  expect_window 'dialog Void advance application'
  click_named 'Correction reason' entry
  "$xapp" type cancel
  click_named 'Evidence reference' entry
  "$xapp" type 'synthetic duplicate application note'
  m10_review_and_post
  expect_window 'description value Voided'
  test "$(sqlite3 -readonly "$ipc_db" "
    SELECT group_concat(action, '|') FROM (
      SELECT action FROM audit_log WHERE event_id = (SELECT event_id FROM posted_events WHERE reference = '$application_ref') ORDER BY revision
    );
    SELECT sum(amount_paisa) FROM supplier_material_writes WHERE kind = 'payment';
  ")" = $'post|edit|void\n3000'
  click_named 'Synthetic material supplier' button
  expect_window 'description value NPR 8[.]00'
  expect_window 'description value NPR 3[.]99'
  expect_window 'description value NPR 30[.]00'
  printf 'M10c supplier profile, dated FIFO cash, explicit advance application, correction and void passed.\n'
}

prepare_material_use() {
  local quantity=$1
  expect_window 'dialog Record material consumption'
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 0 9
  m04_replace 'Quantity 1 (Fixture custom unit)' "$quantity"
  focus_review_control 'Review entry'
  type_keys Return
  expect_window 'Review before posting'
}

check_material_stock_integration() {
  selected 'Synthetic material supplier'
  click_named Materials button
  selected Materials
  click_named 'Stock levels' button
  click_named 'Record consumption' button
  expect_window 'dialog Record material consumption'
  click_named 'Material 1' 'combo box'
  "$xapp" type 'manual'
  type_keys Return
  expect_window 'entry Quantity 1 \(Fixture custom unit\)'
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 0 9
  click_named 'Quantity 1 (Fixture custom unit)' entry
  "$xapp" type 1.005
  m10_review_and_post
  expect_window 'heading Material consumption · MUSE-'
  local posted_reference
  posted_reference=$(sqlite3 -readonly "$ipc_db" "SELECT reference FROM posted_events WHERE prefix = 'MUSE' ORDER BY sequence DESC LIMIT 1;")
  click_named Overview button
  expect_window '^heading Current balances$'
  expect_window 'button Supplier outstanding NPR 508[.]25'
  expect_window 'button Supplier advances NPR 3[.]99'
  expect_window 'button Synthetic manual material.*0[.]999999 Fixture custom unit'
  expect_window 'button Synthetic manual material.*Below minimum'
  "$xapp" side 8 730 380
  selected "$posted_reference"
  click_named 'Synthetic manual material' button
  selected 'Synthetic manual material stock'
  expect_window 'description value 0[.]999999 Fixture custom unit'

  local before
  before=$(sqlite3 -readonly "$ipc_db" 'SELECT revision FROM data_state;')
  click_named 'Record material use' button
  prepare_material_use 1
  expect_window 'I confirm posting with negative material stock'
  focus_review_control Cancel
  type_keys Return
  expect_window 'Discard unsaved changes'
  click_named 'Discard changes' button
  test "$(sqlite3 -readonly "$ipc_db" 'SELECT revision FROM data_state;')" = "$before"

  click_named 'Record material use' button
  prepare_material_use 1
  focus_review_control 'I confirm this backdated entry'
  type_keys space
  focus_review_control 'I confirm posting with negative material stock'
  type_keys space
  focus_review_control 'Confirm and post'
  type_keys Return
  expect_window 'description value Confirmed'
  click_named Overview button
  expect_window 'Negative stock'
  expect_window 'button Synthetic manual material.*-0[.]000001 Fixture custom unit'
  "$xapp" side 8 730 380
  expect_window 'heading Material consumption · MUSE-'
  click_named 'Synthetic manual material' button
  selected 'Synthetic manual material stock'
  expect_window '^description value -0[.]000001 Fixture custom unit$'
  click_named 'Record physical count' button
  expect_window 'dialog Record physical count'
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 1 0
  click_named 'Quantity (Fixture custom unit)' entry
  "$xapp" key Control_L a
  "$xapp" type 1.25
  click_named 'Correction reason' entry
  "$xapp" type recount
  m10_review_and_post
  expect_window 'description value 1[.]250000 Fixture custom unit'
  expect_window '^table cell Physical count$'
  click_named Overview button
  expect_window 'button Synthetic manual material.*1[.]250000 Fixture custom unit'
  expect_window 'button Synthetic manual material.*Below minimum'
  test "$(sqlite3 -readonly "$ipc_db" "
    SELECT material_millionths || '|' || previous_material_millionths
      FROM inventory_movements WHERE revision = (SELECT max(revision) FROM inventory_movements);
    SELECT count(*) FROM supplier_material_writes WHERE kind = 'consumption';
    SELECT count(*) FROM pragma_foreign_key_check;
  ")" = $'1250000|-1\n3\n0'
  printf 'M10d positive low stock, cancelled and confirmed negative stock, physical count, cross-tab refresh and mouse history passed.\n'
}
