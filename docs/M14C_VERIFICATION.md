# M14c desktop correction and compatibility verification

M14c uses schema 22 and workbook format 3. It adds the desktop and read-only viewer integration for the owner-approved M14b backend. All fixtures in this report are synthetic. [Scope and substage status](STATUS.md#m14c--desktop-correction-and-reader-integration) · [Owner authorization](DECISIONS.md#m14c-integration-authorization)

## Operator paths

| Record | Desktop action | Review and history |
| --- | --- | --- |
| Posted dispatch | Open the dispatch and choose **Correct dispatch**. Historical entry is available from the new dispatch dialog. | Date, quantity, revenue, cost, obligations and financial replay, physical movement and shortage details. Expand dispatch versions to inspect earlier line snapshots. |
| Posted receipt or settlement | Open the payment and choose **Correct receipt date**, or use the existing receipt amount and metadata actions. | Receipt dates and cash at posting, linked downstream effects, replaced allocation or waiver instructions and named advance amendments. |
| Linked return or refund | Review documented credit changes from the original dispatch. Open a return to inspect its reconciliation or review a void. Open a refund and choose **Correct mistaken refund entry** for documented entry errors. | Original return cost and stock classifications, effective credit and cost, and refund cash with named receipt sources. Later cash recovery requires a separately approved transaction on the actual recovery date. |
| Customer or supplier opening | Open the party record, then choose **Correct opening balance** in the opening history. | Prior amount, effective amount, preserved cost certainty and exact dependent ledger changes. |
| Supplier purchase, payment, advance application or material consumption | Open the posted transaction, choose **Correct transaction**, and select the historical review in the editor. | Source dates and values, payable or advance, material balances and exact shortage confirmations. Transaction audit retains the evidence reference and original values. |

Corrections retain fiscal references and UUIDs. Before posting, the app binds the draft and reviewed effects to the current data revision and recovery generation. The review checks the required confirmations before sending the write. If the database changes, review the draft again against current records. Unsupported reconciliation conflicts stop the write. The previously approved deferrals remain listed in the decision register. [Approved treatments](DECISIONS.md#m14a-policy-approval-and-m14b-authorization)

## Calendar

The warning begins on 13 January 2027 AD in Nepal. The installed calendar expires on 14 April 2027 AD. Verified cases cover the Nepal midnight boundary, 90 days, the final supported day, unsupported dates, fiscal ordering and preservation of historic mappings through synthetic migration and recovery. An approved contiguous 2084 BS mapping and its production update and restore rehearsal remain outstanding. [Research and update procedure](DATABASE.md#calendar-evidence-and-updates)

## Reproduce the automated and native checks

```sh
python3 scripts/check-bs-calendar.py
python3 scripts/check-obsidian.py
python3 viewer/generate-contract.py --check
python3 scripts/check-doc-links.py
npm run format:check
npm run lint
npm run typecheck
VITEST_MAX_WORKERS=2 npm test -- --testTimeout=20000
npm run build
npm run viewer:lint
npm run viewer:build
cargo fmt --manifest-path src-tauri/Cargo.toml --all --check
CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline
CARGO_BUILD_JOBS=2 cargo clippy --manifest-path src-tauri/Cargo.toml --locked --offline --all-targets -- -D warnings
CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=2 npm run tauri -- build --no-bundle
git diff --check
```

Build the published M13 source at `91c8e36` in a separate working directory and run its `bash scripts/check-m02-native.sh --m12e`. Use the revision-101 synthetic database directory printed by that runner as `GLF_M13_FIXTURE`. It contains the format-2 workbook and the standalone `backups/erp-v0012-r101-*.sqlite3` transfer. The native fixture runner requires Xvfb, an accessibility registry, SQLite, ImageMagick and the other prerequisites it lists. Use the M13 candidate's [native fixture procedure](M13A_VERIFICATION.md) to regenerate the baseline and verify Office interoperability.

In the M14c working directory, build the native release and development executables. Run the new native mode with the synthetic schema-12 transfer. Set `GLF_M02_XVFB` when using a local Xvfb binary. The runner uses the release GUI and the development WebView fixture in an isolated profile and reports its artifact directory as `GLF_M14C_FIXTURE`.

```sh
CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=2 npm run tauri -- build --no-bundle
CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline
GLF_M02_WINDOW_ATTEMPTS=90 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe \
  bash scripts/check-m02-native.sh --m14c "$GLF_M13_FIXTURE"/backups/erp-v0012-r101-*.sqlite3
GLF_VERIFY_FIXTURES=1 GLF_M13_FIXTURE="$GLF_M13_FIXTURE" GLF_M14C_FIXTURE="$GLF_M14C_FIXTURE" npm run viewer:test
```

For the browser check, run `npm run viewer:preview -- --host 127.0.0.1 --port 4174 --strictPort` in another terminal. Use Chromium and its matching ChromeDriver for the local smoke test.

```sh
python3 viewer/tests/m14c-browser.py "$GLF_M14C_FIXTURE"
```

## Reconciliation evidence

| Case | Checked result |
| --- | --- |
| Published revision 101 | The M12e oracle matched the restored database, three standalone images, 498 raw and audit rows, and 58 workbook sheets. LibreOffice opened and saved an editable copy. |
| Corrected dispatch and stock | `D-83/0005` retained the same identity and reference. The quantity changed from 4 to 5 pairs and estimated cost changed from NPR 240.00 to NPR 300.00. The carton dispatch fixture reprocessed four downstream deductions and left 14 sellable white pairs. |
| Receipt, return and refund | `P-83/0005` moved from 22 to 23 July 2026 with NPR 50.00 cash under the same reference. The cost comparison retained NPR 60.00 per pair at posting and used the documented NPR 64.00 per pair for the effective return cost. `REF-83/0001` retained its original NPR 60.00 entry and reflected NPR 50.00 on the effective ledger, funded by the same receipt. |
| Opening and supplier | The unknown-cost customer opening moved from NPR 90.00 to NPR 95.00 and closed at NPR 65.00 due. Supplier balances closed at NPR 50.00 payable and NPR 50.00 advance, with the original NPR 950.00 in cash paid. Material stock closed at 4.875000 tape and −0.500002 film. |
| Production and estimates | The 27-pair shoe and 22-pair upper settlement coverage stayed effective. Total dispatch revenue was NPR 2,267.00. The sales-based estimated margin was NPR 307.00 and the known realised estimated margin was NPR 314.00. |
| Reports and artifacts | The corrected sales report produced a three-page PDF and three PNG pages. The PDF text includes the corrected quantity and historical cost. The 72-sheet automatic workbook and the transfer snapshot import to the same raw records and projections. LibreOffice converted the workbook and retained all 72 sheets. The recovery bundle was verified, an extra synthetic packing payment was posted, then the bundle restored revision 111 and reproduced the corrected Dashboard. The restored workbook recorded the new generation. An independent comparison matched 575 raw and audit rows across the workbook, transfer snapshot, recovery bundle and restored database. |

Record final commands, outcomes and environment boundaries in [STATUS](STATUS.md#m14c--desktop-correction-and-reader-integration). Schedule the ignored `m11_reporting_perf` workload explicitly during M14d or M14e. CORR-01 and CAL-01 remain release blockers pending full release acceptance and owner sign-off.
