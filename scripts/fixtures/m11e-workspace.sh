check_m11e_workspace() {
  local window_id report_directory source_revision previous saved format attempt
  expect_window '^heading Overview$'
  "$xapp" activate
  "$xapp" resize 1360 860
  window_id=$("$xapp" id)
  expect_window 'button Customer outstanding NPR 360[.]00'
  expect_window 'button Estimated sales-based gross margin NPR 302[.]50'
  expect_window 'button Known realised gross margin estimate NPR 322[.]00'
  expect_window 'button Known realised estimate less packing NPR 246[.]75'
  expect_window 'Evidence Tape.*Below minimum.*4[.]250000'
  expect_window 'Evidence Film.*Negative stock.*-0[.]500001'
  expect_window 'button M11E-902.*-3 pairs'
  if rg -q 'Switch to dark theme' <<<"$(read_app)"; then "$xapp" key Control_L Shift_L l; fi
  expect_window 'Switch to light theme'
  magick import -window "$window_id" "$probe/dashboard-dark.png"
  "$xapp" key Control_L Shift_L l
  expect_window 'Switch to dark theme'
  magick import -window "$window_id" "$probe/dashboard-light.png"
  click_named 'Customer outstanding NPR 360.00' button
  selected Reports
  expect_window 'table cell 150[.]00'
  expect_window 'button Evidence Beta'
  expect_window 'table cell 60[.]00'
  click_named 'Evidence Alpha' button
  selected 'Evidence Alpha'
  "$xapp" key Alt_L Left
  selected Reports
  focus_review_control 'Report$' 80
  type_keys space Home Down Down Down Down Return
  expect_window 'check box To current'
  for offset in 1 2 3; do
    click_named 'Customer' 'combo box'
    type_keys Home
    for ((i = 0; i < offset; i++)); do type_keys Down; done
    type_keys Return
    if rg -q '^menu item \[selected\] Evidence Alpha$' <<<"$(read_app)"; then break; fi
  done
  expect_window '^menu item \[selected\] Evidence Alpha$'
  click_named 'To current' 'check box'
  expect_window 'Brought forward.*500[.]00'
  expect_window 'Closing.*150[.]00'
  click_named 'Preview customer statement' button
  expect_window 'dialog A4 report preview'
  expect_window 'image Report preview page 1'
  click_named 'Next preview page' button
  expect_window 'image Report preview page 2'
  report_directory="$XDG_DATA_HOME/com.goodluckfootwear.erp/reports"
  source_revision=$(sqlite3 -readonly "$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3" 'SELECT revision FROM data_state;')
  mkdir "$probe/desktop-documents"
  for format in pdf png; do
    previous=$(find "$report_directory" -mindepth 1 -maxdepth 1 -type d -printf '%f\n' | sort)
    if [[ $format == pdf ]]; then
      click_named 'Save PDF' button
    else
      click_named 'Save PNG pages' button
    fi
    for ((attempt = 0; attempt < ${GLF_M02_WINDOW_ATTEMPTS:-50}; attempt++)); do
      saved=$(comm -13 <(printf '%s\n' "$previous") <(find "$report_directory" -mindepth 1 -maxdepth 1 -type d -printf '%f\n' | sort))
      if [[ $saved =~ ^report-[0-9a-f-]+$ ]]; then break; fi
      sleep .2
    done
    [[ $saved =~ ^report-[0-9a-f-]+$ ]]
    mv "$report_directory/$saved" "$probe/desktop-documents/$format"
  done
  test -s "$probe/desktop-documents/pdf/report.pdf"
  for page in 001 002 003; do test -s "$probe/desktop-documents/png/page-$page.png"; done
  test "$(sqlite3 -readonly "$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3" 'SELECT revision FROM data_state;')" = "$source_revision"
  "$xapp" key Escape
  click_named 'Overview' button
  selected Overview
  focus_review_control 'Evidence Film.*Negative stock' 75
  magick import -window "$window_id" "$probe/dashboard-stock.png"
  "$xapp" close
  wait "$app_pid"
  printf '%s\n' 'M11e native screenshots, balance drill-through, exact clearance, page navigation and release PDF/PNG saves passed.'
}
