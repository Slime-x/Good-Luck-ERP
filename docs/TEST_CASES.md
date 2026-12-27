# Acceptance tests — minimum contract

All amounts are NPR, stored exactly as paisa. Use fictional records, isolated databases and deterministic dates. Implement executable tests alongside code; UI/manual checks supplement rather than replace backend tests. Add edge cases when discovered. IDs below are requirements traceability labels, not evidence that tests already exist.

- AC01 Foundation: clean DB migrates; old fixture upgrades without losing data; migration failure rolls back/restores safely. Foreign key violations and duplicate business IDs rejected. Verify no real data in repo.
- AC02 Exact arithmetic: 0.01 NPR precision; reject invalid/overflowing input. Cumulative partial-payment rounding equals full-payment result. Decimal material quantities exact. BS/AD round trips, invalid dates, Nepal midnight validation of future posting, fiscal boundaries, same-date ordering. Verify unique references with rollback/retry and fiscal configuration changes, including reuse of a displayed suffix. Corrections preserve the posted reference.
- AC03 Atomicity: inject failure before commit at each major write path; no partial movements, orphan allocations, revision or ledger rows. After commit data persists; repeat same request cannot duplicate. Audit tracks revisions/voids/reversals. No unchecked raw SQL from UI.
- AC04 Catalogue: unique article number, multiple colours, fixed mode and capacity, optional colour cost/photo. Boxed is the default and takes 20 pairs. Loose takes 30 pairs. Map each article to the carton SKU for its mode and reject invalid mappings. The two modes use separate SKUs. Historical transactions preserve original packing configuration. Archive retains history and blocks new production. Allow explicit sell-through of remaining stock after a warning and reject dispatch beyond the remaining archived stock. Customer PAN text exactly 9 digits incl leading zeros, unique; multiple phones/branches; location autocomplete/create; region update propagates. Customer default price can be saved or overridden once.
- AC05 UI shell/master data: reopen persists records, tabs and theme behave correctly; keyboard autocomplete, save/cancel, validation and unsaved warning. No dead buttons or fictitious totals.
- AC06 Opening stock/dues: opening 100 pairs and opening Rs 20,000 with estimated cost Rs 18,000; stock and due correct, no current production/wages/new sales. Preserve packed/unpacked counts without consuming a carton. Unknown cost remains unknown. Supplier opening payable and fractional material stock included. Repeated import cannot duplicate entries; manual correction produces signed delta and reason.
- AC07 Production: 200 pairs split 180+20, total reconciles, expand third+ line. 210 boxed pairs yield 10 cartons and 10 unpacked, consuming 10 units of the boxed-carton SKU. If the 10 unpacked pairs remain on hand, later production of 10 pairs of that variant uses one more carton. If those 10 ship first, verify the four-posting case below. 95 loose-mode pairs yield 3 cartons and 5 unpacked and use only the loose-carton SKU. Upper production and other colours do not affect that variant's remainder. Edit/void recalculates carton usage and quantity. Reject invalid totals and ensure a failed write leaves all stock intact.
- AC08 Inventory: track sellable/damaged separately. Show actual packed cartons, unpacked pairs and net shortage. Count correction records split and reason. Filter made/sold and link history; archived items remain queryable.
- AC09 Dispatch: start 210 boxed pairs of 557 white as 10 cartons and 10 unpacked, cost 750, price 950. Sell 5 cartons (100 pairs). Expected 5 cartons and 10 unpacked remaining, 95,000 due, 75,000 estimated cost, 20,000 estimated gross profit. Other colours unaffected. Accept loose dispatch, update the production remainder, and show negative stock confirmation before posting. Cancel leaves no changes. Dispatch is atomic across lines and creates a unique reference. Dispatch uses no new cartons.
- AC10 Historical prices: change default cost and selling price after AC09; prior profit remains 20,000. Customer negotiated default 900 applied to future sale; one-off override does not change stored default. Cost override at dispatch persists. Prevent duplicate submit.
- AC11 Receipt/advance: pay 47,500 on AC09 -> 47,500 outstanding and 10,000 realised estimate (approved proportional rule). Two invoices oldest first, manual allocation validated; no invoice overpayment. Pay 60,000 against 40,000 due -> 20,000 advance; future sale applies once, cash collected remains 60,000. Unknown opening cost payment shown separately, no fabricated zero-profit. Ledger running balance reconciles to obligations minus advances.
- AC12 Settlement: for 95,000 face and 75,000 cost, 90,000 cash plus 5,000 waiver gives zero due, 15,000 realised estimated margin and 90,000 actual cash. Recognise waiver on settlement date and applied advance on allocation date. Test rounding, repeat payments, partial discounts, zero and negative margins. A zero-total dispatch with known cost recognises an estimated loss equal to that cost on its business date.
- AC13 Corrections/returns: sellable returns increment sellable stock, default to original price and reverse the corresponding original estimated cost. Damaged returns increment damaged stock and retain original estimated cost pending recovery or write-off. Reject over-return and audit override reasons. Test approved unpaid, part-paid and fully paid returns, advance and separate refund, with unknown costs kept unknown. Test prior-waiver, excessive-credit and recovery cases after their rules are approved. Edit/void/reverse/backdate preserves cash history and historical prices and previews allocation, stock and carton changes. Invalid changes roll back before any effects persist.
- AC14 Wages: shoe and upper daily counts filter correctly; partial/advance payment leaves unpaid quantities unchanged; manually settle selected rows, only those no longer unpaid. Edit paid day warning. No wage rate/amount owed calculation. Packing payment 5,000 deducts exactly once from realised estimate (e.g. 10,000 -> 5,000 estimate less packing); shoe/upper wages not subtracted again. No packing quantity tracked.
- AC15 Backup foundation: snapshot committed database while live writes exist; verify restored totals, integrity_check and foreign_key_check; failed restore preserves active DB. Backup pre-migration and recover using versioned fixture.
- AC16 Suppliers/materials: receive 100 tape rolls, payable increases by recorded total; consume 30 ->70, low threshold 80 warns; a partial supplier payment lowers payable and keeps the rest outstanding. Receive 1.25 kg, consume 0.30 ->0.95. Test total-only and line-price modes with unknown costs for total-only lines. A supplier payment of Rs 2,000 on Rs 1,200 due results in Rs 800 advance. Applying that Rs 800 to a later Rs 1,000 payable leaves Rs 200 payable and unchanged Rs 2,000 actual cash paid. Test approved FIFO and manual allocation and preserve the dated payment source on explicit application. Cartons are deducted through approved production logic, negative materials require confirmation, and low-stock alerts remain independent. Material corrections and opening entries reconcile.
- AC17 Reports: two branches, one customer balance shown exactly once by collection region. Sort/filter location, region, name/due; click customer. Date ranges show brought-forward + closing balance. “To current” starts at the latest move from positive due to zero due or advance, with full history when that has never happened. BS/AD displayed correctly. Dashboard metrics reconcile to ledgers.
- AC18 Printing: inspect actual customer/internal PDF and PNG output; 20+ readable rows per A4 when feasible, repeated headers/page numbers, multi-page no clipping; customer export contains no internal notes, costs or profits, including metadata/hidden fields. No deceptive invoice/tax output.
- AC19 Excel: automatic debounced export after commit; current revision and time, raw tables and reports agree; failure/locked file creates alternate/notification, committed data intact and previous good file retained. Retry catches up, no out-of-order stale overwrite. Formula-like text safe. Exported workbook cannot change DB.
- AC20 Backup/restore UI: external drive absent/full -> clear warning and no loss of local backup; backup includes managed photos/settings and DB; restore staging validates before active replacement. Test recovery after simulated crash and failed migration. Manual snapshot export opens correctly independent of WAL.
- AC21 Viewer: same synthetic XLSX and DB snapshot produce identical totals/filter behavior; incompatible schema, corrupt/oversized file, missing photos handled; mobile layout readable; no editing and no data-upload/network request. Offline claim only after tested offline. Show revision/timestamp; no accidental public data storage.
- AC22 Release: clean Linux install and update retain data; build commands reproducible with locked dependencies; check app permission scope, no private files in Git/artifacts. macOS/Windows real tests and packages if available, otherwise explicitly pending. All old tests rerun.
- AC23 Pilot: owner performs representative production, dispatch, customer payment, settlement, return, supplier and wage workflows with fake data; independently reconcile balances and stock. Verify backup restore on separate copy and print a report. Opening import reconciliation signed off before real use; no live destructive migration or data reset.

For every completed milestone record test ID, test file/command, actual result, and manual evidence or explicit pending reason in STATUS.md. Add regression case for every accounting/inventory bug discovered later.

## M01 shell acceptance

AC05 covers the desktop shell at M01. Test module access from the sidebar, the overview cards and keyboard-driven module search. Verify tab reuse, active-tab selection after closing, shortcuts, visible focus, narrow and wide layouts, and theme and tab restoration after reopen. Empty screens describe each planned module without posting controls or business figures. The record persistence and form cases in AC05 are verified with their corresponding features.

For changes to either Obsidian variant, check normal-size text at 4.5:1 or higher on its surfaces and focus and selection markers at 3:1 or higher against adjacent surfaces. In the native window, use the mouse and shortcut to switch themes and verify that keyboard focus is visible in the picker and on the selected tab. [W3C text contrast](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html) · [W3C non-text contrast](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html)

The [Linux walkthrough](../README.md#manual-m01-checklist) exercises the native window. Exact automated and native results belong in [project status](STATUS.md#m01--desktop-shell).

## M02 executable foundation checks

| Acceptance | Checks and fixtures |
|---|---|
| AC01 | `src-tauri/src/db/tests.rs` applies the shipped migrations, rejects foreign-key violations and unsupported schemas, upgrades the synthetic `src-tauri/tests/fixtures/m02_v1.sql` data, and injects migration and backup failures. |
| AC02 | `src-tauri/tests/m02_values.rs` checks exact quantities, bounds, D03 rounding, every supported date and Nepal midnight. The calendar unit checks cover every month-end and default and custom fiscal transitions across the supported years. The database cases check calendar-driven counters, suffix reuse, duplicate rejection, rollback and corrected date ordering. |
| AC03 | The database cases abort post, edit, void and reversal after a tentative effect, retry the same request concurrently, and exit a child process before commit. The native IPC probe rejects unknown and SQL commands. |
| AC15 | The database cases snapshot a live WAL while a write is uncommitted, verify the restored reference totals, upgrade older images with prior fiscal policies, preserve counters and reject invalid, out-of-range or blocked restores. |
| AC05 regression | Existing M01 tests exercise navigation, keyboard and theme preferences. The native M02 script exercises database startup, error handling and reopen in isolated AppData. |

The [reproducible commands and Linux checklist](DATABASE.md#manual-m02-checklist-on-linux) and [actual results](STATUS.md#m02--database-foundation) track these cases.

## Packing, stock and material case details

These cases extend the existing acceptance IDs. At M00 their inputs and expected results are documentation. Implement executable tests in the listed milestone. Details marked *proposed* follow the [packing plan](ARCHITECTURE.md#packing-and-stock-rules) and require confirmation before implementation of that case.

| Acceptance case | Inputs | Expected result |
|---|---|---|
| AC07/AC09 · Loose dispatch clears carryover (M05 foundation, M06 integrated) | Start at zero finished stock. Produce 210 boxed pairs of one colour, dispatch 10 unpacked, then produce 10 twice. | After each posting, full cartons and unpacked pairs are `(10, 10)`, `(10, 0)`, `(10, 10)`, `(11, 0)`. Boxed-carton SKU usage deltas are `10, 0, 0, 1`. Net finished stock ends at 220 pairs. Other colours, the loose-carton SKU and individual shoe boxes are unaffected. |
| AC06/AC08 · Physical opening and count correction (M04) | Enter 100 sellable boxed-mode pairs as 4 full cartons and 20 unpacked, plus 2 damaged. Count again and record 4 full cartons, 18 unpacked and 2 damaged with a reason. | Opening is 100 sellable, then the correction reduces it by 2. Damaged remains 2, and no cartons are consumed. A pairs-only input needs the physical split before posting. |
| AC07/AC16 · Carton shortage (M05) | Exactly one full carton can be packed from finished production and the matching big-carton SKU is at zero. Cancel the shortage warning, then retry and confirm. | On cancel, neither production nor any stock posts. On confirm, one packed carton posts and the material count becomes −1. A configured low-stock alert stays visible. |
| AC09 · Mixed dispatch and packing mismatch (M06a) | Start with 3 full boxed cartons and 6 unpacked. Ship 1 full carton plus 11 loose pairs. In a separate fixture, request 1 full carton when 30 unpacked pairs and zero cartons are on hand. | First shipment leaves 1 full carton and 15 unpacked pairs. No additional carton is used and no used carton is credited to supplies. In the other fixture, show the packing mismatch and allow the operator to correct the count or change the quantities before posting. |
| AC08/AC09 · Negative stock and replenishment (M06a) | Start with 1 boxed carton and 3 unpacked pairs. Attempt a dispatch of 1 carton and 8 loose. Cancel once, then confirm. Produce 23 pairs and later 2 more. | Cancel changes nothing. Confirm leaves a shortage of 5 pairs and zero physically counted pairs. Production of 23 clears the shortage and leaves 18 unpacked, consuming no carton. The next 2 create one full carton and consume one matching material unit. |
| AC13 · Replay across loose dispatch (M08, proposed) | Void the 10-pair dispatch from the four-posting case and compare the two later production rows. Simulate failure before commit on a separate attempt. | Effective stock becomes 11 cartons and 10 unpacked. The carton debit moves from the second later production row to the first, with 11 units consumed across all effective entries. Preview both deltas and preserve the original audit trail. On failure stock, material, financial and audit effects stay at their prior committed state. |
| AC13 · Physical treatment of returns (M08, proposed) | In isolated cases return a sellable loose pair, an intact full boxed carton documented as packed, and a damaged pair. | Only the matching unpacked, packed or damaged bucket increases. No carton supply movement posts. Test the corresponding approved cost/credit rules separately. |

## M03a database and IPC checkpoint

| Scope | Reproducible evidence |
|---|---|
| AC01 | `ac01_m03_` tests upgrade a populated schema 2, verify its backup, restore it, and inject a failure after the migration rebuild. `ac01_sql_constraints_` probes foreign keys, immutable packing, exact integer sign and master/audit retention. |
| AC03–04 | `src-tauri/tests/m03_master.rs` exercises concurrent retry, stale revisions, both carton mappings, multiple colours and overrides, fixed packing, exact decimal minimums, PAN validation and duplicates, normalized locations, branches and phones, region lookup, customer prices, optional supplier data and archive behavior. |
| AC15 | The photo test decodes managed pixels, checks metadata removal and deduplication, rejects invalid dimensions and format, rolls a blob back on duplicate article failure, and restores photos and audit history from the selected SQLite revision. |
| AC05 regression and native IPC | `scripts/check-m02-native.sh` runs the existing release UI checks and probes the M02 and M03a commands from a development WebView using isolated data. Master-data forms and whole-milestone review are scoped to later M03 stages. |

## M03 workspace checks

| Subtask | AC04–05 verification |
|---|---|
| M03b | In the actual release, create a measurement unit, choose it by keyboard and enter a six-place minimum. Create an article and colour override, discard an unsaved edit, archive a colour and reopen the article tab. The fixture verifies the exact SQLite values. Frontend and M03a tests cover photo byte validation and storage. |
| M03c | Create a customer with a leading-zero PAN and create its location inline. Add a branch that reuses that location, a textual phone and an exact article price. Review edit history, change the shared region and filter the customer list by it. |
| M03d | Open Suppliers through Ctrl+K. Create an optional-field supplier, edit contact and location, inspect history and archive it. Verify native close protection during a draft and reopen the supplier tab. |

Run `bash scripts/check-m02-native.sh` after building release and debug executables, with the Linux prerequisites from the [database checklist](DATABASE.md#manual-m02-checklist-on-linux). It creates synthetic XDG profiles under `/tmp`. M03e owns the comprehensive review and native photo chooser checks.

## M03e review coverage

| Case | Reproduction and evidence |
|---|---|
| AC01 · Upgrade and constraints | `ac01_m03_` upgrades a populated M02 image or aborts the migration late. The review covers IDs, strict field checks, relationships, fixed packing and archive retention. |
| AC02–03 · M02 regression and M03 writes | The full suite rechecks exact arithmetic, calendar and fiscal rules, concurrent retry, stale revisions and rollback after a late audit failure with a staged photo. |
| AC04 · Master data | Rust fixtures cover both carton modes, duplicate articles and PANs, exact material quantities and customer prices, colour overrides, location reuse, branch and phone links, optional supplier information and archives. The native fixture exercises both capacities, invalid and duplicate PAN, duplicate articles, shared regions, zero colour cost, and archived-colour lookup. |
| AC05 · Native UX | Use the full Linux runner for keyboard and mouse input, tabs, themes, resize, validation, draft protection and restart. The M03e photo drill uses the native GTK chooser, checks the pixels on article and colour records, and confirms replacement fallback and preserved history. |
| AC15 · Backup state | The restore cases reject structurally valid snapshots with changed detail rows, an inconsistent audit chain, altered normalized keys or changed photo bytes. They verify that the live copy survives rejection and that good snapshots retain photos and audit. |

Use the [M03 owner checklist](DATABASE.md#manual-m03-acceptance-on-linux) for manual acceptance. The [status record](STATUS.md#m03e--independent-review-and-owner-handover) records actual command results.

## M03 workspace navigation follow-up

AC05 covers ordered visits across modules and record tabs. `src/workspace/tabs.test.ts` and `app.test.tsx` exercise back and forward, duplicate-event suppression, empty history, closed detail restoration, branching, focus, Ctrl+Tab and modal draft protection. `bash scripts/check-m02-native.sh --history-only` uses X11 side-button events and Alt+arrow in the release. The full runner also revisits article, customer and supplier details and verifies draft protection.

## M04a executable foundation checks

| Scope | Evidence |
|---|---|
| AC01, AC15 · Upgrade and recovery | `ac01_ac15_m04_` upgrades a populated schema 3 with an M03 article, photograph, audit and issued reference, and restores the generated schema 3 image. `ac01_m04_` injects a late migration failure and verifies recovery of schema 3. |
| AC03, AC06 · Opening entries and exact stock | `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --test m04_opening_inventory` checks concurrent replay, duplicate lines and batches, atomic rollback, party and stock relationships, nullable cost, physical carton counts, damaged stock isolation, exact materials, stale revision rejection, audited corrections and backdated reconciliation. |
| AC15 · Schema 4 snapshot | The same integration suite posts a count after creating a snapshot and restores the saved stock, reference and request replay. A structurally valid snapshot with a missing line fails verification and preserves the active database. |
| Native IPC and AC05 regression | The full Linux runner exercises M04a opening, count and correction calls and the existing M01–M03 release workflows. M04 operator forms and end-to-end walkthroughs are verified at the corresponding later stages. |

## M04b–M04d workspace checks

| Scope | Evidence |
|---|---|
| M04b · AC05 and AC06 | `src/opening/accounts.test.tsx` checks keyboard selection, opening preview and backdate confirmation, unknown and zero cost, a linked audited correction, supplier payable and request replay after a failed attempt. |
| M04c · AC03 and AC06 | `src/opening/stock.test.tsx` checks both carton modes in one batch, 210 sellable boxed pairs, damaged pairs, material precision and threshold, and duplicate selection before review. |
| M04d · AC03 and AC06 | The stock tests check dated previous balances, signed changes, revision submission, independent minimum warnings and invalid negative actual counts. The Rust cases verify reconciliation of originally posted and effective adjustments. |
| Linux release | `scripts/fixtures/m04-workspace.sh` exercises account and stock workflows with native input and verifies the posted SQLite values in the isolated profile. [Manual acceptance checklist](DATABASE.md#manual-m04-workspace-checklist-on-linux). |

## M04e reconciliation and review checks

| Case | Reproduction and expected outcome |
|---|---|
| AC01, AC04 and AC15 · Published upgrade | Run `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline ac01_ac15_m04_`. A populated schema 3 image backs up and upgrades through the current schema with its master records, PNG, audit and reference intact. Restoring the original image upgrades it in staging. |
| AC03, AC06 and AC15 · Mixed recovery | Run `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --test m04_opening_inventory`. The mixed opening and restore test reconciles one NPR 20,005.01 opening due across two branches and one NPR 500.25 payable. The restored boxed, loose and material balances are 208 sellable and 3 damaged pairs, 90 sellable and 1 damaged pair, and 0.934567 rolls. Both carton supplies remain at 50 and 27. The opening and count references are preserved, and a reference issued after the saved snapshot is skipped after restore. |
| AC15 · Logical integrity | Alter a count baseline or reattribute a customer opening in a synthetic image with valid SQLite structure and foreign keys. The restore rejects either image and preserves the active database. The missing-line and failed migration cases continue to pass. |
| AC02, AC05 and AC06 · Operator review | `src/opening/posting.test.tsx` covers date conversion during calendar switching and native-independent unload protection for previews prepared from defaults. The account tests distinguish customers with the same name by PAN. The stock tests cover the effect of an opening correction on a same-day count. |
| AC05 and AC06 · Linux release | The M04e section of `scripts/fixtures/m04-workspace.sh` rejects an invalid date and duplicate opening, protects a preview prepared from defaults during native close and navigation, verifies the 30-pair mode, corrects the boxed opening, switches themes and reopens the isolated profile. The SQL reconciliation verifies that the count still contains 8 unpacked pairs and that its posted and effective deltas are −2 and −3. |

## M05a executable service checks

| Case | Reproduction and expected outcome |
|---|---|
| AC01 and AC15 · Upgrade and rollback | Run `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline ac01_ac15_m05_`. A populated schema 4 with an opening replacement survives a forced late migration failure. Migration and restore preserve the opening movement history and the committed request receipt. |
| AC07–08 · Production and inventory | Run `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --test m05_production`. The synthetic cases cover both carton capacities and SKUs, multiple articles and colours, duplicate lines, 1,100 entered lines, exact totals, carryover, opening stock, physical counts, upper isolation, corrections and voids with later restatements. The independent carryover case applies an unpacked removal to the stock projection under `ac07_unpacked_pairs_removed_from_stock_cannot_pack_later`. Integrated dispatch remains an M06 acceptance case. |
| AC03 and AC16 · Atomicity and shortages | The same integration suite checks rollback, concurrent request replay, single daily records, stale previews, archive validation and separate carton shortage confirmation. It verifies that a count can record a physical quantity after a confirmed deficit and that a backdate cannot introduce an unconfirmed downstream shortage. |
| AC05 and AC15 · Native IPC and release reopening | Run the full [Linux native suite](DATABASE.md#manual-m02-checklist-on-linux). `m05a-ipc.js` checks the three typed production calls in WebKitGTK. The release reopens the isolated fixture and shows shoe production movements and the negative carton balance in the existing inventory and material views. |

## M05b shoe workspace checks

- `npm test -- src/production/ledger.test.tsx` checks autocomplete, exact manual-total reconciliation, separate carton and backdate confirmations, expanded lines and custom inclusive date filters.
- `bash scripts/check-m02-native.sh --m05b-only` seeds the isolated M05a IPC fixture and uses the Linux release to post shoe production, protect the draft during mouse-side navigation, confirm a shortage, edit the entry, inspect its audit, and filter totals by BS dates. The fixture checks the original and edited totals and the shortage approval directly in SQLite.

## M05c and M05d workspace checks

- `bash scripts/check-m02-native.sh --m05c-only` posts and corrects a multiline upper record, switches back to Shoes and independently checks the ledger totals and unchanged inventory movement count in SQLite.
- `npm test -- src/inventory/catalogue.test.tsx` checks that the catalogue displays physical packed cartons, opens an article stock tab from the workspace and limits detail production totals to the selected article. `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline ac08_finished_catalogue_balances` checks catalogue projection equality through a production void.
- `bash scripts/check-m02-native.sh --m05d-only` opens the production fixture through Inventory and confirms that stock, production totals and carton scarcity refresh in existing tabs after a correction and void. The full Linux runner also exercises the M04 opening and physical count interactions through article detail tabs.

## M05e independent reconciliation and release checks

Run `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --test m05_production ac07_ac08_ac16_independent_m05_reconciliation` for the independent synthetic fixture. The test compares public inventory balances with hand-calculated quantities and reads the posted carton movements directly from the temporary SQLite file.

| Scenario | Expected result |
|---|---|
| Opening | 25 boxed cartons and 17 loose cartons in material stock. The red variant starts with 2 packed cartons, 5 unpacked pairs and 3 damaged pairs. Opening consumes zero cartons. |
| 200 boxed pairs in two lines and 300 loose pairs | White has 10 packed cartons and loose cream has 10 packed cartons. The matching SKUs each supply 10 units. Material balances are 15 boxed and 7 loose cartons. The boxed minimum of 16 triggers a low-stock indicator while posting requires no shortage confirmation. |
| 210 boxed blue pairs, 7 white pairs and 5 loose cream pairs | Blue has 10 packed cartons and 10 unpacked pairs. White carries 7 unpacked pairs and cream carries 5. The material balances are 5 boxed and 7 loose cartons. An exact replay of the request adds no effects. |
| 10 more blue pairs and 15 red pairs | Blue reaches 11 packed cartons. Red's 5 eligible opening pairs combine with 15 new pairs and form one more carton. Both deductions leave 3 boxed and 7 loose cartons. Upper production of 500 pairs leaves those balances and the 747-pair shoe total intact. |
| Edit the 210-pair blue line to 209 | The later blue line leaves 19 unpacked pairs. The later boxed deduction changes from 2 cartons to 1, and boxed supply rises to 4. Moving the edit onto another occupied shoe production date fails atomically. |
| Void the edited day | Blue retains the later 10 pairs unpacked, and the shoe ledger totals 525 pairs. Boxed supply returns to 14. The original, edited and void revisions remain accessible. |
| Post 300 red pairs with 14 cartons available | Cancellation leaves all balances and the revision intact. Confirmation uses 15 cartons and leaves a deficit of 1. A later count separates 361 sellable pairs from 4 damaged pairs while the 825-pair production total stays intact. |
| Restart and restore | Restart retains 825 shoe pairs. Restoring the saved image recovers 747 shoe and 500 upper pairs, the earlier stock, the masters and opening history, and the original request receipt. New references skip numbers issued after the selected snapshot. |

`src/production/ledger.test.tsx` checks that the review presents the submitted article, colour and quantities even for upper production. `src/production/period.test.tsx` verifies that switching calendars converts pending custom dates without changing the applied filter. An invalid date leaves the typed input available for correction.

Run `bash scripts/check-m02-native.sh --m05e` after building release and debug executables. The runner performs the full release regression and IPC suite and then opens separate synthetic profiles for the shoe and upper workflows. The shoe check exercises three-line keyboard entry, expansion, cancelling and confirming a shortage, an audited correction, BS filtering and reopen. The inventory check verifies the managed article photo and refresh after editing and voiding. `python3 scripts/check-doc-links.py` checks the handbook's local links and anchors.

## M06a dispatch service and IPC checks

| Scope | Reproduction and acceptance |
|---|---|
| AC01, AC15 · Upgrade and recovery | Run `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline ac01_ac15_m06_upgrades_and_restores_populated_m05_database`. The fixture opens a populated schema 5 database, injects a migration failure, upgrades to the current schema and restores the verified schema 5 snapshot through staging. The original stock and production receipt match after upgrade and restore. |
| AC03–04, AC06, AC09–10, AC12 · Dispatch and accounting | Run `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --test m06_dispatch`. Cases cover price and cost precedence, zero and negative margins, financial snapshots, multiple lines and variants, both packing modes, shared dues across branches, delivery validation, archived sell-through, date safeguards, stale input, duplicate requests and late transaction rollback. A 100-pair dispatch at Rs. 950 with Rs. 750 estimated unit cost leaves 100 pairs and moves the shared due from Rs. 50,000 to Rs. 145,000. The sale has Rs. 95,000 revenue, Rs. 75,000 estimated cost and Rs. 20,000 estimated gross margin. The fixture restores snapshots from before and after the dispatch and verifies the original receipt and exact account and stock state. |
| AC07–09 · Physical stock | The same suite posts the full 210 → dispatch 10 unpacked → produce 10 → produce 10 sequence. Expected carton usage is 10, 0, 0, 1, with 11 full cartons and zero unpacked pairs at the end. It verifies mixed dispatch, packing mismatch, exclusion of damaged pairs, shortage rejection and confirmation, count reconciliation, replenishment and rejection of earlier changes that would alter a dispatch. |
| Linux native regressions and IPC | Build release with `npm run tauri -- build --no-bundle` and debug with `cargo build --manifest-path src-tauri/Cargo.toml --locked --offline`. Run `bash scripts/check-m02-native.sh --m06a` with `GLF_M02_XVFB` set to an alternate Xvfb executable when needed. The runner uses isolated XDG profiles. It exercises M01–M05 release workflows and the M06a preview, failed shortage write, successful posting, request replay, dispatch detail, carton sequence and snapshot through Tauri IPC. SQLite checks the one dispatch movement, opening and dispatch obligation after posting. |

## M06b–M06d dispatch workspace checks

| Stage | Reproduction and acceptance |
|---|---|
| M06b · AC03, AC05, AC09–10 | Run `bash scripts/check-m02-native.sh --m06b-only` after building release and debug. The fixture selects a customer and delivery branch, checks stock and prices, protects a shortage draft on mouse-side navigation, then reviews and posts two lines with a one-off price. The original stock and obligations survive the unconfirmed preview. The committed dispatch has 21 pairs and Rs. 19,800 revenue. |
| M06c · AC05, AC09–10 | Run `bash scripts/check-m02-native.sh --m06c-only`. The fixture searches by reference, opens the read-only detail showing price and cost snapshots, follows mouse-side history and restores the selected record after reopening. Frontend tests cover exact revenue sort, search and custom BS bounds. The Rust fixture verifies the negotiated default, the one-off override and persisted totals after master prices change. |
| M06d · AC06–10 | Run `bash scripts/check-m02-native.sh --m06d-only`. The fixture keeps customer and article tabs open while posting, then checks the updated Rs. 79,300 shared outstanding and 199 sellable pairs with 9 cartons and 19 unpacked pairs. It opens the posted dispatch from the customer, reopens the app, and rechecks stock, outstanding and theme. The Rust fixture verifies the account history response omits internal estimates and article totals count only that article's posted lines. |

## M06e reconciliation and release checks

Run `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --test m06_dispatch`. The three independent 100-pair sales start from 200 boxed sellable pairs and Rs. 50,000 opening due. Each leaves 100 sellable pairs, preserves the separate damaged stock, records Rs. 75,000 estimated cost, zero actual cash collected, and zero new big-carton consumption.

| Pricing case | Revenue (NPR) | Estimated gross margin (NPR) | Resulting outstanding (NPR) |
|---|---:|---:|---:|
| Catalogue default at Rs. 950 per pair | 95,000 | 20,000 | 145,000 |
| Customer default at Rs. 900 per pair | 90,000 | 15,000 | 140,000 |
| One-time override at Rs. 700 per pair | 70,000 | −5,000 | 120,000 |

The fixture changes the catalogue price and cost, archives and replaces the negotiated price where applicable, and restores a snapshot after restart. The original financial snapshots and account reconcile. Separate cases reject snapshots with changed price provenance, a wrong stock deduction, or a missing obligation, even when SQLite integrity and foreign-key checks pass. The missing-carton case confirms that selling 2 cartons plus 1 pair against 1 carton plus 3 pairs keeps 2 unpacked pairs and records a 20-pair physical shortage. The established D02 scenario still uses 10, 0, 0 and 1 big cartons.

Run `bash scripts/check-m02-native.sh --m06e` after building both executables. It runs the full Linux regression suite and M06 IPC fixture, then exercises dispatch entry, history and integration in an isolated release profile. The review also checks the negotiated price, rejection of an empty quantity, and explicit confirmation of a 6-pair shortage in a 480 × 420 dark-mode window. Use `--m06e-only` for the focused dispatch review.

## M07a customer accounting service and IPC checks

| Scope | Reproduction and acceptance |
|---|---|
| AC02–03, AC06, AC11–12 | Run `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --test m07_accounting`. Fixed paisa expectations cover FIFO by date and sequence, branch sharing, manual targeting, partial payments, settlements, full waivers, unknown cost, negative margin and zero-value dispatches. Split payments round to the same two paisa as a single payment. |
| AC11–12 · Cash and margin | A Rs. 47,500 receipt against Rs. 95,000 face and Rs. 75,000 cost leaves Rs. 47,500 debt and Rs. 10,000 realised estimate. Two such receipts finish at Rs. 20,000. A separate Rs. 90,000 settlement with a Rs. 5,000 waiver ends at Rs. 15,000 realised estimate. An advance test starts with Rs. 60,000 actual cash and Rs. 40,000 debt allocation. It verifies multiple source receipts, an explicit hold and partial override, exact allocation dates and zero additional cash when applying credit. |
| AC01, AC03, AC15 | Run `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline ac01_ac15_m07_upgrades_populated_m06_and_replays_legacy_dispatch`. The fixture verifies late DDL failure, migration of populated schema 6, dispatch request replay and actual restoration of the earlier backup with payment counters retained. The accounting suite additionally covers late posting failure, stale preview, duplicate request, restore, restart, altered snapshot data and blocked historical changes. |
| Native Linux | Build development with `cargo build --manifest-path src-tauri/Cargo.toml --locked --offline` and release with `npm run tauri -- build --no-bundle`. Run `bash scripts/check-m02-native.sh --m07a` for native regressions and accounting IPC. Run `--m07a-only` for focused IPC and a release restart of the seeded profile. The isolated fixture reconciles Rs. 125,000 sales, Rs. 110,000 cash, Rs. 5,000 waiver, Rs. 10,000 outstanding and Rs. 19,000 estimated realised gross margin. |

## M07b–M07d workspace and ledger checks

After building debug and release as above, run `bash scripts/check-m02-native.sh --m07b-only`, `--m07c-only` and `--m07d-only` with `GLF_M02_XVFB` configured if needed.

- M07b covers native FIFO and manual entry, draft protection, advancing excess cash, search and an immutable payment detail.
- M07c covers explicit waiver confirmation, distinct cash and waiver amounts and a loss recognised on the settlement date.
- M07d opens the existing customer account, posts a settlement, records an advance and applies it to a dispatch. Verify lifetime and custom-period figures, brought-forward advance, the customer dispatch and payment views, original transaction links and restart.
- `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --test m07_accounting` also verifies filtered balances, same-day ordering, unknown opening cost, a zero-value dispatch and the original receipt link for an applied advance. `npm test -- --testTimeout=20000` exercises the shared BS/AD week, month, year and custom periods and the payment confirmation forms.

## M07e independent reconciliation and release checks

Build the release and debug executables as above. Run `bash scripts/check-m02-native.sh --m07e-oracle` to post fixtures through native IPC and compare the live database and its snapshot using `scripts/check-m07-reconciliation.py`. The oracle uses Python fractions, rebuilds the sequence from raw business dates and immutable sequences, and checks every stored allocation and margin delta. Its results do not depend on the application's margin or balance routines.

| Fixture | Expected accounting in NPR unless marked as paisa |
|---|---|
| A · Partial and full payment | Rs. 95,000 face and Rs. 75,000 estimated cost. The first Rs. 47,500 allocation leaves Rs. 47,500 due and Rs. 10,000 realised. The second leaves zero due and Rs. 20,000 realised. |
| B · Settlement | Rs. 90,000 actual cash plus a Rs. 5,000 waiver clears Rs. 95,000 face. Final estimated realised margin is Rs. 15,000. |
| C · Advance | Rs. 60,000 collected clears Rs. 40,000 and leaves Rs. 20,000 advance. Applying it to the next Rs. 30,000 dispatch with Rs. 24,000 cost leaves Rs. 10,000 due and realises Rs. 4,000 on that dispatch. The date filter shows no additional cash and Rs. 4,000 realised on the application date. |
| D · Allocation order | Rs. 350 FIFO clears the older Rs. 250 opening and allocates Rs. 100 to the first same-day dispatch. Rs. 200 manual goes to the second branch's dispatch. Total actual cash and allocated cash are Rs. 550, due is Rs. 600, and realised margin is Rs. 235. |
| E · Unknown cost | Rs. 300 and Rs. 500 clear the Rs. 800 opening. The full Rs. 800 is allocated against unknown cost. Each affected margin is unknown. |
| F · Rounding | Five paisa face and two paisa cost produces three paisa margin with either split or single payment. Paying one paisa on a two-paisa sale with three paisa cost realises a one-paisa loss. |

Run `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline` for the real migration, concurrent request replay, immutable storage, rollback and staged restore cases. The M07e regressions include a zero opening with historical cost, a plausible cash change in a backup, and manual allocation redirected between equivalent obligations. The frontend regression confirms that a date change cannot silently remove an entered allocation.

Run `bash scripts/check-m02-native.sh --m07e` for M01–M06 desktop and native IPC regressions, the independent oracle, and payment, settlement and ledger flows on the Linux release. The M07 portion verifies both Obsidian themes, draft protection with mouse side buttons, settlement confirmation, advance override and automatic application, filtered amounts, original receipt and dispatch detail tabs, restart and SQLite integrity. Use `GLF_M02_WINDOW_ATTEMPTS=150` on slower Xvfb sessions to give accessibility checks more time.

## M08a service checkpoint checks

| Acceptance | Fixture and expected result |
|---|---|
| AC04, AC09–10, AC13 · linked return quote | In `src-tauri/tests/m07_accounting.rs`, quote a 20-pair sellable intake from a 100-pair dispatch line at Rs. 950 selling price and Rs. 750 cost per pair. Expect a requested credit of Rs. 19,000 and Rs. 15,000 cost to reverse. Quote 20 unpacked pairs or one intact carton and preserve their distinct physical classification. A second line exercises a negotiated Rs. 1.01 credit, exact Rs. 600.01 per-pair cost and a damaged pair. Reject excess quantity, duplicate positions, missing override reason, wrong customer and a date before dispatch. The quote succeeds for an archived colour and leaves the data revision and outstanding balance unchanged. |
| AC07–09, AC13, AC16 · physical dispatch replay | The four-posting case in `src-tauri/tests/m06_dispatch.rs` ends at 11 cartons and no loose pairs. Preview removing the 10-pair dispatch. The first later production now uses one carton and the next uses zero. The resulting projection contains 11 cartons and 10 loose pairs with the same material balance. A second fixture rejects the hypothetical change when a later dispatch would open a different number of cartons. Both previews preserve the committed history. |
| AC03, AC11–13 · receipt correction | Correct a method and then clear a note after subsequent customer activity. Check the original event ID, reference, business date, manual allocation and account totals. Reject an unconfirmed or stale edit. Repeating the same request returns its original revision. An injected late failure rolls back the request, audit and edit. |
| AC01, AC15 · migration and restore | Restore actual snapshots before and after an edit. Reject a structurally valid image with altered corrected metadata. Upgrade and restore a populated schema 8 image with a sealed manually allocated receipt and compare its original audit snapshot byte for byte. |
| AC13 · return and refund postings | The Rs. 95,000 sale fixture returns 20 sellable pairs for Rs. 19,000 and reverses Rs. 15,000 of estimated cost. The unpaid case leaves Rs. 76,000 due. The paid case leaves Rs. 19,000 of advance and Rs. 16,000 realised margin. A separate refund consumes the advance and leaves Rs. 76,000 net cash. A damaged full return retains its original estimate and sends released cash to the eligible older invoice. Legacy intake keeps unknown cost and receives no refundable advance. A zero-value dispatch restores eligible cost with zero credit. |
| AC02–03, AC13 · repeat and exceptional cases | Split returns totalling 20 pairs on a Rs. 1.01 price and Rs. 0.37 cost preserve exact credit and cost. A later dispatch consumes the older released advance before a refund may draw the remaining source. Excess quantity, excess cash refunds, waived dispatches and repeat submissions keep committed history consistent. A forced late return failure rolls back its reference, stock, cash and advance effects. |
| AC03, AC07–09, AC13, AC16 · audited correction | Void the 10-pair dispatch in the D02 fixture and verify the physical and carton changes in a restored snapshot. A separate reversal issues a linked reference and rolls back on a late failure. Voiding an independent latest return restores its quantity eligibility, original realised margin and cash allocation. |
| AC11–13, AC15 · financial receipt replay | Correct an earlier Rs. 60 receipt to Rs. 70. Later manual allocations require an eligible replacement and explicit confirmation. The original Rs. 60 and its immutable allocation remain readable, the effective account shows Rs. 110 of receipts and Rs. 40 due, and no refund occurs. An advance financed by corrected cash is recalculated on a later dispatch and can be released on a subsequent return and refunded from the appropriate source. |

Run `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline` for the suite. Build the Linux release and development executables, then run `bash scripts/check-m02-native.sh --m08a-ipc`. The native fixture uses isolated synthetic M07 activity to test linked return quotes, physical dispatch replay, metadata and cash corrections, a damaged return and actual refund, with confirmation, stale revisions, replay, snapshot and Linux release restart. Full historical corrections across linked stock and financial dependencies remain open in [CORR-01](CORR-01.md). [Current handover](STATUS.md#m08a--returns-and-correction-service-foundation).

## M08b–M08d workspace checks

| Scope | Reproduction and expected results |
|---|---|
| M08b · AC04, AC09–10, AC13 | Run the native runner with `--m08b`. Post one linked damaged pair for NPR 30,000, then record one legacy unpacked pair with unknown cost and zero credit. Find the original and return references, test draft protection, and reopen the return tab after restart. The fixture expects zero cash refunds at this point. |
| M08c · AC03, AC11–13 | Run `--m08c`. Void the independent legacy return and inspect its reason. Confirm a separate NPR 20,000 cash refund, keep the NPR 110,000 recorded receipt total and reopen the refund after restart. Reverse an unallocated dispatch under a new reference. The existing Rust tests exercise the explicit manual allocation replacement and replay checks. |
| M08d · AC07–08, AC11–13 | Run `--m08d`. Open article stock and the combined customer ledger before posting, revisit them after posting and confirm the return credit, distinct cash refund, damaged intake, voided status and original references. Verify the final ledger after restart. The Rust tests check the return and refund ledger values, retained damaged cost, unknown-cost quantities, effective receipt history, reversed dispatch, and zero duplicate effect from audit rows. |

Run `bash scripts/check-m02-native.sh --m08d` from the repository root after building both Linux executables. The runner uses synthetic isolated profiles. [Verification results](STATUS.md#m08bm08d--authorized-sequence).

## M08e independent financial and inventory checks

The expected amounts below are calculated from the synthetic quantities, unit prices, unit costs and receipt amounts. Tests read the committed projections or individual persisted records after posting and compare them with these expectations. Run the focused Rust fixtures with `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --test m06_dispatch --test m07_accounting`.

| Protocol fixture | Independently reconciled results |
|---|---|
| A · Unpaid sellable | 100 × NPR 950 gives NPR 95,000 in sales. Twenty unpacked pairs credit NPR 19,000 and reverse 20 × NPR 750 in cost. The original NPR 75,000 cost falls to NPR 60,000. Due and net sales are NPR 76,000, estimated gross margin is NPR 16,000, and cash is zero. Stock moves from 35 cartons and 40 unpacked pairs after dispatch to 35 cartons and 60 unpacked pairs. |
| B · Paid sellable and actual refund | The same return changes realised estimated margin by −NPR 4,000 on the return date. Due is zero and NPR 19,000 of the original NPR 95,000 cash becomes refundable advance. The later confirmed refund uses exactly this advance, leaving NPR 76,000 cash retained and NPR 16,000 realised margin. The refund creates no further credit, margin or stock movement. The forced late refund failure preserves the request and fiscal number for a safe retry. |
| C · Paid damaged | Twenty damaged pairs credit NPR 19,000, leave 740 sellable pairs and raise damaged stock by 20. The full NPR 75,000 cost stays in the sale, including NPR 15,000 attributable to the damaged items. NPR 76,000 net sales less that cost gives NPR 1,000 gross and realised margin after full settlement. The return reduces realised margin by NPR 19,000 and creates NPR 19,000 of refundable advance without recording cash out. |
| D · Split versus single intake | A 100-pair sale at 101 paisa per pair and 37 paisa cost has 10,100 paisa face and 3,700 paisa cost. The 9,000-paisa receipt recognises 5,703 paisa of margin from the exact ratio 9,000 × 6,400 / 10,100. Returning 7 unpacked and 13 damaged pairs in either one or two events credits 2,020 paisa and reverses 259. Revised face and cost are 8,080 and 3,441 paisa. The same 920-paisa advance, −1,064-paisa return-date margin adjustment and 4,639-paisa realised margin follow. After 20 pairs are returned, 80 remain eligible. |
| E · Historical stock replay | For D02, 210 − 10 + 10 + 10 gives 220 sellable pairs and 11 cartons. Void the unallocated 10-pair dispatch. The replay gives 230 sellable pairs, 11 cartons and 10 unpacked pairs. One carton debit moves from the second later production event to the first. Carton supplies remain at 19 of the initial 30. The NPR 9,500 due is removed and realised margin remains zero. A separate backdated return leaves an existing 5-pair shortage and all 20 returned unpacked pairs at intake. Later production of 5 clears the shortage and packs the 20 loose pairs, recording the single carton debit at production. With zero carton supply, the same posting requires explicit shortage approval and its −1 carton balance survives restore. |
| F · Receipt and manual reallocation | Three NPR 50 obligations cost NPR 30, NPR 25 and NPR 20. Correct FIFO cash from NPR 60 to NPR 70. A later NPR 40 manual receipt previously assigned wholly to the second obligation must be split NPR 30 to the second and NPR 10 to the third. That leaves NPR 40 due, NPR 110 actual cash and zero refunds or advance. The realised margins are NPR 20, NPR 25 and NPR 6, for NPR 51 total. In the advance fixture, the dispatch cash application changes from NPR 10 to NPR 20 and the displayed margin from NPR 3.33 to NPR 6.67. The original application remains readable. |
| G · Approved exceptions and guards | The older NPR 8,000 invoice receives NPR 6,000 released cash, leaving NPR 2,000 due after the paid amount on the returned sale is released. A reasoned NPR 1,000 legacy credit leaves NPR 1,000 due and no new cash or refundable advance. Its 20 pairs retain unknown cost. Existing focused cases check price overrides against immutable originals, zero-value dispatches, confirmed shortages, rejected over-returns and over-refunds, and blocked unsafe dates and waived-obligation returns. Damaged recovery and write-off remain deferred. |

The legitimate schema 8 upgrade, receipt corrections, stock correction, refund and return histories survive actual restore. Integrity fixtures also use copies of synthetic backups with a changed return classification, refund source or replay margin. Restore rejects these copies even when SQLite integrity and foreign-key checks pass. The current account survives each rejection. The active histories retain their enforced immutable records and the original M07 receipt audit baseline.

Run `bash scripts/check-m02-native.sh --m08e-receipt` with the usual Linux runner environment. The fixture reuses the M07 IPC seed, corrects the first cash receipt from NPR 47,500 to NPR 50,000, and changes a later settlement's waiver from NPR 5,000 to NPR 2,500 with separate approval. The original NPR 110,000 in receipts and their audit bytes stay readable. Effective receipts become NPR 112,500, due stays NPR 10,000, realised margin becomes NPR 21,500 and no cash refund occurs. The fixture checks rejection without a replacement and without its confirmation, then restarts the release. It then corrects another receipt from NPR 20,000 to NPR 19,000 and checks both advance amounts and their NPR 4,000 and NPR 3,800 margins on the linked dispatch. Use `--m08d` for the linked and legacy return, refund, reversal, void and cross-module checks, and `--m07e` for the earlier desktop regression.

## CORR-01 open acceptance cases

Each item remains **open** pending owner-operated acceptance and explicit sign-off. The expected outcomes below define the release acceptance cases under AC13 and related cases. References to M08 or M13 behavior describe the baseline before M14. [Release-blocking register](CORR-01.md)

The M14a acceptance matrix adds independently checkable mixed fixtures, M10 supplier and material replay, calendar and release checks. M14e records the technical results and remaining release gates. [M14 acceptance matrix](M14A_AUDIT.md#acceptance-matrix) · [Independent verification](M14E_VERIFICATION.md)

### CORR-01.1 · In-place dispatch correction

**Open · AC02–03, AC07–10, AC13, AC15.** Edit a posted multi-line dispatch under the same UUID and fiscal reference. Exercise quantities, a price or cost correction and a moved business date against later production. Compare the immutable originals with the revised lines, physically counted stock, receivables, margin and carton material balances. Reopen both versions through the existing detail and restore a snapshot. Replay the request and inject a late failure. At M13, in-place editing was unavailable and the eligible void and reversal paths had their own passing tests.

### CORR-01.2 · Dependent payment allocations

**Open · AC03, AC09, AC11–13, AC15.** Correct a dispatch whose due was partially cleared by FIFO, a specific manual allocation and a waiver, then replay a later advance application. Compare each affected receipt and allocation with an independent expected sequence. Preserve the original actual receipts and their audit snapshots. Reject an unapproved manual move and an unfunded explicit advance; require explicit confirmation before applying an eligible manual replacement. At M13, `ac13_paid_return_cash_refund_and_excess_claim_reconcile` checked the paid-dispatch refusal and unchanged revision.

### CORR-01.3 · Subsequent returns and refunds

**Open · AC03, AC08–09, AC11–13, AC15.** Correct an original dispatch or receipt with two partial returns, subsequent advance use and a real cash refund. Compare original and revised quantity eligibility, financial credit, cost recovery, source funding, any remainder, actual outflow and realised margin. Test a proposed change that exceeds eligible funding, an unsupported refund correction and a late transactional failure. At M13, `ac13_paid_return_cash_refund_and_excess_claim_reconcile` checked that a receipt amount change and return void are both refused after refund, in preview and at the write boundary.

### CORR-01.4 · Dependent opening-balance corrections

**Open · AC03, AC06, AC11–13, AC15, AC23.** Correct a known-cost opening with a FIFO receipt, later waiver and linked return credit. Repeat with unknown historical cost and a manual allocation covering both an opening and dispatch. Check the original opening audit, remapped funding, exact balances and cost certainty, restart, and staged restore. At M13, `ac02_dates_guard_unsafe_changes_and_references_survive_actual_restore` checked the opening correction refusal after receipt posting.

### CORR-01.5 · Joint inventory and financial replay

**Open · AC02–03, AC06–13, AC15–16, AC22–23.** Correct a dated posting before later production that packs a remainder, downstream dispatch, receipt and return. Verify the business-date and immutable-sequence order, original references, corrected stock splits, carton debits, shortage consent, exact rounding, running due and advance, and unchanged historical cash receipts. Repeat with equal-date postings, a moved receipt date, an invalidated later deduction, stale confirmation, forced rollback, migration and actual restore. At M13, `ac02_ac03_invalid_backdated_and_stale_requests_leave_no_effects` checked backdated dispatch refusal with no revision increase, and `ac13_dispatch_void_stock_preview_rejects_changed_later_dispatch_deduction` checked the incompatible downstream deduction guard.

## M09a service checks for AC14

- Post 200 and 300 shoe pairs, plus 400 upper pairs. Record a shoe partial payment of NPR 20,000.01 and an upper advance of NPR 1,100.02. Verify both remain unsettled. Explicitly settle the 500 shoe pairs, then post 250 more shoe pairs within the selected production dates. Verify 750 total, 500 settled, 250 unpaid and one unpaid day. Reject duplicate rows and cross-department coverage. Opening and damaged inventory contribute zero pairs.
- Confirm a range, then insert a backdated record within it. Edit one settled production record and void another. Verify both previews identify the original coverage, both writes require acknowledgment, and current production uses only effective quantities. Preserve the original coverage and cash. Confirming coverage changes does not bypass a dependent dispatch refusal under CORR-01.
- A 100-pair dispatch with NPR 950 selling price and NPR 750 estimated cost gives NPR 20,000 sales-based margin. After NPR 500 is allocated to unknown opening cost, NPR 47,500 on the sale realises NPR 10,000 known estimated margin. Deduct July packing payments of NPR 5,100.02 to get NPR 4,899.98 known, with NPR 500 still flagged for unknown cost. Shoe and upper cash figures remain separate. An August packing payment marked as covering July affects August only. Corrections and erroneous-payment voids change the effective cash exactly once.
- Verify one fiscal reference for concurrent request replay, stale and conflicting request rejection, rollback on a forced late coverage insertion failure, and restored wage and coverage history. Fail migration 0011 after DDL to verify the prior schema and backup remain usable. Reject a wage snapshot with a substituted amount even when its SQLite schema and foreign keys remain valid.
- Run the isolated Linux `scripts/check-m02-native.sh --m09a` scenario to check actual IPC, the settled warning and acknowledgment, cancel and discard, and on-disk reconciliation.

## M09b through M09d workspace checks for AC14

- Record a department payment and confirm it separately from coverage. Select production records, review the affected dates and pairs, and confirm coverage. Check payment detail links, current paid and unpaid filters, and effective cash with the original payment date and type.
- Record and correct a Packing payment with a covered period earlier than its payment date. Verify that the effective payment and the covered dates are independently visible and that payment detail retains the original action and amount.
- Open a production record's settlement from the ledger. Check historical coverage after a production edit and the unpaid total for current production. Open Overview to verify the Rust period amounts, the separate packing deduction and incomplete historical estimates. Repeat the reads after restart.
- Run `scripts/check-m02-native.sh --m09b`, `--m09c` and `--m09d` with an isolated Linux display. The automated fixtures compare exact payment and coverage values as well as the relevant cash and production business dates.

## M09e independent reconciliation

The isolated Linux fixture seeds production, opening stock, one sale and one receipt through typed IPC. The operator actions run against the release. The SQL oracle in `scripts/check-m09-reconciliation.py` reads the live image and the verified snapshot in read-only mode. Literal inputs and integer or rational arithmetic determine the expectations. The reopened IPC reads and Overview are checked against the same expected numbers.

| Protocol case | Independent expectation |
|---|---|
| A · Shoe cash and coverage | 200 + 300 + 250 = 750 pairs. The NPR 20,000 partial payment leaves all 750 pairs unpaid across three dates and changes neither inventory nor margin. Reviewing and confirming 200 + 300 covers 500 pairs and leaves 250 across one unpaid day, with the same cash outflow. |
| B · Upper isolation | 400 pairs remain unpaid after the NPR 30,000 advance until explicitly covered. The upper entries add zero finished pairs and use zero cartons. The only shoe cash is the NPR 20,000 partial and the separately posted NPR 40,000 payment. Each settlement cites its department's payment. |
| C · Estimated margins | 750 × NPR 950 = NPR 712,500 sales. 750 × NPR 750 = NPR 562,500 estimated cost. The sales-based estimate is NPR 150,000. NPR 475,000 is two thirds of face, so the realised estimate is NPR 100,000. Packing payments of NPR 10,000.01 and NPR 4,999.99 total NPR 15,000. The adjusted estimate is NPR 85,000. Shoe and upper cash of NPR 60,000 and NPR 30,000 appear separately. The original dispatch snapshots and both unadjusted estimates remain as posted. |
| D · Payment dates | An additional NPR 700.03 paid on 1 August cites a July covered period. July stays at NPR 85,000 adjusted and August is negative NPR 700.03. The domain correction fixture moves a July payment to August and reverses an erroneous August payment. Only effective versions contribute to the resulting period totals. |
| E · Correction and retained coverage | Editing the previously covered 200-pair shoe day to 220 gives 770 current pairs. The original 500 covered pairs remain in the audit and only 300 apply to current revisions. The resulting 220 + 250 = 470 unpaid pairs span two dates. The planned void of the 400-pair upper record is canceled. Cash and payment references survive. The dependent dispatch refusal remains under CORR-01. |

Opening stock contributes 100 sellable and seven damaged pairs to inventory. The original 750 shoe pairs consume 37 cartons and the dispatch removes 750 sellable pairs. The accepted correction adds 20 sellable pairs and one carton of usage, leaving 120 sellable and seven damaged pairs. Wage and settlement events have zero stock movements. Separate Rust fixtures cover archived products, return and damaged-stock exclusion, date-corrected payments, unknown historical return costs, stale reviews, replay, rollback, migration and actual restore.

Run `bash scripts/check-m02-native.sh --m09e` using Xvfb. It checks review and confirmation, multiple selections, browser-style mouse history, paid and unpaid views, both themes, draft cancellation, financial date filters, warnings and restart. Re-run the SQL check on either retained synthetic image with `python3 scripts/check-m09-reconciliation.py PATH final`. The `partial` stage is checked during the test before coverage.


## M10a foundation checks

| Scope | Synthetic evidence |
|---|---|
| AC06, AC16 · Supplier projection | Open NPR 50,000, buy NPR 30,000, pay NPR 25,000 and then NPR 70,000. Verify NPR 55,000 remains after the first payment and the second leaves NPR 15,000 advance and NPR 95,000 actual cash. A new NPR 20,000 purchase records its full face. Explicitly apply NPR 15,000 and verify NPR 5,000 due and unchanged cash. Exercise a same-date application edit and void with original versions retained. |
| AC02, AC03, AC07, AC16 · Material projection | Verify six-place quantities, per-line paisa rounding and SQL NULL prices for total-only lines. Exercise positive low stock, declined and confirmed shortages, later stock correction and the stock revision guard. Use boxed production to consume its own cartons and verify the loose SKU separately. |
| AC03, AC13 · Safe refusal | Reject cross-supplier, future and over- or under-allocated manual payments, stale reviews, changed duplicate requests, changes to allocated purchases and opening dues, and a stock correction that would worsen downstream shortages. Concurrent exact retries post once. Inject a failure at allocation insert and verify no committed revision or fiscal number is consumed. |
| AC01, AC15 · Migration and recovery | Upgrade populated schema 11 with a supplier due, material opening and packing payment. Force a late migration error before upgrade, read the old backup, and restore it through staging. Restore a populated schema 12 image and reject an image with a tampered allocation while keeping the live database. |

Run `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --test m10_suppliers` and `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline ac01_ac15_m10a_`. The Linux WebKit fixture `bash scripts/check-m02-native.sh --m10a` exercises the five scoped commands, inspects SQLite, and restarts the release with the same synthetic profile. Full M10 desktop workflow reconciliation belongs to M10e. [Implementation handover](STATUS.md#m10a--supplier-and-material-domain-foundation)


## M10b–M10d workspace checks

| Stage | Synthetic desktop scenario |
|---|---|
| M10b · AC02–03, AC05–06, AC16 | From Materials, open Purchases and enter two catalogue items using the keyboard. Review 1.005 units at NPR 1.00 and two cartons at NPR 2.00. Verify NPR 5.01 and open the stored reference. In the total-only flow verify unknown line costs. |
| M10c · AC03, AC05–06, AC13, AC16 | Open the supplier's account from the purchase. Record dated FIFO cash, apply an advance to a later total-only purchase, and confirm the two source links. Correct and void the application, verify the audit and original cash, and check that the supplier balance refreshes. The focused frontend case also checks manual allocation to an opening due. |
| M10d · AC03, AC05, AC07, AC16 | Use stock down to a positive quantity below its minimum. Cancel a negative-stock review and confirm the revision is stable. Post the confirmed deduction, review the movement and record a physical count. Check cross-tab navigation, stock and supplier totals on Overview, and persisted state on restart. |

Run `npm run build` followed by `bash scripts/check-m02-native.sh --m10b` and `--m10c` with the debug executable and the isolated display settings in [STATUS](STATUS.md#m10bm10d--authorized-sequence). Build the release with `npm run tauri -- build --no-bundle` and use `bash scripts/check-m02-native.sh --m10d` to run all three workspace cases on the release. The fixture uses synthetic profiles and SQLite reconciliation. Follow the existing CORR-01 gate for dependent historical corrections.

## M10e independent verification

| Approved scenarios | Acceptance | Independent evidence |
| --- | --- | --- |
| 1–4 · Supplier settlement | AC06, AC16 | Assert balances after each event through native IPC. Reconstruct balances from the dated opening, receipt, payment and original allocation rows in SQLite. Verify the explicit advance application records no second cash event. |
| 5–6 · Prices | AC02, AC03, AC16 | Independently round 1.005000 rolls at NPR 1.00 and 0.300001 kg at NPR 2.50. Read SQL NULL prices and line amounts for both multi-line total-only receipts. |
| 7–11 · Stock | AC05, AC07, AC16 | Rebuild the material balance from stock observations and movement rows. Exercise positive low stock, cancel and confirm a one-millionth shortage, then record an actual count from its negative baseline. Verify both carton SKUs against separate production and dispatch movement records. |
| 12 · Margin | AC09, AC11, AC16 | Compare native nonzero estimates before and after supplier activity and calculate them independently from dispatch lines, receipts and packing cash. |
| 13 · Rejected writes | AC03, AC13, AC16 | Verify exact retries and rejections at the IPC boundary. Inject failure on the second purchase line and compare the revision, request, fiscal counter, stock and payable before retrying. |
| 14 · Recovery | AC01, AC15, AC16 | Roll back an injected migration failure against populated schema 11, upgrade and restore that image. Actually restore schema 12, compare source records, reopen the database and reject tampered staged images. Compare native live and managed snapshot records independently. |

The focused UI regressions cover preserved manual allocations when a payment date changes, explicit clearing, and opening dates in both calendar modes. See the [M10e report](M10E_VERIFICATION.md) for observed amounts, exact reproduction commands, failures and platform coverage.

## M11a reporting foundation checks

- AC02/AC17 in `src-tauri/src/db/reporting/tests.rs` verifies inclusive default and custom fiscal boundaries, out-of-range and reversed date errors, empty summary, and a write committing while a report holds its earlier read-only snapshot.
- AC17 in `m07_accounting.rs` verifies one collection-region balance across multiple branches, a later sale on the same date as the most recent clearance, fallback to complete history, and brought-forward, period and current balances. The paid return fixture checks dated refunds, return credits, recovered estimate and realised margin movement separately from new cash.
- The supplier and wage fixtures in `m10_suppliers.rs` and `m09_wages.rs` exercise the reporting contract over posted advance applications, material movement, production settlement, damaged returns, unknown historical cost and packing cash across reporting months. The material case verifies a signed period movement wider than the range of individual balances. Figures reconcile to the existing supplier, inventory, wage and customer projections.
- `bash scripts/check-m02-native.sh --m11a-ipc` uses an isolated WebKit profile to post a synthetic opening and receipt. It invokes the four reporting commands, compares their schema and data revisions, checks BS and AD dates and verifies that reads leave the revision intact. The M11b and M11c workspace interactions and AC18's generated document checks remain staged.

## M11b–M11d workspace and document checks

- AC17. In an isolated native workspace, open Overview with a synthetic due. Follow the current amount to Reports and open the customer record. Return with Alt+Left. Use the dated balance table, collection selectors, default pagination and the Customer ledger option with “To current”. The frontend tests exercise exact sorting and scope changes, and the Rust tests exercise the resolved report snapshot.
- AC18. In Reports, select a customer ledger and compare the customer statement with the internal preview. PDF and PNG use the same A4 layout with opening and closing balances, repeated headings and numbered pages. Export a long report and confirm page count and content using `scripts/check-m11d-artifacts.py`. The isolated native fixture generates a three-page landscape statement and a two-page portrait internal ledger. It checks source revision after export, and the artifact checker examines the actual PDF text and metadata and PNG files.
- Use the saved PDF for physical printing through the system PDF viewer. macOS, Windows and physical printing remain separate verification items.

## M11e independent reporting checks

| Approved scenarios | Acceptance | Independent check |
| --- | --- | --- |
| 1–6 · Branches, customers, receipts, returns and margin | AC04, AC09, AC11–12, AC17 | Post through the native commands and reconstruct due, actual cash and refunds, waived and allocated amounts, return cost and both margin estimates from raw SQLite records. Compare to Overview, global reports and individual ledgers. |
| 7–11 · Supplier, wages and physical stock | AC06–08, AC14, AC16–17 | Check supplier face, cash and advance at each step. Replay stock buckets and material quantities. Reconcile explicit shoe and upper coverage. Check the packing payment in its actual posting period and compare margins before and after supplier activity. |
| 12–14 · Period, clearance and calendar | AC02, AC17 | Compare inclusive dates, brought-forward and closing balances, an exact same-day clearance and a never-cleared account. Compare BS and AD, current-year and explicit-year fiscal requests, and the snapshot held during a concurrent commit. |
| 15 · Large reports and confidentiality | AC17–18 | Check a multi-page customer statement and internal ledger in the preview, rendered PDFs and PNG pages. Extract reference counts, headings, page numbers and metadata. Exercise customer-safe fields separately. Measure native responsiveness on 5,760 customer activity rows. |

Run `bash scripts/check-m02-native.sh --m11e` and the read-only `scripts/check-m11e-reconciliation.py` against the isolated profile it prints. See the [verification report](M11E_VERIFICATION.md) for the independent figures and full Linux test commands.

## M12a export and recovery foundation checks

- AC19. Keep a read-only WAL view open during a new commit and independently read the workbook's bound revision. Verify startup catch-up, coalesced posts, identical-request replay, and unaffected database writes when workbook delivery fails. Obstruct the managed destination and primary filename to exercise retry, previous usable content and alternate publication. Delay a candidate across newer revision publication and restore activation.
- AC19. Reopen the XLSX through Calamine, check metadata and headers, and verify exact decimal text and names starting with `=`, `+`, `-` and `@` remain literal. File failures change export status independently of committed business history.
- AC20 and AC15. Open a generated SQLite snapshot while the source uses WAL. Verify the manifest, leading-zero synthetic PAN, embedded photo and fiscal policy. Reject a modified database image and an unsafe manifest path. Restore a verified older synthetic image and check its revision, safe recovery copy and new publication generation. The existing migration and fiscal high-water regression tests exercise the shared restore path.
- Run the native `--m12a-ipc` mode in an isolated Linux profile to check the allowed commands, rejected activation request, background export, recovery manifest, and SQLite CLI integrity and foreign keys for both generated images. [Commands and results](STATUS.md#m12a--export-and-recovery-foundation)

## M12b workbook checks

The Linux artifact IPC fixture generates format 2 in the managed and selected export paths. `scripts/check-m12-workbook.py` reads the XLSX ZIP and worksheet XML independently, checks that no formula cells were generated, and compares the raw synthetic PAN, revision and readable due with SQLite. Calamine and LibreOffice exercise the workbook reader and Office interoperability paths. The Rust tests regenerate after restart, reject stale publication and keep the last usable workbook across destination failures.

## M12c backup checks

Use the synthetic Rust retention fixture to advance the scheduler clock, mount and remove a temporary directory, and check separate local and external status. Reconnect the original marked directory, verify the staged settings and SQLite image, and verify that the retained manual backup survives automatic pruning. The native `--m12c-ipc` mode runs the scoped backup commands and compares the complete SQLite image in the local and external bundles. Use an isolated profile throughout.

## M12d restore checks

- The Rust guided-restore test prepares a real backup, cancels one token, rejects a stale review after another committed write and rejects incorrect confirmation text. It then restores the older revision and independently verifies the safety bundle and new restore generation. The AC15 regression checks reference high-water marks and invalid or failed replacements.
- The UI draft guard test verifies that an unposted transaction review cancels the restore readiness event. The isolated native `--m12d-ipc` fixture checks the typed preview, a stale confirmation, actual activation and regenerated workbook. The `--m12d-workspace` fixture exercises the production release dialog and returns to Overview on the restored generation.

## M12e independent verification

The cross-module fixture compares 58 generated worksheets and three standalone images against the restored live SQLite data. The workbook check uses raw OOXML and an independent accounting and stock oracle. The LibreOffice check opens, edits, saves and reopens a copy and compares the managed XLSX and logical SQLite contents before and after. The standalone images and manifest inventory are checked separately.

The Linux fault fixture injects ENOSPC on the export and external-copy flush paths, obstructs the primary export name, and uses SIGKILL at a staged export and before the fourth write to the live restore destination WAL. The Rust cases inject a rejected atomic replacement, release a delayed workbook after a restore, reject a corrupt copy on restart and reconnect, exercise destination changes during debounce, and restore a pre-failure migration image. The release workspace operates both themes. The performance run uses a populated, independently named synthetic profile. [Commands, outcomes and limitations](M12E_VERIFICATION.md)

## M13a local import and projections

The R10 and AC21 foundation checks use native M12 exports from the shared M11 reporting fixture and the independent M12 reconciliation. `npm run viewer:test` validates both file formats against the same expected figures when `GLF_M13_FIXTURE` points to the generated profile. The suite compares exact raw data, report periods, ledger balances and stock. It checks invalid records, unsupported files, resource limits, worker cancellation and retention of the active dataset. The separate Chromium check exercises the production worker and WASM, replacement, clearing and local asset requests. Responsive, offline and expanded platform cases remain assigned to later stages. [Commands and evidence](M13A_VERIFICATION.md)

## M13b–M13d controlled viewer checks

AC21 stage checks cover both Obsidian themes, keyboard import and clearing, responsive layout at 390 × 844 and 360 × 800, matching paginated reports from both export formats, BS and AD period behavior, and SQLite photo decoding. The production offline check verifies local workbook and snapshot imports, report use, cached reopening and an update that waits for existing tabs. The cache inspection compares actual keys against the build asset list. [Commands and results](M13BCD_VERIFICATION.md)

## M13e independent acceptance

The synthetic M12 fixture exercises all fifteen parity checks against desktop IPC and independent source arithmetic. The browser review covers the actual CSP-enabled production build in Chromium, Firefox and Linux WebKit, with documented viewport and touch emulation. The fixture runner checks rejected replacements, literal markup, exact data, local browser requests, storage, offline reopening and update recovery. The large Chromium run samples the local renderer responsiveness and browser-process memory. [Independent results and reproduction](M13E_VERIFICATION.md)
