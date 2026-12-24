# M13e independent viewer verification

The owner authorized M13e on 24 December 2026 from the local M13d checkpoint based on published M12 commit `8600b30`. The review covers R10 and AC21. The source files are synthetic. The viewer accepts original M12 workbook format 2 and standalone SQLite schema 12. The release uses migration 0012 and the static production build in `viewer/dist/`.

## Independent financial and inventory parity

The native `--m12e` fixture posted a fresh dataset through the desktop IPC. It generated an original workbook and SQLite transfer snapshot at revision 101. The M12 checker compared 58 sheets and 498 raw and audit rows to the standalone SQLite files and the restored database. The independent source-row oracle reconstructs obligations and cash from source records, uses rational arithmetic for cumulative realised estimates, and reconciles stock from physical movements. The desktop M11 IPC also checked its named golden values. The viewer's fixture-backed tests compared both inputs with those values and the browser matrix compared actual report rows and values in both formats.

| Check | Independently reconciled result |
| --- | --- |
| Customer dues and advances | NPR 360.00 outstanding and 0.00 current advance. Alpha shows an interim NPR 100.00 advance after the July 22 receipt. |
| Multi-branch and regional dues | Alpha's two branches contribute once to East. East and West are NPR 150.00 each, NG is NPR 60.00 and Others is NPR 0.00. |
| Receipts, settlements, returns and refunds | NPR 1,660.00 cash received, NPR 50.00 waived, NPR 320.00 in return credits and NPR 60.00 in cash refunds. |
| Supplier payables, payments and advances | NPR 50.00 payable, NPR 950.00 actual cash paid and NPR 500.00 purchases in the period. NPR 150.00 of interim advance applies later. Current advance is NPR 0.00. |
| Sales and margin | Gross dispatch revenue NPR 2,190.00, net sales NPR 1,870.00, sales-based estimate NPR 302.50 and known realised estimate NPR 322.00. |
| Packing adjustment | NPR 75.25 in actual packing payments reduces the known realised estimate to NPR 246.75. The shoe and upper payments are reported separately. |
| Unknown cost | NPR 60.00 allocated cash with unknown estimate and one returned pair with unknown cost. |
| Shoe and upper production and settlement | 40 shoe pairs with 27 settled and 13 unpaid. 40 upper pairs with 22 settled and 18 unpaid. |
| Finished stock | Ivory has 3 cartons, 5 unpacked pairs, 4 damaged pairs and 65 sellable pairs. Black has a 3-pair shortage and −3 sellable pairs. White has 15 sellable pairs. |
| Materials and alerts | Tape purchases 3.500000 and manual use 2.500000, closing stock 4.250000 below minimum. Film manual use 1.000001 yields −0.500001, both negative and below minimum. Boxed carton stock is 9.000000. |
| BS, AD and fiscal periods | BS 2083-04-05 through 2083-04-08 matches AD 21–24 July. The bounded sales and known realised estimates are −NPR 100.00 and −NPR 28.00. The fiscal policy begins 2083-04-05. Through 20 August the packing-adjusted estimate is −NPR 103.25. |
| Brought forward and closing | Across customers the July range brings forward NPR 80.00 and closes at NPR 290.00. Current due remains NPR 360.00. |
| To current | Alpha clears on July 22 and starts at that receipt, with NPR 500.00 brought forward and NPR 150.00 closing. The viewer includes the subsequent M12 receipt metadata correction, so the audit-visible window has 51 rows. Beta kept its full history. |

The study uses the reviewed, supported posting rules. The exact leading-zero synthetic PAN was rendered in the customer detail. The large catalogue cost of 9,007,199,254,740,993 integer paisa rendered as NPR 90,071,992,547,409.93. Literal formula-like text survived import. The same selected catalogue item showed a decoded local photo from SQLite and an unavailable photo from Excel. SQLite transfers carry schema, revision and posting timestamps. Restore generation and export time are available only in the workbook. [Source-row oracle](../scripts/check-m11e-reconciliation.py) · [M12 workbook reconciliation](../scripts/check-m12e-reconciliation.py) · [M13a compatibility and limits](M13A_VERIFICATION.md#formats-and-limits)

## Defects and regressions

An interrupted app update left an empty cache for the failed release. The regression served one named build asset with HTTP 503 and observed the extra cache while the current dataset stayed loaded. Failed installation now removes its candidate cache. The next complete build waited for existing tabs to close and activated successfully. Firefox also demonstrated that its browser-managed update check can reach the local listener under network emulation. The viewer now reuses its existing registration and starts explicit update checks only while online. The final offline tests disconnected the listener as well as setting the browser offline.

The phone-sized navigation clipped module names inside a horizontal strip. The responsive viewer now uses a labelled module select with a 44-pixel touch target. Desktop retains the sidebar. The browser checks switch modules at 390 × 844 and 360 × 800 and verify that the document width stays inside the viewport.

An individual material alert could show only the negative-stock warning when stock was also below minimum. Both warnings now remain visible together. The report-page regression checks the synthetic film in both input formats. [Browser and negative-fixture runner](../viewer/tests/m13e-browser.cjs) · [App update regression](../viewer/tests/offline-smoke.cjs)

## Production security, privacy and offline checks

The browser review served the actual static output at a nested localhost path with the generated CSP response headers. Browser request events and the independent HTTP listener captured method, path and request body length. All HTTP traffic observed was same-origin GET for allowlisted code and assets, with zero request bodies. Local SQLite photo object URLs did not reach the server. The review recorded 39 actual HTTP requests from Chromium, 20 from Firefox and 16 from WebKit. The browser event traces recorded 72, 20 and 398 events, respectively, including cache-served resources and local blob URLs. For the offline phase, all three contexts reported offline and the HTTP listener was stopped. Fresh pages then opened the cached app and imported both local files.

The Chromium test rejected truncated workbook and SQLite files, incompatible workbook and SQLite versions, removed worksheets, missing IDs, malformed identifiers, a formula element, a document type, a 49 MiB file and a small ZIP that declared 97 MiB of expanded content. All failed replacements retained the previous dataset. Markup canaries in both formats appeared as text. No corresponding image or script node appeared and the host saw no canary request. A real in-progress large import was cancelled successfully. The test then replaced the current dataset, opened subsequent report pages and cleared it. The update regression covered an incomplete install and a successful update across two open tabs.

Browser inspection checked local storage, session storage, cookies, IndexedDB, the origin-private file-system root where exposed, service worker registrations and cache keys. The theme preference was the only application value written to browser storage. The ten cached paths consisted of the entry HTML, main script, CSS, worker, font, WASM, manifest and three install icons. Cache contents were checked before import, with data loaded and after clearing and reopening. Review traces and the browser screenshots are retained in `src-tauri/target/m13e-verification/browser/`.

## Browser and mobile evidence

Browser runs use isolated Linux profiles. The screenshots contain only synthetic data.

| Environment | Scope |
| --- | --- |
| Chromium 159.0.8154.58 | Desktop, 390 × 844 and 360 × 800 layout, touch-enabled 360 × 800 emulation, negative files, cancellation, large data, offline and app update. |
| Firefox 159.0, Playwright build 1572 | Desktop and both phone-sized viewports, two input formats, report checks, storage and offline reopening. |
| WebKit 27.2, Playwright build 2388 on Linux | Desktop and both phone-sized viewports, two input formats, report checks, storage and offline reopening. Linux WebKit did not expose a touch sensor in this environment. |
| Physical iPhone Safari and Android | Pending. M15 retains physical iPhone Safari and owner-operated acceptance. |

![Chromium desktop overview with synthetic balances](evidence/m13e/desktop-overview.png)

![Linux WebKit at a 390 by 844 iPhone 13-sized viewport](evidence/m13e/iphone-13-webkit-viewport.png)

![Chromium at an Android-sized touch viewport](evidence/m13e/android-touch-emulated.png)

## Performance

The desktop performance profile reached revision 6,735 using ordinary service writes. It had 240 customers, 4,800 dispatches, 960 receipts, 576 purchases and 60 production days. The native workbook export succeeded. A second consistency check used the SQLite backup API from the command line to create the paired standalone stress image in DELETE journal mode. SQLite integrity and foreign keys passed. The independent comparison matched all 38,152 raw and audit rows and 5,760 customer activity rows. The primary revision-101 pair used the app's native snapshot action. The additional attempt to use the native transfer action on the large fixture exceeded the test window after workbook export. No large native transfer completion time is claimed.

The Chromium runner times from file selection through the ready state and samples the main thread with a 16 ms interval. Linux process-tree proportional set size (PSS) is sampled at roughly 100 ms and includes the browser, renderer and workers. The peak is the largest observed sample. Both formats used the replacement path with a previous valid dataset present. These figures are local measurements.

| Input | Bytes | Ready | Page timer | Baseline PSS | Peak PSS | Increase |
| --- | ---: | ---: | --- | ---: | ---: | ---: |
| XLSX | 1,960,688 | 4.48 s | 281 ticks, 33 ms max gap | 568.3 MiB | 703.8 MiB | 135.5 MiB |
| SQLite | 9,547,776 | 1.89 s | 118 ticks, 33 ms max gap | 665.9 MiB | 736.8 MiB | 70.9 MiB |

The native benchmark exported the workbook in 11.96 seconds. The viewer paginated all 5,760 customer activity rows into pages of 100. Browser process peaks are Linux evidence. The physical mobile memory limit and home-screen installation remain unverified.

## Reproduction

Run commands from the repository root. Use isolated Linux native runner prerequisites from the M12 report. When system Xvfb is available, omit its explicit assignment. [Native prerequisites and M01–M12 command list](M12E_VERIFICATION.md#reproduction)

```sh
export GLF_M02_XVFB="$PWD/src-tauri/target/m08-verification/native-tools/usr/bin/Xvfb"
export GLF_M02_WINDOW_ATTEMPTS=230 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe
bash scripts/check-m02-native.sh --m12e

export GLF_M13_FIXTURE="/path/printed/by/the/runner/m11e/data/com.goodluckfootwear.erp/database"
review_cases=$(mktemp -d /tmp/glf-m13e-cases.XXXXXXXX)
python3 viewer/tests/m13e-fixtures.py "$GLF_M13_FIXTURE" "$review_cases"
python3 viewer/generate-contract.py --check
npm run viewer:lint
npm run viewer:test
npm run viewer:build
npm run format:check
VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000
```

Use the isolated driver and its matching browser builds. The browser runner starts its own local HTTP listener and writes evidence to the supplied directory. A supported Playwright Linux distribution supplies the WebKit runtime libraries. On this CachyOS host, the Ubuntu fallback needed compatible ICU 74 and libxml2 libraries extracted for the test browsers. System packages were left in place. The Playwright Linux wrapper loads its own `sys/lib` directories. The local fallback used Ubuntu ICU 74 and libxml2 plus the libbacktrace and JPEG XL libraries supplied by the test bundle. [Ubuntu ICU package](https://packages.ubuntu.com/noble/amd64/libicu74/download) · [Ubuntu XML package](https://packages.ubuntu.com/noble/amd64/libxml2/download)

```sh
driver=$(mktemp -d /tmp/glf-m13e-driver.XXXXXXXX)
export PLAYWRIGHT_BROWSERS_PATH=$(mktemp -d /tmp/glf-m13e-browsers.XXXXXXXX)
npm install --prefix "$driver" --save-exact --ignore-scripts --no-audit --no-fund playwright-core@1.65.2
"$driver/node_modules/.bin/playwright-core" install firefox webkit
export NODE_PATH="$driver/node_modules"
evidence=src-tauri/target/m13e-verification/browser
for engine in chromium firefox webkit; do
  GLF_M13_ENGINE="$engine" node viewer/tests/m13e-browser.cjs "$GLF_M13_FIXTURE" "$review_cases" "$evidence"
done
node viewer/tests/offline-smoke.cjs "$GLF_M13_FIXTURE"
```

To repeat the preceding-stage browser smoke, run the production preview in one terminal and the smoke script in another.

```sh
npm run viewer:preview -- --host 127.0.0.1 --port 4174 --strictPort
NODE_PATH="$driver/node_modules" node viewer/tests/browser-smoke.cjs "$GLF_M13_FIXTURE"
python3 scripts/check-doc-links.py
git diff --check
```

For the performance pair, set the profile variable from the Rust test output and the database variable from the native export runner. Select the SQLite backup output into the same synthetic profile. The `--m11e-perf` mode independently exercises the desktop report workload. The browser runner takes the optional stress fixture path from the environment.

```sh
GLF_M11E_KEEP_PROFILE=1 CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --test m11_reporting_perf -- --ignored --nocapture
export GLF_M11E_PERF_PROFILE="/path/from-the-Rust-fixture"
bash scripts/check-m02-native.sh --m11e-perf
bash scripts/check-m02-native.sh --m12e-perf
export GLF_M13E_PERF_FIXTURE="/path/from-m12e-perf/m11e-perf/data/com.goodluckfootwear.erp/database"
sqlite3 -readonly "$GLF_M13E_PERF_FIXTURE/erp.sqlite3" ".backup '$GLF_M13E_PERF_FIXTURE/backups/erp-v0012-r6735-review.sqlite3'"
sqlite3 "$GLF_M13E_PERF_FIXTURE/backups/erp-v0012-r6735-review.sqlite3" 'PRAGMA journal_mode=DELETE; PRAGMA integrity_check; PRAGMA foreign_key_check; SELECT revision FROM data_state;'
python3 - "$GLF_M13E_PERF_FIXTURE" <<'PYTHON'
import sqlite3, sys
from pathlib import Path
from runpy import run_path

fixture = Path(sys.argv[1]).resolve()
checks = run_path('scripts/check-m12e-reconciliation.py')
book = checks['workbook'](fixture / 'exports/good-luck-footwear.xlsx')
snapshot = fixture / 'backups/erp-v0012-r6735-review.sqlite3'
with sqlite3.connect(snapshot.as_uri() + '?mode=ro', uri=True) as connection:
    assert checks['raw_reconciliation'](connection, book) == 38152
    assert connection.execute('SELECT revision FROM data_state').fetchone() == (6735,)
assert (len(book), len(book['Sales History']) - 1, len(book['Customer Ledger']) - 1) == (58, 4800, 5760)
PYTHON
GLF_M13_ENGINE=chromium node viewer/tests/m13e-browser.cjs "$GLF_M13_FIXTURE" "$review_cases" "$evidence"
```

## Desktop regression

The complete automated `scripts/check-m02.sh` command exited 0 on the final candidate. It ran 64 frontend tests and 153 Rust tests, formatting, ESLint, TypeScript, Clippy, calendar and Obsidian checks, and the unbundled Linux desktop release build. The desktop opt-in performance test ran separately. Vite emitted its existing desktop chunk-size advisory. Viewer lint, TypeScript, production build, the seven fixture-backed tests, generated contract check and documentation checks also passed.

The following native modes exited 0 on the Linux desktop. The cumulative `--m07e` run was interrupted after the shell, master, opening, production and M07 workspace checks and the M06 integration check had passed. The dedicated `--m07e-oracle` and `--m06e-only` continuations exited 0 and covered the accounting oracle, dispatch history and shortage review.

| Native scope | Modes that completed |
| --- | --- |
| Earlier account and dispatch review | `--m07e-oracle`, `--m06e-only` |
| Returns, wages and materials | `--m08d`, `--m08e-receipt`, `--m09d`, `--m09e`, `--m10d`, `--m10e` |
| Reports and document exports | `--m11a-ipc`, `--m11-workspace`, `--m11e`, `--m11e-perf` |
| Export, backup, restore and interruptions | `--m12a-ipc`, `--m12c-ipc`, `--m12d-ipc`, `--m12d-workspace`, `--m12e`, `--m12e-faults`, `--m12e-workspace`, `--m12e-perf` |

Independent checks reconfirmed the M11 PDF and PNG pages and the M12 interrupted-restore safety image. Logs are in `src-tauri/target/m13e-verification/logs/`. For exact native substitutions and the independent document and SQLite checks, see the [M12 native reproduction commands](M12E_VERIFICATION.md#reproduction). Run native modes serially because they use a shared loopback port. The desktop platform was Linux.

```sh
for mode in --m07e-oracle --m06e-only --m08d --m08e-receipt --m09d --m09e --m10d --m10e --m11a-ipc --m11-workspace --m11e --m12a-ipc --m12c-ipc --m12d-ipc --m12d-workspace --m12e-faults --m12e-workspace; do
  bash scripts/check-m02-native.sh "$mode" || exit
done
```

## Hosting and handover

For a separately approved release, serve only `viewer/dist/` over HTTPS and apply the generated `_headers` to the HTML and assets. Use an origin or canonical directory URL with a trailing slash, serve WASM as `application/wasm` and keep the service-worker script revalidatable. [Owner transfer, offline and static-host instructions](VIEWER_GUIDE.md)

The owner approved M13 as a development checkpoint for GitHub `main`. CAL-01 and CORR-01 remain mandatory production release requirements. Physical iPhone Safari and Android verification remain pending. Personal end-to-end acceptance remains deferred to M15. Public website deployment and M14 require separate authorization.
