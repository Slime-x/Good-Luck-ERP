# M14e independent release acceptance

**Technical review complete on 26 December 2026. Production release is blocked.** CAL-01 lacks verified contiguous 2084 BS coverage. CORR-01 is technically verified for the tested scope and awaits explicit owner sign-off. The review used synthetic data on CachyOS Linux x86-64, schema 22 and workbook format 3. [Scope and status](STATUS.md#m14e--independent-release-review) · [Approved acceptance matrix](M14A_AUDIT.md#acceptance-matrix)

## Executive summary

- A freshly migrated native correction fixture reached revision 111. Independent arithmetic reproduced NPR 437 customer outstanding, NPR 50 supplier payable, NPR 50 supplier advance, NPR 307 estimated sales margin and NPR 314 known realised estimate. The live database, workbook, transfer and verified recovery image matched 575 raw and audit rows. Original rows remained intact across 48 business and audit tables. The native interface posted dispatch and receipt corrections and rejected and cancelled a reviewed shortage without a posted change.
- The Pacman candidate passed clean install, upgrade from a rebuild of published M13 source, recovery, uninstall and reinstall. The upgrade preserved all 51 original tables. A separate replacement profile recovered the records, photo and saved theme from a manual bundle and matched all 65 tables in the recovery image.
- SQLite transfer generation ran logical history checks while holding a live WAL read transaction. It now releases the live read after copying the committed image. The private copy still passes the original verification and atomic publication. Data & backups displays an indeterminate status during generation. The browser report tables now explicitly preserve their accessible roles in the phone-width layout.

## CORR-01 technical evidence

The commands preserve the posted event and reference and append the correction audit and effective rows. Customer replay orders by effective Nepal business date and immutable event sequence. Financial effects preserve the original source attribution and represent reviewed changes with signed differences. Stock calculations reconcile intended sale quantities, documented counts and physical packing. The restore verifier rechecks historical effects from original transactions and original requests under the candidate schema. A structurally valid database with inconsistent logical history is rejected. The historical test fixtures exercise staged restoration of the original and the corrected snapshots, including generation invalidation when the restored revision number matches an earlier reviewed revision. Evidence by case follows. [Dispatch versions](../src-tauri/src/db/dispatch/edits.rs) · [Financial replay](../src-tauri/src/db/accounting/financial_corrections.rs) · [Stock replay](../src-tauri/src/db/opening_inventory/stock/production.rs) · [Migration and restore](../src-tauri/src/db/migration.rs)

| Acceptance item | Successful and native evidence | Refusal, confirmation, rollback and recovery | Technical recommendation |
| --- | --- | --- | --- |
| CORR-01.1 dispatch lines, price, cost, date and branch | The mixed boxed and loose test changes NPR 27,500 revenue and NPR 19,500 cost to NPR 37,200 and NPR 27,200, with the untouched loose line retained. The edited sale moved into FY 2082 while retaining D-83/0001. The native GUI changed D-83/0005 from four to five pairs and displayed the original version. | The Rust case tests wrong branch, bad line identity, impossible carton request, cost consent, stale preview, concurrent duplicate retry, late abort, before/after restoration and restart. The GUI refused an unconfirmed shortage and discarded the correction at revision 101. | Technically verified for the tested correction paths. Retain owner sign-off on the source documents and review. |
| CORR-01.2 FIFO, manual allocations, waivers and advances | The focused fixture preserves NPR 195 actual receipts and NPR 10 waived, leaves NPR 25 due and changes advance from zero to NPR 20 after a reviewed replacement. Separate cases review changed named funding and paid dispatch void. The native manual replacement preserved the original allocation and required separate consent. | The fixture refuses an omitted split, requires the exact manual receipt confirmation, aborts a late allocation insert and restores both snapshots. An unapproved funding change stays visible. The mixed native fixture exercises replay through the real WebView and displays downstream effects. | Recommend technical acceptance of the tested replay and manual review. Include a named funding amendment in owner operation. |
| CORR-01.3 subsequent returns and actual refunds | The cost replay fixture corrects sellable cost, retains damaged pairs and the genuine NPR 50 outflow, and leaves NPR 950 net cash and NPR 20 advance. The native document-based review changed an existing credit to NPR 95 and a historical return cost to NPR 64 per pair. | The suite rejects an invalid return date, quantity or real refund funding, requires historical cost consent, and restores before and after. The approved waived-obligation deferral remains in force. | Recommend technical acceptance of the supported return and genuine refund paths. Compare allocation and returned-stock histories in the owner workflow. |
| CORR-01.3 mistaken refund and duplicate | The focused case retains the original NPR 50 record, corrects the effective outflow to NPR 30, voids the duplicate and records a genuine later NPR 10 payment under a separate reference and date. The fresh native IPC fixture corrected a documented entry and exported the original and effective amounts. | Unrelated receipt source, missing entry-error confirmation, stale review and a late failure inserting refund funding are covered. The original NPR 70 in the fixture survives the failed write and both before/after images restore. | Recommend technical acceptance of the documented-entry correction. Review proof and any named funding sources during owner operation. |
| CORR-01.4 customer opening | Known and unknown opening versions share the original batch and reference. The focused test corrects the known amount to NPR 90 with NPR 50 historical cost. The unknown-cost customer retains NPR 80 allocated to an unknown estimate. The native IPC fixture corrected an unknown-cost opening to NPR 95. | Wrong customer, guessed historical cost, missing historical cost confirmation, invalid manual split and late failure are covered. Before/after restoration preserves the original meanings of both customer openings. | Recommend technical acceptance of the supported opening replay. Owner operation should compare the known and unknown examples separately. |
| CORR-01.4 supplier opening, payments and named advances | Opening change from NPR 50 to NPR 40 keeps NPR 95 in actual supplier payments, NPR 5 due and NPR 10 advance in FIFO and manually allocated fixtures. The native IPC fixture corrected the supplier opening, purchase and payment and retained an applied advance. Native GUI checks also corrected and voided an advance application with evidence. | Wrong supplier, invalid manual amounts and a shortfall on the named payment are tested. A focused replay restores both images and verifies the source payment and purchase identities. | Recommend technical acceptance of the supplier cases within D09. Compare the named funding and both account balances during owner operation. |
| CORR-01.5 prior deductions, material shortages, settlement and dates | Native mixed replay recalculated four downstream dispatch deductions and retained wage coverage of 27 shoe pairs and 22 upper pairs. The carton test moves an earlier one-carton shortage while preserving NPR 125 wage cash and the two covered production records. The supplier case moves a material purchase after consumption and exposes a 0.100000-roll interim deficit. A receipt moved across the July fiscal boundary retains P-83/0001 and the original audit date. | Missing exact carton, finished or material shortage consent refuses the operation. An unsupported move of a receipt refuses replay. The respective fixtures recover both snapshots and the native GUI checks cancellation. Genuine production input changes remain subject to the existing M09 settlement review. | Recommend technical acceptance of the tested historical movements and coverage. Review physical observations and each chronological shortage during owner operation. |

The native GUI evidence in the mixed fixture covers actual dispatch and receipt correction, review, cancellation, shortage refusal, previous versions, side buttons and theme switching. A second native profile corrected the mistaken refund from NPR 50 to NPR 45 after proof, named-source review and an unconfirmed write refusal. It then corrected the supplier opening from NPR 450 to NPR 440, preserving the NPR 500 original and both audited versions. The other mixed transactions were posted through typed requests in the native WebView. The checked corrections are recommended for owner acceptance in the M15 synthetic pilot, which requires separate authorization. [Owner sign-off requirements](CORR-01.md)

Ten focused before-and-after pairs were retained from the Rust restoration fixtures. For every pair the independent checker preserved the original row multiset across 62 tables and checked integrity and foreign keys. It separately reconciled mixed dispatch, cash, margin and return allocation, known and unknown opening obligations, manual and FIFO supplier instructions, exact material shortage chronology, fiscal reference preservation and production coverage. The mixed native test and the ten focused pairs use different posting sequences.

### Independent mixed reconciliation

The Python checker opens SQLite read-only and reads raw records. It follows original and replacement revisions, matches event UUIDs, retains the original row multiset, recalculates obligation effects in date/sequence order with rational-number rounding, and recalculates supplier FIFO and named advance funding from original instructions. It sums quantities from the count, production, sale and return movement sources and verifies that each dispatch movement accounts for the requested pairs and any shortage. It checks the resulting balances against the readable workbook. [Reconciliation checker](../scripts/check-m14e-corrections.py) · [Case checker](../scripts/check-m14e-cases.py)

| Metric | Independently reconciled result |
| --- | --- |
| Customer dues | NPR 150, 150 and 60 originally. NPR 222, 150 and 65 after correction. Closing customer advances were zero. |
| Customer receipts and refunds | NPR 1,660 received, NPR 50 refunded, NPR 1,610 net cash. NPR 50 waived. |
| Sales and estimated margins | NPR 2,267 gross dispatches less NPR 315 return credits gives NPR 1,952 net sales. NPR 307 sales-based estimate and NPR 314 known realised estimate. NPR 60 cash with unknown estimate. |
| Supplier | NPR 950 cash paid, NPR 50 payable and NPR 50 advance. NPR 150 applied from its named payment. |
| Finished stock | 3 boxed cartons plus 4 loose and 4 damaged on the first variant. A 3-pair shortage on the second. 14 loose on the third. |
| Materials | 9 boxed cartons, 0 loose cartons, 4.875000 rolls of tape and a 0.500002-roll film deficit. |
| Audit and coverage | Receipt effective date changed from 22 to 23 July 2026. Original records and fiscal counters retained. Two original wage coverage links unchanged. |

## CAL-01 calendar evidence

The committee publishes the national Panchanga for 2083 BS. Its 2084 BS notice requests manuscripts and approval before publication. A public 2084 grid checked by the review was labelled projected. The official publication pages and searches on 25–26 December 2026 did not establish a contiguous verified 2084 day map. **CAL-01 remains release-blocking.** [2083 national Panchanga](https://npns.gov.np/pages/panchanga-of-the-year-2083-5/) · [2084 approval notice](https://npns.gov.np/content/18/notice-regarding-publication-of-panchang/) · [Projected calendar disclosure](https://bhetghatmedia.com/en/patro?cal=bs&m=9&y=2084)

The frozen-data check confirmed all 21 reviewed rows. Coverage is 2063-01-01 through 2083-12-30 BS and 14 April 2006 through 13 April 2027 AD, inclusive. The warning begins on 13 January 2027 at midnight Nepal time, equivalent to 12 January 2027 at 18:15 UTC. The first unsupported day is 14 April 2027 AD. The Rust calendar cases cover Nepal date rollover, both warning boundaries, conversion and fiscal anchors. A fiscal report with a supported through-date continues to work where a full fiscal year needs an out-of-range next boundary. Recovery rejects valid Gregorian dates outside the installed calendar. The update rehearsal preserves existing calendar mappings, historical fiscal policy and references and verifies older images. An actual 2084 update and installed recovery remain blocked on the primary and corroborating sources. [Native calendar](../src-tauri/src/calendar.rs) · [Preservation and recovery procedure](DATABASE.md#calendar-evidence-and-updates)

## Installation and disaster recovery

The final local Pacman archive was installed through a disposable root and package database on CachyOS. The upgrade used a local package reconstructed from M13 as published at `91c8e36`. M13 already opened the revision-101 fixture before the upgrade. Schema 12 migrated to 22 and stayed at revision 101. The comparison included all previously stored fields, photos, posting identifiers, references, audit records, request fingerprints and fiscal policies. The candidate made a manual bundle through its UI, restored it in place, and after removal left the active database and backup manifest byte-identical. Reinstall reopened the same profile. A fresh replacement-computer profile verified and restored a local copy of the bundle and reproduced all 65 source tables, the photograph and the light theme. Clean profile revision 0 opened and reopened. Removal preserved its profile too. [Installation drill](../scripts/fixtures/m14d-install.sh)

| Packaged operation | Measured time and memory |
| --- | --- |
| M13 upgrade and Overview | 2,469 ms with schema migration under concurrent load. |
| First launch | 2,011 ms, 237.6 MiB peak process-tree PSS. |
| Restart | 1,256 ms, 234.7 MiB peak process-tree PSS. |

## Security and privacy

- The refreshed RustSec database at `bc59f0e1a3b483937cc168f612e1fee83e0216ec` reported zero vulnerabilities. The unfiltered audit still flags unmaintained `chrono` 0.4.45 in the lockfile. `cargo tree --locked --offline --target all -i chrono` found no active dependency path. The Rust runtime uses `time`. The desktop and viewer share the npm lock. Both full and production npm audits reported zero advisories in the captured audit results. [RustSec advisory](https://rustsec.org/advisories/RUSTSEC-2026-0543.html)
- The single local `main` Tauri capability exposes enumerated domain commands. The origin check and CSP constrain navigation, and the production policy restricts script, style, image and IPC sources. SQL writes use typed commands and fixed parameterized statements. Restore validates the app identifier, exact schema, archive inventory, size, no-follow regular-file inputs on Unix, descriptor byte count, manifest digest, SQLite integrity, foreign keys and logical history before staged activation. Workbook import is read-only, checks ZIP resource budgets, format and typed records. Viewer SQL runs behind a read-only importer with a schema allowlist.
- The release inventory checker scanned Git filenames and credential patterns, inspected the remapped native binary and verified the package file allowlists. Each corrected browser run retained ten application assets and only the theme preference. Chromium, Firefox and WebKit recorded 25, 27 and 25 local application GET requests, respectively, and zero requests reaching the closed server during offline import. Browser IndexedDB, OPFS, session storage and cookies had no business data in those profiles. Abrupt termination can leave private staging files in a data directory. Physical security of recovery copies and system browser and WebKitGTK updates remain operational considerations. [Artifact inventory checker](../scripts/check-m14d-artifacts.py) · [Native application policy](../src-tauri/tauri.conf.json)

## Performance and reliability

The local Ryzen 3 3200G has four logical CPUs and 7.2 GiB addressable RAM. M14d measured a 124.81-second standalone transfer after statement caching. The 4,800-dispatch M14e diagnostic found the SQLite CLI physical copy took 31–33 ms and standalone integrity and foreign-key checks took 125–129 ms on the prior synthetic workload image. These independently measured operations are small compared with full publication. The Rust logical verifier `verify_reconciliations` replays each historical stock prefix in commit order to check original saved effects, shortages and corrected effects. Source review identifies this repeated replay as the expensive path. A bulk algorithm change needs equivalence evidence for every historical correction, count and shortage.

The revised writer releases its live WAL read before local image validation. The dedicated regression tests that an independent business write and WAL truncation succeed while the unverified image still represents the earlier revision. Automatic recovery jobs can still hold their own consistent read. The indeterminate desktop message covers both copying and verification and the ordinary success and failure states remain visible in Data & backups. [Transfer writer](../src-tauri/src/db/snapshot.rs) · [Native transfer drill](../scripts/fixtures/m14e-transfer.sh)

In the lower-load release GUI rerun, the work-in-progress message appeared after 845 ms. The operator switched modules and posted an NPR 55.01 packing wage 12.45 seconds after starting the transfer. The live profile advanced to revision 6737. The complete transfer published at 140.93 seconds, stayed at revision 6736 and contained no later wage. An unwritable transfer directory then displayed a storage failure and preserved the live revision. The parallel automatic recovery job held its own WAL read during the checkpoint probe, which reported `1|14|0`. The earlier GUI run with concurrent native, browser and Rust workloads and swapping published in 246.04 seconds. Background load limits elapsed-time comparisons with M14d.

The final release-mode workload passed in **943.15 seconds**, excluding compilation. It freshly posted 4,800 dispatches, 960 receipts, 576 purchases and 60 production days across 240 customers. Correction increased a historical sale by NPR 1, and the test verified NPR 19,201 outstanding and NPR 28,800 received. The isolated desktop storage-failure drill displayed the error, produced no transfer and retained revision 0. The frontend regression verifies indeterminate progress, a disabled second submission, failure feedback and a successful retry.

| Measured final Rust workload operation | Time |
| --- | --- |
| Seed | 374.28 s |
| Overview and customer activity | 431.15 ms and 381.58 ms median, respectively. |
| Historical preview and commit | 246.18 ms and 380.95 ms. |
| SQLite transfer | 240.01 s |
| Recovery bundle creation and verification | 153.40 s and 165.21 s. |
| Automatic full workbook export | 1.97 s |
| Chromium on the fresh workload workbook and transfer | 3.84 s and 1.25 s. Sampled trees peaked at 611.1 MiB and 668.6 MiB. |
| Native large ledger and first page | 1,070 ms to read 5,760 rows, 12 ms to format and sort and 444 ms to lay out the report and its first page. |
| Native PDF and PNG encoding | 318 ms for the 300-row PDF, 1,973 ms for all 262 pages and 514 ms for three PNG pages. The WebView process tree peaked at 623.7 MiB. The longest event-loop gap during the full PDF was 113 ms. |

## Automated and native regression evidence

The locked Rust suite passed **173 tests**. Its standard run ignored one workload, which passed in the separate release-mode run above. Clippy with warnings denied and Rust formatting passed. All **66 desktop tests** passed with formatting, lint and TypeScript checks. Both production builds passed. The desktop bundle emitted the Vite chunk-size warning. The fixture-backed viewer suite ran all **eight tests** with zero skips, and its lint, type checking and reader-contract generation passed. Legacy and corrected browser acceptance passed in Chromium, Firefox and WebKit.

The native M12 workbook opened and edited a disposable copy in LibreOffice with all 72 sheets intact. The original workbook and source SQLite data were preserved. Its three standalone images and restored WAL matched 498 raw and audit rows. The independent document checker verified five PDF pages against their matching PNGs and confirmed that customer-safe files omit the fixture's confidential examples. The native fault harness passed locked and full-disk export retry, interrupted publication recovery, SIGKILL during live restore and delivery retry to a simulated external destination. **Thirty named native workflows passed**, including the cumulative baseline. Initial failed and interrupted attempts are retained in the logs. Reruns updated obsolete schema and prompt assertions and paced native keyboard input. Each workflow listed below completed successfully after these fixture changes.

| Native scope | Passing runs and recorded evidence |
| --- | --- |
| M01–10 foundational and operating fixtures | The cumulative default run passed app startup, process locking, keyboard and side buttons, both themes, saved workspaces, catalogue, customers, suppliers, actual photo checks, stock openings and counts, and production/carton reconciliation. `--m05b-only`, `--m05c-only`, `--m05d-only`, `--m06c-only`, `--m06e-only`, `--m07b-only`, `--m07c-only`, `--m07d-only`, `--m07e-oracle`, `--m08b`, `--m08d`, `--m09a`, `--m09c`, `--m09d`, `--m09e`, `--m10d` and `--m10e` passed. `--m08e-receipt` passed with its verified revision-10 seed in a fresh profile. |
| M11 reports | `--m11-workspace`, `--m11e` and `--m14d-documents` passed. The release build produced PDF and PNG reports. The separate read-only checker compared period balances, exact estimates, page counts and privacy-facing output. |
| M12 recovery and artifacts | `--m12e`, `--m12e-faults` and `--m12e-workspace` all passed on the candidate. `--m12e` generated the schema-22 fixture, exercised native postings and recovery and ran the read-only workbook and LibreOffice checks. |
| M13 viewer | The full legacy Chromium run checked 16 cases including invalid files and offline reopening. The legacy Firefox and WebKit runs verified storage and offline behavior. All three engines passed the corrected-file checks. |
| M14 candidate | `--m14c`, `--m14d-install`, `--m14e-correction-dialogs`, `--m14e-transfer` and `--m14e-transfer-failure` passed. The large packaged transfer published a verified earlier revision while the current profile accepted a new posting. |

## Platform evidence and release gates

| Platform | Evidence and supported scope |
| --- | --- |
| CachyOS Linux x86-64 | Actual native WebKitGTK desktop, Pacman package and isolated installed recovery. Candidate only pending release gates. |
| Apple Silicon macOS | DMG configuration prepared. Native build, signing, notarization, installation and runtime acceptance remain pending. |
| Windows | Current-user NSIS and bundled WebView2 configuration prepared. Native build, offline installation and runtime acceptance remain pending. |
| Desktop Chromium 159.0.8154.58 | Actual Linux browser, both formats, two phone-sized viewports and offline cache. |
| Firefox 159.0 | Playwright Linux Firefox build 1572, both formats, two phone-sized viewports and offline cache. |
| WebKit 27.2 | Playwright Linux WebKit build 2388, both formats, two phone-sized viewports and offline cache. |
| Physical iPhone Safari and physical Android browsers | Physical devices untested. Phone-sized Linux browser viewports provide layout evidence. |
| Physical printer and external drive | PDF/PNG and filesystem-based external backup are exercised. Physical printing and drive-removal behavior remain pending. |

Production blockers are CAL-01 primary and corroborating source verification and installed update rehearsal, and the owner-operated CORR-01 acceptance and explicit sign-off. Platform-specific packaging and physical device limits restrict claims to tested environments. Long full-history replay, leftover private staging after abrupt termination and the Vite chunk-size warning are non-blocking limitations of this Linux development checkpoint. Approved deferrals are returns against waived obligations, damaged-stock disposition and complex supplier returns and refunds. [Owner decisions](DECISIONS.md#m14a-policy-approval-and-m14b-authorization)

## Local reproduction and artifacts

Use the locked toolchains on CachyOS. Storing the local artifacts and logs under `src-tauri/target/m14e-verification/` keeps the synthetic records outside Git. This directory contains the `packages` and `repeat-package` archives, `SHA256SUMS`, `logs`, fresh revision-111 `corrections` and the case snapshots. The published-source upgrade fixture remains in `src-tauri/target/m14d-verification/baseline/`.

| Local candidate in `src-tauri/target/m14e-verification/packages/` | SHA-256 |
| --- | --- |
| `good-luck-footwear-erp-0.1.0-2-x86_64.pkg.tar.zst` | `9d387ad8505d8962a5d341034217b2d43b3d57ffb75e41a1b1f7cf844dd127a1` |
| `good-luck-footwear-viewer-m14e.tar.gz` | `20a2075c63fe2773cb905caf18db6cf76538be67be6b37724527b759402aa1a9` |

Both archive recipes reproduced byte for byte from the same inputs. Local candidate packaging and the browser suite use application assets only. The Linux package is unsigned for the disposable installation drill and uses the host runtime libraries.

```sh
export review="$PWD/src-tauri/target/m14e-verification"
export legacy="$PWD/src-tauri/target/m14c-verification/legacy"
export GLF_M02_XVFB="$PWD/src-tauri/target/m08-verification/native-tools/usr/bin/Xvfb"
export GLF_M02_RELEASE_BINARY="$review/verified-release/good-luck-footwear-erp"
export GLF_M02_WINDOW_ATTEMPTS=140 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe
GLF_M14E_CASE_EVIDENCE="$review/cases" VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true \
  bash scripts/check-m02.sh --testTimeout=20000
GLF_VERIFY_FIXTURES=1 GLF_M13_FIXTURE="$legacy" GLF_M14C_FIXTURE="$review/corrections" npm run viewer:test
npm run viewer:lint
python3 viewer/generate-contract.py --check
python3 scripts/check-doc-links.py
python3 scripts/check-m14e-cases.py "$review/cases"
bash scripts/check-m02-native.sh --m14c "$legacy"/backups/*.sqlite3
python3 scripts/check-m14e-corrections.py "$legacy"/backups/*.sqlite3 /path/to/native/profile/database
bash scripts/check-m02-native.sh --m14e-transfer src-tauri/target/m14d-verification/workload/backups/*.sqlite3
bash scripts/check-m02-native.sh --m14d-install src-tauri/target/m14d-verification/baseline/*.pkg.tar.zst \
  "$review"/packages/*.pkg.tar.zst "$legacy"/backups/*.sqlite3
GLF_M14D_PERF=1 CARGO_BUILD_JOBS=2 cargo test --release --manifest-path src-tauri/Cargo.toml --locked --offline \
  --test m11_reporting_perf -- --ignored --nocapture
cargo tree --manifest-path src-tauri/Cargo.toml --locked --offline --target all -i chrono
"$review/security-tools/cargo-audit-x86_64-unknown-linux-gnu-v0.22.2/cargo-audit" audit \
  --no-fetch --stale --db "$review/security-tools/advisory-db" --file src-tauri/Cargo.lock --json
npm audit --json
npm audit --omit=dev --json
python3 scripts/check-m14d-artifacts.py viewer/dist "$review"/packages/*.pkg.tar.zst
```

Run `bash scripts/check-m02-native.sh` for the cumulative baseline and repeat it with the individual mode flags in the native outcomes table. The desktop runs use a disposable Xvfb display, accessibility bus and local IPC fixture server. The native transfer failure message can be checked with Tesseract when the WebKitGTK accessibility tree omits the visible text. The fresh synthetic seed for the manual receipt check is in `native-evidence/receipt-seed/` and can be supplied as its optional argument.

See the existing M14d build and package instructions for generating a candidate and the M13 baseline. Use the pinned Playwright driver with Chromium, Firefox or WebKit and the M14e runner for browser checks. On CachyOS the WebKit test bundle uses the verified Ubuntu ICU 74 and libxml2 packages in temporary test storage and a browser path without spaces. The local static host serves the production `_headers` policy. [Build and package reproduction](M14D_VERIFICATION.md#platform-preparation-and-reproducing-local-artifacts) · [Browser runner](../viewer/tests/m14e-browser.cjs)

```sh
for engine in chromium firefox webkit; do
  node viewer/tests/m14e-browser.cjs "$engine" "$review/corrections" "$review/logs/browser-$engine.json"
done
```

## M15 owner-operated synthetic checklist

This checklist is for separate authorization. Use a disposable profile, manufacturing records made for the pilot, and paper expectations with NPR and exact quantities. Record who performed each step, the expected and actual values, the prior and final data revisions, and any mismatch.

1. Check the signed-off candidate checksum and start in an empty profile. Confirm the date calendar, fiscal boundaries, theme, keyboard and side buttons. Record the candidate version and current supported Nepal dates.
2. Create synthetic opening registers for finished pairs, cartons, material stock, customer dues with known and unknown costs, and supplier dues. Reconcile the opening workbook and printed counts with the source register. Create and verify a manual recovery bundle.
3. Follow an ordinary synthetic factory cycle through shoe and upper production, dispatch, receipts, cash advance, settlement and a separate cash-backed return and refund. Enter supplier purchases, payments and a named advance application. Reconcile the cashbook and physical stock before continuing.
4. Repeat the approved CORR-01 cases in the desktop. Try an omitted manual replacement, a genuine refund invalidation, an unconfirmed shortage and a stale preview. Confirm that the revisions and reports remain unchanged. Post the documented allowed corrections, compare original and effective versions and check the same fiscal references, supplier settlement, cash, stock and estimated margins.
5. Print customer and internal PDF and PNG samples, verify page order and customer-visible information, open the two desktop exports on the required mobile browsers and try offline reopening. Compare both import formats with the audited source workbook. Test removal and reconnection of the intended external drive with synthetic recovery data.
6. Drill computer replacement from the verified recovery folder in a separate empty profile. Confirm theme, photos, references, balances and audit history. Re-export and compare the workbook and snapshot against the paper ledger. If anything differs, preserve both copies and record the earliest differing reference.
7. Rehearse the approved calendar update and backup recovery after the supported mappings are ready. Record owner acceptance of the calendar, every CORR-01 case and each release blocker. Obtain separate authorization for any production release or real opening-data transfer.
