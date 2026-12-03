# Shared by the isolated native regression runner.

type_keys() {
  "$xapp" keys "$@"
}

check_workspace_history() {
  profile history
  launch "$release" workspace-history
  expect_window '^heading Overview$'
  "$xapp" activate
  "$xapp" side 8 600 380
  selected Overview
  click_named Inventory
  click_named Production
  click_named Overview
  click_named Inventory
  "$xapp" side 8 600 380
  selected Overview
  "$xapp" key Alt_L Left
  selected Production
  "$xapp" side 9 600 380
  selected Overview
  "$xapp" key Alt_L Right
  selected Inventory
  "$xapp" side 8 600 380
  selected Overview
  click_named Reports
  "$xapp" side 9 600 380
  selected Reports
  test "$(read_app | rg -c 'page tab( \[[^]]+\])* Inventory$')" -eq 1
  "$xapp" key Control_L Tab
  selected Overview
  "$xapp" key Control_L Shift_L Tab
  selected Reports
  "$xapp" close
  wait "$app_pid"
  printf 'Native mouse sides and Alt+arrow followed visit order, handled empty history, and cleared the forward branch. Ctrl+Tab and Ctrl+Shift+Tab still cycled open tabs.\n'
}

check_catalogue_and_materials() {
  click_named Materials
  selected Materials
  expect_window '^heading Materials$'
  expect_window 'Boxed big carton'
  expect_window 'Loose big carton'
  click_named 'New unit'
  expect_window 'dialog New unit'
  type_keys r o l l
  click_named Save
  expect_window 'Edit unit roll'
  click_named 'New material'
  expect_window 'dialog New material'
  type_keys t a p e Tab r o l l Down Return Tab
  "$xapp" key Control_L a
  type_keys 1 period 2 3 4 5 6 7
  click_named Save
  expect_window 'Edit tape'

  click_named Catalogue
  selected Catalogue
  click_named 'New article'
  expect_window 'dialog New article'
  type_keys 9 0 1 Tab 3 9 minus 4 3 Tab 1 2 period 3 4 Tab 2 4 period 5 6
  click_named Save
  expect_window '^heading Article 901$'
  selected 'Article 901'
  click_named 'New colour'
  expect_window 'dialog New colour'
  type_keys b l u e Tab 1 period 2 5
  click_named Save
  expect_window '1\.25 per pair · Colour cost'
  click_named 'Edit article'
  expect_window 'dialog Edit article'
  "$xapp" key End
  "$xapp" key 2
  "$xapp" key Escape
  expect_window 'Discard unsaved changes'
  click_named 'Keep editing'
  expect_window 'dialog Edit article'
  "$xapp" key Escape
  click_named 'Discard changes'
  expect_window '^heading Article 901$'
  click_named 'Archive colour blue'
  expect_window 'dialog Archive colour blue'
  click_named Archive
  expect_window 'No active colours'
  click_named 'Show archived colours'
  expect_window 'heading blue'
  "$xapp" close
  wait "$app_pid"
  launch "$release" master-reopen
  expect_window '^heading Article 901$'
  "$xapp" activate
  selected 'Article 901'
  click_named Catalogue
  "$xapp" side 8 600 380
  selected 'Article 901'
  "$xapp" side 9 600 380
  selected Catalogue
  "$xapp" key Alt_L Left
  selected 'Article 901'
  local db="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
  test "$(sqlite3 -readonly "$db" "
    SELECT minimum_stock_millionths FROM materials WHERE name='tape';
    SELECT article_number, production_cost_paisa, pairs_per_carton FROM articles;
    SELECT production_cost_paisa, archived FROM article_colours JOIN master_entities USING (id);
    PRAGMA foreign_key_check;
  ")" = $'1234567\n901|1234|20\n125|1'
  printf 'M03b desktop unit, material, exact minimum, article, colour override, draft discard, archive and restart passed.\n'
}

check_customers_and_locations() {
  "$xapp" resize 1360 860
  click_named Customers
  selected Customers
  click_named 'New customer'
  expect_window 'dialog New customer'
  type_keys d e m o Tab 0 0 0 0 0 0 0 0
  click_named 'Add location'
  expect_window 'Add reusable location'
  type_keys j u n c t i o n
  click_named 'Create location'
  click_named Save
  expect_window 'dialog New customer'
  click_named PAN
  type_keys End 1
  click_named Save
  expect_window '^heading demo$'
  selected demo

  click_named Customers
  click_named 'New customer'
  expect_window 'dialog New customer'
  type_keys d u p Tab 0 0 0 0 0 0 0 0 1 Tab j u n Return
  click_named Save
  expect_window 'That customer PAN already exists'
  discard_review_form
  click_named demo
  selected demo

  click_named 'Edit customer'
  type_keys End 2
  click_named Save
  expect_window '^heading demo2$'
  selected demo2
  click_named Customers
  "$xapp" side 8 600 380
  selected demo2
  "$xapp" key Alt_L Right
  selected Customers
  "$xapp" key Alt_L Left
  selected demo2
  click_named 'Audit history'
  expect_window 'Updated'

  click_named 'New branch'
  expect_window 'dialog New branch'
  type_keys s h o p Tab j u n Return
  click_named Save
  expect_window 'Edit branch shop'
  click_named 'New phone number'
  expect_window 'dialog New phone number'
  type_keys 0 0 1 2
  click_named Save
  expect_window 'Edit phone 0012'

  click_named 'New article price'
  expect_window 'dialog New article price'
  click_named Article
  type_keys 9 0 1 Return Tab 2 0 period 0 3
  click_named Save
  expect_window 'Edit price for article 901'

  click_named Locations
  selected Locations
  click_named 'Edit location junction'
  expect_window 'dialog Edit location'
  type_keys Tab Home
  click_named Save
  click_named Customers
  selected Customers
  click_named Region
  type_keys Home Down Return
  expect_window 'button demo2'
  local db="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
  test "$(sqlite3 -readonly "$db" "
    SELECT c.name, c.pan, l.region, (b.location_id=c.collection_location_id)
      FROM customers c JOIN locations l ON l.id=c.collection_location_id
      JOIN customer_branches b ON b.customer_id=c.id;
    SELECT phone FROM customer_phones;
    SELECT selling_price_paisa FROM customer_article_prices;
    SELECT count(*) FROM locations;
    SELECT count(*) FROM audit_log a JOIN customers c ON a.master_id=c.id;
    PRAGMA foreign_key_check;
  ")" = $'demo2|000000001|east|1\n0012\n2003\n1\n2'
  printf 'M03c desktop inline location creation, reuse, PAN, branch, phone, exact article price, audit and region propagation passed.\n'
}

check_suppliers_and_workspace() {
  "$xapp" key Control_L k
  expect_window 'dialog Go to module'
  type_keys s u p p l Return
  selected Suppliers

  click_named 'New supplier'
  expect_window 'dialog New supplier'
  type_keys s a m p l e Tab End
  click_named Save
  expect_window '^heading sample$'
  selected sample
  click_named Suppliers
  "$xapp" side 8 600 380
  selected sample
  "$xapp" side 9 600 380
  selected Suppliers
  "$xapp" key Alt_L Left
  selected sample

  click_named 'Edit supplier'
  expect_window 'dialog Edit supplier'
  click_named Phone
  type_keys 0 0 9
  click_named 'Contact details'
  type_keys d e s k
  click_named Location
  type_keys j u n Return
  click_named Save
  expect_window '^heading sample$'
  click_named 'Audit history'
  expect_window 'Updated'

  click_named 'Edit supplier'
  type_keys End x
  "$xapp" side 8 600 380
  "$xapp" side 9 600 380
  "$xapp" key Alt_L Left
  "$xapp" key Alt_L Right
  expect_window 'dialog Edit supplier'
  "$xapp" close
  expect_window 'Discard unsaved changes'
  click_named 'Keep editing'
  "$xapp" key Escape
  click_named 'Discard changes'
  expect_window '^heading sample$'

  click_named 'Archive supplier'
  expect_window 'dialog Archive supplier'
  click_named Archive
  click_named Suppliers
  expect_window 'No suppliers match your filters'
  click_named Status
  type_keys Home Down Return
  expect_window 'button sample'
  "$xapp" key Control_L Tab
  selected sample
  expect_window '^heading sample$'

  "$xapp" close
  wait "$app_pid"
  launch "$release" supplier-reopen
  expect_window '^heading sample$'
  "$xapp" activate
  selected sample
  local db="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
  test "$(sqlite3 -readonly "$db" "
    SELECT s.name,s.supplier_type,coalesce(s.pan,'NONE'),s.phone,s.contact_details,l.name,e.archived
      FROM suppliers s JOIN master_entities e USING (id) JOIN locations l ON l.id=s.location_id;
    SELECT count(*) FROM audit_log a JOIN suppliers s ON a.master_id=s.id;
    PRAGMA foreign_key_check;
  ")" = $'sample|miscellaneous|NONE|009|desk|junction|1\n3'
  printf 'M03d desktop supplier optional fields, shared location, audit, archive, native draft protection, keyboard navigation and detail-tab restart passed.\n'
}
