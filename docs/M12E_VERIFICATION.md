# M12e independent export and disaster-recovery verification

The CachyOS Linux review used kernel 7.3.7-2 x86_64, GTK 3.24.52, WebKitGTK 2.54.4 and LibreOffice Calc 26.8.3.1. The owner authorized M12e on 23 December 2026 from the verified, uncommitted M12d checkpoint on `main` at `ce87692`. R10, AC19 and AC20 govern the review. AC15 covers migration and restore regressions. Every generated file and restore in this review uses an isolated synthetic profile. The development checkpoint uses database schema 12, workbook format 2 and recovery bundle format 2.

M12e passed the 20 approved scenarios within the Linux scope and the fault-injection limits described below. CAL-01 and CORR-01 remain open. The owner-operated acceptance stays at M15.

## Independent reconciliation and workbook editing

The native WebView posted the existing cross-module fixture through normal Rust IPC. It included multi-branch customers, opening receivables and payables, dispatches, receipts, waivers and advances, returns and refunds, production, explicit wage coverage and department payments, supplier purchases and cash, material consumption and stock alerts. The test also posted a customer-specific price, a leading-zero phone number and a receipt metadata correction that retained the original event ID. Four additional synthetic articles exercised literal names, a catalogue cost above JavaScript's safe integer range in paisa and a normalized PNG. Those four quick commits shared one export attempt.

The Python checker decoded the actual XLSX from OOXML with the standard library and opened SQLite read-only. It matched each exported source row and every Audit row against SQLite, checked frozen headers and autofilters, and rejected formulas in any sheet. The existing independent source-row oracle replays face amounts, allocations and return effects using integer and rational arithmetic. It derives the known realised margin without reading stored margin deltas. The Excel comparison covers the worksheet values and the independent source totals.

| Reconciled figure | Result |
| --- | ---: |
| Gross dispatch revenue | NPR 2,190.00 across 50 dispatches |
| Dispatch cost estimate | NPR 1,627.50 |
| Return credits and recovered sellable cost | NPR 320.00 and NPR 60.00 |
| Net sales after returns | NPR 1,870.00 |
| Customer cash receipts and refunds | NPR 1,660.00 and NPR 60.00 |
| Customer outstanding by East, West and NG | NPR 150.00, NPR 150.00 and NPR 60.00 |
| Customer outstanding and advance | NPR 360.00 and NPR 0.00 |
| Supplier payable and advance | NPR 50.00 and NPR 0.00 |
| Sales-based and known realised estimates | NPR 302.50 and NPR 322.00 |
| Cash and returned pairs with unknown cost | NPR 60.00 and 1 pair |
| Actual packing payment and known realised less packing | NPR 75.25 and NPR 246.75 |
| Finished shoe production and unpaid pairs | 40 and 13 |
| Upper production and unpaid pairs | 40 and 18 |
| Finished Ivory inventory | 3 cartons, 5 unpacked, 65 sellable and 4 damaged pairs |
| Finished Black and White sellable balance | −3 and 15 pairs |
| Tape, film and boxed carton stock | 4.250000, −0.500001 and 9.000000 units |

All 58 worksheets passed, including 43 allowlisted source tables and Audit. The workbook kept the leading-zero synthetic PAN `000000971` and the four literal prefixes `=`, `+`, `-` and `@`. It represented the large catalogue cost as the exact string `9007199254740993` in paisa. The actual receipt correction retained the literal `@M12E corrected note`. The Rust test also verifies all four prefixes in receipt notes. LibreOffice opened the 58 sheets, wrote a different balance into an independent XLSX copy, saved it and reopened it. The managed workbook and logical SQLite dump retained their original bytes and digest, respectively.

## Recovery evidence

The development WebView produced the revision-101 workbook, a transfer image and a format-2 local recovery directory. It copied the recovery directory to a marked synthetic external destination. The application was open and its authoritative database remained in WAL mode when the three independent standalone images opened with DELETE journaling. The checker matched all 498 raw and audit rows in the workbook against each SQLite image and the restored database. It also checked the embedded PNG, manifest sizes and hashes, and the saved shell theme. The external SQLite image was byte-identical to the local one.

The fixture posted two additional packing transactions, restored the revision-101 external bundle, and posted again. After the last discarded reference `WAGE-83/0005` the application issued `WAGE-83/0006`. A second, local restore returned the live database to revision 101 and generated a workbook at restore generation 2. The read-only source oracle reconciled the restored balances, margin, stock and production described above. The safety history preserved the later active states.

The Rust recovery case restored the saved fiscal start day after a later policy change and independently recovered the embedded PNG.

The AC15 migration test injected a failed DDL sequence while opening a populated schema-1 fixture. The prior schema and revision remained intact. The independent pre-migration image opened as schema 1, revision 1. After a successful upgrade and another business transaction, the restored pre-failure image became schema 12, revision 1, with the revision-2 safety copy preserved.

## Defects found and fixed

External delivery kept a persisted receipt and previously used only the receipt and the existence of its target directory after app restart. Corrupting the delivered image without changing its size reproduced a healthy external status with unusable bytes. The scheduler now revalidates a previously delivered bundle once on startup and again after a failed destination check before clearing the error. The regression also covers reconnecting a changed image under the same destination marker. A clean local copy remains independently verifiable throughout.

Changing export settings during a pending debounce previously let the worker consume the settings wakeup and start its only attempt with the superseded configuration. The publication guard discarded that candidate, leaving status at **Running** and the new destination without a workbook. The worker now reads the current configuration after draining the debounced batch. The regression reproduced the timeout with the old worker and now verifies that the selected folder receives the initial current workbook.

## Fault and interruption evidence

| Case | Fault or interruption observed | Result |
| --- | --- | --- |
| Inaccessible output folder | Linux directory permissions in the Rust export-worker regression. The test has a separate obstruction branch for runners that bypass modes. | A committed post remained visible in SQLite, the primary workbook stayed usable, and the retry published the new revision when access returned. |
| Primary filename obstruction | The native runner held the prior workbook and occupied the primary name with a directory. A focused Rust regression separately injected a rejected atomic replacement while the existing workbook stayed at its primary path. | The real alternate opened at the latest revision. Removing the obstruction let the worker publish automatically. In the injected replacement case the primary opened at the previous revision throughout the failure. |
| Full export destination | Linux test shim returned ENOSPC when flushing the unpublished XLSX. | The revision-4 post committed while the revision-3 primary remained byte-identical. Disarming the error let the running worker publish revision 4. |
| Interrupted export | SIGKILL in the development desktop process at the staged XLSX flush before publication. | The revision-5 primary and the staged revision-6 XLSX both opened independently. The primary remained byte-identical to the copy taken just before the crash point. Restart caught up to revision 6. |
| External destination unavailable, reconnect and retention | Rust synthetic drive detached and restored by filesystem renames. The test advances the scheduler clock. | The local image remained verified. No recovery directory appeared at the substitute path. Retry delivered to the original marker, automatic versions rotated, and the manual version remained verified. |
| External destination full | Linux test shim returned ENOSPC when flushing the copied database inside the external staging directory. | The local backup stayed verified and the external destination had no published SQLite image from the failed copy. Retry delivered a byte-identical revision-6 image, independently opened by SQLite. |
| Corrupt or unsafe recovery data | Mutated SQLite and settings contents, unsafe manifest path, oversized image, and a traversing snapshot selector. A separate injected SQLite write-lock conflict exercised live replacement failure. | The verifier rejected the files or the activation failed. The active state was unchanged and the retained safety copy remained available. |
| Interrupted restore | SIGKILL in the development desktop process just before the fourth write to the live restore destination WAL, after staging, confirmation and the safety copy. | SQLite reopened the original revision 6 with integrity and foreign keys intact. The safety bundle independently opened at revision 6. The restarted app published a usable workbook. Its complete logical SQLite dump matched the safety image. |
| Delayed publication | A test publishes correctly written newer and older candidates out of order, then pauses a real workbook candidate on a separate thread across restore and releases it after the restored workbook publishes. | The older candidate failed to replace the newer primary in both attempts. The restored generation and workbook stayed current. |

The injected ENOSPC and atomic replacement rejection exercise the production error paths. The abrupt interruptions terminate real Linux processes, with no graceful application shutdown. Verification covers Linux. Windows, macOS, Microsoft Excel sharing locks, physical external drives and drive removal, exhausted devices, hardware power failure and physical printers remain untested.

## Workload and responsiveness

The retained synthetic profile reached revision 6,735 through ordinary service writes. It has 240 customers, 4,800 dispatches, 960 receipts, 576 material purchases and 60 production days. Seeding took 225.47 seconds on the review machine. The final native performance mode copied that marked profile with the SQLite backup API and published a 1,960,355-byte XLSX. The manual export took 11,773 ms in the development WebView, with a simultaneous Overview read and status polling. The 16 ms GUI timer delivered 589 ticks and the maximum observed gap was 29 ms. The initial candidate took 13,757 ms with a 37 ms maximum gap. These are local observations including workbook validation and publication. The independent ZIP and XML check opened the final workbook and found all 58 sheets, 4,800 sales rows and 5,760 customer activity rows.

## Automated and native regression

The standard suite exited 0 with 64 frontend tests in 27 files, 153 Rust tests, formatting, ESLint, TypeScript, Clippy with warnings denied, and the unbundled Linux release build. It also passed the calendar and Obsidian contrast fixtures. Cargo and dependency resolution ran offline. The standard run excludes the opt-in performance workload, which ran separately. Vite printed its existing chunk-size advisory. The separate Linux development build exited 0.

The focused artifact suite passed all 14 tests. It covers exact workbook representations, destination changes during debounce, a rejected replacement against a real primary workbook, delayed publication, verified reconnect, unsafe stage rejection and real restored SQLite state. The case for the late migration failure also passed separately.

The release workspace ran manual export, backup and guided restore using the keyboard and pointer in both Obsidian themes. Each manual export produced a fresh workbook that independently opened at the current generation. Each manual backup and restore safety image passed SQLite verification. Both restores reopened Overview at revision 3 with the NPR 20.01 customer balance. Light reached generation 2 and dark reached generation 3. The review dialogs and Overview were visually inspected from the runner’s four screenshots, retained under `src-tauri/target/m12e-verification/screenshots/`. WebKitGTK intermittently omitted visible export status text from its accessibility tree. The runner verifies the resulting files and SQLite contents following the native actions.

All 19 Linux native modes in the table exited 0 on the final application build. Logs and exit codes are under `src-tauri/target/m12e-verification/logs/`. An earlier grouped run ended while starting M07e. The dedicated run passed after the opening-account fixture was updated to reach the customer picker by keyboard focus in the expanded Data & backups panel.

| Native runner modes | Exit | Coverage |
| --- | ---: | --- |
| `--m07e` | 0 | M01–M07 shell, SQLite lock and reopen, master data, opening balances, stock, production, dispatch and customer accounting. |
| `--m08d`, `--m08e-receipt` | 0 each | Returns, refunds, receipt corrections, replacement allocations, reopened history and advances. |
| `--m09d`, `--m09e` | 0 each | Wage payments, coverage, packing, corrected totals and restart. |
| `--m10d`, `--m10e` | 0 each | Supplier and material workflows, replay, stock, restart and snapshot reconciliation. |
| `--m11a-ipc`, `--m11-workspace`, `--m11e`, `--m11e-perf` | 0 each | Reporting, drill-through, native PDF/PNG save, and the 5,760-row report workload. |
| `--m12a-ipc`, `--m12c-ipc`, `--m12d-ipc`, `--m12d-workspace` | 0 each | Artifact IPC, external delivery, stale confirmation checks and guided restore. |
| `--m12e`, `--m12e-faults`, `--m12e-workspace`, `--m12e-perf` | 0 each | Independent reconciliation, file failures and process crashes, light and dark themes, and the large XLSX workload. |

The separate M11d checker passed two A4 PDFs and five PNG pages with 52 distinct references per PDF. The M11e checker independently verified the revision-94 activity and five PDF pages with their matching PNG pages.

## Owner backup and recovery procedure

1. Open **Data & backups**. Use **Backup now** before a major change or before moving the computer. Wait for the confirmation and check that the latest verified local backup shows the expected revision and time.
2. For a second copy, enter an existing folder on your backup drive in **External drive folder path** and select **Save backup settings**. Before ejecting the drive, check that **Latest verified external backup** shows the expected revision and time and the external copy warning has cleared. If delivery fails, keep the local backup and reconnect the same drive. Check its write access and available space. The app retries while open. If a copy lost integrity, use **Backup now** to create a fresh version and retain earlier copies for review.
3. Keep copies of the complete recovery folder, including `manifest.json`, `database.sqlite3` and `settings.json`. Use **Create SQLite transfer snapshot** when you need a standalone data image. Use a recovery bundle when you need the database and its saved theme together.
4. Finish or discard draft entries before restoring. Find the required backup in **Data & backups** and use **Verify** or **Review restore**. Compare the backup date and revision to the currently active database. Record the safety backup ID shown in the review. It contains the data the app is about to replace.
5. When you are ready to proceed, type `RESTORE` and select **Restore database**. Wait for the Overview confirmation and check a recent transaction and its balance. If the active revision changed while you were reviewing, start the review again to create a current safety copy. If you selected the wrong point in time, use the recorded safety bundle through the same review.
6. If the ERP cannot open, keep the original data directory and recovery media intact. Arrange recovery in a separate clean profile so the original files remain available for inspection.

The default automatic interval is 24 hours while the app is open, with 14 automatic versions retained. Manual and safety backups remain available under their own history entries. Your independent Excel copies can be edited in Calc or Excel. The ERP continues to use SQLite for posting and recovery.

## Reproduction

Use a Linux workstation with the native runner dependencies, LibreOffice and its Python UNO bindings. On the review machine, the bundled Xvfb extraction path was available. Omit `GLF_M02_XVFB` if system Xvfb is already on `PATH`.

```sh
VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000
CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline
CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --lib db::artifacts
CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --lib ac01_failed_migration_rolls_back_ddl_and_data
GLF_M11E_KEEP_PROFILE=1 CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --test m11_reporting_perf -- --ignored --nocapture

export GLF_M11E_PERF_PROFILE="/path/printed/by/the/performance/test"
export GLF_M02_XVFB="$PWD/src-tauri/target/m08-verification/native-tools/usr/bin/Xvfb"
export GLF_M02_WINDOW_ATTEMPTS=230 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe
bash scripts/check-m02-native.sh --m12e
bash scripts/check-m02-native.sh --m12e-faults
bash scripts/check-m02-native.sh --m12e-workspace
bash scripts/check-m02-native.sh --m12e-perf
GLF_M02_WINDOW_ATTEMPTS=100 bash scripts/check-m02-native.sh --m07e
for mode in --m08d --m08e-receipt --m09d --m09e --m10d --m10e --m11a-ipc --m11-workspace --m11e --m11e-perf --m12a-ipc --m12c-ipc --m12d-ipc --m12d-workspace; do
  bash scripts/check-m02-native.sh "$mode" || exit
done
python3 scripts/check-doc-links.py
git diff --check
```

Set `m11_workspace_probe` and `m11_review_probe` to the paths printed by `--m11-workspace` and `--m11e` to repeat the independent earlier document checks.

```sh
python3 scripts/check-m11d-artifacts.py "$m11_workspace_probe/m11d/data/com.goodluckfootwear.erp/reports"
m11_review_dir="$m11_review_probe/m11e/data/com.goodluckfootwear.erp"
python3 scripts/check-m11e-reconciliation.py "$m11_review_dir/database/erp.sqlite3" "$m11_review_dir/reports"
```

Keep the paths printed by the native runner for reviewing the workbook files, safety manifests, fault markers and theme screenshots. Each mode uses a new temporary profile. Set `probe` to the profile directory printed by `--m12e` to rerun the independent and LibreOffice checks. Give Calc a fresh output folder for each run.

```sh
artifact_dir="$probe/m11e/data/com.goodluckfootwear.erp/database"
python3 scripts/check-m12e-reconciliation.py "$artifact_dir" "$probe/external/Good Luck Footwear Recovery"
python3 scripts/check-m12e-office.py "$artifact_dir" "$probe/office-repeat"
```

Set `fault_probe` to the directory printed by `--m12e-faults` to compare the recovered database with the safety image after the interrupted restore.

```bash
fault_dir="$fault_probe/m12a/data/com.goodluckfootwear.erp/database"
safety_image=("$fault_dir"/recovery/backup-safety-*/database.sqlite3)
test "${#safety_image[@]}" -eq 1
cmp <(sqlite3 -readonly "$fault_dir/erp.sqlite3" .dump) <(sqlite3 -readonly "${safety_image[0]}" .dump)
```

Set `perf_probe` to the isolated directory printed by `--m12e-perf` to independently inspect its result.

```sh
perf_book="$perf_probe/m11e-perf/data/com.goodluckfootwear.erp/database/exports/good-luck-footwear.xlsx"
python3 - "$perf_book" <<'PY'
from pathlib import Path
from runpy import run_path
from sys import argv

book = run_path('scripts/check-m12e-reconciliation.py')['workbook'](Path(argv[1]))
assert dict(book['Metadata'][1:])['dataRevision'] == '6735'
assert (len(book), len(book['Sales History']) - 1, len(book['Customer Ledger']) - 1) == (58, 4800, 5760)
PY
```

## Handover

The owner approved M12 as a verified development checkpoint and authorized `Complete M12 automatic exports, backups and recovery` on GitHub `main`. The publication review confirmed the evidence for M12's R10 scope, AC19 and AC20, and the AC15 recovery regressions. The read-only workbook and SQLite reconciliation and all 14 focused artifact tests passed again. M13 requires separate authorization.
