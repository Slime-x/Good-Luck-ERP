# M13b–M13d viewer verification

The owner approved M13a and authorized M13b, M13c and M13d in order. R10 and AC21 govern this checkpoint. The work starts from the reviewed M13a worktree on published M12 commit `8600b30` and uses schema 12 and workbook format 2.

## M13b responsive viewer

The production build passed the Chromium 159 check on Linux. The desktop test opened Excel by keyboard, rejected a damaged replacement while retaining the current dataset, replaced it with SQLite, switched both Obsidian themes, searched the stock alerts, inspected the snapshot status, and cleared data by keyboard. The 390 × 844 and 360 × 800 viewport checks found no page overflow on Overview and Stock alerts. These are desktop browser emulations. Physical mobile hardware remains outside this stage's evidence.

`npm run viewer:lint`, `npm run viewer:build`, `python3 scripts/check-obsidian.py`, the six `npm run viewer:test` checks with the M12 fixture, and the Chromium smoke command below passed. Chromium observed one theme preference entry and no IndexedDB, business-data storage, or requests outside the local build.

```sh
export GLF_M13_FIXTURE="/path/printed/by/the/runner/m11e/data/com.goodluckfootwear.erp/database"
npm run viewer:build
npm run viewer:preview -- --host 127.0.0.1 --port 4174 --strictPort
```

With the preview running, run the browser check in another terminal. The driver is the same temporary Playwright install documented in the M13a reproduction. [Synthetic exports and browser prerequisites](M13A_VERIFICATION.md#reproduction)

```sh
NODE_PATH="$browser_driver/node_modules" node viewer/tests/browser-smoke.cjs "$GLF_M13_FIXTURE"
```

## M13c business reports

The worker serves searchable, sortable pages of up to 100 rows from the M13a projections. Overview shows activity for the selected period and current balances and stock from the export. The Customers and Suppliers modules provide account windows, branches, and dispatch or purchase detail. Catalogue provides articles, colour stock and the associated movement, production and dispatch history. Production & wages shows explicit coverage, payments and the packing payment list. Reports contains cross-account and cross-department views. Dates can be displayed in BS or AD and entered in either calendar. The fiscal reports use the policy stored in the export. To current uses the desktop ledger transition.

`npm run viewer:lint`, `npm run viewer:build` and all seven fixture-backed `npm run viewer:test` tests passed. The new test matched the worker report pages from SQLite and Excel for 12 views and verified To current, search, region filtering, exact monetary sorting and page boundaries. The earlier shared golden checks continue to reconcile raw rows, report totals, fiscal-period boundaries and account and stock windows with the desktop.

Chromium 159 passed the production check using the same command documented for M13b. It exercised a customer region filter, Alpha's NPR 500.00 brought-forward To current balance, branch details, the bundled SQLite product photograph, the BS July 21–24 range with the NPR −100.00 sales-based estimate, regional balances and the 390-pixel report layout. The PNG was decoded through a browser-local object URL. The browser exercised the static build on Linux. Broader browsers and mobile hardware remain for independent verification and the owner pilot.

## M13d offline integration

The local production build is in `viewer/dist/`. It includes a relative-path web manifest, install icons, bundled Inter and SQLite WASM, a build-specific service worker and static security headers. The service worker caches a generated allowlist of application paths. A new cache is populated before activation. Old tabs keep their dataset and app build until they close. Activation removes older viewer caches within the same scope.

The final Chromium 159 online smoke passed under the production CSP. It included both file formats, failed replacement, reports, SQLite PNG decode and clearing. The trace showed same-origin application GETs and a local blob photo URL, with no upload bodies. The only local preference entry was the viewer theme. IndexedDB and session storage remained empty. The active build used one service worker registration and one application cache.

The offline check served the original production build at a nested localhost path with the generated response headers. Chromium reopened it with browser networking disabled, imported Excel and SQLite from local files, and opened a report. In the update simulation, a second build cache populated while the original tabs remained open and retained revision 101. After those tabs closed, only the new cache remained. The updated HTML reopened offline, displayed the import screen, imported the SQLite snapshot and cleared it. Cache inspection found ten allowlisted application paths. It contained no ERP data, filename, generated report or photo URL. Browser storage contained no business data. [Owner and hosting guide](VIEWER_GUIDE.md)

```sh
npm run viewer:lint
npm run viewer:build
GLF_M13_FIXTURE="/path/to/synthetic/database" npm run viewer:test
python3 viewer/generate-contract.py --check
npm run format:check
python3 scripts/check-doc-links.py
git diff --check
NODE_PATH="$browser_driver/node_modules" node viewer/tests/offline-smoke.cjs "$GLF_M13_FIXTURE"
```

The offline check serves its own ephemeral local HTTP port. The separate online smoke uses the preview command above. Desktop Chromium viewport emulation is the mobile layout evidence. Firefox, WebKit, real Android hardware, physical iPhone Safari, home-screen installation and independent release-level checks remain pending. M13e requires separate authorization and Very High reasoning. CAL-01 and CORR-01 remain open. Owner-operated acceptance remains at M15.

The desktop regression command exited 0 with 64 frontend and 153 Rust tests, calendar and Obsidian contrast checks, formatting, ESLint, TypeScript, Clippy, and the unbundled Linux release build. The opt-in desktop performance test remained skipped by the standard command. Vite printed its existing desktop chunk-size advisory.

```sh
VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000
```
