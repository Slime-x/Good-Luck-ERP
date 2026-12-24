# M13a viewer import and reporting verification

The owner authorized M13a after M12 publication. On 23 December 2026, the clean local `main` and GitHub `main` matched `8600b300160e7fb0e124c7e8c5ea36cbee808fd1`. This checkpoint covers the import and reporting foundation under R10 and AC21. SQLite remains at migration 0012.

## Formats and limits

| Input | Accepted | Metadata and available data |
| --- | --- | --- |
| Excel | Original M12 workbook format 2 with schema 12, 58 named sheets and literal text cells | Exact revision, profile UUID, restore generation and UTC export time. All raw export tables and audit rows. Product photo bytes are unavailable. |
| SQLite | Application ID `0x474C4645`, schema 12, standalone DELETE-journal snapshot and exact published table, index, view and trigger definitions | Exact revision from `data_state`, original UTC posting times and normalized embedded PNGs. The standalone M12 image has no profile UUID, restore generation or export timestamp. These fields are unavailable in the viewer. |

Use the desktop exporter to create a new file if the viewer reports an incompatible format. Independently edited Excel files, recovery directories and live WAL files are outside the import contract. The XLSX readers validate the raw sheet column layout, exact text values, relationships, primary and unique keys, generated fields and table constraints. The readable sheets are checked for safe worksheet structure and are excluded as sources of business totals. Format 2 long text is reassembled from its indexed continuations. SQLite checks the exact schema catalog before running integrity and foreign-key checks. Both readers check record identifiers, required values, cross-table links and audit revisions.

The viewer accepts up to 48 MiB per file, 80 ZIP members, 96 MiB of declared and streamed decoded workbook XML, 125,000 rows per sheet or table, 250,000 rows and 2.5 million cells across an import, 500,000 shared strings, 24 Mi UTF-16 code units in the retained text budget and 8 MiB of SQLite photo bytes. SQLite workbook constraint checking uses a private in-memory database with a 64 MiB page limit. These are admission and retention limits for the importer. Browser process memory also includes structured rows, indexes, projection rows, parser buffers, the WASM heap and the last successful dataset during replacement. The loader permits one pending worker and one active dataset worker. It terminates the pending worker on cancel or after 90 seconds and retains the last valid dataset through rejection. Clearing data terminates both workers.

The browser input is opened by file signature in a dedicated module worker. The SQLite engine uses a read-only deserialized image, an authorizer, defensive mode, trusted schema off, and disabled extensions, views, triggers and attachments. The OPFS and key-value VFS configurations are disabled. Workbook formula elements, document types, unexpected ZIP parts and external workbook relationships are rejected. User text is passed as values and rendered as text. All code and WASM come from the static build. The stage includes a small import surface for verification. Responsive navigation, business report screens and offline assets are separate authorized stages.

## Shared golden results

The native M12e runner seeded the existing independent M11 fixture by posting through the desktop IPC. It produced a matching format-2 workbook and transfer snapshot at revision 101. The Python source-row oracle recalculated cash, allocations, estimated and realised margin, supplier accounts and physical stock. The browser and desktop tests now share the same expected values. [Golden fixture](../scripts/fixtures/m11e-report-golden.json) · [M11 evidence](M11E_VERIFICATION.md) · [M12 evidence](M12E_VERIFICATION.md)

The viewer parity test matched the two formats across all imported raw records and all-time and date-bounded projections. It checked the following desktop results.

| Result | Value |
| --- | --- |
| Customer and supplier current due | NPR 360.00 and NPR 50.00, respectively |
| Customer due on 21–24 July | NPR 80.00 brought forward and NPR 290.00 closing |
| Net sales, sales-based and known realised estimates | NPR 1,870.00, NPR 302.50 and NPR 322.00 |
| Packing-adjusted known realised estimate | NPR 246.75 after NPR 75.25 in actual packing cash |
| Unknown historical cost | NPR 60.00 of allocated cash and one returned pair tracked separately |
| Shoe and upper pair totals | 40 each with 13 shoe and 18 upper pairs unpaid |
| Finished stock | Ivory at 60 packed, 5 unpacked and 4 damaged pairs. Black at −3 sellable pairs. |
| Material stock | Tape at 4.250000, film at −0.500001 and boxed cartons at 9.000000 |

The same fixture verifies the two Alpha branches count once in East, Alpha’s To current history starts at the latest clearance, and Beta keeps full history. The July range resolves identically in BS and AD. The custom fiscal policy starts on 2083-04-05 and yields a packing-adjusted estimate of −NPR 103.25 through 20 August. Both inputs preserve the 9,007,199,254,740,993-paisa catalogue cost, leading-zero PAN and formula-like literal text.

## Reproduction

Run from the repository root. The native command uses a temporary synthetic profile and prints its directory. The workbook, snapshot and browser profile stay out of Git. The runner needs the repository's debug and Linux release desktop builds. Omit the Xvfb path assignment if the system provides Xvfb on `PATH`.

```sh
CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline

GLF_M02_WINDOW_ATTEMPTS=230 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe \
  GLF_M02_XVFB="$PWD/src-tauri/target/m08-verification/native-tools/usr/bin/Xvfb" \
  bash scripts/check-m02-native.sh --m12e

export GLF_M13_FIXTURE="/path/printed/by/the/runner/m11e/data/com.goodluckfootwear.erp/database"
python3 viewer/generate-contract.py --check
npm run viewer:lint
npm run viewer:test
npm run viewer:build
npm run viewer:preview -- --host 127.0.0.1 --port 4174 --strictPort
```

Use the separate viewer config. Set `GLF_M13_FIXTURE` to run the actual M12 parity and file mutation cases. Without it the suite runs the format, size, calendar and worker lifecycle tests, with the M12 file tests skipped. With the preview running, select the original workbook, try a damaged replacement, then select the transfer snapshot. Confirm that revision 101 stays available after rejection, SQLite shows unavailable generation and time, and Clear data removes the dataset. The same browser check runs with system Chromium and a separately installed Playwright driver.

```sh
browser_driver=$(mktemp -d /tmp/glf-m13-browser-driver.XXXXXXXX)
npm install --prefix "$browser_driver" --save-exact --ignore-scripts --no-audit --no-fund playwright-core@1.65.2
NODE_PATH="$browser_driver/node_modules" node viewer/tests/browser-smoke.cjs "$GLF_M13_FIXTURE"
VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000
python3 scripts/check-doc-links.py
git diff --check
```

## Linux evidence and stage boundary

The fresh `--m12e` run exited 0. The independent checker matched 498 raw and audit rows across three standalone images and the restored database. The viewer tests passed all six cases with the fixture set, including altered schema, invalid identifiers or missing fields, unsupported versions, truncation, missing sheets, formulas, file and expanded ZIP size, replacement, cancellation, and clearing. Viewer TypeScript, ESLint and the static production build passed.

Chromium 159 loaded the real static production build over localhost. On the final build the workbook took 0.82 seconds and the SQLite replacement 0.21 seconds from file selection to the ready message on this machine. The trace contained only same-origin GET requests for the page, CSS, JavaScript, worker and WASM and had zero request bodies. Browser storage inspection found zero local or session storage entries, IndexedDB databases, Cache Storage entries and service-worker registrations. The damaged file retained the previously selected workbook and the Clear data button worked via keyboard. The separate synthetic M12e performance workbook had 6,735 revisions and 4,800 dispatches. Passing its file path as `GLF_M13_PERF_WORKBOOK` to the browser check produced a 3.86-second import, 241 timer ticks, and a 20 ms maximum observed gap on the 16 ms page timer. Measurements are local observations, including browser automation. Peak process memory, Firefox, WebKit, actual iPhone Safari, Android, responsive layout, offline behavior and release-level privacy verification remain separate. CAL-01 and CORR-01 remain open. Owner-operated acceptance remains at M15.

The full automated desktop regression exited 0 with 64 frontend and 153 Rust tests, calendar and contrast checks, formatting, ESLint, TypeScript, Clippy and the unbundled Linux release build. The opt-in Rust performance fixture was skipped by that standard command. Vite reported the existing desktop chunk-size advisory. The native M12e fixture and the browser workload above ran separately.
