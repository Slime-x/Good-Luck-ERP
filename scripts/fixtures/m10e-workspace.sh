check_m10e_workspace() {
  launch "$release" m10e-workspace
  expect_window '^heading Current balances$'
  "$xapp" activate
  "$xapp" resize 1360 860
  expect_window 'button Supplier outstanding NPR 5002[.]76'
  expect_window 'button Estimated sales-based gross margin NPR 4800[.]00'
  expect_window 'button Known realised gross margin estimate NPR 1800[.]00'
  expect_window 'button Known realised estimate less packing NPR 1500[.]00'
  expect_window 'button Review Tape.*75[.]000000 Review roll'
  expect_window 'button Review Tape.*Below minimum'

  m04_open_module s u p p l i e r s
  click_named 'Review Components' button
  selected 'Review Components'
  click_named 'Supplier account' 'toggle button'
  expect_window '^table cell 2083-04-01$'
  expect_window 'description value NPR 5,000[.]00'
  expect_window 'description value NPR 95,000[.]00'
  click_named 'Payment history' 'toggle button'
  expect_window '^table cell NPR 70,000[.]00$'
  click_named 'Supplier period' 'combo box'
  type_keys End Return
  m04_replace 'From date' 2 0 8 3 minus 0 4 minus 0 1
  m04_replace 'Through date' 2 0 8 3 minus 0 4 minus 0 7
  click_named 'Apply dates' button
  expect_window 'description value NPR 15,000[.]00'
  expect_window 'description value NPR 95,000[.]00'
  click_named 'Advance applications' 'toggle button'
  expect_window 'No supplier activity in the selected history and dates'

  click_named Overview button
  selected Overview
  focus_review_control 'Review Tape.*Below minimum' 65
  click_named 'Review Tape · Below minimum · 75.000000 Review roll' button
  selected 'Review Tape stock'
  expect_window 'description value 75[.]000000 Review roll'
  local before
  before=$(sqlite3 -readonly "$ipc_db" 'SELECT revision FROM data_state;')
  m10e_shortage_review
  focus_review_control Cancel
  type_keys Return
  expect_window 'Discard unsaved changes'
  click_named 'Discard changes' button
  test "$(sqlite3 -readonly "$ipc_db" 'SELECT revision FROM data_state;')" = "$before"
  expect_window 'description value 75[.]000000 Review roll'
  m10e_shortage_review
  focus_review_control 'I confirm this backdated entry'
  type_keys space
  focus_review_control 'I confirm posting with negative material stock'
  type_keys space
  focus_review_control 'Confirm and post'
  type_keys Return
  expect_window 'description value Confirmed'
  click_named 'Review Tape' button
  selected 'Review Tape stock'
  expect_window 'description value -0[.]000001 Review roll'
  click_named 'Record physical count' button
  expect_window 'dialog Record physical count'
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 1 2
  click_named 'Quantity (Review roll)' entry
  "$xapp" key Control_L a
  "$xapp" type 77.125
  click_named 'Correction reason' entry
  "$xapp" type reconcile
  m10_review_and_post
  expect_window 'description value 77[.]125000 Review roll'
  expect_window '^table cell Physical count$'
  click_named Overview button
  expect_window 'button Review Tape.*77[.]125000 Review roll'
  expect_window 'button Review Tape.*Below minimum'
  expect_window 'button Known realised gross margin estimate NPR 1800[.]00'
  "$xapp" close
  wait "$app_pid"

  launch "$release" m10e-restart
  expect_window 'button Review Tape.*77[.]125000 Review roll'
  expect_window 'button Supplier outstanding NPR 5002[.]76'
  expect_window 'page tab Review Tape stock'
  "$xapp" activate
  "$xapp" close
  wait "$app_pid"
  printf 'M10e release history and date filters, shortage cancellation and confirmation, physical count, refreshed stock and restart passed.\n'
}

m10e_shortage_review() {
  click_named 'Record material use' button
  expect_window 'dialog Record material consumption'
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 1 1
  click_named 'Quantity 1 (Review roll)' entry
  "$xapp" type 75.000001
  focus_review_control 'Review entry'
  type_keys Return
  expect_window 'I confirm posting with negative material stock'
  expect_window 'would have -0[.]000001 on the business date'
}
