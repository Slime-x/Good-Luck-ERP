# Review the protocol inputs through the Linux release. The separate Python
# oracle checks the resulting SQLite rows without calling financial projections.

review_wage_payment() {
  local button=$1 amount=$2 day=$3 kind=$4
  click_named "$button"
  expect_window 'dialog Record payment'
  click_named 'Actual amount paid (NPR)' entry
  "$xapp" type "$amount"
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus "${day:0:1}" "${day:1:1}"
  if [[ $kind != ordinary ]]; then
    focus_review_control 'Payment type'
    type_keys "${kind:0:1}"
  fi
}

post_wage_review() {
  click_named 'Review entry'
  expect_window 'Review before posting'
  if [[ -n ${1:-} ]]; then expect_window "^description value $1$"; fi
  production_post_review
  expect_window 'button Open WAGE-'
}

settle_reviewed_selection() {
  local reference=$1
  click_named "Review selected coverage for $reference" button
  expect_window 'dialog Settle production'
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 0 7
  click_named 'Review entry'
  expect_window "$2 pairs to settle"
  focus_review_control 'I confirm this backdated entry'
  type_keys space
  focus_review_control 'I confirm settlement of these production records'
  type_keys space
  focus_review_control 'Confirm and post'
  type_keys Return
  expect_window '^table cell Paid$'
}

set_review_period() {
  local first_month=$1 first_day=$2 last_month=$3 last_day=$4
  click_named 'Report period' 'combo box'
  type_keys End Return
  m04_replace 'From date' 2 0 8 3 minus 0 "$first_month" minus "${first_day:0:1}" "${first_day:1:1}"
  m04_replace 'Through date' 2 0 8 3 minus 0 "$last_month" minus "${last_day:0:1}" "${last_day:1:1}"
  focus_review_control 'Apply dates' 65
  type_keys Return
}

check_m09e_workspaces() {
  launch "$release" m09e-workspace
  expect_window '^heading Overview$'
  "$xapp" activate
  "$xapp" resize 1360 860
  click_named 'Switch to light theme'
  expect_window 'Switch to dark theme'
  open_wages

  review_wage_payment 'Record wage payment' 20000 06 partial
  post_wage_review 'Partial payment'
  expect_window 'description value NPR 20,000[.]00'
  expect_window 'description value 750'
  local partial_ref upper_ref
  partial_ref=$(sqlite3 -readonly "$ipc_db" "SELECT reference FROM posted_events WHERE prefix = 'WAGE';")
  python3 scripts/check-m09-reconciliation.py "$ipc_db" partial
  click_named "Open $partial_ref"
  selected "$partial_ref"
  expect_window '^description value Partial payment$'
  "$xapp" side 8 730 375
  selected Wages
  "$xapp" side 9 730 375
  selected "$partial_ref"
  "$xapp" side 8 730 375
  selected Wages

  local -a shoe_refs
  mapfile -t shoe_refs < <(sqlite3 -readonly "$ipc_db" "SELECT reference FROM posted_events WHERE prefix = 'SHOE' ORDER BY sequence;")
  click_named "Select production ${shoe_refs[0]}" 'check box'
  click_named "Select production ${shoe_refs[1]}" 'check box'
  settle_reviewed_selection "$partial_ref" 500
  expect_window 'description value 250'
  click_named 'Production status' 'combo box'
  type_keys End Return
  expect_window '^table cell Unpaid$'
  if rg -q '^table cell Paid$' <<<"$(read_app)"; then return 1; fi
  click_named 'Production status' 'combo box'
  type_keys Home Down Return
  expect_window '^table cell Paid$'
  if rg -q '^table cell Unpaid$' <<<"$(read_app)"; then return 1; fi

  review_wage_payment 'Record wage payment' 40000 06 ordinary
  post_wage_review
  expect_window 'description value NPR 60,000[.]00'
  click_named Uppers
  expect_window 'heading Uppers wages'
  click_named 'Select all unpaid'
  review_wage_payment 'Record wage payment' 30000 06 advance
  post_wage_review 'Advance'
  expect_window '^table cell Advance$'
  expect_window '^table cell Unpaid$'
  upper_ref=$(sqlite3 -readonly "$ipc_db" "SELECT e.reference FROM posted_events e JOIN wage_payments p ON p.revision = e.created_revision WHERE p.department = 'upper';")
  settle_reviewed_selection "$upper_ref" 400

  click_named Packing
  expect_window 'heading Packing wages'
  review_wage_payment 'Record packing payment' 10000.01 06 ordinary
  post_wage_review
  review_wage_payment 'Record packing payment' 4999.99 07 ordinary
  post_wage_review
  expect_window 'description value NPR 15,000[.]00'
  review_wage_payment 'Record packing payment' 700.03 16 ordinary
  m04_replace 'Covered from' 2 0 8 3 minus 0 4 minus 0 1
  m04_replace 'Covered through' 2 0 8 3 minus 0 4 minus 1 5
  post_wage_review
  expect_window '^table cell 2026-07-17 to 2026-07-31$'

  click_named Overview button
  selected Overview
  expect_window '^heading Period activity$'
  set_review_period 4 01 4 15
  expect_window '^button Estimated sales-based gross margin NPR 150000[.]00$'
  expect_window '^button Known realised gross margin estimate NPR 100000[.]00$'
  expect_window '^button Known realised estimate less packing NPR 85000[.]00$'
  expect_window '^button Shoe wage payments NPR 60000[.]00$'
  expect_window '^button Upper wage payments NPR 30000[.]00$'
  expect_window '^button Packing payments NPR 15000[.]00$'
  set_review_period 4 16 5 15
  expect_window '^button Known realised estimate less packing NPR -700[.]03$'
  expect_window '^button Packing payments NPR 700[.]03$'
  click_named 'Switch to dark theme'
  expect_window 'Switch to light theme'

  m04_open_module p r o d u c t i o n
  selected Production
  expect_window 'Period total · 750 pairs'
  click_named 'Search production' 'entry'
  "$xapp" type 0001
  click_named Edit
  expect_window 'dialog Edit shoe production'
  m04_replace 'Pairs 1' 2 2 0
  click_named 'Correction reason' entry
  type_keys r e c o u n t
  click_named 'Review entry'
  expect_window 'WSET-.* covers 200 pairs'
  expect_window 'The edited record will require explicit settlement coverage'
  focus_review_control 'I confirm this backdated entry'
  type_keys space
  focus_review_control 'I confirm the change to settlement coverage'
  type_keys space
  focus_review_control 'Confirm and post'
  type_keys Return
  expect_window 'Period total · 770 pairs'
  expect_window 'Unpaid production · 470 pairs'
  click_named History
  expect_window 'dialog History'
  expect_window 'Historical coverage'
  type_keys Escape

  click_named Uppers
  expect_window 'Period total · 400 pairs'
  click_named Void
  expect_window 'dialog Void upper production'
  click_named 'Correction reason' entry
  type_keys r e c o u n t
  click_named 'Review entry'
  expect_window 'WSET-.* covers 400 pairs'
  expect_window 'Voiding removes this record from current production totals'
  click_named Cancel
  expect_window 'Discard unsaved changes'
  click_named 'Discard changes'
  expect_window 'Period total · 400 pairs'
  python3 scripts/check-m09-reconciliation.py "$ipc_db" final

  "$xapp" close
  wait "$app_pid"
  launch "$release" m09e-release-reopen
  expect_window 'Period total · 770 pairs'
  expect_window 'Unpaid production · 470 pairs'
  expect_window 'Switch to light theme'
  selected Production
  "$xapp" activate
  "$xapp" close
  wait "$app_pid"
  printf 'M09e release payment types, separate coverage, paid filters, period totals, edit and void review, history, themes, mouse history and restart passed.\n'
}
