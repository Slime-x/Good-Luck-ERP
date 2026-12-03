# Persistent project status

Last updated 3 December 2026. **M00 is verified at `92a1bd0`. M01 is verified on CachyOS Linux and approved by the owner, including both Obsidian themes. M02 is verified on CachyOS Linux and approved by the owner with calendar coverage through 2083-12-30 BS. Future calendar coverage and the expiry warning are tracked for production under CAL-01. The owner approved M03 functionality. The owner approved the navigation follow-up after verification on CachyOS Linux and authorized the M03 checkpoint on GitHub main. M04–M15 are pending.**

## M03a · Master-data foundation

The owner authorized M03a from clean, published `main` at `b4470dd`. M03a is verified. The later stage checkpoints appear below.

| Scope | State and implementation |
|---|---|
| AC01 and AC04 · Schema | Migration `0003_master_data.sql` extends M02 audit and adds stable master IDs, typed foreign keys, uniqueness constraints, archive state and fixed boxed/loose packing. The two carton SKUs are physically distinct supply identities using the built-in carton unit. Schema version is `3`. |
| AC03–04 · Rust services and typed IPC | `src-tauri/src/db/master/`, `commands.rs` and `src/native/master.ts` implement transactional master writes, reads, lists and audit, with shared request replay, exact values and optimistic concurrency. Covers articles, colours, costs, prices, materials/units, locations/regions, customers/branches/phones, customer prices and suppliers. |
| AC15 · Migration and photos | The version 2 recovery fixture preserves its posted reference and audit through upgrade and restore. Managed PNG blobs share the catalogue transaction and consistent SQLite snapshot. Rejected writes and failed migrations preserve previous committed state. |
| AC05 · Linux regressions | Release shell, scoped IPC, typed validation, keyboard and pointer navigation, startup, resizing, themes and reopen passed on isolated synthetic profiles. Master-data form flows belong to M03b–M03d, with full review in M03e. |

| Verification | Actual result |
|---|---|
| `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh` | Passed calendar and palette checks, Prettier, ESLint, TypeScript, 10 frontend tests, Vite, rustfmt, Clippy with `-D warnings`, 40 Rust tests and the native release build without bundling. |
| `cargo fmt --manifest-path src-tauri/Cargo.toml --all --check`, `CARGO_BUILD_JOBS=2 cargo clippy --manifest-path src-tauri/Cargo.toml --locked --offline --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline` | Final rerun passed. Includes 7 new cases in `src-tauri/src/db/tests.rs` and `src-tauri/tests/m03_master.rs`, including a late audit failure after a photo replacement, exact costs and quantities, archive and retry, and database restore. |
| `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true cargo build --manifest-path src-tauri/Cargo.toml --locked`, `GLF_M02_XVFB=/tmp/glf-m02-tools/usr/bin/Xvfb bash scripts/check-m02-native.sh` | Passed debug build and the native test. The first native run could not bind X11 sockets in the sandbox. The host rerun passed release startup and instance locking, keyboard and mouse shell interactions, theme/tab restoration, all ten M02/M03a commands, the expected rejection paths, and SQLite integrity and foreign-key checks. |
| Source review | `git diff --check`, native script syntax and local Markdown link checks passed. The workspace shell and theme sources match M02. All pending tracked and new source files remain uncommitted. The Git staging area is empty. |

The [database guide](DATABASE.md#m03a-master-data) records the typed service and snapshot contracts. The photo write contract accepts bounded static PNGs. M03b supplies import and display, and M12 handles backup scheduling and capacity under the existing 4 GiB snapshot limit. macOS, Windows, installer packaging and physical power loss were untested. The normal ERP database was outside the test profiles.

M03a closed at the owner authorization gate. The second-stage authorization is recorded below. CAL-01 remains tracked for production.

## M03b–M03d · Master-data workspace

The owner authorized the second stage. Work proceeds through AC04 and AC05 in this order:
1. M03b adds materials, units and the visual catalogue in `src/master/`, using M03a UUIDs, exact decimal strings, immutable packing and local photographs. Extend existing workspace tabs for individual article records.
2. M03c reuses the forms and selectors for locations, customers, branches, phones, customer pricing and audit history. Collection region continues to follow the shared location.
3. M03d adds supplier profiles and verifies workspace integration, including keyboard search and tabs. Update the status and stop before M03e.

### M03b · Materials and catalogue

Verified on CachyOS Linux for AC04–05. `src/master/{materials,catalogue,photos,editor,ui,data}.tsx` adds material and unit management, search/sort/filter, visual article and colour records, fixed packing display, managed photographs and archive. The existing workspace now opens article detail tabs by UUID and restores them on restart. Schema remains `3`, with no migration after `0003`.

- `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh` passed the existing regression suite, 40 Rust tests and unbundled release build. After the additional photo frame validation, `npm run format:check && npm run lint && npm run typecheck && npm test` passed all 12 frontend tests, and `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true npm run tauri -- build --no-bundle` passed.
- `GLF_M02_XVFB=/tmp/glf-m02-tools/usr/bin/Xvfb bash scripts/check-m02-native.sh` passed the M01/M02 regressions, all ten M02/M03a IPC commands and the new M03b desktop workflow. Native keyboard and mouse entry created a unit, material, article and colour, changed and discarded an edit, archived a colour and reopened an article detail tab. SQLite verified the exact minimum, cost and carton capacity. An initial probe failed to read the table-cell quantity through AT-SPI after the material saved. The fixture now asserts that value from isolated SQLite.
- PNG validation and photo storage/restore are covered by frontend and Rust/native IPC checks. The native file chooser and visual verification of uploaded PNG/JPEG remain M03e checks. macOS and Windows were untested. Changes remain uncommitted on `main`.

The next authorized subtask is M03c locations, customers, branches, phones and prices.

### M03c · Locations, customers and pricing

Verified on CachyOS Linux for AC04–05. `src/master/{locations,customers,customer-records,history}.tsx` adds the searchable Locations and Customers directories, inline location creation, customer detail tabs, branches, textual PAN and phones, default article prices, archive and profile audit. Collection region resolves through the shared location on every read. The existing customer UUID is the shared-ledger identity for later stages. Schema remains `3`.

- `npm run format:check && npm run lint && npm run typecheck && npm test` passed 14 frontend tests. Focused tests checked invalid PAN, leading zeros, selecting a new location in the same editor, and region/PAN filters. `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true npm run tauri -- build --no-bundle` passed.
- `GLF_M02_XVFB=/tmp/glf-m02-tools/usr/bin/Xvfb bash scripts/check-m02-native.sh` passed M01/M02, M03a IPC, M03b and M03c. The native UI created and immediately reused a location, saved and renamed a customer, displayed the profile audit, added its branch, phone and article price, and found the customer after the shared location's region changed. The isolated SQLite check confirmed one location, a linked branch, leading zeros, an exact selling price, two profile audit rows and intact foreign keys.
- The next authorized subtask is M03d suppliers and workspace integration. macOS and Windows were untested. Changes remain uncommitted on `main`.

### M03d · Suppliers and workspace integration

Verified on CachyOS Linux for AC04–05. `src/master/suppliers.tsx` adds supplier profiles and searchable, sortable directories with type/status filtering. Supplier name is required. Type initially selects Business, with Individual and Miscellaneous available. PAN, phone, contact and location remain optional. Supplier detail tabs use the same profile history, reusable location picker and archive flow as the other master workspaces. The shared editor guards native window close when a draft exists. The main window has scoped Tauri listen, unlisten and destroy permissions for this flow. Master records continue to use schema `3` and M03a's typed IPC.

- `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh` passed 15 frontend tests, 40 Rust tests, Prettier, ESLint, TypeScript, Vite, rustfmt, Clippy with `-D warnings`, the palette and calendar checks and the unbundled release build.
- `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true cargo build --manifest-path src-tauri/Cargo.toml --locked` and `GLF_M02_XVFB=/tmp/glf-m02-tools/usr/bin/Xvfb bash scripts/check-m02-native.sh` passed. The Linux runner exercised the M01/M02 shell, all ten existing IPC commands and M03b–M03d. M03d opened Suppliers through Ctrl+K, created a miscellaneous supplier with its optional fields empty, added a phone, contact and shared location, reviewed history, kept an unsaved draft after a native close request, archived the supplier and restored its detail tab after restart. Isolated SQLite confirmed the archived row, retained contact details, three audit entries and intact foreign keys.
- `git diff --check` and `bash -n` for the native runner and workspace fixture passed. Changes remain uncommitted on `main` with an empty staging area. macOS, Windows and installer bundles were untested. The native photo chooser and visual upload checks remain for M03e.

The second stage is complete. M03e requires Very High reasoning and explicit owner authorization. CAL-01 remains tracked for M14.

## M03e · Independent review and owner handover

The owner authorized M03e only. The review starts from the uncommitted M03a–M03d checkpoint on `main`.

1. Cross-check R02, R03, R08 and R09 with D01, D06, D08, D09 and AC04–05. Inspect the UI, typed IPC and Rust validation for packing, relationships, exact values, audit, archive and restart.
2. Exercise the actual release and IPC using isolated synthetic XDG profiles. Extend the native fixture for the file chooser, image pixels, duplicate validation, both packing modes and rejected writes. Verify staged recovery against AC01, AC03 and AC15.
3. Fix reproduced defects in `src/master/` and `src-tauri/src/db/master/`. Preserve migration compatibility, stable IDs and atomic writes. Re-run the M01/M02/M03 gates, update the manual checklist and stop for owner review.

### Findings and corrections

- Recovery had accepted valid-looking copies whose normalized master details, duplicate keys, audit chain or photo bytes had drifted. `db/master/{mod,rows,save,photo}.rs` now checks all four, including the migration-owned carton identities. Four regression tests reproduce the gaps and verify that rejection preserves the active database. Migration `0003_master_data.sql` remains the milestone migration and the supported schema version is `3`.
- A refreshed record could change the revision sent by an already-open editor. `editor.tsx` now keeps the revision that populated the draft. A regression test refreshes the live record and confirms the draft gets the stale-revision response.
- An empty selected photo could be treated as an omitted file. The editor now rejects it. The preview displays an unavailable state if image decoding fails, and the colour fallback identifies the associated colour for accessibility.
- Archived colour names were omitted from archived catalogue searches. Archived articles now show their retained variants and can be found by those names. A catalogue regression test covers both.
- Duplicate validation was visibly rendered but omitted from the Linux accessibility tree. Master-form, archive and inline-location errors now expose labelled alerts. The native probe reads the warning from the reviewed release.

### Verification evidence

- `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh` passed 18 frontend tests and 44 Rust tests, calendar and palette checks, Prettier, ESLint, TypeScript, Vite, rustfmt, Clippy with `-D warnings` and the native release build without bundling.
- `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true cargo build --manifest-path src-tauri/Cargo.toml --locked` passed for the native IPC executable.
- `GLF_M02_XVFB=/tmp/glf-m02-tools/usr/bin/Xvfb bash scripts/check-m02-native.sh --review-only` passed. X11 keyboard and mouse selected real synthetic PNG and JPEG files in GTK. The runner sampled their pixels on the card and detail in both Obsidian themes and after restart, verified zero as an explicit colour override, checked the loose 30-pair carton mapping, and confirmed duplicate rejection, photo removal and fallback, retained photo history and historical lookup.
- `GLF_M02_XVFB=/tmp/glf-m02-tools/usr/bin/Xvfb bash scripts/check-m02-native.sh` passed in a single isolated X11 session. The checked release exercised M01/M02 startup, instance locking, keyboard and pointer navigation, both themes, compact layout and restart, then all M03 workspaces. It rejected an eight-digit PAN, a duplicate PAN and a duplicate article. Temporary databases checked boxed and loose SKU mapping, exact thresholds, prices and cost overrides, the shared collection region, supplier archive and draft protection. The photo drill sampled real rendered pixels. The development WebView exercised all ten scoped database commands, the consistent SQLite snapshot, request replay and the rejection paths. SQLite integrity and foreign-key checks passed in the native fixtures. An earlier run was interrupted by SIGTERM after the supplier archive had committed. The completed rerun used one display and batched synthetic key sequences.
- `git diff --check`, shell syntax, C fixture compilation with `-Wall -Wextra -Werror`, generated-file hygiene, the empty Git staging area, and local Markdown links and anchors passed. The new native runner creates its databases, photos and screen captures under `/tmp`. The reviewed release and working changes stay uncommitted on `main`, based on `b4470dd`.

AC04–05 pass for the M03 catalogue, materials and party workflows. AC01, AC03 and AC15 cover migrations, write atomicity, audit consistency and recovery. AC02 and M01/M02 regressions passed. The archived-stock sell-through, transaction-level overrides and accounting aspects of the acceptance cases are tracked in their scheduled milestones. macOS, Windows, installer bundles, and physical power-loss behavior remain untested on this release. CAL-01 and the existing 4 GiB snapshot cap remain tracked.

M03 is ready for owner review on Linux. Follow the [manual M03 acceptance checklist](DATABASE.md#manual-m03-acceptance-on-linux). A proposed checkpoint message after owner approval is `Complete M03 master data and verification`. Publication and M04 require explicit authorization.

## M03 follow-up · Workspace navigation history

The owner approved M03 functionality and requested browser-style navigation before committing. AC05 covers this follow-up. The existing implementation is in `src/workspace/tabs.ts`, `app.tsx` and `module-dialog.tsx`, with frontend and native regressions in `tabs.test.ts`, `app.test.tsx`, `scripts/check-m02-native.sh` and its workspace and X11 input fixtures. It uses the existing tab IDs, modal draft protection and session history. Schema version is `3` with migration `0003_master_data.sql`.

- On 3 December, the previous session's temporary native evidence and Xvfb binary were unavailable. The resumed verification reused the existing code and extracted a signature-verified Arch Xvfb package into `/tmp/glf-m03-xvfb` for the private display.
- `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh` exited 0. The run passed 22 frontend tests, 44 Rust tests, calendar and palette checks, Prettier, ESLint, TypeScript, Vite, rustfmt, Clippy and the unbundled Linux release build.
- `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true cargo build --manifest-path src-tauri/Cargo.toml --locked` exited 0 for the native IPC fixture.
- `GLF_M02_XVFB=/tmp/glf-m03-xvfb/usr/bin/Xvfb bash scripts/check-m02-native.sh` exited 0 on CachyOS with WebKitGTK 2.54.3. Native X11 side-button events and Alt+Left/Right followed visit order, revisited article, customer and supplier details, preserved a supplier draft, handled empty history and cleared the abandoned forward branch. The suite also verified tab reuse, Ctrl+Tab and Ctrl+Shift+Tab, the existing shell shortcuts, both Obsidian themes, restart, master-data workflows, the photo chooser and all ten scoped database IPC commands. Every profile was temporary and synthetic.
- `git diff --check`, shell syntax, X11 fixture compilation with warnings as errors, and 61 local documentation links and anchors passed. The resumed verification reused the existing implementation. The work remains uncommitted on `main` with an empty staging area. Wayland, macOS and Windows were untested for this follow-up.

From the repository root, launch with `./src-tauri/target/release/good-luck-footwear-erp`. Run `bash scripts/launch-m02-isolated.sh` to review in a temporary profile. See the [manual acceptance checklist](DATABASE.md#manual-m03-acceptance-on-linux). The owner approved this follow-up and authorized committing and publishing the checkpoint to GitHub main. The checkpoint message is `Complete M03 master data and verification`.

## M02 · Database foundation

The owner approved `ccc9028` and authorized M02 only. Clean local `main`, local `origin/main` and the GitHub `refs/heads/main` all resolved to that commit before edits. M01 provides the desktop setup, local navigation policy and regression tests. It has no SQLite schema or write commands.

| Subtask | State and implementation | Acceptance |
|---|---|---|
| M02a · Storage and schema | Verified. `src-tauri/src/db/mod.rs` and `migration.rs` manage the SQLite path, process lock, WAL connections and migrations `0001`–`0002`. SQLite 3.54.1 is bundled through rusqlite 0.43.0. | AC01. Clean startup, foreign keys, uniqueness, M02 v1 upgrade, and migration/backup failure handling. |
| M02b · Values and writes | Verified through 2083 BS. Exact coverage through 2100 BS awaits source data. `values.rs`, `calendar.rs` and `db/write.rs` implement checked NPR/material/pair arithmetic, BS/AD, policy versions, reference counters, transactional request replay and immutable audit history. | AC02–03. Date coverage includes every supported day and Nepal midnight. Failure before commit, abrupt process exit, concurrent retries and fiscal-policy rollback pass. |
| M02c · Recovery and IPC | Verified on Linux. `db/snapshot.rs` writes consistent local snapshots and checks staged restores. `commands.rs`, `src/native/database.ts` and the main-window capability implement typed IPC. The [database guide](DATABASE.md) describes schema, lifecycle and manual verification. | AC01–03, AC15 and AC05 regression. Live WAL snapshots, invalid and blocked restores, old-image recovery, all five native IPC commands, both themes and desktop navigation pass. |

### M02 owner review follow-up · 2 December 2026

The anchored offline table in `src-tauri/src/calendar/data.rs` covers **2063-01-01 through 2083-12-30 BS** (**2006-04-14 through 2027-04-13 AD**). This adds 18 historical years. The 2081–2083 mappings, stored Gregorian dates and schema version 2 carry forward. The requested 2084–2100 years remain unsupported. The calendar committee’s 2084 notice invites submissions for approval, and a future-year candidate has uncorroborated rows with 367 and 364 days. See the [sources, coverage limits and extension procedure](DATABASE.md#calendar-evidence-and-updates).

| Gate | Actual result |
|---|---|
| Source evidence and AC02 | `python3 scripts/check-bs-calendar.py --sambat /tmp/glf-sambat-32014630-calendar.csv --go-bs /tmp/glf-m02-go-bs-v070.go` passed. It compared 21 AD anchors and 252 month lengths with the pinned sambat table, and all 252 lengths with go-bs v0.7.0. The offline mode checks the frozen overlap, continuity and year lengths. Rust checks passed across 7,670 days in both directions, all month boundaries, all five supported Gregorian leap days, default and custom fiscal starts and Nepal midnight. Range errors show both supported ranges and explain when an app update is needed. |
| Recovery, migration and references | AC01, AC03 and AC15 passed with synthetic databases. A version 1 backup with a prior fiscal policy restores into schema 2 with its dates and references intact. The restore preserves issued counter high-water marks. An out-of-range date in a structurally valid backup is rejected before replacement. A missing legacy fiscal start blocks issuance in that period with a typed error. Pre-migration backup, aborted transactions, duplicate retries, interrupted processes and failed live replacement passed. |
| Financial arithmetic | Existing D03 exact paisa and six-place material arithmetic passed the new integer rounding comparison, including signed ties, near ties and 64-bit overflow edges. The earlier settlement and split-payment fixtures also passed. |
| Full automated gate | `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh` passed on 2 December. It ran 33 Rust checks, 10 frontend tests, the offline calendar and contrast checks, Prettier, ESLint, TypeScript, Vite, rustfmt, Clippy and the Tauri release build without bundling. |
| Native Linux and IPC | `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true cargo build --manifest-path src-tauri/Cargo.toml --locked` and `GLF_M02_XVFB=/tmp/glf-m02-tools/usr/bin/Xvfb bash scripts/check-m02-native.sh` passed. The release passed startup, instance locking, both Obsidian themes, focus, keyboard and mouse navigation, resizing and tab/theme persistence. The native development WebView exercised all five scoped IPC commands, the supported range, historical leap-day conversion, rejection of 2100 BS with range details, request replay and snapshot integrity. Each run used isolated XDG profiles and synthetic data. |
| Reproducibility | Calendar checking, theme contrast and Linux shell and IPC regression sources are under `scripts/`. All three shell scripts passed syntax checks. `git diff --check` passed, the staging area is empty, and the workspace components and source styles match `ccc9028`. The [database checklist](DATABASE.md#manual-m02-checklist-on-linux) lists the commands and system dependencies. |

The usage-limit interruption made the prior native process output unavailable. Xvfb was missing on resume. A signed Arch package supplied it in a temporary directory. The initial GPG check needed the installed ASCII-armored keyring converted to binary form; the signature then verified. The repository's native suite passed on the rerun. macOS, Windows, installer bundles and physical power-loss behavior remain untested.

### Initial M02 verification evidence · 1 December 2026

All database tests used synthetic SQL, temporary Rust database directories or native profiles under `/tmp`. The normal application database and WebView profile were outside the test runs.

| Gate | Command and result |
|---|---|
| Locked install | `npm ci --offline --no-audit --no-fund --cache /tmp/glf-m01-npm` installed 241 packages from the lockfile. Cargo used its locked dependency list and local cache after the first fetch. |
| Formatting, lint, typecheck, tests and builds | `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh` passed. The script ran Prettier, ESLint, TypeScript, Vitest, Vite, rustfmt, Rust Clippy with `-D warnings`, Rust tests, the Tauri release build without bundling, and `git diff --check`. |
| AC05 and typed contracts | Vitest passed 10 tests, including the 8 existing shell cases and 2 IPC wrapper and error presentation cases. The workspace, UI component and theme sources match `ccc9028`. |
| AC01, AC02, AC03, AC15 and native policy | Rust passed 26 checks. `src-tauri/src/db/tests.rs` ran 17 database cases and a subprocess helper. `src-tauri/tests/m02_values.rs` ran five value and calendar cases. The three existing native navigation-policy tests passed. The pinned calendar matched all 36 month lengths and the Gregorian anchor in a separate source comparison. |
| Native Linux and IPC | `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true cargo build --manifest-path src-tauri/Cargo.toml --locked` passed. `GLF_M02_XVFB=/tmp/glf-m01-ui/usr/bin/Xvfb bash scripts/check-m02-native.sh` then passed using an isolated host X11/WebKitGTK session. The release reached Overview after its typed database health check, displayed the second-instance lock error, reopened schema 2 and passed integrity and foreign-key checks. The development WebView exercised all five allowed commands, input validation, same-request replay, conflicting request rejection, backup creation and rejection of SQL/restore commands. The snapshot verified at revision 1. |
| Native M01 regression | `bash /tmp/glf-m01-ui/obsidian-light-native-check.sh "$PWD/src-tauri/target/release/good-luck-footwear-erp"` passed on host X11. It exercised mouse and keyboard themes, picker and tab focus, navigation, resize from 1200×800 to 480×420 and back, and restoration of theme and open tabs. |
| Source hygiene | 57 local Markdown links and anchors, changed-file whitespace, the existing DB/backup/export ignore rules and an empty Git staging area passed review. Bash syntax checks passed for all three M02 scripts. |

Initial attempts encountered restricted DNS for GitHub, a connector request-schema error, and missing uncached Cargo crates. A direct read-only remote check confirmed `ccc9028` and the dependency fetch populated the cache. Early Rust checks found SQLite parameter width and Chrono date-increment compile errors, then a Clippy slice-reference warning. Those were corrected and rerun. The first calendar source comparison incorrectly split the Rust array declaration; the corrected check passed. X11 could not bind in the restricted terminal. The host X11 rerun reached both windows, and the M02 test reader was corrected to read the startup error paragraph through AT-SPI. Both native checks then passed.

The initial calendar covered BS 2081-01-01 through 2083-12-30 (AD 2024-04-13 through 2027-04-13). The owner-review follow-up above extends the historical range. Recovery is verified with SQLite data and synthetic posts. A successful restore retains reference-counter high-water marks and recovers the selected data revision. Restore UI, external-drive scheduling, photo/settings backup and exports remain in M12. M02 was exercised on CachyOS x86_64 with GTK 3.24.52 and WebKitGTK 2.54.3. macOS, Windows, installers, and physical power-loss behavior remain untested.

The owner accepted the M02 checkpoint and authorized its publication to GitHub `main` as `Complete M02 SQLite infrastructure and reliability foundation`. This checkpoint contains the reviewed source, schema version 2, permission scope, lockfiles, synthetic fixtures, test scripts, calendar attribution and documentation. The [manual verification checklist](DATABASE.md#manual-m02-checklist-on-linux) reproduces the Linux checks.

## M01 · Desktop shell

The owner authorized M01 independently after M00. It covers the M01 roadmap gate and the shell portion of AC05. The working tree was clean at `92a1bd0` before implementation.

- Root npm, Vite, TypeScript and ESLint configuration and `src-tauri/` provide the desktop launch, locked builds and local-only native navigation. `rust-toolchain.toml` pins Rust 1.100.1.
- `src/workspace/`, `src/components/ui/` and `src/styles.css` provide all planned desktop destinations, module search, browser-like tabs, Obsidian light and dark themes, and empty states. Theme, open tabs and the active tab persist in local WebView preferences.
- Schema migrations and the export schema are pending their respective milestones. The owner approved publishing the M01 checkpoint to `main` with the commit message `Complete M01 desktop application and GUI foundation`.

### M01 verification evidence

CachyOS x86_64 with KDE Wayland, GTK 3.24.52 and WebKitGTK 2.54.3. Node 24.22.3, npm 12.2.3 and Rust 1.100.1.

| Gate | Command and result |
|---|---|
| Locked install | `npm ci --offline --no-audit --no-fund --cache /tmp/glf-m01-npm` installed the locked dependencies from cache. The manifest and lockfile agree on dependencies and Node support. |
| Frontend formatting, lint and types | `npm run format:check`, `npm run lint` and `npm run typecheck` passed. |
| AC05 frontend tests | `npm test` passed all 8 cases in `src/workspace/app.test.tsx`. These exercise planned modules, tab reuse and close behavior, keyboard navigation and focus, search, themes, preference restoration and recovery from stale preferences. The reverse-tab case covers the key value observed in WebKitGTK. |
| Frontend build | `npm run build` passed. Vite produced the local HTML, CSS, script and font. The output includes the font license. |
| Native policy and style | `cargo fmt --manifest-path src-tauri/Cargo.toml --all --check`, `CARGO_BUILD_JOBS=2 cargo clippy --manifest-path src-tauri/Cargo.toml --locked --offline --all-targets -- -D warnings`, and `CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline` passed. The 3 Rust tests cover native development and bundled-origin navigation policy. |
| Native release build | `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true npm run tauri -- build --no-bundle` built `src-tauri/target/release/good-luck-footwear-erp`. |
| Native KDE Wayland launch | Ran `./src-tauri/target/release/good-luck-footwear-erp` in the real Linux session with temporary preferences. The window rendered the Overview and its empty state. |
| AC05 native Linux interaction | Ran the final release in an isolated Xvfb display with XTest keyboard/mouse input and AT-SPI assertions using `bash /tmp/glf-m01-ui/native-check.sh "$PWD/src-tauri/target/release/good-luck-footwear-erp"`. Passed sidebar and overview-card navigation, single-tab reuse, mouse tab selection and close, Ctrl+Tab and reverse cycling, arrow keys, Delete, Ctrl+K search, Enter, Escape, Ctrl+W, both theme controls, and restoration of dark theme and open tabs after close and reopen. Resize passed from 1200×800 to 480×420 and back. The compact picker and active tab stayed reachable. |
| Git and fixtures | `git diff --check` and 45 local Markdown links and anchors passed. `git check-ignore` confirmed protection for local configuration, build output, exports, private assets and database files. Fixtures use module identifiers, theme and tab preferences. |

Initial tooling and native checks identified several issues. The locked install used approved registry access after DNS failed in the restricted terminal. The installed Oxlint binary returned exit 132, and the TypeScript 7 candidate did not satisfy the TypeScript ESLint parser's supported range. ESLint 10 and TypeScript 6 passed. The first release build was interrupted with exit 143 and succeeded on retry. Native testing exposed a blank release window when startup used the development origin, an unidentified key value for WebKitGTK Shift+Tab, and Escape being consumed by the search field. Startup now uses Tauri's build mode, reverse cycling checks the Tab key code, and the dialog handles Escape directly. The final release passed all three retests.

The development launch `npm run tauri -- dev` rendered the native shell after Tauri CLI 2.13.0 timed out trying to download its optional GStreamer asset plugin. Use the built executable for daily review, or the two-command development route in the [launch guide](../README.md#launch-on-linux) to bypass the CLI download step.

### M01 · Obsidian dark theme

The owner-selected palette is implemented in `src/styles.css` and verified on CachyOS Linux under AC05. The existing dark-mode selector and storage preference apply Obsidian. The selected sidebar row uses an accent stripe, the selected tab has an accent edge, and keyboard focus uses the shared outline.

| Check | Result |
|---|---|
| Contrast and palette | `python3 /tmp/glf-m01-ui/obsidian-contrast.py` verified all eight requested values and the existing light token values. Across the checked Obsidian surfaces, primary text measured at least 14.27:1, muted text at least 5.81:1, and accent, focus and selection marks at least 10.08:1. Primary action labels measured at least 13.46:1. |
| Native focus and theme switching | `bash /tmp/glf-m01-ui/obsidian-native-check.sh "$PWD/src-tauri/target/release/good-luck-footwear-erp"` passed in isolated X11/WebKitGTK. The pointer and shortcut switched themes, dark preferences restored on reopen, and navigation, tabs and resize passed. Captures showed the accent outline on the search field and focused tab. Pixel samples matched the requested dark surfaces and focus colour. |
| Light rendering | `magick compare -metric AE /tmp/glf-m01-ui/overview-light-before-obsidian.png /tmp/glf-m01-ui/obsidian-check-light.png null:` reported zero different pixels for the light Overview. |
| Regression and release | Re-ran the frontend formatting, lint, type and test commands, the native formatting, Clippy and test commands, and the native release build from the table above. All passed, including 8 frontend tests and 3 Rust tests. `git diff --check` passed. |

### M01 · Obsidian light theme

The light palette and shared sidebar indicator are in `src/styles.css`. The existing theme switch applies the two Obsidian variants. Verified under AC05 on CachyOS Linux and reopened the release in the owner's KDE session with the existing preference profile.

| Check | Result |
|---|---|
| Contrast | `python3 /tmp/glf-m01-ui/obsidian-light-contrast.py` verified both palettes. Across the checked light surfaces, primary text measured at least 13.96:1, muted text 6.09:1, and focus and selection markers 11.74:1. Primary action labels measured at least 10.01:1. The resolved dark tokens matched the previous build. |
| Native interaction | `bash /tmp/glf-m01-ui/obsidian-light-native-check.sh "$PWD/src-tauri/target/release/good-luck-footwear-erp"` passed in isolated X11/WebKitGTK. Verified light picker and tab focus, mouse and shortcut theme switches, navigation, resizing and preference restoration. `magick compare -metric AE /tmp/glf-m01-ui/obsidian-dark-before-light-change.png /tmp/glf-m01-ui/obsidian-light-check-dark.png null:` reported zero different pixels for the dark Overview. |
| Regression and release | Re-ran the frontend formatting, lint, type and test commands, the native formatting, Clippy and test commands, and the native release build from the M01 table. All passed, including 8 frontend tests and 3 Rust tests. `git diff --check` passed. |

### Final M01 checkpoint verification

The approved checkpoint covers the desktop foundation and both Obsidian variants. The final rerun used CachyOS Linux and the same pinned toolchain as above.

| Check | Final result |
|---|---|
| Locked frontend install and checks | `npm ci --offline --no-audit --no-fund --cache /tmp/glf-m01-npm` installed 240 packages. `npm run format:check`, `npm run lint`, `npm run typecheck` and `npm test` passed. All 8 AC05 frontend tests passed. |
| Native checks and release build | `cargo fmt --manifest-path src-tauri/Cargo.toml --all --check`, `CARGO_BUILD_JOBS=2 cargo clippy --manifest-path src-tauri/Cargo.toml --locked --offline --all-targets -- -D warnings`, and `CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline` passed. All 3 Rust tests passed. `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true npm run tauri -- build --no-bundle` passed, including its `npm run build` step. |
| Obsidian and native AC05 rerun | The contrast and isolated WebKitGTK commands in the light-theme table passed on the final release. Keyboard focus, mouse and keyboard switching, navigation, resizing and theme and tab restoration passed. |
| Source review | Reviewed all 42 changed paths, the local-only Tauri settings, the shared palette and package lockfile integrity. `git diff --check` and 45 local Markdown links and anchors passed. Build outputs, private files and local data are excluded by the ignore rules. |

## M00 checkpoint

- Reviewed `AGENTS.md`, `START_HERE.md`, `PROMPTS.md`, `README.md` and every file in `docs/`. Reconciled R01–R10 and AC01–AC23 with approved D01–D10, including distinct carton SKUs, physical unpacked carryover, ordinary returns, and supplier advances. Preserved the earlier proposals in the [decision register](DECISIONS.md#owner-approval-and-corrections--2026-12-01).
- [Packing rules](ARCHITECTURE.md#packing-and-stock-rules) describe deterministic proposals for opening, mixed dispatch, returns, correction and shortage handling. [Acceptance cases](TEST_CASES.md#packing-stock-and-material-case-details) specify the owner-approved sequence and future edge cases. The affected milestones will confirm the proposed operating details, exceptional returns and supplier advance allocation policy before implementation of those cases.
- The owner approved `sudo pacman -Syu --needed webkit2gtk-4.1 nodejs-lts-krypton npm rustup`, completed installation and configured stable Rust in Konsole. The independent verification below used the installed versions. [Setup guide](M00_SETUP.md).
- The documentation checkpoint on `main`, based on `68614a3`, updates `START_HERE.md`, the decision register, requirements, roadmap, status and acceptance cases. It adds the architecture and setup guide. The checkpoint commit message is `Complete M00 requirements and environment verification`.

## Verification evidence

| Check | Actual result |
|---|---|
| `cat /etc/os-release`, `uname -smr`, KDE/Wayland session variables and socket presence | CachyOS rolling, kernel `7.3.5-2-cachyos`, `x86_64`. KDE Wayland socket present. |
| `pacman -Q webkit2gtk-4.1 nodejs-lts-krypton npm rustup base-devel`; `pacman -Dk` | All installed. Package versions were WebKitGTK `2.54.3-1`, Node `24.22.3-2`, npm `12.2.3-1`, Rustup `1.29.3-1` and base-devel `1-2`. Pacman reported no database errors. |
| `git --version`, `cc --version`, `c++ --version`, `make --version`, `pkg-config --version`; `pacman -Q binutils` | Git 2.56.1, GCC/G++ 16.2.1, GNU Make 4.4.1, pkg-config 3.0.11 and binutils 2.47. |
| `node --version`, `npm --version`, `npx --version`; `npm --offline --cache "$m00_probe_dir/npm-cache" --prefix "$m00_probe_dir/js" run verify` | Node 24.22.3 and npm/npx 12.2.3. A temporary npm script ran Node and confirmed the Node 24 major version. |
| `rustup --version`, `rustup show active-toolchain`, `rustup component list --installed`, `rustc --version`, `cargo --version`, `cargo fmt --version`, `cargo clippy --version` | Rustup 1.29.3 with default `stable-x86_64-unknown-linux-gnu`. Rust and Cargo 1.100.1, rustfmt 1.11.0 and Clippy 0.1.100. The initial `rustup --version` hit a subprocess write error in the sandbox. The same version and active toolchain checks passed outside the sandbox. Other Rust commands ran in the sandbox. |
| `cargo fmt --manifest-path "$m00_probe_dir/rust/Cargo.toml" --check`; `cargo clippy --manifest-path "$m00_probe_dir/rust/Cargo.toml" --offline --all-targets -- -D warnings`; `cargo test --manifest-path "$m00_probe_dir/rust/Cargo.toml" --offline` | Format and Clippy passed. Cargo compiled and ran one synthetic integer-sum test successfully in a dependency-free temporary Rust crate. |
| `pkg-config --modversion` for `webkit2gtk-4.1`, `javascriptcoregtk-4.1`, `gtk+-3.0`, `glib-2.0`, `librsvg-2.0`, `openssl` and `sqlite3` | Libraries resolved at 2.54.3, 2.54.3, 3.24.52, 2.90.2, 2.63.4, 4.1.0 and 3.54.1, respectively. |
| `pkg-config --cflags --libs webkit2gtk-4.1 javascriptcoregtk-4.1 gtk+-3.0 glib-2.0 librsvg-2.0 openssl sqlite3`; `cc -Wall -Wextra -Werror "$m00_probe_dir/probe.c" -o "$m00_probe_dir/probe" "${m00_c_flags[@]}"`; `"$m00_probe_dir/probe"` | Compiled against installed headers, linked to the native libraries and ran successfully. The C probe used a symbol from each named library, including the OpenSSL TLS and crypto libraries. |
| `c++ -x c++ -Wall -Wextra -Werror -o "$m00_probe_dir/cxx" -` with a minimal C++ source, then `"$m00_probe_dir/cxx"` | The C++ compiler built a runnable executable. |
| `sqlite3 --version`; `sqlite3 -bail ':memory:'` with commit, integrity and foreign-key fixtures | SQLite 3.54.1. The in-memory fixture committed two integer values and returned total `225`, `foreign_keys=1` and `integrity_check=ok`. A second fixture rejected an invalid foreign key. |
| `git diff --check`, an equivalent whitespace check for added files, and a read-only `python3 -` consistency check | No whitespace errors. Checked 39 local links and anchors, R01–R10, D01–D10, M00–M15, AC01–AC23 and the written packing, dispatch, shortage, correction, settlement and supplier-advance examples. |
| Application build, acceptance tests, native window, packaging and macOS/Windows | Pending their planned milestones. M00 checks used temporary synthetic fixtures outside the repository and the installed Linux tools. |

## Initial preflight evidence

| Check before the owner's install | Actual result |
|---|---|
| `git status --short --branch`, `git log -8 --oneline --decorate`, `git ls-files`, `git log -2 --stat`, `git diff --stat`, `git diff --cached --stat` | Clean documentation-only baseline. |
| `cat /etc/os-release`, `uname -m`, `uname -sr`, `hostnamectl` | CachyOS rolling, `x86_64`, `Linux 7.2.7-1-cachyos`. `hostnamectl` exited 1 because the managed terminal could not connect to the system bus. KDE/Wayland environment markers and a Wayland socket were present. |
| `command -v node npm npx rustup rustc cargo rustfmt cargo-clippy cargo-tauri tauri` and common user toolchain directories | All listed commands absent from `PATH`. Common Rust and Node install directories were absent. Git, `sqlite3`, `cc`, `c++`, `make`, `pkg-config` and `sudo` are present. |
| `pacman -Q base-devel webkit2gtk-4.1 gtk3 glib2 librsvg openssl xdotool curl wget file appmenu-gtk-module libappindicator-gtk3 libayatana-appindicator sqlite nodejs npm rustup` | Core C/GTK tools and system SQLite installed. Expected missing-package results for WebKit, Node/npm, Rustup and native extensions are detailed in the [setup guide](M00_SETUP.md). `pacman -Dk` reported no package database errors. |
| `pkg-config --modversion webkit2gtk-4.1` and separate checks for `gtk+-3.0`, `glib-2.0`, `librsvg-2.0`, `openssl`, `sqlite3`, `ayatana-appindicator3-0.1` | WebKitGTK 4.1 lookup failed as expected. Other listed package versions resolved. |
| `pacman -Sp --needed --print-format '%n %v' webkit2gtk-4.1 nodejs-lts-krypton npm rustup` | Print-only package resolution succeeded from the cached indexes. No package database refresh or installation. |
| `sqlite3 ':memory:' 'PRAGMA foreign_keys = ON; SELECT sqlite_version(); PRAGMA foreign_keys; WITH fixture(paisa) AS (VALUES (100), (125)) SELECT sum(paisa) FROM fixture;'` | Passed. Returned `3.54.0`, `1`, `225`. This checks only the system CLI and library path. |
| `cc -x c -Wall -Wextra -Werror -o "$probe_dir/probe" - -lsqlite3` with a small synthetic C source calling `sqlite3_libversion_number()`, then `"$probe_dir/probe"` | Compiled, linked and ran successfully. The temporary executable under `/tmp` was removed. |
| `sudo pacman -Syu --needed webkit2gtk-4.1 nodejs-lts-krypton npm rustup` | Codex terminal reached the password prompt and stopped with exit `1` and `sudo: a password is required`. This attempt made no system changes. |
| `pacman -Q webkit2gtk-4.1 nodejs-lts-krypton npm rustup` after the Codex attempt | Pacman recorded the start of a system update at 16:47 Nepal time. The four packages were still missing at the 16:55 pre-install check. The post-install results are recorded above. |

## Next smallest task

M03 has owner approval. M04 awaits separate owner authorization. [CAL-01](ROADMAP.md#cal-01--production-calendar-readiness) is open for M14 and applies before production deployment. Track verified calendar extensions as source data becomes available, implement the expiry warning and verify the operator update and recovery procedure. The current calendar range carries forward for unrelated development.

## Checkpoint template (update each session)
- Current milestone/subtask and status:
- Owner-approved decisions / decisions pending:
- Existing features verified (paths and test IDs):
- Files changed and why:
- Current schema/migration/export version:
- Exact commands executed and outcomes (pass/fail/not run):
- Manual UI/OS checks actually performed:
- Known bugs, limitations and blocked work:
- Git branch / commit hash / uncommitted changes:
- Next smallest unfinished task and prerequisites:
- Owner review/approval status:

Do not erase earlier decisions or completed evidence. Keep milestone checklist concise; archive lengthy logs separately if necessary. Never treat a proposed test or a successful build as proof of business correctness.
