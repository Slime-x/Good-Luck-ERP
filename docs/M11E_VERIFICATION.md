# M11e independent reporting verification

**Verified on Linux on 21 December 2026.** The owner authorized M11e after the uncommitted M11a–M11d checkpoint on `main` at `be168da`. R09, AC17 and AC18 govern the review. D03–D10 still govern the amounts. SQLite schema 12 remains current through `0012_supplier_materials.sql`. The review uses synthetic data and fresh profiles.

## Review findings and fixes

| Finding | Correction and check |
| --- | --- |
| “Current FY to date” fetched today's converted date and the fiscal policy separately, then sent a derived year back to a second snapshot. A policy change could move today's date to a different year between those reads. | The new `fiscalToDate` request derives the year and both boundaries inside the same reporting transaction that reads business data. The Rust test moves July 25 across the fiscal boundary by changing the policy and checks the resolved years and revisions. Clearing the date filter also resets its controls. |
| The global customer activity table used UUID order for same-date ties, which could scramble the posting sequence. A collection report also lacked a closing total for its actual filtered population. | The activity rows carry the immutable sequence, with revision and stable ID for ties. Matching closing totals use integer paisa across all results, including searches and rows beyond the current page. Frontend tests cover the sequence transition from 9 to 10 and an amount beyond the JavaScript safe integer range. |
| A statement could show a new dispatch charge and the reduced advance in separate columns without identifying the applied advance. Unknown-cost exposure was also absent from the internal customer row when its known contribution was zero. | The customer-safe model now includes the amount of advance used as a distinct field and the same allowlist tests continue to exclude PAN, notes, cost and margin. The internal ledger exposes unknown allocated cash, waived cash and returned pair counts as separate evidence from the known estimate. |
| The sales read queried dispatch effectiveness for each row. Supplier history fetched the header, lines and allocations for each event. Production history separately queried coverage for each record. | Sales effectiveness is included in its list query. Supplier history uses one ordered header query and two batched child queries with the same filters. Production reads explicit coverage with the production rows. Legacy detail, correction, recovery and reporting tests check these paths, and the same-snapshot fixture checks global and account views. |
| Measuring repeated text and finalizing document files occupied the UI thread. The full 262-page PDF produced a 391 ms timer gap even after yielding between page groups. Wrapping a long name could divide a multi-code-point character. | The renderer caches measurements, keeps graphemes intact, yields between 128-row layout chunks and cancels obsolete preview layouts. A local worker encodes PDF and PNG using the same laid-out content. The WebView fallback yields between PDF page groups. A focused test checks that yielding retains all rows. The native workload checks the worker for the full export. |

## Independent synthetic source reconciliation

The native fixture posts through the ordinary Rust commands. `scripts/check-m11e-reconciliation.py` opens that SQLite image in read-only mode. The checker uses source dispatch line prices and estimates, opening accounts, receipt and refund rows, the signed cash allocations and the return effects. It independently recomputes the cumulative realised amount using rational numbers rounded to the nearest paisa with ties away from zero. It reads no stored realised-margin deltas and calls no ERP report code. It separately reconciles the supplier applications and the stock movements. The native fixture compares the results with the report and account APIs.

### Customer balances and margins

The dates below are Gregorian 2026 unless marked BS.

- Evidence Alpha has one East collection location and shops in East and West. The account starts with NPR 50.00 of unknown-cost opening due. NPR 350.00 clears that opening and pays NPR 300.00 on its first dispatch. NPR 650.00 cash and NPR 50.00 waived clear the remainder of that dispatch. A second NPR 500.00 dispatch is cleared by a NPR 600.00 receipt on July 22 with NPR 100.00 left in advance.
- A paid sellable return credits NPR 100.00 and reverses NPR 60.00 of estimated cost. NPR 60.00 is paid as an actual cash refund. The following NPR 400.00 dispatch applies the remaining NPR 140.00 in advance. Its two damaged returned pairs credit NPR 200.00 and retain the original estimate. NPR 60.00 remains due, then 45 low-value dispatches add NPR 90.00. East closes at NPR 150.00 in one account. The second branch contributes no separate balance.
- Evidence Beta in West still owes NPR 150.00. Its two-pair dispatch has a negative sales estimate and its one-pair zero-value dispatch recognises a NPR 140.00 estimated loss. The NG account has an unknown-cost opening of NPR 90.00, NPR 10.00 in actual cash and a NPR 20.00 credit from one unknown-cost legacy damaged pair. It closes at NPR 60.00. Current total debt across all three regions is NPR 360.00, with no remaining advance.
- “To current” starts at the July 22 Alpha receipt, carries forward NPR 500.00 due, and shows 50 rows through NPR 150.00 closing. Beta has never cleared its dues and has all three events in scope. The July 21–24 range carries forward NPR 80.00 in total, closes at NPR 290.00, and still reports NPR 360.00 as current. BS and AD identify the same boundaries. The changed fiscal policy starts 2083 reports at 2083-04-05, or July 21. Both the explicit-year and current-year requests agree through August 20.
- Alpha's first dispatch realises NPR 350.00 after the waiver. The paid sellable return reduces the second dispatch's realised estimate from NPR 200.00 to NPR 160.00. The damaged return leaves the third estimate at −NPR 28.00 after applying NPR 140.00 cash to the remaining NPR 200.00 face with NPR 240.00 cost. Beta contributes −NPR 160.00 including the free dispatch. Known realised totals NPR 322.00. The NPR 60.00 allocated to unknown-cost openings is separate.

| Figure | All dates, NPR | July 21–24, NPR |
| --- | ---: | ---: |
| Dispatch revenue | 2,190.00 | 1,100.00 |
| Return credits | 320.00 | 300.00 |
| Recovered estimate on sellable intake | 60.00 | 60.00 |
| Actual customer receipts | 1,660.00 | 650.00 |
| Actual cash refunds | 60.00 | 60.00 |
| Waiver | 50.00 | 0.00 |
| Sales-based gross margin estimate | 302.50 | −100.00 |
| Known realised gross margin estimate | 322.00 | −28.00 |
| Packing cash | 75.25 | 0.00 |
| Known realised estimate less packing | 246.75 | −28.00 |

The July 21–August 20 custom fiscal slice has a sales-based estimate of −NPR 97.50 and a known realised estimate less packing of −NPR 103.25. Packing cash on August 20 covers July dates and is deducted once on August 20. Shoe and upper cash of NPR 30.00 and NPR 40.00 never reduce the margin again. The global sales ledger has 50 effective dispatches and the global financial activity matches the receipt and refund source rows.

### Supplier, production and stock

| Supplier event | Due, NPR | Advance, NPR | Actual cash paid to date, NPR |
| --- | ---: | ---: | ---: |
| NPR 500.00 opening and NPR 300.00 purchase | 800.00 | 0.00 | 0.00 |
| NPR 250.00 partial payment | 550.00 | 0.00 | 250.00 |
| NPR 700.00 payment | 0.00 | 150.00 | 950.00 |
| NPR 200.00 purchase | 200.00 | 150.00 | 950.00 |
| NPR 150.00 explicit application | 50.00 | 0.00 | 950.00 |

The supplier changes leave the customer estimates unchanged. Shoe and upper production each total 40 pairs. Explicit coverage settles 27 shoe and 22 upper pairs. The other 13 and 18 remain unpaid even after the department's partial cash payments. The historical settlement ledger and current production views reconcile the coverage rows.

Finished variant M11E-901 closes with 60 packed, 5 unpacked, and 4 damaged pairs. The dated window starts with 13 unpacked pairs and closes with 5 unpacked and 3 damaged. M11E-902 is short 3 pairs. The bulk variant has 15 unpacked pairs left and no shortage. The boxed carton supply goes from 10 to 9. Tape ends below minimum at 4.250000 rolls and film ends negative at −0.500001 rolls. The checker reconstructs the stock buckets from the raw observations, production, dispatch, return and material movement rows.

## Dashboard and document evidence

The fresh reporting profile finished at schema 12 and data revision 94. SQLite returned `ok` for integrity and no foreign-key violations. The native fixture compared the same revision across dashboard, global and account reads and after both formats were saved. The Linux release then saved both formats from the customer statement preview. Its extracted PDF text and PNG pixels matched the independently checked artifacts, and the source revision stayed at 94. The concurrency regression separately checks that a committed write cannot alter an already-open report snapshot.

The customer statement opens at NPR 500.00 due, shows the NPR 600.00 clearance receipt, NPR 60.00 refund and NPR 140.00 advance use, and closes at NPR 150.00 due with zero advance. It has three landscape A4 pages with all 50 account references in order, once each. The internal sales ledger has two portrait pages and all 50 dispatches once each. Independently summing the printed columns gives NPR 2,190.00 in revenue, NPR 1,627.50 in estimated dispatch cost and NPR 562.50 in dispatch-only estimated margin. Subtracting NPR 320.00 in return credits and adding NPR 60.00 of recovered cost gives the dashboard's NPR 302.50 sales-based estimate.

I rendered both PDFs with `pdftoppm` and inspected their pages alongside the five actual PNGs. The sample shows repeated headings, readable amounts and references, correct footers and complete final rows. PNGs measure 1684 × 1191 pixels for landscape and 1191 × 1684 for portrait. `pdftotext -layout`, `pdfinfo`, `pdfinfo -meta` and PNG chunk checks confirmed that the customer copy omitted the fixture's confidential data, including another customer's name, a PAN marker, internal notes and cost and margin fields. The customer-safe model is checked independently before rendering. The internal sales ledger retained the intended estimated cost and margin columns and the synthetic internal note.

The evidence directory is `src-tauri/target/m11e-verification/` inside the local checkout. It is ignored by Git. The synthetic database stays in the isolated temporary profile.

| Evidence | Paths in the evidence directory |
| --- | --- |
| Overview in both themes and stock alerts | `dashboard-light.png`, `dashboard-dark.png`, `dashboard-stock.png` |
| Customer statement | `customer-safe/statement.pdf`, `customer-safe/page-001.png` through `page-003.png` |
| Internal sales ledger | `internal/sales-ledger.pdf`, `internal/page-001.png` and `page-002.png` |
| Machine output and complete working-tree file list | `logs/`, including `logs/workspace-files.txt` |

## Performance

The benchmark posts 4,800 dispatches, 960 receipts, 576 material purchases and 60 upper-production records for 240 customers and 24 supplier accounts using normal posting entry points and real migrations. Seeding took 231.12 seconds and produced revision 6,735. The benchmark takes seven complete Rust service readings, including JSON serialization, in the development profile against the same retained profile. The host ran Linux x86_64 with four AMD Ryzen 3 3200G cores and WebKitGTK 2.54.4. Times are milliseconds.

| Read | Before median | After median | After maximum | After response bytes |
| --- | ---: | ---: | ---: | ---: |
| Overview | 538.61 | 610.52 | 620.28 | 134,529 |
| Sales | 436.57 | 263.50 | 297.32 | 1,843,396 |
| Customer activity | 563.49 | 619.58 | 645.49 | 3,071,351 |
| Supplier transactions | 193.80 | 56.90 | 57.81 | 414,355 |
| Upper production | 23.76 | 11.22 | 11.47 | 36,075 |

Overview and customer activity did not improve in the measured runs. The current global customer activity response is about 3.1 MB for 5,760 rows, including the additional ordering key. The UI paginates to 100 visible rows after loading the selected range. The service runs on Tauri's blocking pool while the WebView waits asynchronously. A second seed produced the same revision and response sizes in 251.78 seconds. Its seven-sample medians were 563.92 ms for Overview, 253.03 ms for sales, 616.13 ms for customer activity, 57.63 ms for supplier transactions and 11.35 ms for upper production.

The Linux WebKit run polls a 16 ms timer during each operation. The longest gap includes the start and end segments of the operation.

| Operation | Wall time, ms | Timer ticks | Longest gap, ms |
| --- | ---: | ---: | ---: |
| Overview IPC | 542 | 28 | 20 |
| Customer activity IPC | 684 | 35 | 30 |
| Format and sort 5,760 rows | 8 | 0 | 8 |
| Layout all 262 pages and draw the first preview page | 385 | 18 | 26 |
| Encode a 300-row PDF in the worker | 162 | 8 | 20 |
| Encode the full 262-page PDF in the worker | 1,058 | 51 | 70 |
| Encode three PNG pages in the worker | 285 | 15 | 20 |

Before layout yielded, preview preparation took 125 ms without a timer tick. Before moving encoding into the worker, the full PDF took 1,893 ms and produced a 391 ms timer gap. The three-page PNG sample took 211 ms with a 135 ms gap. The full worker-encoded PDF was 562,325 bytes before base64 encoding. The existing export boundary accepts up to 512 PNG pages and 96 MiB of encoded data. The largest timed PNG job used three pages.

## Test results

The complete `bash scripts/check-m02.sh --testTimeout=20000` run exited 0. It checked all 21 reviewed calendar years and workspace contrast, then passed Prettier, ESLint, TypeScript, 64 frontend tests in 27 files, the Vite build, Rust formatting, Clippy with warnings denied and 139 Rust tests. The optional performance workload was ignored by the standard suite and passed when invoked separately. The unbundled Linux release build and `git diff --check` exited 0. Vite reported its chunk-size advisory for the 533.96 kB entry bundle and the 812.71 kB report worker, which loads during export.

The independent `python3 scripts/check-m11e-reconciliation.py` run exited 0. It verified all source-row and file assertions. A supplemental OCR run used `tesseract` on each customer PNG and recovered the opening and closing balances and all three page numbers. It found none of the confidential fixture markers. The visual inspection also covers the internal PDF and PNG pages, which display the expected internal figures.

The Linux native suite used isolated Xvfb, WebKitGTK and AT-SPI sessions. The final worker changes are confined to document encoding.

| `bash scripts/check-m02-native.sh` mode | Exit | Coverage |
| --- | ---: | --- |
| `--m07e` | 0 | M01–M07 desktop, SQLite, posting, account and restart workflows on the worker-enabled release. |
| `--m08d`, `--m08e-receipt` | 0 each | Earlier Linux return, refund and receipt-correction workflows. |
| `--m09d`, `--m09e` | 0 each | Earlier Linux wage payments, explicit coverage, packing, account history and restart. |
| `--m10d`, `--m10e` | 0 each | Supplier and material workflows, stock adjustments and restart. The M10e run also reconciled the managed snapshot. |
| `--m11a-ipc`, `--m11-workspace` | 0 each | Reporting IPC, dashboard drill-through, keyboard history and statement pagination. The separate M11d artifact checker passed its 52-reference fixture. |
| `--m11e` | 0 | Independent native source fixture, both themes and stock alerts, “To current”, preview page navigation and release PDF and PNG saves. |
| `--m11e-perf` | 0 | Overview and ledger at revision 6,735, 262-page layout, full PDF encoding and three-page PNG encoding. |

Earlier native attempts exposed stale Inventory and supplier amount selectors. The fixtures now use the actual accessible action or value, including the compact view's spacing. Editing the shared shell runner during one attempt interrupted that run. A full rerun passed. The first worker-enabled M11e attempt saved a valid PDF, but the window-tree helper missed the save notification. The rerun verified the actual output files of both formats and passed.

## Reproduction

Use the locked dependencies and a Linux workstation with the native runner's tools. Set the Xvfb path below if it is unavailable on `PATH`. The first performance run takes several minutes to post the synthetic data. Its retained profile can be reused for repeated reads. The file marker prevents the performance runner from opening an ordinary application profile.

```sh
VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000

GLF_M11E_KEEP_PROFILE=1 CARGO_BUILD_JOBS=1 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --test m11_reporting_perf -- --ignored --nocapture
export GLF_M11E_PERF_PROFILE="/path/printed/by/the/performance/test"
CARGO_BUILD_JOBS=1 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --test m11_reporting_perf -- --ignored --nocapture

export GLF_M02_XVFB="$PWD/src-tauri/target/m08-verification/native-tools/usr/bin/Xvfb"
export GLF_M02_WINDOW_ATTEMPTS=160 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe
bash scripts/check-m02-native.sh --m11e
bash scripts/check-m02-native.sh --m11e-perf
bash scripts/check-m02-native.sh --m11a-ipc
bash scripts/check-m02-native.sh --m11-workspace
bash scripts/check-m02-native.sh --m07e
bash scripts/check-m02-native.sh --m08d
bash scripts/check-m02-native.sh --m08e-receipt
bash scripts/check-m02-native.sh --m09d
bash scripts/check-m02-native.sh --m09e
bash scripts/check-m02-native.sh --m10d
bash scripts/check-m02-native.sh --m10e
python3 scripts/check-doc-links.py
git diff --check
```

Use the temporary paths printed by `--m11e` and `--m11-workspace` for `probe` and `m11d_probe`, respectively.

```sh
profile="$probe/m11e/data/com.goodluckfootwear.erp"
python3 scripts/check-m11e-reconciliation.py "$profile/database/erp.sqlite3" "$profile/reports"
python3 scripts/check-m11d-artifacts.py "$m11d_probe/m11d/data/com.goodluckfootwear.erp/reports"
```

The report fixture stores PDF and PNG evidence in the managed `reports` folder. The native workspace opens Overview, drills into Reports and the individual customer tab, and saves the “To current” statement in both formats from the release preview. The runner retains that second set under `$probe/desktop-documents/`. Open a saved PDF with a local PDF viewer for physical printing.

## Changed files and release gates

- Reporting and batched reads in `src-tauri/src/db/reporting/{mod,tests}.rs`, `db/accounting/activity.rs`, `db/dispatch/history.rs`, `db/production/history.rs`, `db/suppliers/records.rs`, and `db/wages/history.rs`.
- Report period, dashboard accessibility, balances and ordering in `src/native/reporting.ts`, `src/reporting/{period,dashboard,workspace,workspace.test}.tsx` and `src/reporting/tables.ts`. Rendering, statement projection and their tests are in `src/reporting/print/`.
- Native regression and evidence in `scripts/check-m02-native.sh`, `scripts/fixtures/{m11e-ipc,m11e-perf-ipc}.{html,js}`, `scripts/fixtures/{m11e,m05,m10}-workspace.sh`, `scripts/check-m11e-reconciliation.py` and `src-tauri/tests/m11_reporting_perf.rs`.
- The reporting contract, decisions, acceptance checks and handover are documented in `docs/{ARCHITECTURE,DATABASE,DECISIONS,TEST_CASES,STATUS}.md` and this report. The full working-tree diff includes the earlier owner-approved M11a–M11d work. Schema 12 is unchanged, and M11e introduced no dependency.
- CAL-01 and CORR-01 remain open and mandatory for production release. macOS, Windows, installer bundles and physical printers remain unverified. Personal end-to-end acceptance remains at M15. The owner approved `Complete M11 dashboard, reporting and document exports` for GitHub `main`. M12 awaits separate authorization. [Checkpoint approval](STATUS.md#m11-development-checkpoint-approval)
