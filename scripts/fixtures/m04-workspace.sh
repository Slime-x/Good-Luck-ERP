# Run after the M03 workspace fixture, in its isolated synthetic profile.

m04_replace() {
  local field=$1
  shift
  click_named "$field"
  "$xapp" key Control_L a
  type_keys "$@"
}

m04_preview_and_post() {
  click_named 'Review entry'
  expect_window 'Review before posting'
  click_named 'I confirm this backdated entry.'
  type_keys Tab Tab Tab
  expect_window 'button \[focused\] Confirm and post'
  type_keys Return
  local tree
  for attempt in {1..50}; do
    tree=$(read_app)
    if ! rg -q '^dialog ' <<<"$tree"; then return; fi
    sleep .2
  done
  printf 'The posting dialog did not close. Observed\n%s\n' "$tree" >&2
  return 1
}

m04_open_module() {
  "$xapp" key Control_L k
  expect_window 'dialog Go to module'
  type_keys "$@" Return
}

open_stock_article() {
  click_named "Open stock for article $1"
  expect_window "^heading Article $1 stock$"
}

check_opening_workflows() {
  "$xapp" resize 1360 860
  m04_open_module d a t a
  selected 'Data & backups'
  focus_review_control 'Customer$' 70
  type_keys space
  type_keys d e m o Return
  expect_window 'Enter opening balance'
  focus_review_control 'Enter opening balance$' 70
  type_keys Return
  expect_window 'dialog Enter opening balance'
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 0 1
  click_named 'Customer due (NPR)'
  type_keys 2 0 0 0 0
  m04_preview_and_post
  click_named 'Correct opening balance'
  expect_window 'dialog Correct opening balance'
  expect_window 'Historical cost remains unknown'
  m04_replace 'Customer due (NPR)' 1 9 5 0 0
  m04_replace 'Correction reason' p a p e r
  focus_review_control 'Review correction' 55
  type_keys Return
  expect_window 'Review historical correction'
  focus_review_control 'Confirm correction' 55
  type_keys Return
  expect_window 'Opening balance saved'
  expect_window 'Correct opening balance'
  printf 'M04b native customer picker, opening preview, backdate confirmation, corrected due and preserved unknown cost passed.\n'

  m04_open_module s u p p l i e r s
  selected Suppliers
  click_named 'New supplier'
  expect_window 'dialog New supplier'
  type_keys m i l l
  click_named Save
  expect_window '^heading mill$'
  click_named 'Enter opening balance'
  expect_window 'dialog Enter opening balance'
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 0 1
  click_named 'Supplier payable (NPR)'
  type_keys 5 0 0 period 2 5
  m04_preview_and_post
  printf 'M04b native supplier payable from supplier details passed.\n'

  m04_open_module c a t a l o g u e
  selected Catalogue
  click_named 'Open article 901'
  expect_window '^heading Article 901$'
  click_named 'New colour'
  expect_window 'dialog New colour'
  type_keys w h i t e
  click_named Save
  expect_window 'heading white'

  m04_open_module i n v e n t o r y
  selected Inventory
  click_named 'Enter opening stock'
  expect_window 'dialog Enter opening stock'
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 0 1
  click_named Article
  type_keys 9 0 1 Return
  click_named Colour
  type_keys w h i t e Return
  m04_replace 'Packed cartons (20 pairs each)' 1 0
  m04_replace 'Unpacked sellable pairs' 1 0
  m04_replace 'Damaged pairs' 2
  m04_preview_and_post
  open_stock_article 901
  click_named Colour
  type_keys w h i t e Return
  expect_window 'Record physical count'
  click_named 'Record physical count'
  expect_window 'dialog Record physical count'
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 0 2
  m04_replace 'Unpacked sellable pairs' 8
  click_named 'Correction reason'
  type_keys r e c o u n t
  m04_preview_and_post
  printf 'M04c and M04d native finished opening stock and physical count passed.\n'

  m04_open_module m a t e r i a l s
  selected Materials
  click_named 'Stock levels'
  expect_window 'heading Material stock'
  click_named 'Enter opening stock'
  expect_window 'dialog Enter opening stock'
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 0 1
  click_named Material
  type_keys t a p e Return
  m04_replace 'Quantity (roll)' 1 period 2 3 4 5 6 7
  m04_preview_and_post
  expect_window 'Record physical count'
  click_named 'Record physical count'
  expect_window 'dialog Record physical count'
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 0 2
  m04_replace 'Quantity (roll)' 0 period 9 3 4 5 6 7
  click_named 'Correction reason'
  type_keys r e c o u n t
  m04_preview_and_post

  local db="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
  test "$(sqlite3 -readonly "$db" "
    SELECT party_kind,amount_paisa,coalesce(historical_cost_paisa,'unknown')
      FROM opening_accounts ORDER BY revision;
    SELECT kind,packed_pairs,unpacked_pairs,damaged_pairs,material_millionths,
      unpacked_pairs-previous_unpacked_pairs,material_millionths-previous_material_millionths
      FROM inventory_movements ORDER BY revision;
    SELECT count(*) FROM inventory_movements
      WHERE target_id IN (SELECT id FROM materials WHERE carton_mode IS NOT NULL);
    PRAGMA integrity_check;
    PRAGMA foreign_key_check;
  ")" = $'customer|2000000|unknown\ncustomer|1950000|unknown\nsupplier|50025|unknown\nopening|200|10|2|0|10|0\ncount|200|8|2|0|-2|0\nopening|0|0|0|1234567|0|1234567\ncount|0|0|0|934567|0|-300000\n0\nok'
  printf 'Native material opening and exact count passed. SQLite verified opening dues, adjustments and zero carton usage.\n'
}

check_m04_review() {
  m04_open_module c a t a l o g u e
  selected Catalogue
  click_named 'New article'
  expect_window 'dialog New article'
  type_keys 9 0 2 Tab 3 9 minus 4 3 Tab 1 2 Tab 2 4
  click_named 'Packing mode'
  type_keys End Return
  click_named Save
  expect_window '^heading Article 902$'
  click_named 'New colour'
  expect_window 'dialog New colour'
  type_keys b l a c k
  click_named Save
  expect_window '^heading black$'

  m04_open_module i n v e n t o r y
  selected Inventory
  open_stock_article 902
  click_named Colour
  type_keys b l a c k Return
  expect_window 'Record physical count'
  click_named 'Enter opening stock'
  expect_window 'dialog Enter opening stock'
  click_named 'Review entry'
  expect_window 'Review before posting'
  "$xapp" side 8 600 380
  "$xapp" key Alt_L Right
  expect_window 'Review before posting'
  "$xapp" close
  expect_window 'Discard unsaved changes'
  click_named 'Keep editing'
  expect_window 'Review before posting'
  click_named 'Edit entry'

  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 9 9
  click_named 'Review entry'
  expect_window 'does not exist'
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 0 1
  m04_replace 'Packed cartons (30 pairs each)' 2
  m04_replace 'Unpacked sellable pairs' 3 0
  m04_replace 'Damaged pairs' 1
  click_named 'Historical cost per pair (NPR, blank if unknown)'
  type_keys 0
  m04_preview_and_post
  expect_window 'Correct opening stock'
  click_named 'Enter opening stock'
  expect_window 'dialog Enter opening stock'
  m04_replace 'Unpacked sellable pairs' 3 1
  click_named 'Review entry'
  expect_window 'already has an opening entry'
  discard_review_form

  m04_open_module i n v e n t o r y
  selected Inventory
  open_stock_article 901
  click_named Colour
  type_keys w h i t e Return
  expect_window 'Correct opening stock'
  click_named 'Correct opening stock'
  expect_window 'dialog Correct opening stock'
  m04_replace 'Business date' 2 0 8 3 minus 0 4 minus 0 1
  m04_replace 'Unpacked sellable pairs' 1 1
  click_named 'Correction reason'
  type_keys p a p e r
  m04_preview_and_post
  expect_window 'Stock movement history'

  if [[ $(read_app) == *"Switch to light theme"* ]]; then
    click_named 'Switch to light theme'
  fi
  expect_window 'Switch to dark theme'
  "$xapp" key Control_L Shift_L l
  expect_window 'Switch to light theme'
  "$xapp" close
  wait "$app_pid"
  launch "$release" m04-reopen
  expect_window '^heading Article 901 stock$'
  "$xapp" activate
  expect_window 'Switch to light theme'
  click_named Colour
  type_keys w h i t e Return
  expect_window 'Correct opening stock'
  expect_window 'Stock movement history'

  local db="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
  test "$(sqlite3 -readonly "$db" "
    SELECT ar.article_number, m.kind, m.pairs_per_carton, m.packed_pairs, m.unpacked_pairs, m.damaged_pairs,
           coalesce(m.historical_cost_per_pair_paisa, 'unknown'), e.reference
      FROM inventory_movements m JOIN articles ar ON m.article_id=ar.id
      JOIN audit_log a USING (revision) JOIN posted_events e USING (event_id)
      WHERE m.kind <> 'count' ORDER BY m.revision;
    SELECT c.unpacked_pairs, c.unpacked_pairs-c.previous_unpacked_pairs, c.unpacked_pairs-o.unpacked_pairs
      FROM inventory_movements c
      JOIN inventory_movements o ON c.target_id=o.target_id
      WHERE c.kind='count' AND o.kind='openingCorrection';
    SELECT count(*) FROM inventory_movements
      WHERE target_id IN (SELECT id FROM materials WHERE carton_mode IS NOT NULL);
    PRAGMA integrity_check;
    PRAGMA foreign_key_check;
  ")" = $'901|opening|20|200|10|2|unknown|OPEN-83/0003\n902|opening|30|60|30|1|0|OPEN-83/0005\n901|openingCorrection|20|200|11|2|unknown|OPEN-83/0003\n8|-2|-3\n0\nok'
  printf 'M04e native validation, clean preview draft protection, both packing modes and themes, opening correction, and restart reconciled.\n'
}
