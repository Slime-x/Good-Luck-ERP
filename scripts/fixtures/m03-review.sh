# Each review run uses its own profile and synthetic solid-colour photographs.

choose_review_photo() {
  local label=$1 path=$2 attempt x y
  if [[ -n $(read_app "$label") ]]; then
    click_named "$label"
  else
    click_named 'Choose File'
  fi
  for attempt in {1..35}; do
    if "$xapp" chooser; then break; fi
    sleep .15
  done
  if ! "$xapp" chooser; then
    printf 'The native file chooser did not take focus.\n%s\n' "$(read_app)" >&2
    return 1
  fi
  "$xapp" activate-chooser
  "$xapp" key Control_L l
  "$xapp" key Control_L a
  "$xapp" type "$path"
  "$xapp" key Return
  if "$xapp" chooser; then
    read -r x y <<<"$(read_app Open button)"
    "$xapp" chooser-click "$x" "$y"
  fi
  for attempt in {1..35}; do
    if ! "$xapp" chooser; then "$xapp" activate; return; fi
    sleep .15
  done
  magick import -window root "$probe/chooser-diagnostic.png"
  printf 'The native file chooser did not accept %s.\n%s\n' "$path" "$(read_app)" >&2
  return 1
}

expect_review_colour() {
  local name=$1 expected=$2 role=${3:-image} geometry x y pixel attempt
  expect_window "^${role}( \[[^]]+\])* $name$"
  for attempt in {1..30}; do
    geometry=$(read_app "$name" "$role")
    if read -r x y <<<"$geometry" && [[ -n $x && -n $y ]]; then
      pixel=$("$xapp" pixel "$x" "$y")
      if [[ $pixel =~ $expected ]]; then
        printf 'Native image %s rendered colour #%s.\n' "$name" "$pixel"
        return
      fi
    fi
    sleep .12
  done
  printf 'Image %s expected colour %s but had %s.\n' "$name" "$expected" "${pixel:-no pixel}" >&2
  return 1
}

discard_review_form() {
  "$xapp" key Escape
  expect_window 'Discard unsaved changes'
  click_named 'Discard changes'
}

check_m03_review() {
  local picture="$probe/review-b.png" jpeg="$probe/review-c.jpg" db
  magick -size 24x18 xc:'#1f7edd' "PNG24:$picture"
  magick -size 24x18 xc:'#dd4b52' -sampling-factor 4:4:4 -quality 95 "$jpeg"
  profile review
  launch "$release" review
  expect_window '^heading Overview$'
  "$xapp" activate
  "$xapp" resize 1360 860
  if [[ $(read_app) == *"Switch to light theme"* ]]; then
    click_named 'Switch to light theme'
  fi
  expect_window 'Switch to dark theme'
  click_named Catalogue
  click_named 'New article'
  expect_window 'dialog New article'
  type_keys 9 1 0 Tab 3 8 minus 4 2 Tab 1 1 period 2 5 Tab 2 5 Tab End
  choose_review_photo Photograph "$picture"
  click_named Save
  expect_window '^heading Article 910$'
  expect_review_colour 'Article 910' '^1f7edd$'
  click_named 'New colour'
  expect_window 'dialog New colour'
  type_keys c o r a l Tab 0
  choose_review_photo Photograph "$jpeg"
  click_named Save
  expect_window '0\.00 per pair · Colour cost'
  expect_review_colour coral '^d[cd][45][a-c]5[1-3]$'
  magick import -window "$("$xapp" id)" "$probe/catalogue-light.png"

  click_named Catalogue
  expect_review_colour 'Open article 910' '^1f7edd$' button
  click_named 'New article'
  expect_window 'dialog New article'
  type_keys 9 1 0 Tab 4 0 Tab 1 Tab 2
  click_named Save
  expect_window 'That article number already exists'
  discard_review_form
  click_named 'Open article 910'
  selected 'Article 910'
  "$xapp" key Control_L Shift_L l
  "$xapp" resize 480 420
  expect_window '^heading Article 910$'
  expect_window 'button Go to module'
  "$xapp" resize 1360 860
  "$xapp" close
  wait "$app_pid"
  launch "$release" review-reopen
  expect_window '^heading Article 910$'
  "$xapp" activate
  "$xapp" resize 1360 860
  selected 'Article 910'
  expect_window 'Switch to light theme'
  expect_review_colour 'Article 910' '^1f7edd$'
  expect_review_colour coral '^d[cd][45][a-c]5[1-3]$'

  magick import -window "$("$xapp" id)" "$probe/catalogue-dark.png"

  click_named 'Edit colour coral'
  expect_window 'dialog Edit colour'
  click_named 'Remove current photograph'
  click_named Save
  expect_review_colour 'coral · article photo' '^1f7edd$'
  click_named 'Archive colour coral'
  expect_window 'dialog Archive colour coral'
  click_named Archive
  expect_window 'No active colours'
  click_named 'Archive article'
  expect_window 'dialog Archive article'
  click_named Archive
  expect_window 'heading coral'
  click_named Catalogue
  expect_window 'No articles match your filters'
  click_named Status
  type_keys Home Down Return
  click_named 'Search catalogue'
  type_keys c o r a l
  expect_window 'button Open article 910'

  db="$XDG_DATA_HOME/com.goodluckfootwear.erp/database/erp.sqlite3"
  test "$(sqlite3 -readonly "$db" "
    SELECT a.packing_mode, a.pairs_per_carton, m.carton_mode, e.archived, a.photo_id IS NOT NULL
    FROM articles a JOIN materials m ON m.id=a.carton_material_id JOIN master_entities e ON e.id=a.id;
    SELECT production_cost_paisa, archived, photo_id IS NULL FROM article_colours JOIN master_entities USING (id);
    SELECT count(*) FROM master_photos;
    SELECT count(*) FROM audit_log WHERE master_photo_id IS NOT NULL;
    PRAGMA integrity_check;
    PRAGMA foreign_key_check;
  ")" = $'loose|30|loose|1|1\n0|1|1\n2\n3\nok'
  "$xapp" close
  wait "$app_pid"
  printf 'M03e native chooser, PNG and JPEG pixels, restart, zero override, loose carton mapping, duplicate rejection, photo removal and archived-colour search passed.\n'
}
