# M10e independent verification

The owner authorized this review after M10a–M10d. The starting checkpoint was the uncommitted schema 12 work on `main` at `9cc8a90`. The scope is R04, R08, R09 and D09, including AC01–03, AC05–07, AC09, AC11, AC13, AC15 and AC16. All records, application profiles and managed snapshots used synthetic data.

## Review and defects

The existing foundation tests already covered the principal supplier figures through projections, eligible and invalid manual allocations, committed request replay, stale revisions, rollback after an allocation insert and restoration of a basic schema 11 image. The existing native M10d scenario checked desktop entry, shortfalls, corrections and refresh with smaller supplier amounts. Its customer margin test started at zero. M10e adds a separate WebKit fixture with the approved supplier figures, both carton SKUs, nonzero sales and realised estimates, and a read-only SQLite reconciliation. The SQLite checker reconstructs the figures from the original account, payment, allocation, stock observations and movement rows. It also checks the managed snapshot separately from the live image.

| Defect reproduced | Correction and regression |
| --- | --- |
| Changing the payment business date removed an ineligible drafted manual allocation from the payload. If the earlier date had no eligible balance, the remaining payload could preview all the cash as an advance. | The editor retains and names unavailable selections. It blocks review until the operator clears them or chooses an eligible date. `finance-editor.test.tsx` reproduced the unexpected preview call before the fix and exercises clearing the stale allocation. |
| The opening due used an AD date in the BS supplier ledger column. | The supplier ledger uses the shared calendar conversion for the effective opening date. `supplier-ledger.test.tsx` failed to find the BS opening cell before the fix and now checks both calendar views. |

There is no schema change after migration `0012_supplier_materials.sql`. The supported correction model still requires the original business date and rejects changes with dependent payments, applications or unsafe downstream stock effects. See [CORR-01](CORR-01.md#m10a-supplier-and-material-dependencies).

## Independent reconciliation

### Supplier cash and obligations

| Event | Payment allocation | Outstanding (NPR) | Advance (NPR) | Actual cash to date (NPR) |
| --- | --- | ---: | ---: | ---: |
| Opening due of 50,000 | Opening balance | 50,000.00 | 0.00 | 0.00 |
| Receipt of 30,000 | Full purchase payable | 80,000.00 | 0.00 | 0.00 |
| Payment of 25,000 | 25,000 to the opening due | 55,000.00 | 0.00 | 25,000.00 |
| Payment of 70,000 | 25,000 to the opening due and 30,000 to the first purchase | 0.00 | 15,000.00 | 95,000.00 |
| Receipt of 20,000 | Full new payable | 20,000.00 | 15,000.00 | 95,000.00 |
| Explicit application of 15,000 | Second payment revision to second purchase revision | 5,000.00 | 0.00 | 95,000.00 |

The checker verifies the dated revisions and the original payment and obligation links at each step. A second supplier has NPR 2.00 of opening due and an NPR 1.76 receipt. A manually selected NPR 1.00 payment goes to the receipt, leaving the older opening due intact and NPR 2.76 outstanding. Both openings share one batch and remain distinct by supplier. The business, individual and miscellaneous suppliers had no PAN, phone number or location entered.

### Stock, pricing and margins

- Both total-only receipts contain two material lines with NULL unit prices and line amounts. Individual prices were independently rounded with decimal arithmetic. 1.005000 rolls at NPR 1.00 produced 101 paisa, and 0.300001 kg at NPR 2.50 produced 75 paisa. The stored total was 176 paisa.
- Tape opened at 5.250000 rolls. Receipt quantities of 100.500000, 10.250000 and 1.005000 raised it to 117.005000. A mixed-material consumption used 42.005000 rolls of tape and 0.300000 kg of paper. The resulting seed balance was 75.000000 rolls of tape and 1.475001 kg of paper. The tape minimum is 80.000000. The desktop scenario checks low stock at a positive balance, a cancelled attempt to use 75.000001 rolls, a confirmed shortage of −0.000001, and a physical observation of 77.125000.
- Production of 45 boxed pairs and 65 loose pairs used two cartons of each SKU. The separate opening carton balances were 20 boxed and 12 loose. SQLite recorded a two-carton deduction against each material ID. The resulting carton counts were 18 and 10.
- The independent margin calculation used 40 pairs at NPR 150.00 with cost NPR 90.00, and 30 pairs at NPR 200.00 with cost NPR 120.00. NPR 12,000.00 revenue less NPR 7,200.00 estimated cost produced NPR 4,800.00 in sales margin. NPR 4,500.00 cash realised three eighths of that margin, or NPR 1,800.00. The separate NPR 300.00 packing payment yielded NPR 1,500.00 after packing. The fixture checked those nonzero projections before and after the supplier transactions.

## Recovery, GUI and regression results

### Rejected writes and recovery

- The native IPC fixture rejected a changed payload under a committed request ID, a stale revision, an advance application beyond the remaining advance, a cross-supplier manual allocation, an unconfirmed shortage and a void with dependent payment history. It checked the revision after each refusal. Retrying the original purchase returned the same posting and left the revision unchanged.
- The Rust late-failure fixture rejected the second line of a two-line purchase after the first line was written inside the transaction. It checked zero changes to stock, payable, purchase rows, the posting reference counter and the committed request. Retrying after the injected failure was removed issued the first reference and posted the two lines once. Existing Rust tests also inject a late allocation failure and exercise concurrent exact retry.
- The populated schema 11 migration fixture now includes an opening supplier due, material stock, an M09 packing payment and settled upper production. The injected migration failure preserved schema 11 and a verified backup. Upgrade to 12 and actual staged restoration of the schema 11 snapshot preserved the original payroll, coverage, payable and stock.
- The schema 12 recovery fixture restored a real snapshot after a later payment had changed the account. Restoration recovered NPR 5.00 due, NPR 150.00 in actual payments, both original advance links, the material receipt and count, and the confirmed shortage history. The restored count had an original preceding quantity of −0.000001. Restart reproduced the same balances and the next posting retained the issued-reference high-water mark. Two test copies passed SQLite integrity and foreign-key checks after tampering with total-only line prices or a shortage confirmation. The staged verifier rejected both copies and preserved the active database and revision.

### Desktop and command results

The M10e desktop run exited 0 on the unbundled Linux release. It inspected the supplier ledger in BS, filtered to the earlier advance balance, cancelled the first shortage review without changing the revision, confirmed the shortage on retry, and posted the existing physical count. The stock tab and Overview refreshed, and the release reopened with the same stock alert and supplier totals. SQLite independently found 77.125000 rolls after the count, its original −0.000001 baseline, and the separate low-stock threshold of 80.000000. The managed snapshot and live database matched at revision 28 across 9 transaction headers, 9 material lines, 5 supplier allocations, 5 inventory observations, 4 production stock movements and 1 customer allocation. Both images passed SQLite integrity and foreign-key checks.

The automated runner passed calendar and palette checks, Prettier, ESLint, TypeScript, 56 frontend tests in 24 files, Rust formatting, Clippy with warnings denied, 132 Rust tests, the frontend build and the unbundled Linux release build. Vite reported a 507.01 kB main chunk against its 500 kB advisory. The build exited 0. The focused frontend and supplier Rust suites were rerun after additions to their assertions and passed with 3 and 6 tests respectively. The separately filtered populated schema 11 recovery test passed. The final Clippy and debug build checks also exited 0.

| Native mode | Observed result |
| --- | --- |
| `--m10e` | Exit 0 on the complete rerun, including the direct comparison between the final live records and the matched managed snapshot. |
| `--m10d` | Exit 0. The release passed purchases, supplier account and correction flows, positive low stock, shortage review, physical count, cross-tab refresh, mouse history, compact layout, theme change and restart. |
| `--m09e` | Exit 0. SQLite independently reconciled 300 settled and 470 unpaid shoe pairs, NPR 85,000.00 July packing-adjusted margin and negative NPR 700.03 in August against the live and snapshot images. |
| `--m09d` | Exit 0. The release passed upper payment and separate coverage, covered packing dates and audit, active production links, packing-adjusted margin and restart. |
| `--m08d` | Exit 0. Return and refund, dispatch reversal, corrected receipt history, stock refresh and restart passed. |
| `--m08e-receipt` | Exit 0 after fixing its expected data revision. Manual replacement, separate consent, restart and the original and replayed advances passed. |
| `--m07e` | Exit 0 on the full rerun. Workspace navigation, keyboard and mouse history, compact layout, both themes, database startup and locking, master data and photo handling, opening balances, production, dispatch and customer accounting passed. The live and managed snapshot customer records reconciled independently. |

The first M07e invocation reached the reopened dispatch and stopped at the next Overview expectation while the runner was being edited. A fresh invocation passed that transition and found an offscreen click target. M10d's added Overview content places the original Inventory quick link below the initial viewport. The fixture now reaches it by keyboard focus, then clicks it with the mouse and checks the resulting tab. The first receipt-correction run stopped because the fixture used schema version 12 as the expected transaction revision. The original cash, corrected cash, allocations and margin already matched. The rerun verifies schema 12 and revision 11 independently. An earlier M10e desktop attempt was interrupted by a host restart. Both completed M10e runs exited 0, and the final command included the direct live-to-snapshot comparison.

Shell and JavaScript syntax, Python parsing, documentation links, tracked and new-file whitespace checks and the empty Git index check passed. The M10 checkpoint is verified on Linux with the scope and release gates below.

## Reproduction

Run the following commands from the repository root with the locked project dependencies installed. The separate debug build provides the native IPC executable. For Linux desktop checks use Xvfb and the runner's GTK, AT-SPI, SQLite and X11 tools. When Xvfb is installed outside `PATH`, set `GLF_M02_XVFB` to its executable. This workspace used `src-tauri/target/m08-verification/native-tools/usr/bin/Xvfb`.

```sh
VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000
CARGO_BUILD_JOBS=1 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline
VITEST_MAX_WORKERS=2 npm test -- src/suppliers/finance-editor.test.tsx src/suppliers/supplier-ledger.test.tsx
CARGO_BUILD_JOBS=1 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --test m10_suppliers
CARGO_BUILD_JOBS=1 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline ac01_ac15_m10a_
CARGO_BUILD_JOBS=1 cargo clippy --manifest-path src-tauri/Cargo.toml --locked --offline --all-targets -- -D warnings

export GLF_M02_WINDOW_ATTEMPTS=120 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe
bash scripts/check-m02-native.sh --m10e
bash scripts/check-m02-native.sh --m07e
bash scripts/check-m02-native.sh --m08d
bash scripts/check-m02-native.sh --m08e-receipt
bash scripts/check-m02-native.sh --m09d
bash scripts/check-m02-native.sh --m09e
bash scripts/check-m02-native.sh --m10d
```

The M10e runner prints its isolated temporary directory and performs the reconciliation automatically. To repeat the final source comparison, set `run_dir` to that directory and run these commands while the synthetic files are available.

```sh
db_dir="$run_dir/m10e-review/data/com.goodluckfootwear.erp/database"
python3 scripts/check-m10-reconciliation.py "$db_dir/erp.sqlite3" final
python3 scripts/check-m10-reconciliation.py "$db_dir"/backups/erp-v0012-*.sqlite3 final --same-records-as "$db_dir/erp.sqlite3"
```

For owner review on Linux, `bash scripts/launch-m02-isolated.sh` opens the built release with a fresh empty profile for synthetic entries. The [acceptance cases](TEST_CASES.md#m10e-independent-verification) describe the keyboard and mouse flows and expected figures. Native evidence is from Linux x86_64 with WebKitGTK 2.54.4. macOS, Windows and desktop installer bundles remain untested. Personal end-to-end acceptance remains at M15.

## Files and release gates

- `src/suppliers/finance-editor.tsx` and `supplier-ledger.tsx` contain the two UI fixes. The corresponding `*.test.tsx` files exercise the regressions.
- `src-tauri/tests/m10_suppliers.rs` and `src-tauri/src/db/tests.rs` add transactional, migration and actual restore evidence. The active schema remains 12, with migration `0012_supplier_materials.sql` from M10a.
- `scripts/check-m02-native.sh`, `scripts/fixtures/m10e-ipc.js`, `scripts/fixtures/m10e-workspace.sh` and `scripts/check-m10-reconciliation.py` run the isolated desktop scenarios and compare stored records.
- `scripts/fixtures/m08-workspace.sh` checks schema version 12 and transaction revision 11 separately in the receipt-correction scenario.
- `docs/STATUS.md`, `docs/TEST_CASES.md`, `docs/DECISIONS.md`, `docs/DATABASE.md`, `docs/ARCHITECTURE.md` and `docs/ROADMAP.md` record the scope, checks, UI behavior and handover. The working tree includes the earlier M10a–M10d implementation based on `9cc8a90`. Local evidence is under `src-tauri/target/m10e-verification/`, an ignored build directory.

[CAL-01](ROADMAP.md#cal-01--production-calendar-readiness) and [CORR-01](CORR-01.md) remain mandatory production release requirements. CORR-01 also gates real-data migration. The earlier M08 business deferrals and the M10 deferral of complex supplier returns, refunds and unsupported historical adjustments remain in effect. The owner approved the verified M10 development checkpoint for GitHub `main`. M11 awaits separate authorization. [Checkpoint approval](STATUS.md#m10-development-checkpoint-approval)
