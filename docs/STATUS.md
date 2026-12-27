# Persistent project status

Last updated 27 December 2026. **M00–M07, the owner-approved M08 subset, and M09–M13 are published. The owner approved M14 as a verified technical development checkpoint for GitHub `main`. CAL-01 and CORR-01 remain mandatory production release requirements. CORR-01 also blocks real-data migration. Final owner-operated acceptance is deferred to M15.**

## M14e · Independent release review

**Verified Linux development checkpoint. Production release remains blocked.** The candidate uses schema 22 and workbook format 3. Test data and installation profiles are synthetic. [Approved plan](M14A_AUDIT.md#controlled-implementation-plan) · [Owner authorization](DECISIONS.md#m14e-independent-release-review-authorization)

| Substage | Dependencies, checks and files | Acceptance |
| --- | --- | --- |
| e1 · Historical evidence | Compare the M13 baseline and fresh native correction artifacts from `scripts/fixtures/m14c-*` with a separate SQLite oracle. Review receipt, return, stock and supplier replay, snapshot validation and the M14b rejection cases. | CORR-01.1–05, AC02–03, AC06–16, AC23. Preserve original rows, references, exact paisa and quantities, reviewed effects and rollback. |
| e2 · Calendar and security | Check committee publications, frozen BS/AD mappings, Nepal warning boundaries and upgrade/recovery. Review the active Cargo graph, Tauri capability, import bounds, IPC and the actual static package. | CAL-01, AC02, AC15, AC20–22. Extend mappings only with documented verification. |
| e3 · Native and packaged acceptance | Run fresh native profiles, artifact and browser parity, crash and external-delivery tests. Verify disposable Pacman installation, published M13 upgrade, recovery, removal and reinstall. | AC01–22. Preserve history, photos, settings and user data. Report platform support from actual evidence. |
| e4 · Performance and handover | Rerun the opt-in workload, isolate transfer verification phases and test responsiveness. Record candidate payloads, checksums and remaining release gates in `M14E_VERIFICATION.md`. | AC15, AC17–22. Preserve full recovery checks. Prepare the M15 owner checklist for review. |

**e1 and e2 verified on the covered scope.** The fresh revision-111 native fixture, independent SQLite reconciliation and ten focused snapshot-pair comparisons passed. Actual native corrections covered dispatch, receipt, manual allocations, mistaken refund, supplier opening and advance application. The final RustSec and npm advisory scans reported zero vulnerabilities. The unfiltered Rust lock audit retains the inactive optional `chrono` maintenance warning. The Nepal warning boundaries and all 21 frozen calendar years passed verification. CAL-01 remains blocked on approved 2084 BS mappings and an installed calendar update and recovery drill. [Technical acceptance and calendar sources](M14E_VERIFICATION.md#corr-01-technical-evidence)

**e3 and e4 verified on CachyOS Linux.** The packaged M13 schema-12 upgrade, 51-table preservation check, installed restore, uninstall, reinstall and fresh-profile recovery passed. Linux Chromium, Firefox and WebKit verified both export formats, legacy input, phone-sized layouts and offline reopening. The locked Rust suite passed 173 tests, the desktop passed 66, and the viewer ran eight fixture-backed tests with zero skips. Thirty named native workflows passed. The opt-in release workload passed in 943.15 seconds. The final native transfer took 140.93 seconds and captured revision 6736 while a concurrent packing write advanced the live profile to revision 6737. The operating interface displayed both verification and storage-failure feedback. The Linux and static viewer artifacts reproduced locally, with checksums in `src-tauri/target/m14e-verification/packages/`. [Commands and platform limits](M14E_VERIFICATION.md#local-reproduction-and-artifacts)

**Owner-approved technical development checkpoint.** The owner authorized the M14 checkpoint commit and push to GitHub `main`. CORR-01 remains open pending owner-operated acceptance and explicit sign-off. CAL-01 remains open pending primary and corroborating 2084 BS calendar evidence and the installed update and recovery drill. M15, production release, public deployment and real-data migration require separate authorization. [Checkpoint approval](DECISIONS.md#m14-development-checkpoint-approval--2026-12-27)

## M14d · Security, performance and local release packages

**Verified CachyOS x86-64 development checkpoint.** The build retains schema 22, workbook format 3 and the existing app identity. All verification used synthetic profiles. CAL-01 and CORR-01 remain open under their existing release gates. [Approved plan](M14A_AUDIT.md#controlled-implementation-plan)

| Substage | Dependencies and files | Acceptance |
| --- | --- | --- |
| d1 · Dependencies and boundaries | Refresh RustSec and npm data, inspect Cargo/npm locks, date and timestamp code, Tauri capabilities and CSP, Rust file and recovery boundaries and viewer imports. | AC02, AC15, AC20–22. Resolve advisories with maintained compatible dependencies and preserve persisted timestamps and audit replay. |
| d2 · Workload and reliability | Run the opt-in Rust profile, time correction, reports and artifact generation, and measure the production viewer on paired large synthetic files. | AC03, AC13, AC15, AC17–21. Check results independently and retain bounded measurements on the local Ryzen host. |
| d3 · Local packages and guides | Package the approved native build and published baseline for isolated CachyOS installation tests. Prepare macOS, Windows and static viewer build instructions and owner procedures. | AC15, AC21–22. Verify package install, upgrade, launch, data preservation, recovery and removal with checksums. Record platform limits. |

**d1 security.** Patched `serde_json` from 1.0.154 to 1.0.157. The refreshed RustSec and npm scans found zero candidate vulnerabilities. The direct `chrono` dependency was replaced with the already locked `time` crate. The unfiltered lock scan still reports the optional `serde_with` dependency on `chrono`. The active all-target Cargo graph contains no `chrono` edge. Recovery now rejects linked and special input files at the open boundary on Unix and limits manifest inventory reads. The test suites verified timestamp preservation and restore compatibility. Chromium loaded the current synthetic Excel and SQLite pair with nine local application GET requests, ten application cache entries and empty session and IndexedDB storage.

**d2 performance.** The opt-in 4,800-dispatch test passed. The historic preview and write took 127 ms and 218 ms on this Ryzen 3 3200G. Native correction IPC now uses the blocking pool. The large SQLite transfer took 149.09 s and the same revision took 124.81 s after statement caching. The full Excel export took 1.23 s. Native PDF and PNG encoding, large ledger and Chromium workload imports have recorded measurements.

**d3 packages and owner instructions.** The published M13 ELF was rebuilt from `91c8e36` and packaged as the private upgrade fixture. The candidate package passed isolated Pacman installation, upgrade, migration, preservation of theme, photographs and history, manual backup, actual restore and removal. The final build removes local checkout and Cargo source paths from compiler diagnostics. Both the candidate package and static viewer archive reproduced byte for byte under the documented checks. Checksums and artifacts are in `src-tauri/target/m14d-verification/packages/`. Apple Silicon DMG and Windows NSIS configurations are prepared for later native host verification. [Operator guide](OWNER_GUIDE.md) · [Verification and reproduction](M14D_VERIFICATION.md)

**Owner review checkpoint.** The standard suites passed 172 Rust tests, 65 desktop tests and all eight fixture-backed viewer tests. The ignored Rust workload passed separately. The hardened candidate also passed the native correction and restore regression and Chromium offline import from the regenerated artifacts. The worktree remains local and uncommitted. Suggested commit title is `Complete M14d security, performance and local release packaging`. M14e requires separate authorization.

## M14c · Desktop correction and reader integration

**Verified Linux implementation checkpoint.** The local candidate builds on published `91c8e36` and the owner-approved M14b engine at schema 22 and workbook format 3. All verification used synthetic data. CORR-01 remains open for full release acceptance and owner sign-off. CAL-01 remains open for approved 2084 BS coverage and its production update rehearsal. [Owner authorization](DECISIONS.md#m14c-integration-authorization) · [Approved plan](M14A_AUDIT.md#controlled-implementation-plan)

| Substage | Dependencies and files | Acceptance and invariants |
| --- | --- | --- |
| c1 · Calendar readiness | Verify primary and corroborating sources. Expose native coverage in `calendar.rs` and show it in Overview and shared date-entry fields. | AC02 and CAL-01. Check Nepal midnight, 90-day threshold, final supported day and unsupported dates. Retain every published mapping. Record source limits and offline update recovery. |
| c2 · Desktop correction reviews | Wire typed `commands.rs` handlers and capabilities to the existing editors and records in `src/corrections` and the affected workspaces. | CORR-01.1–05 and AC03, AC06–16. Show the compared versions, review exact downstream effects, bind confirmations to the saved preview and retain draft/cancel/retry behavior. |
| c3 · Export and viewer parity | Verify desktop reports and exports, version the generator and readers in `viewer`, then generate fresh synthetic schema 22 / format 3 fixtures. | AC15, AC17, AC19–21. Compare effective and original views and preserve the supported schema 12 / format 2 contract. Run fixture-backed tests in both formats. |
| c4 · Integrated verification | Use c1–c3 in an isolated Linux profile. Exercise actual GUI posting, cross-module reports, PNG/PDF, Excel, SQLite and restore. | AC02–03, AC13–15 and AC19–22. Run the full suites and native checks, record results and stop at M14c. The explicit performance workload remains scheduled for M14d or M14e. |

**c1 calendar.** The `calendar_coverage` command and the Overview and business-date notices provide the inclusive 90-day warning using Nepal business dates. The native tests verify Nepal midnight and the 90-day and final-date boundaries. The calendar checker confirmed that all 21 frozen years are unchanged. The installed range ends at 2083-12-30 BS (13 April 2027 AD). A verified contiguous 2084 edition and production update rehearsal remain open. [Calendar evidence and update procedure](DATABASE.md#calendar-evidence-and-updates)

**c2 desktop corrections.** The typed commands in `src-tauri/src/commands/historical.rs` expose the reviewed M14b writes through the existing workspaces. The dialogs compare historical values and replay results, show original identities and exact shortage details, and keep confirmation, cancellation and post-refresh behavior in the shared draft dialogs. Receipt date, linked return credit and cost, and supplier transaction details distinguish original and effective values. In the first native run, a cancelled dispatch correction left revision 101 intact and a successful correction created revision 102 with the original reference and both line snapshots.

**c3 format and parity.** Both readers now accept the published schema 12 and workbook format 2 and the correction schema 22 and workbook format 3. The fresh published snapshot and workbook passed the native M12e oracle, including LibreOffice reopening. Migrating a copy of the revision-101 snapshot and applying corrections through the candidate produced paired revision-111 artifacts. All eight viewer tests ran with both fixture directories and no skips. The new case compares raw rows, corrected dispatch quantities and cost, replayed advances, return credits and cost, effective refunds, openings, supplier obligations, stock, settlement coverage and margins. [Reader contracts](DATABASE.md#m13a-viewer-input-compatibility)

**c4 integration verification.** The isolated Linux release GUI rejected an unconfirmed shortage and cancelled a draft at revision 101. It posted the dispatch and receipt corrections by keyboard and mouse, checked the original dispatch version and exercised the side buttons and theme switch. The native correction commands then verified the dependent opening, return, refund, supplier and material postings and exact report totals. The corrected ledger produced a three-page PDF and three PNG pages. A verified recovery bundle restored revision 111 after an additional synthetic packing payment and reproduced the same corrected Dashboard. An independent comparison matched 575 raw and audit rows across the workbook, transfer snapshot, recovery bundle and restored database. Chromium loaded both format-3 and schema-22 files, and LibreOffice converted the workbook with all 72 sheets intact.

The final automated suites passed 170 Rust tests, 65 desktop tests and eight fixture-backed viewer tests. All viewer compatibility tests executed. The calendar digest and theme contrast checks, generated reader contract, formatting, lint, type checks, Clippy, production web builds, unbundled Linux release build and 372 documentation links and anchors passed. The desktop build emitted the Vite chunk-size warning. Windows, macOS, installed bundles and physical mobile remain outside this verification. The ignored `m11_reporting_perf` workload remains scheduled for explicit execution during M14d or M14e. Synthetic fixtures, reports, screenshots and logs are under `src-tauri/target/m14c-verification/`. [Commands and reconciliation evidence](M14C_VERIFICATION.md)

**Owner review checkpoint.** Suggested commit title is `Complete M14c desktop corrections and viewer compatibility`. The candidate remains local and uncommitted. The next authorized milestone requires separate owner instruction. The approved deferrals for waived returns, damaged-stock disposition and complex supplier returns and refunds carry forward.

## M14b · Historical reconciliation

**Verified domain checkpoint on synthetic data.** The candidate is based on published `91c8e36` and schema 12. The worktree contains migrations 0013 through 0022, workbook format 3 and the uncommitted M14a and M14b work. Owner policies and safeguards are recorded in the decision register. [Owner authorization](DECISIONS.md#m14a-policy-approval-and-m14b-authorization)

**b1 — Verified on synthetic data.** Migration 0013 and `db/dispatch/edits.rs` add audited dispatch versions and generation- and revision-bound reviews. Stock replay recalculates later production movements and verifies stored history during restore. The mixed edit verified original fiscal references, stale and duplicate requests, late transactional rollback and actual restoration. The legacy viewer generator is pinned to schema 12.

**b2 — Verified on synthetic data.** Migration 0014 and `db/accounting/financial_corrections.rs` reuse the receipt replay planner for dispatch edits, voids and reversals. Signed allocation rows retain cash and waiver totals and record exact reviewed manual replacements. Named advance funding is preserved or explicitly amended with a reason, named receipts and amount. The positive FIFO/manual/waiver test independently reconciled 19,500 paisa of cash, 1,000 waived, 2,500 due, 2,000 advance and 5,750 realised margin. The amendment and paid-void test restored both revisions and independently reconciled 12,000 cash, 4,000 due and 11,000 advance. The paid-cancellation regression exercises the new preview and still verifies refusal of an unreviewed write and cancellation after a linked return.

**b3a — Verified on synthetic data.** Migration 0015 and `db/accounting/financial_corrections/returns.rs` extend the shared planner to chronological return credits, sellable costs, receipt-funded lots and genuine refunds. The three focused tests cover changed sellable return costs with a genuine refund, a documented revised return credit followed by a receipt cash correction, and a return void with dependent cash. The full Rust suite passed 160 tests with one opt-in performance case ignored at schema 15.

**b3b — Verified on synthetic data.** Migration 0016 and `db/returns/refund_corrections.rs` implement a reviewed mistake correction and duplicate-entry void using the original refund identity, date and documented receipt funding. The new fixture independently reconciled corrected and original cash, refund funding, return quantities, a separate later payment, duplicate and stale requests, forced late rollback and restoration of both snapshots. The populated schema 12, 13, 14 and 15 upgrade and restore case passed.

**b4a — Verified on synthetic data.** Migration 0017 and `db/opening_inventory/customer_corrections.rs` replay customer openings under the original batch, party, collection location, date and sequence. The synthetic write independently reconciled 17,000 paisa of cash, 1,000 waived and 6,600 total realised margin with zero due. A second party in the same batch retained unknown cost and 8,000 paisa in the unknown-margin cash total. The receipt integrity validator verifies reviewed later opening versions. Both snapshots were restored. The populated schema 12 through 16 fixture passed upgrade and restoration.

**b4b — Verified on synthetic data.** Migration 0018 and `db/suppliers/opening_corrections.rs` replay the original payment and named advance application using effective date and original sequence. Both FIFO and reviewed manual cases changed the opening from 5,000 to 4,000 paisa and reconciled 500 due, 1,000 advance, 9,500 cash, and a 1,500 application from the original payment. They checked immutable allocation history, unchanged material quantities, rollback, original references, stale retries and actual restoration of both snapshots. The schema 18 full Rust regression passed 163 tests with one opt-in performance case ignored. It also reverified b3b and b4a.

**b5a — Verified on synthetic data.** Migrations 0019 through 0021 implement reviewed downstream dispatch deductions, receipt date edits and documented historical dispatch posting. The 18 dispatch and 41 customer accounting tests passed on schema 22. The stock case kept one full carton and two unpacked pairs after editing the earlier dispatch, and separately required exact consent for a one-pair historical shortage. The receipt moved across the fiscal boundary with its original reference and a genuine dependent refund. The new historical dispatch replayed a later receipt and reallocated 5,000 paisa without duplicating cash. Each case restored the original and corrected histories.

**b5b — Verified on synthetic data.** Migration 0022, `db/suppliers/historical.rs` and the supplier replay handle reviewed purchases, payments, advances and consumption under the documented date and original sequence. The date and quantity fixture independently found a 0.100000-unit historical deficit, required exact consent, then moved the consumption to its documented date and retained 1.150000 units of closing stock. The payment correction preserved the original identity and named funding, required evidence confirmation for the cash entry change and restored 3,500 paisa due, 3,100 advance and 9,600 actual paid. An amount change that would underfund the named application failed. A separate stock fixture verified the one-carton shortage, isolated carton SKU and original wage payment and settlement coverage through actual restore.

**Verification.** `CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline` passed 169 tests with one opt-in performance case ignored. Populated schema 12, 13, 14, 15, 16 and 21 snapshots upgraded and restored through schema 22. `CARGO_BUILD_JOBS=2 cargo clippy --manifest-path src-tauri/Cargo.toml --locked --offline --all-targets -- -D warnings` passed. `VITEST_MAX_WORKERS=2 npm test -- --testTimeout=20000` passed 64 desktop tests. `npm run lint`, `npm run build`, `npm run viewer:lint`, `npm run viewer:build`, `python3 viewer/generate-contract.py --check`, Rust formatting, Markdown formatting and all 359 local links and anchors passed. `npm run viewer:test` passed three tests and skipped four that require a generated schema 12 M12 export fixture. In a fresh Linux Xvfb profile, the schema 22 app opened Overview, passed SQLite integrity and foreign-key checks, opened the module picker from the keyboard and selected Inventory with the mouse. The sandbox initially blocked Xvfb's local socket. The successful retry used approved local X11 access.

**Owner review checkpoint.** Suggested commit title is `Complete M14b historical reconciliation`. The worktree is uncommitted. M14c desktop and viewer integration, the CAL-01 calendar work, cross-platform release verification and owner-operated acceptance remain pending. CAL-01 and CORR-01 remain open and the production migration restriction still applies. Returns against waived obligations, damaged-stock disposition and complex supplier returns and refunds remain deferred. [Substage acceptance matrix](M14A_AUDIT.md#acceptance-matrix)

## M14a · Architecture and release audit complete

GitHub `main`, local `main` and `origin/main` matched the published M13 commit `91c8e36` at the start of the owner-authorized audit. The audit identifies the existing guards, replay and data contract, recovery and reporting dependencies, factory examples, and AC13, AC22, CORR-01 and CAL-01 acceptance cases. At audit completion the published baseline used schema 12, workbook format 2 and recovery formats 1 and 2. The owner subsequently approved F1–F5, the calendar warning and M14b. [M14a audit and implementation plan](M14A_AUDIT.md) · [Policy approval](DECISIONS.md#m14a-policy-approval-and-m14b-authorization)

The baseline passed 64 desktop frontend tests, 153 Rust tests, Clippy, formatting, lint, types and the unbundled Linux release build. One opt-in Rust performance test was skipped. The isolated `--m12e` retry exercised actual restore and matched 498 SQLite raw and audit rows and 58 workbook sheets. All seven viewer tests passed using the fresh synthetic exports. The npm advisory scan found zero advisories. RustSec flagged three advisories in `serde_json` 1.0.154 and the unmaintained `chrono` 0.4.45 dependency. Release remediation and rescanning are pending. CAL-01 still lacks an approved 2084 BS edition and corroborating mapping evidence. Installer and cross-platform operation remain unverified. [Exact commands and outcomes](M14A_AUDIT.md#m14a-verification-and-limits)

The M14a audit and supporting documentation remain uncommitted with the authorized M14b work.

## M13e · Independent viewer checkpoint verified

Fresh native revision-101 workbook and SQLite exports reconcile across all 15 R10 and AC21 parity checks. The production build passed Chromium 159, Firefox 159 and Linux WebKit 27.2. Chromium touch and desktop browser viewport emulation cover phone-sized layouts. No physical mobile device was used. With the local listener disconnected, all three browsers reopened the app and imported both formats from local files. Browser and server traces showed only application asset traffic and local photo object URLs. Browser storage held no imported business data.

The review fixed failed update-cache cleanup, offline registration reuse, cropped mobile navigation, and the case where a negative material also qualifies for the below-minimum warning. Chromium opened 38,152 matching stress fixture rows in 4.48 seconds from XLSX and 1.89 seconds from SQLite. Peak process-tree PSS was 703.8 MiB and 736.8 MiB, respectively. These are Linux measurements. The native large transfer action exceeded its review window. The performance SQLite image was made with the SQLite backup API and independently reconciled to the native workbook.

All seven fixture-backed viewer tests, lint, type checking, formatting, the viewer production build and the full automated desktop regression passed. The native M01–M12 review completed its recorded modes, with the interrupted cumulative case covered by separate accounting and dispatch confirmations. Migration 0012 is unchanged. The local build is in `viewer/dist/`. [Report, screenshots, exact commands and remaining platform limits](M13E_VERIFICATION.md)

The owner approved M13 as a verified development checkpoint and authorized `Complete M13 offline read-only ERP web viewer` on GitHub `main`. The publication review matched R10 and AC21 to the local read-only imports, exact parity, invalid-file checks, and browser privacy and offline evidence. The recorded mobile evidence covers emulation. Physical iPhone Safari and Android verification remain pending. Personal end-to-end acceptance remains deferred to M15. CAL-01 and CORR-01 remain mandatory production release requirements. Website deployment and M14 require separate authorization.

## M13d · Offline production build verified

The local artifact is `viewer/dist/`, approximately 1.8 MiB. The final Chromium 159 production checks passed under the generated CSP. Chromium reopened the app at a nested localhost path with network access disabled, imported both formats locally, opened a report, and cleared data. The update fixture kept revision 101 loaded while the new app version waited, then verified activation and older cache removal after the open tabs closed. The ten cache keys were application assets. The theme preference was the only page setting persisted in the online test.

Viewer lint, TypeScript, production build, formatting, generated-contract and link checks passed. All seven fixture-backed viewer tests passed. `VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000` exited 0 with 64 frontend and 153 Rust tests, Clippy and the unbundled Linux release build. No migration was added. [Commands and evidence](M13BCD_VERIFICATION.md#m13d-offline-integration) · [Owner guide](VIEWER_GUIDE.md)

The checkpoint is local, unstaged and uncommitted on `main` from `8600b30`. Review title proposed for the completed local scope is `Complete M13a–M13d viewer, reports and offline integration`. The M13d checkpoint was reviewed and the owner subsequently authorized M13e. CAL-01 and CORR-01 remain open. Personal and physical iPhone acceptance stay at M15.

## M13c · Business report views verified

Overview, Customers, Catalogue, Production & wages, Suppliers & materials and Reports now read exact projection pages through the local worker. Supported dates and fiscal boundaries use the desktop calendar table. Account details, ledger windows, stock histories, branch details and local SQLite PNGs are available. All seven synthetic viewer tests, lint, production build and the Chromium report check passed. Schema 12 remains current. Work advances to M13d under the same authorization. [Evidence](M13BCD_VERIFICATION.md#m13c-business-reports)

## M13b · Responsive foundation verified

The owner approved M13a and authorized M13b–M13d in sequence. M13b uses shared Obsidian tokens, an import screen, responsive sidebar navigation, a dashboard, searchable stock alerts and snapshot status. Theme is the sole browser preference written. Chromium 159 exercised both files and themes, keyboard entry and clearing, invalid replacement and 390 × 844 and 360 × 800 viewports. Viewer lint, production build, shared contrast checks and all six fixture-backed tests passed. Schema 12 remains current. Work advances to M13c under the same authorization. [Evidence](M13BCD_VERIFICATION.md#m13b-responsive-viewer)

## M13a · Local import and projections verified

The owner authorized this stage from clean, published `main` at `8600b30`. The R10 and AC21 import foundation is in `viewer/`. Desktop migration 0012 and workbook format 2 remain current. The static React and TypeScript build reads both export formats in a dedicated worker. A common `bigint` model preserves exact paisa, pairs, material millionths, recorded effects, and unknown costs. The SQLite transfer image has a revision and UTC posting times. Its profile, generation and export timestamp are unavailable.

- `GLF_M13_FIXTURE=/path/to/synthetic/database npm run viewer:test` passed six tests with the fresh revision-101 exports. Both formats matched the shared M11 golden expectations. The invalid file checks covered version, schema, corruption, formula and size rejection. The loader kept the active dataset on failure or cancellation.
- `npm run viewer:lint`, `npm run viewer:build`, `python3 viewer/generate-contract.py --check`, documentation link validation and `git diff --check` passed. Chromium 159 verified the production worker and WASM, both imports, failed replacement, keyboard clearing, local-only asset requests and empty app storage. The synthetic 6,735-revision workbook opened in 3.86 seconds with a 20 ms maximum observed timer gap.
- `VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000` passed 64 frontend and 153 Rust tests, formatting, lint, type checking, Clippy, and the Linux release build. The fresh native `--m12e` run passed the desktop IPC, M11 oracle, M12 recovery and LibreOffice checks for the paired viewer files. [Exact commands, platform limits and reproduction](M13A_VERIFICATION.md)

The M13a implementation and verification are unstaged and uncommitted on `main` from `8600b30`. The proposed review checkpoint title is `Complete M13a local viewer import and reporting foundation`. The owner subsequently approved M13a and authorized M13b–M13d. CAL-01 and CORR-01 stay open and personal acceptance stays at M15.

## M12e · Independent verification complete on Linux

The owner authorized the 20 M12e scenarios from the verified M12d working tree on `ce87692`. R10, AC19, AC20 and the AC15 recovery regressions passed using isolated synthetic profiles. M12 runs on migration 0012 with workbook and recovery format 2. Restoring an older revision preserved fiscal high-water marks, and workbook or external-copy failures left business commits intact.

- `src-tauri/src/db/artifacts/export.rs` resolves export settings when the debounce window closes. `backup.rs` revalidates external copies on startup and reconnect. The artifact tests reproduce both defects and cover invalid images, stale export publication and isolated recovery.
- `scripts/check-m02-native.sh` and its M12e fixtures exercised actual native files, availability failures, injected ENOSPC and two process interruptions. The independent workbook, SQLite and LibreOffice checkers reconciled 58 sheets and 498 raw and audit rows against the restored database and three standalone images. Both themes passed. The 6,735-revision workload exported in 11,773 ms with a measured maximum WebView timer gap of 29 ms.
- The final automated candidate passed 64 frontend tests, 153 Rust tests, formatting, lint, type checking, Clippy and both Linux builds. All 14 focused artifact cases and 19 native modes spanning M01–M12 passed. The optional reporting performance fixture and independent M11 reports passed separately. Native logs and screenshots are retained under `src-tauri/target/m12e-verification/`. [Commands, platform limits and owner recovery procedure](M12E_VERIFICATION.md)

The owner approved the M12 development checkpoint and authorized `Complete M12 automatic exports, backups and recovery` on GitHub `main`. The publication review checked the report against the scoped R10 requirements, AC19, AC20 and the AC15 recovery regressions. The read-only workbook and SQLite reconciliation and all 14 focused artifact tests passed again. M13a was subsequently authorized from the published checkpoint.

## M12b–M12d · Authorized sequence

The owner approved M12a and authorized M12b, M12c and M12d in order. Verify and document each stage before starting the next. Preserve schema 12, SQLite authority, audited fiscal references and the approved M11 projections.

1. M12b, AC19. Extend `db/artifacts/` and the Data & backups workspace with allowlisted raw data, the existing report projections, persisted delivery settings and status. Inspect the workbook independently and check post-commit catch-up and retry.
2. M12c, AC20. Add managed recovery history, automatic local and external delivery, verification, retention and a separate transfer snapshot action. Verify the local artifact when external delivery fails.
3. M12d, AC20. Add guided restore with draft protection, the verified safety copy, guarded activation, cache reset and Overview status. Verify with an isolated synthetic profile and stop for Very High reasoning and separate authorization.

### M12b · Verified on Linux

Workbook format 2 adds allowlisted raw tables, audit data and the M11 transaction and production projections. The Data & backups panel configures the existing managed or a chosen folder and export delay. It shows publication and alternate-file status and can wake the worker immediately. [Format and units](DATABASE.md#m12b-workbook-format-2)

- The frontend checks in `VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000` passed formatting, lint, type checking, 64 tests and Vite build. Its first Rust Clippy run flagged three style issues. After correction, `CARGO_BUILD_JOBS=2 cargo clippy --manifest-path src-tauri/Cargo.toml --locked --offline --all-targets -- -D warnings` and `CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline` passed, with 147 Rust tests and the opt-in performance case ignored.
- `CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --lib db::artifacts` passed 8 cases on the final M12b source, including Calamine validation for formula-like names and notes, exact text amounts, previous workbook preservation, retry, debounce and restart.
- The Linux development build and `bash scripts/check-m02-native.sh --m12a-ipc` passed with the Xvfb settings below. The first selected-folder run exposed a sandbox marker accepted as a Git repository. The corrected check recognizes an actual Git directory or worktree file. The rerun generated a format 2 workbook both in the managed folder and the selected folder with a 125 ms delay. The bundled checker independently verified 58 worksheets, schema 12, revision 3, leading-zero PAN, literal text and NPR 20.01 against SQLite. LibreOffice Calc 26.8.3.1 opened the generated 58-sheet workbook with an isolated profile using the conversion command below.
- The locked-file behavior was exercised with directory permissions and an occupied primary filename. Physical full-device and Excel sharing-lock checks remain pending.

### M12c · Verified on Linux

Data & backups now shows local and external recovery status, configurable scheduling and retention, versioned history and verification, and a separate SQLite transfer action. Recovery format 2 includes the embedded photographs, fiscal settings and a checksummed shell-theme file. The default interval is 24 hours with 14 automatic versions retained. Manual backups and the latest verified recovery copy are protected. [Recovery format and delivery](DATABASE.md#m12c-recovery-format-2-and-scheduling)

- `CARGO_BUILD_JOBS=2 cargo clippy --manifest-path src-tauri/Cargo.toml --locked --offline --all-targets -- -D warnings` passed. `CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --lib db::artifacts` passed 9 tests including a simulated disconnect, external retry on reconnect, a settings change while disconnected, retention and restart. Debug build passed with `CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline`.
- `npm run typecheck`, `npm run lint` and `VITEST_MAX_WORKERS=2 npm test -- src/opening/accounts.test.tsx src/workspace/app.test.tsx --testTimeout=20000` passed with 13 frontend tests.
- `bash scripts/check-m02-native.sh --m12c-ipc` passed with the Xvfb settings below. The local and external revision-3 database images matched byte for byte and opened independently. The external target was an isolated Linux directory, exercising the delivery path without claiming physical device tests.

### M12d · Verified on Linux

Data & backups guides restoration of managed local or external recovery bundles and known SQLite snapshots. It displays the staged candidate and active database with a verified safety copy before confirmation. The Rust plan binds confirmation to one verified stage, checks the current origin and revision at activation, and keeps the fiscal reference high-water marks. The front end checks open drafts and refreshes the workspace and Overview on success. [Restore contract and operator steps](DATABASE.md#m12d-guided-restore-contract)

- `CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --lib db::artifacts` passed 10 tests, including cancellation, stale review, wrong confirmation and older-image restore. The prior AC15 checks cover failed replacement and fiscal reference preservation.
- `VITEST_MAX_WORKERS=2 npm test -- src/opening/posting.test.tsx --testTimeout=20000` passed the two targeted cases, including the draft guard for an unposted review.
- `bash scripts/check-m02-native.sh --m12d-ipc` passed with the Xvfb settings below. After a stale review and rejected incorrect confirmation, it restored revision 3 from revision 5 and published a new workbook at generation 1. Independent SQLite checks found no integrity or foreign-key failures in the restored database or either safety image at revision 4 and 5.
- The first whole-suite attempt found a duplicate live-status role during module search. The Overview uses a separately labelled polite region and the revised frontend suite passed all 64 tests without changing that regression test.
- On 23 December, `VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000` exited 0. It ran the calendar and contrast checks, formatting, lint, TypeScript, 64 frontend tests, Rust formatting, Clippy with warnings denied, 149 Rust tests and the unbundled Linux release build. The opt-in performance case was excluded and Vite reported its existing bundle-size advisory.
- The release's first native run reached the restore review and created the safety copy. WebKitGTK's AT-SPI tree exposed its UUID as a description value. The runner now checks that exact UUID and opens the safety SQLite image independently before submitting. A second run committed the restore and reopened Overview at generation 2. OCR confirmed the visible success notice. The final `bash scripts/check-m02-native.sh --m12d-workspace` run exited 0 after the native helper was updated to read AT-SPI status-bar text. It verified the safety copy, keyboard and pointer confirmation, the Overview notice, revision 3 and restore generation 2.

For M12d reproduction, run the full suite above, build the debug binary with the command below, then run both `--m12d-ipc` and `--m12d-workspace` using the documented Xvfb setup. The workspace run uses keyboard navigation to the restore review and pointer confirmation. Use the printed isolated profile for independent SQLite checks.

The authorized sequence stops at M12d. SQLite schema 12 remains current and the workbook and recovery bundle both use format 2. The checkpoint is unstaged and uncommitted on `main` at `ce87692`. Linux external delivery was tested with an isolated folder and a simulated disconnect. Physical external drives, device-full behavior, actual Excel sharing locks, macOS, Windows and the independent disaster-recovery review remain pending. CAL-01 and CORR-01 remain open. The next gate is owner review, Very High reasoning and separate authorization for M12e.

## M12a · Export and recovery foundation

**Verified on Linux.** The owner authorized M12a only after M11 publication. The working tree started clean on `ce87692`, and `git ls-remote --exit-code origin refs/heads/main` confirmed the same GitHub checkpoint. R10, AC19 and AC20 are scoped to the foundation in this stage. Schema remains 12 with no migration.

1. Reuse the M02 WAL backup and restore path and the M11 read projections. Capture the database identity, generation and revision from a pinned view. Keep business commits independent of file I/O and reserve a new generation before any restored image becomes active.
2. Implement verified XLSX publication, debounced post-commit scheduling and retry in `src-tauri/src/db/artifacts/`. Add manifest-backed recovery snapshots with staged checks. Keep the existing pre-migration and stand-alone snapshot paths.
3. Expose scoped artifact commands and typed status through `commands.rs`, the main-window capability and `src/native/artifacts.ts`. Verify using synthetic artifacts and the existing regression runner before stopping for owner review.

The managed XLSX uses M11's all-time summary and current balances and inventory. M12a includes workbook format 1, recovery manifest format 1, and a profile UUID and restore generation. The existing stand-alone SQLite snapshot and pre-migration recovery copy remain usable. Recovery includes the embedded photographs and fiscal policy. The Rust restore service validates before activation and preserves the previously issued fiscal high-water marks. Restore activation is internal until M12d. [Architecture](ARCHITECTURE.md#m12a-export-publication-and-recovery) · [Artifact and M13 reader contracts](DATABASE.md#m12a-artifact-contracts)

### M12a verification and reproduction

```sh
CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --lib db::artifacts -- --nocapture
VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000
CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline

export GLF_M02_XVFB="$PWD/src-tauri/target/m08-verification/native-tools/usr/bin/Xvfb"
export GLF_M02_WINDOW_ATTEMPTS=160 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe
bash scripts/check-m02-native.sh --m12a-ipc
bash scripts/check-m02-native.sh --m11-workspace
python3 scripts/check-m11d-artifacts.py "$m11_report_folder"
python3 scripts/check-doc-links.py
git diff --check
```

- The focused Rust run passed all eight M12a tests. The cases exercised actual worksheets and SQLite images, WAL snapshot isolation, post-commit batching and restart catch-up, inaccessible output and blocked replacement, automatic retry, literal formula-like strings, large exact values, and stale publication across revisions and restore. The backup fixture recovered schema 12 at revision 2 from revision 3, including a synthetic PNG and fiscal settings. A corrupted image and an unsafe manifest path were both rejected without replacing the live database.
- The full `scripts/check-m02.sh` command exited 0. It passed calendar and Obsidian contrast checks, Prettier, ESLint, TypeScript, 64 frontend tests in 27 files, the Vite build, Rust formatting, Clippy with warnings denied, 147 Rust tests and the unbundled Linux release build. The opt-in M11 performance test was ignored by the standard suite. Vitest emitted a worker shutdown timeout message before reporting all tests passed. Vite repeated the existing bundle size advisory.
- The Linux development build and native IPC runner exited 0 under isolated Xvfb and WebKitGTK 2.54.4. The runner exercised the existing M02–M05a IPC, the five M12a commands and rejection of restore activation from the WebView. SQLite independently opened the stand-alone and recovery images while the source used WAL. Both reported DELETE journaling, `integrity_check = ok`, zero foreign-key errors, revision 3 and the exact synthetic PAN `000000012`.
- The `--m11-workspace` release regression exited 0 with the background worker enabled. It exercised Overview, report drill-through, keyboard navigation and paginated customer previews. The generated workbook revision 58 matched the isolated source revision. The independent M11 artifact checker passed two PDF files, five PNG pages, all 52 references per PDF and customer-safe content. Use the reports directory printed by the runner as `m11_report_folder` for the checker.
- LibreOffice Calc 26.8.3.1 opened the actual generated XLSX and converted it to ODS in an isolated local profile. Python's standard XML and SQLite readers checked all seven sheet names, revision 3, schema 12, restore generation 0, the literal formula-like customer name and NPR 20.01 due against the source's 2,001 paisa. Python also independently recomputed the backup image size and SHA-256. The first sandboxed Calc attempt produced no output. The isolated rerun with local socket access passed.
- For Calc reproduction, use the managed database directory printed by the native runner as `artifact_dir`. Run the commands below, then open the converted `good-luck-footwear.ods`. The customer's due is in the `Customer Balances` sheet. The `Metadata` sheet shows revision 3.

```sh
inspection_dir=$(mktemp -d /tmp/glf-m12a-calc.XXXXXXXX)
libreoffice "-env:UserInstallation=file://$inspection_dir/profile" --headless --convert-to ods --outdir "$inspection_dir" "$artifact_dir/exports/good-luck-footwear.xlsx"
sqlite3 -readonly "$artifact_dir/erp.sqlite3" 'SELECT party_id, amount_paisa FROM opening_accounts;'
```

The native obstruction test used Linux directory permissions and an occupied primary filename. Excel sharing locks, Windows and macOS behavior, physical external drives, full-device failures, and interrupted restore activation remain for later verification. All artifacts came from isolated synthetic profiles. The checkpoint is unstaged and uncommitted on `main` at `ce87692`. It includes the Rust artifact services, typed IPC, dependency lock, ignore rules, synthetic fixtures and documentation. The documentation check verified 229 local links and anchors. The staging area is empty. CAL-01 and CORR-01 remain open. The owner subsequently approved M12a and authorized the M12b–M12d sequence recorded above.

## M11 development checkpoint approval

The owner approved the verified M11a–M11e work and authorized `Complete M11 dashboard, reporting and document exports` on GitHub `main`. The publication review checked the approved R09 scope and AC17–AC18 against the Linux verification report, including the 15 synthetic scenarios, independent SQLite reconciliation, native desktop regressions, inspected PDF and PNG output, and performance evidence. The read-only SQLite and document checks passed again on the retained M11e profile at revision 94. SQLite schema remains 12. CAL-01 and CORR-01 remain open, personal end-to-end acceptance remains at M15, and M12a was separately authorized after publication. [M11e verification report](M11E_VERIFICATION.md)

## M11e · Independent verification

**Verified on Linux.** The owner authorized R09, AC17 and AC18 verification from the uncommitted M11a–M11d checkpoint on `be168da`. The review covered the reporting milestone and the established M01–M11 desktop workflows.

1. Review the report snapshots, date and cash semantics, search and sorting, customer-safe projection, layout, and export path. Use independently calculated fixtures in a fresh native profile. Reconcile report results with read-only SQLite queries before judging the dashboards or documents.
2. Exercise date and fiscal boundaries, multi-branch collection, corrected and effective financial activity, stock alerts, and consistency across revisions. Compare representative screen and document output. Use temporary synthetic performance fixtures and measure read time, result size, and desktop responsiveness.
3. Fix reproduced defects with focused regressions. Run the complete automated checks and Linux native regressions. Record exact commands, sample artifacts, limitations, and the working-tree handover in `docs/M11E_VERIFICATION.md`. Stop at M11e. CAL-01 and CORR-01 remain open.

The independent review covered all 15 synthetic scenarios. SQLite replay at schema 12 and revision 94 matched NPR 360.00 customer due, NPR 1,660.00 in receipts, NPR 60.00 in refunds, and NPR 246.75 in the known realised estimate after packing. The native release saved both formats without changing that revision. The three-page customer statement and two-page internal sales ledger passed visual inspection, text extraction, confidentiality and pagination checks. The local evidence includes the dashboard in both themes and the stock alerts.

The final automated runner exited 0 with 139 Rust tests, 64 frontend tests, formatting, lint, type checking, Clippy and the unbundled Linux release. The native modes passed across M01–M11. On 5,760 customer rows the worker encoded the 262-page PDF in 1,058 ms, with a maximum observed WebView timer gap of 70 ms after the earlier 391 ms gap. `src-tauri/target/m11e-verification/` holds the samples and logs. The verification report lists exact commands, fixes and changed paths. No new migration was needed. CAL-01 and CORR-01 remain open, and macOS, Windows, installer bundles and physical printers remain unverified. [Verification report](M11E_VERIFICATION.md)

## M11b–M11d · Authorized sequence

The owner approved M11a and authorized M11b, M11c and M11d in order. That checkpoint ended after M11d.

1. M11b (AC17). Replace Overview's separate summaries with the reporting snapshot in `src/reporting/`. Add dated activity, current balances, stock alerts and existing posting actions. Verify and record the dashboard before changing Reports.
2. M11c (AC17). Implement global ledgers and regional collections in the existing Reports workspace. Verify filters, stable pagination, reconciliation and workspace links before adding documents.
3. M11d (AC18). Produce offline A4 reports from typed customer-safe and internal models. Inspect actual PDF and PNG outputs before stopping for the independent verification gate.

### M11b · Overview

Verified at the dashboard checkpoint with synthetic frontend tests and the reporting Rust tests. `src/reporting/dashboard.tsx` shows current balances and dated activity from one snapshot. It includes effective recent business activity, stock alerts, existing posting dialogs and verified local snapshot creation. Excel export is identified as scheduled for M12. Schema remains 12.

- `npm run typecheck`, `npm run lint`, and `npm run build` exited 0. Vite reported the bundle size advisory.
- `VITEST_MAX_WORKERS=2 npm test -- src/reporting/dashboard.test.tsx src/workspace/app.test.tsx src/production/period.test.tsx` passed 13 tests. It covered fiscal-period changes, current amounts, workspace links, focus, and the existing period controls.
- `CARGO_BUILD_JOBS=1 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --lib reporting` passed both reporting tests. Native and release regression will be run on the integrated checkpoint.

### M11c · Reports and regional collections

Verified at the workspace checkpoint. The Reports tab uses the existing customer, supplier and item tabs for drill-through. It includes account balances and timelines, regional filters, exact due sorting, 100-row default pagination, dated transaction and wage ledgers, and article and material movement histories. Customer “To current” uses the M11a transition. Dashboard metrics now carry the selected date period and calendar to Reports. The global activity command runs its existing domain projections in a single reporting snapshot. Schema remains 12.

- `npm run typecheck`, `npm run lint`, `VITEST_MAX_WORKERS=2 npm test -- src/reporting src/workspace/app.test.tsx`, and `npm run build` exited 0. The 13 frontend tests covered balance sorting beyond the JavaScript safe integer range, regional filtering, default pagination, report links and the read-only Reports workspace.
- `CARGO_BUILD_JOBS=1 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --lib reporting` passed all three reporting tests, including global reads using the same resolved fiscal bounds and revision. The first workspace run expected Reports to remain a placeholder. The updated assertion checks the shipped report selector and the absence of posting actions.

### M11d · Offline A4 reports

**Verified on Linux.**

The report preview and file output are implemented in `src/reporting/print/` and `src-tauri/src/report_files.rs`. From Reports, choose an account, collection list, article or another ledger, then preview its internal report. A selected customer ledger also offers a customer statement. It uses a dedicated allowlist model and prints the full selected period. Internal previews use all matching rows across pages. Reports save to an application-managed report folder, and the preview displays the folder path. Open a saved PDF with a local PDF viewer for physical printing. Schema remains 12 and the PDF dependency is pinned to jsPDF 4.2.1.

```sh
VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000
export GLF_M02_XVFB="$PWD/src-tauri/target/m08-verification/native-tools/usr/bin/Xvfb"
export GLF_M02_WINDOW_ATTEMPTS=120 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe
bash scripts/check-m02-native.sh --m11-workspace
bash scripts/check-m02-native.sh --m10e
python3 scripts/check-m11d-artifacts.py "$report_folder"
```

Use the isolated `reports` folder printed by the M11 workspace runner for `report_folder`. Omit `GLF_M02_XVFB` if system Xvfb is available. The final automated runner exited 0 and passed 138 Rust tests, 61 frontend tests, lint, formatting, type checking, Clippy and the unbundled Linux release build. Vite reported a 533.23 kB main-chunk advisory. The M11 native runner exited 0 after checking the dashboard-to-ledger link with the mouse, Alt+Left workspace history and page navigation in the customer preview. The M10e desktop regression exited 0 and reconciled supplier, inventory and margin figures against the live and managed snapshot at revision 28.

The isolated WebKit fixture saved a three-page landscape customer PDF, a two-page portrait internal PDF and five separate PNG pages. All 52 dispatch references appeared exactly once in both PDFs. The statement's closing due was NPR 5,204.48. The checker found no other customer, production estimate or internal note sentinel in statement text or PDF metadata and no PNG text metadata. A visual review of both formats confirmed repeated headers, page numbers and readable rows without clipping. The first statement page has 20 rows. The fixture also verified that report generation preserved the SQLite data revision. Native outputs and inspection images are outside Git.

The earlier native attempts selected a different account when the test assumed a fixed list order. The workspace runner now checks the selected customer before opening the preview. The M10e fixture also needed a longer keyboard focus pass to reach the new stock alerts. macOS, Windows, installer bundles and physical printers were outside this check. The separate M11e review is recorded above. CAL-01 and CORR-01 remain open.

## M11a · Reporting engine and shared projections

**Verified on Linux.** The owner authorized M11a only from published M10 (`be168da`). Verification covers the R09 reporting engine and the foundation of AC17. The dashboard and report workspace checks remain in M11b–M11c. AC18 remains scheduled for M11d–M11e.

1. Adapt the existing customer activity, supplier account, wage and inventory reads to project inclusive AD business-date windows. Keep current balances independent of the selected window. Preserve effective corrections, payment dates, allocation dates, explicit coverage and cost certainty.
2. Add `src-tauri/src/db/reporting/`, narrowly scoped read commands and `src/native/reporting.ts`. Resolve calendar and fiscal bounds and read all parts of each response in one SQLite snapshot. Use the designated collection location for regional attribution. Keep schema 12 and the existing screens.
3. Exercise the contracts with real migrations and synthetic data, run repository regressions, document the revision and period semantics, then stop for the owner’s High reasoning and M11b gate.

The working tree contains the Rust reporting module, shared calculation changes, scoped Tauri permissions, TypeScript bindings, synthetic fixtures and documentation. The active schema is 12 through `0012_supplier_materials.sql`. The accounting coverage includes an exact same-day “To current” transition, one region per customer with multiple branches, separate cash and advance events, and packing wages on their actual payment date. Fiscal filters read the saved policy and support an explicit end date within the fiscal year when CAL-01 limits the next boundary. [Reporting contract](DATABASE.md#m11a-report-contract-version-1) · [Acceptance cases](TEST_CASES.md#m11a-reporting-foundation-checks)

```sh
VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000
GLF_M02_XVFB="$PWD/src-tauri/target/m08-verification/native-tools/usr/bin/Xvfb" GLF_M02_WINDOW_ATTEMPTS=120 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe bash scripts/check-m02-native.sh --m11a-ipc
GLF_M02_XVFB="$PWD/src-tauri/target/m08-verification/native-tools/usr/bin/Xvfb" GLF_M02_WINDOW_ATTEMPTS=120 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe bash scripts/check-m02-native.sh --m10e
```

The final automated runner exited 0. It passed the calendar and palette checks, Prettier, ESLint, TypeScript, 56 frontend tests, Rust formatting, Clippy with warnings denied, 136 Rust tests, the frontend build and the unbundled Linux release build. Vite retained its existing 507.01 kB main chunk advisory. The Rust fixtures include a report reading the same revision during a concurrent committed write and a material period movement wider than the range of a single stock balance.

The M11a native run invoked all four reporting commands in an isolated Linux WebKit profile. An independent `sqlite3 -readonly` query returned `ok` for integrity, no foreign-key errors, 2,001 paisa in opening customer due, 3,002 paisa in opening supplier due, 2,501 paisa in receipts and 2,001 paisa allocated. The report and source agreed at revision 5. The existing M10e native regression also exited 0, including keyboard and mouse workflows, restart and matching live and managed snapshot rows at revision 28. The first sandboxed native attempt could not bind X11 sockets. The isolated rerun with local socket access passed. With system Xvfb, omit `GLF_M02_XVFB` from the reproduction commands.

macOS, Windows and installer bundles were outside this Linux check. CAL-01 and CORR-01 remain open. M11a stayed uncommitted through that review. The owner subsequently approved the checkpoint and authorized M11b–M11d.

## M10 development checkpoint approval

The owner approved M10a–M10e and authorized `Complete M10 suppliers, materials and payable accounting` on GitHub `main`. The publication review checked the approved M10 scenarios against the M10e report and its completed Linux evidence. The checkpoint uses schema 12. The existing correction limits, CAL-01, CORR-01 and M15 acceptance still apply. The owner subsequently authorized M11a from that published checkpoint. [M10e verification report](M10E_VERIFICATION.md)

## M10e · Independent verification

**Verified on Linux.** The owner authorized M10e from the then-uncommitted M10a–M10d development checkpoint on `main` at `9cc8a90`. The later checkpoint approval covers publication of M10.

1. Review D09, the schema 12 migration, the shared stock/account services and M10 UI against all 14 approved scenarios. Add an independent native fixture and a read-only SQLite checker for the actual supplier obligations, cash, allocation sources, individual line rounding, stock observations, both cartons and nonzero customer margins. Cover AC06–07, AC09, AC11 and AC16.
2. Check dated eligibility and draft behavior, duplicate/stale/invalid writes, correction limits, rollback, populated schema 11 upgrade and actual staged restore. Fix reproduced defects with specific regressions in the Rust and frontend suites. Cover AC01–03, AC05, AC13 and AC15.
3. Reconcile the live native dataset, managed snapshot and reopened release profile. Run the automated checks and the established Linux regressions across M01–M10. Record the actual results, migration, remaining release gates and reproduction commands in the verification report. Stop at M10e.

The independent fixture reconciled NPR 5,000.00 due, zero advance and NPR 95,000.00 in actual cash after the approved application. It checked exact line rounding, unknown total-only line costs, both carton SKUs, the confirmed shortage and physical count, and nonzero customer margins. The Linux release and the managed snapshot agreed on revision 28 and all checked source rows. Rust verified populated schema 11 migration and rollback, actual staged schema 12 restoration and tamper rejection. The migration remains `0012_supplier_materials.sql`.

M10e fixes the manual supplier payment draft in `src/suppliers/finance-editor.tsx` and the opening due date in `src/suppliers/supplier-ledger.tsx`. Focused frontend tests reproduce both issues. `src-tauri/tests/m10_suppliers.rs` and `src-tauri/src/db/tests.rs` strengthen write, recovery and migration verification. The independent synthetic dataset and reconciliation live in `scripts/fixtures/m10e-ipc.js`, `scripts/fixtures/m10e-workspace.sh` and `scripts/check-m10-reconciliation.py`. The standard automated suite exited 0 with 56 frontend and 132 Rust tests, formatting, lint, type checking, Clippy and the unbundled Linux release build. [Verification report](M10E_VERIFICATION.md)

The Linux native runner exited 0 in all seven final modes, `--m07e`, `--m08d`, `--m08e-receipt`, `--m09d`, `--m09e`, `--m10d` and `--m10e`. The receipt replay fixture now checks schema and data revision separately. The M01 workspace case scrolls Overview's Inventory quick link into view before clicking it. The report records the failed attempts, commands, system settings and source row counts. macOS, Windows and installer bundles remain untested. Local evidence is in the ignored `src-tauri/target/m10e-verification/` directory.

## M10b–M10d · Authorized sequence

The owner approved M10a and authorized M10b, M10c and M10d in sequence on 19 December 2026. The starting tree is the uncommitted schema 12 foundation on `main` at `9cc8a90`. M10e and publication require separate authorization.

1. **M10b verified on Linux.** Add purchase entry, history and reference tabs in `src/suppliers/`, connected from Materials and supplier profiles. Reuse the catalogue, exact values, dated draft and review controls, and stock and payable previews. Verify AC02–03, AC05–06 and AC16 before starting M10c.
2. **M10c verified on Linux.** Extend supplier profiles with authoritative balances, dated ledgers, FIFO and reviewed manual payments, explicit applications, and supported audited corrections. Preserve original cash and allocation identities. Verify AC03, AC05–06 and AC13, AC16 before starting M10d.
3. **M10d verified on Linux.** Integrate manual use and confirmed shortages with the existing stock workspace, movement history and stock counts. Extend Overview with supplier and material projections. Verify AC03, AC05, AC07 and AC16, including immediate refresh, and stop for owner review and Very High reasoning.

### M10b · Material purchase interface

The Materials workspace offers purchase entry and dated history, with links from supplier profiles and stock movements. Purchase details open by stable event ID and resolve the issued reference for the tab. `src/suppliers/{material-lines,purchases,transaction-editor,history,detail}.tsx` uses the shared searchable picker, dated draft and review, stock history, and the schema 12 M10a contracts. The live individual total uses integer paisa and the shared six-place input rules. The posting review shows the authoritative Rust result, including unknown line prices in total-only mode.

`VITEST_MAX_WORKERS=2 npm test -- --testTimeout=20000` passed all 52 tests. `npm run lint`, `npm run build`, the focused purchase test, and `CARGO_BUILD_JOBS=1 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --test m10_suppliers` passed. On Linux, the `--m10b` native fixture used the built frontend in the isolated development WebView and posted 1.005 custom units and two loose cartons. The issued reference opened in the selected detail tab and SQLite independently returned 501 paisa and the two stored line amounts of 101 and 400 paisa. The first probes exposed brittle keyboard/scroll selectors. The successful posting trace reached the detail tab with suffix 82 under the seeded fiscal policy, and the original runner had expected suffix 83. The runner now reads the actual issued reference. The corrected `bash scripts/check-m02-native.sh --m10b` run exited 0. macOS and Windows remain untested.

### M10c · Supplier accounting interface

Supplier profile tabs now have a Supplier account view. `src/suppliers/{supplier-ledger,finance-editor,allocations,detail}.tsx` reads the authoritative supplier balance, keeps opening dues separate from purchases and cash, and lists dated ledger, purchase, payment and advance application records. Payment defaults to FIFO with a manual option against dated obligations. Advance applications identify both source records. The transaction detail shows effective and historical revisions with reviewed same-date correction and void actions.

`VITEST_MAX_WORKERS=2 npm test -- --testTimeout=20000` passed 53 frontend tests. `npm run typecheck`, `npm run lint`, and `npm run build` exited 0. The first manual allocation test found the same reference in hidden draft fields and the visible review. It now checks the accessible review cell. The Vite build warned that the main chunk exceeded 500 kB after minification.

`bash scripts/check-m02-native.sh --m10c` exited 0 using the isolated Linux WebView and the display settings below. It posted FIFO cash of NPR 10.00, received an NPR 8.00 total-only purchase, applied an NPR 3.99 advance, and displayed NPR 4.01 due with NPR 30.00 in actual cash. A correction and void preserved the application audit and returned the supplier to NPR 8.00 due and NPR 3.99 advance with the same cash. SQLite independently checked the allocations, cash and post/edit/void sequence. Earlier native probes corrected a non-unique supplier search and the profile toggle accessibility role. Schema remains 12. macOS and Windows remain untested.

### M10d · Material consumption and inventory integration

`src/suppliers/{consumption,stock-levels}.tsx` and the shared stock workspace add dated manual use, independent low-stock and negative-stock alerts, movement source links, and physical counts. A consumption review uses the stock preview's revision and separately records the shortage confirmation. The existing transaction refresh updates material, account and Overview tabs after successful writes. The scoped `materials_overview` read adds supplier totals and active material levels from the existing Rust projections at one revision. Schema remains 12.

`CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000` exited 0 with 54 frontend and 130 Rust tests, calendar and palette checks, formatting, lint, type checking, Clippy, and the unbundled Linux build. After moving the supplier profile dialogs outside the profile/account switch, `VITEST_MAX_WORKERS=2 npm test -- --testTimeout=20000`, `npm run typecheck`, `npm run lint`, and `CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true npm run tauri -- build --no-bundle` passed again. The final Vite build warned that the 506.27 kB main chunk exceeded its 500 kB advisory threshold.

`bash scripts/check-m02-native.sh --m10d` passed on Linux x86_64 with WebKitGTK 2.54.4 and the display settings below using 100 window attempts. The rebuilt release reran the M10b and M10c workflows and opened the supplier profile editor from Account. Overview showed NPR 508.25 in supplier dues and NPR 3.99 in advances. The synthetic material crossed from 0.999999 units below the minimum to −0.000001 after an explicit confirmation. Cancelling the first shortage review left the revision unchanged. The existing physical count set stock to 1.250000 and SQLite retained the negative baseline. Overview and the stock tab refreshed immediately, and the low-stock alert showed after restart. The fixture also passed mouse history, compact resize and the light theme. The first M10d run reached the negative Overview alert and exposed an offscreen tab locator. The runner now exercises mouse history and the material-source link. `bash scripts/check-m02-native.sh --m09e` also exited 0 on the final release. It reconciled both the live and snapshot records, including NPR 85,000.00 July packing-adjusted margin, negative NPR 700.03 in August, and 300 settled and 470 unpaid shoe pairs. macOS, Windows and installer bundles remain untested.

## M10a · Supplier and material domain foundation

**Verified on Linux.** The owner authorized M10a only. Local `main` was clean at `9cc8a90`, and GitHub compare reported the same published M09 checkpoint on `main`. D09's pending advance allocation decision is superseded by the M10 authorization.

1. Add migration 0012 and Rust transaction services in `db/suppliers/` for purchases, cash payments, allocations, advance applications and consumption. Reuse the opening accounts, audit, fiscal references and write receipts. Validate integer paisa, millionths, immutable cost and unit snapshots, and eligibility in business-date and immutable-sequence order. Cover AC02–03, AC06 and AC16.
2. Extend the shared stock timeline and carton replay. Keep observation, automatic carton use and manual effects in the same projection. Reject unsafe dependent historical changes and require revision-bound confirmation for new manual shortages. Keep CORR-01 open. Cover AC06–07, AC13 and AC16.
3. Register typed IPC and verify a populated schema 11 upgrade, staged restore, tamper rejection, late rollback, stale review, request replay and relevant regressions. Cover AC01, AC03 and AC15. Stop for owner review before the interface stages.


Implementation is uncommitted on `main` from `9cc8a90`. Migration `0012_supplier_materials.sql` adds three immutable tables. `src-tauri/src/db/suppliers/` handles supplier transactions, balances and snapshot validation. The existing `opening_inventory/` services reconcile material and carton movements. The main-window capability registers the five scoped commands through `commands.rs` and `src/native/suppliers.ts`. Historical migrations 0001–0011 match the published checkpoint. [Schema and commands](DATABASE.md#m10a-supplier-and-material-transactions)

`CARGO_BUILD_JOBS=1 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline` exited 0 with 130 Rust tests on the final source. This includes replacement and void audit history, shared stock and customer-margin regressions, migration rollback from populated schema 11, actual restore of schema 11 and 12, tamper rejection, concurrent retry and late failure rollback. The first foundation run exposed fixture expectations for six-place quantity strings. The first full run also found four remaining active-schema assertions still expecting 11. Both were corrected and the rerun passed while retaining the original legacy schema assertions. The stock preview regression covers opening quantities before a first receipt and after voiding the only receipt.

`VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000` passed calendar and palette checks, formatting, lint, type checking, all 51 frontend tests and the frontend build. This invocation stopped at the four Rust assertions above. The Rust suite was rerun separately. `CARGO_BUILD_JOBS=2 cargo clippy --manifest-path src-tauri/Cargo.toml --locked --offline --all-targets -- -D warnings`, `cargo fmt --manifest-path src-tauri/Cargo.toml --all --check`, `npm run typecheck` and `npm run lint` exited 0 on the final source. `CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline` exited 0 for the Linux debug executable. The first sandbox run of `bash scripts/check-m02-native.sh --m10a` hit the X11 socket restriction. The elevated isolated `bash scripts/check-m02-native.sh --m10a-ipc` run then exited 0 with WebKitGTK 2.54.4, the five M10a commands and the M02–M05a IPC regressions. SQLite independently found NPR 20.00 cash, two allocations, minus one millionth of a unit in stock, and valid integrity and foreign keys. Omitting the allocation mode selected FIFO. Parallel compilation filled swap, so the original release build and one Rust test rerun were stopped. The final `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true npm run tauri -- build --no-bundle` exited 0. The rebuilt release reopened the schema 12 profile and reached Overview. `bash scripts/check-m02-native.sh --m10a` passed with the same isolated display settings.

Native reproduction uses `GLF_M02_XVFB="$PWD/src-tauri/target/m08-verification/native-tools/usr/bin/Xvfb"` when no system Xvfb is installed. The Linux runs also set `LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe` and `GLF_M02_WINDOW_ATTEMPTS=150` for M10a. The `bash scripts/check-m02-native.sh --m09e` rerun used 100 window attempts and exited 0. The initial M09e run selected Ordinary payment in the native fixture while the test expected Partial payment. The fixture now selects by keyboard and checks the payment type in preview before posting. The rerun reconciled the live and snapshot records, including NPR 85,000.00 July packing-adjusted margin, negative NPR 700.03 in August, 300 settled shoe pairs and 470 unpaid shoe pairs. macOS, Windows and installer bundles remain untested.

The supplier reconciliation recorded NPR 80,000 in opening and purchase dues, NPR 55,000 due after the first payment, NPR 15,000 advance after the second, then NPR 5,000 due and NPR 95,000 unchanged actual cash after explicit application. AC16 foundation coverage is separate from the pending M10 interfaces and M10e verification. Corrections stay on their original business date. Later supplier finance or worsened downstream shortages can block a correction or backdate. [Foundation checks](TEST_CASES.md#m10a-foundation-checks) · [CORR-01](CORR-01.md#m10a-supplier-and-material-dependencies)

## M09 checkpoint approval

The owner approved the verified M09 development checkpoint for publication to GitHub `main` as `Verify M09 department wages and production settlement`. This approval covers the 0011 development schema and the supported M09e evidence. [CAL-01](ROADMAP.md#cal-01--production-calendar-readiness) and [CORR-01](CORR-01.md) remain open release requirements. Personal end-to-end acceptance remains at M15.

## M09e · Independent verification

**Verified.** The owner authorized only M09e from the uncommitted M09d checkpoint on `main` at `9a98397`. The scope is AC14, R04, R07 and D10, with AC01, AC03 and AC15 for migration, write integrity and snapshot checks.

1. Reconcile fixtures A–E from fixed quantities, unit costs, receipts and wage cash in `scripts/check-m09-reconciliation.py`. Drive the native release through `scripts/fixtures/m09e-workspace.sh` and check the live database, the reopened native projections and a verified snapshot.
2. Review and test `src-tauri/src/db/{wages,production,accounting}/` and the wage, production and Overview interfaces. Verify distinct business dates, exact paisa, immutable review coverage, M08 migration, request replay, restore and CORR-01 safe refusals. Preserve the original dispatch snapshots and separate packing deduction.
3. Run the complete automated and Linux regression suites. Record defects, remaining blockers and reproducible commands. Stop for owner review after M09e.

Two focused regressions reproduced an omitted period indicator for unknown historical return cost and a snapshot check that skipped wage data attached to an audit entry without a posting identity. Both pass after the fixes. The existing 0011 schema is unchanged.

`VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000` and `CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline` exited 0. The full suite passed 51 frontend and 125 Rust tests, including rollback and restoration of populated schema 10 production, stale and concurrent requests, exact paisa, and safe CORR-01 refusals. It also passed formatting, lint, type checking, Clippy, the frontend build and the unbundled Linux build.

`bash scripts/check-m02-native.sh --m09e` passed on the rebuilt Linux release. The independent checker agreed on the live database and verified snapshot. Partial payment left 750 shoe pairs unpaid over three dates. After coverage and edit, current shoe output was 770, of which 300 remained covered and 470 were unpaid over two dates. The 400 upper pairs remained covered after the void review was canceled. July cash was NPR 60,000 for Shoes, NPR 30,000 for Uppers and NPR 15,000 for Packing. July sales-based and realised estimates remained NPR 150,000 and NPR 100,000. July was NPR 85,000 less Packing and August was negative NPR 700.03. [Expected and actual reconciliation](TEST_CASES.md#m09e-independent-reconciliation)

All six native commands below exited 0 on Linux x86_64 with WebKitGTK 2.54.4. The earlier supported M08 return, refund, dispatch reversal and receipt-replay cases passed. The M07e desktop rerun covered both themes, tab history, mouse side buttons, keyboard and draft protection, resize, restart, stock and dispatch workflows, and live and snapshot accounting reconciliation. The M09e replay preserves the original covered revisions and cash history. Both snapshot publication in the native run and actual staged restoration in Rust passed. The populated schema 10 test verified rollback, upgrade, an explicitly settled pre-upgrade production record, and restoration to its original unpaid state.

```sh
export GLF_M02_WINDOW_ATTEMPTS=150 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe
export GLF_M02_XVFB="$PWD/src-tauri/target/m08-verification/native-tools/usr/bin/Xvfb"
bash scripts/check-m02-native.sh --m09e
bash scripts/check-m02-native.sh --m09d
bash scripts/check-m02-native.sh --m09a
bash scripts/check-m02-native.sh --m08d
bash scripts/check-m02-native.sh --m08e-receipt
bash scripts/check-m02-native.sh --m07e
```

The native commands use synthetic profiles. Omit `GLF_M02_XVFB` when Xvfb is installed on the path. Logs and the initial failing regression output are under `src-tauri/target/m09e-verification/`. Documentation links, shell and JavaScript syntax, Git diff checks, and whitespace checks on added files passed. Schema 11 uses `0011_department_wages.sql` and M09e adds no migration. M00–M08 migration files match the published checkpoint. M09e changes the wage snapshot verifier, period accounting and Overview projections, the Rust and frontend tests, and the native fixture and SQLite oracle. At the end of M09e the worktree had 32 modified tracked paths and 18 new source paths, with an empty index.

Run `bash scripts/launch-m02-isolated.sh` from the repository root to open the built release with a fresh Linux profile. macOS, Windows and installer bundles remain untested. CAL-01, CORR-01 and the M08-01 and M08-04 business deferrals remain tracked. Personal end-to-end acceptance belongs to M15. Proposed checkpoint commit message is `Verify M09 department wages and production settlement`.

## M09b–M09d · Authorized sequence

The owner authorized M09b, M09c and M09d in order from the verified, uncommitted M09a schema 11 checkpoint. Each stage uses AC14, R04, R07 and D10. M09e has a separate authorization.

1. M09b adds the shared Shoes and Uppers workspace, BS/AD period and paid-status filters, separate cash and coverage reviews, and searchable histories with detail tabs. It reads M09a projections and keeps payment linkage optional.
2. M09c extends the same workspace and payment review for Packing. Covered dates are descriptive and payment business dates govern period cash.
3. M09d integrates current coverage into the production ledger and the authoritative period margin projection into the overview. Existing correction safeguards and historical cost snapshots govern the writes.

### M09b · Shoes and Uppers

**Verified.** `src/wages/` and the existing shell record tabs support department-specific cash and coverage reviews, active coverage selection, paid-status and BS/AD period filters and searchable payment history. The history read includes linked coverage counts. Schema remains 11.

`npm run typecheck`, `npm run lint`, `VITEST_MAX_WORKERS=2 npm test -- --testTimeout=20000` (48 tests), `CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --test m09_wages` (five tests), and `npm run tauri -- build --no-bundle` passed. `bash scripts/check-m02-native.sh --m09b` passed with the isolated display settings listed below. The final Linux run independently found one NPR 123.01 outflow and 10 covered upper pairs. Fixture reruns corrected ambiguous accessibility locators. Changes are uncommitted. M09c is next under the existing authorization.

### M09c · Packing

**Verified.** The Packing view shares the wage payment editor and searchable history and adds optional BS/AD covered dates. The amount summary uses the Rust projection by payment business date. Payment detail supports reviewed, reasoned corrections and erroneous-entry reversals. `npm run typecheck`, `npm run lint`, `VITEST_MAX_WORKERS=2 npm test -- --testTimeout=20000` (49 tests), and `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true npm run tauri -- build --no-bundle` passed. `bash scripts/check-m02-native.sh --m09c` passed with the isolated display settings below. The native check read the original NPR 55.01 and its effective NPR 60.02 correction on the same reference. Both versions retain the 17 July–15 August covered period. A fixture rerun stabilized native input focus. Schema remains 11. Changes are uncommitted. M09d is next under the existing authorization.

### M09d · Production and financial integration

**Verified.** The existing compact production ledger reads each record's revision-specific settlement and a Rust-calculated unpaid period total. Settlement detail and audit links retain the historical coverage. Overview uses the Rust financial projection and shared period filter. Wage histories separate settlement event dates from payment and production dates. Schema remains 11. The full automated suite passed with 51 frontend and 123 Rust tests and built the unbundled Linux release. The first integrated Linux run reached the verified coverage link, corrected Packing amount, separate upper cash, packing-adjusted estimate and restart. Its final window-close operation missed focus, so the fixture now activates the restarted window before closing. The integrated rerun, M09a, both M08 release regressions and the full M07e desktop regression exited 0 on Linux x86_64 with WebKitGTK 2.54.4. The M07e run covered both themes, mouse side buttons, keyboard workflows, draft protection, earlier operational workflows, restart and independent SQLite reconciliation.

`VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000` and `CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline` exited 0. Test logs are under `src-tauri/target/m09d-verification/`. The Linux commands are `bash scripts/check-m02-native.sh --m09d`, `--m09a`, `--m08d`, `--m08e-receipt` and `--m07e` with the display settings below. The integrated fixture observed a negative NPR 60.02 packing-adjusted estimate, unchanged unadjusted margins and NPR 123.01 shown separately as actual upper wage cash. The production and finance focused tests checked paid and unpaid filter navigation, the period request and historical unknown margin. Documentation links, shell syntax and tracked and untracked whitespace checks passed. The changes are uncommitted. macOS, Windows and installer bundles remain untested. [Workspace acceptance cases](TEST_CASES.md#m09b-through-m09d-workspace-checks-for-ac14)

## M09a · Wage payment and settlement foundation

**Verified.** The owner authorized M09a only. The baseline was a clean `main` at `9a98397`, matching `origin/main`. The GitHub compare returned identical for the published M08 checkpoint and remote `main`. [M08 checkpoint](https://github.com/Slime-x/Good-Luck-ERP/commit/9a983977abd0c860d7f4b9719b966839d95554ee)

1. Implement AC14, R04, R07 and D10 in migration 0011 and the Rust and typed IPC wage services. Reuse M05 production revisions, fiscal reference issuance, atomic audited writes and replay. Keep cash, production quantities and explicit settlement coverage independent.
2. Integrate the settlement warning into the existing production correction preview and preserve its stock and CORR-01 gates. Reuse customer period activity for the packing-adjusted estimate and retain unknown historical amounts.
3. Verify migration and rollback, domain and snapshot behavior, Linux IPC and production warnings, and all supported M01–M08 regressions. Stop after updating this checkpoint.

Implementation paths include `src-tauri/migrations/0011_department_wages.sql`, `src-tauri/src/db/wages/`, the production and accounting services, `src/native/wages.ts`, and the existing production editor. Synthetic verification uses `src-tauri/tests/m09_wages.rs` and `scripts/check-m02-native.sh --m09a`. [Schema and semantics](DATABASE.md#m09a-department-wage-payments-and-settlements)

`VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000` exited 0 with 47 frontend and 123 Rust tests. Calendar and palette checks, formatting, lint, type checking, Clippy, the frontend build and the unbundled Linux release build passed. `CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline` exited 0 for the debug executable. The first runs exposed a test-fixture lifetime issue, a Clippy finding and earlier tests that still expected active schema 10. The final suite preserves the historical schema 10 assertions and checks the new active schema 11.

```sh
export GLF_M02_WINDOW_ATTEMPTS=150 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe
export GLF_M02_XVFB="$PWD/src-tauri/target/m08-verification/native-tools/usr/bin/Xvfb"
bash scripts/check-m02-native.sh --m09a
bash scripts/check-m02-native.sh --m08d
bash scripts/check-m02-native.sh --m08e-receipt
bash scripts/check-m02-native.sh --m07e
```

All four native runs exited 0 on Linux x86_64 with WebKitGTK 2.54.4. The earlier release checks covered both themes, mouse side buttons, keyboard navigation, restart, draft protection, independent SQLite reconciliation, and the supported stock and customer-account workflows. The first native launch hit the sandbox's X11 socket restriction. An elevated isolated rerun reached the expected warning and exposed a mismatch in the fixture's accessibility lookup and fiscal suffix. The corrected run verified the warning text for both edit and void, draft cancellation, production correction consent, IPC and SQLite reconciliation. With a system Xvfb, omit `GLF_M02_XVFB`. Local logs are under `src-tauri/target/m09a-verification/`.

The AC14 fixtures verified 750 shoe pairs split into 500 settled and 250 unpaid, with one unpaid day and NPR 20,000.01 paid exactly once. They also verified separate upper coverage, the effect of a backdated row inside a previously covered range, supported corrections and the dependent-dispatch CORR-01 guard. July's known realised estimate of NPR 10,000.00 less NPR 5,100.02 in actual packing payments yielded NPR 4,899.98 known, retaining NPR 500 in cash with unknown margin. August used only August payments even when they cited July as their covered period. The suite exercised a negative result and confirmed that shoe and upper cash leaves both estimated margins unchanged. Migration rollback, duplicate request replay and duplicate coverage rejection, corrupted snapshot rejection and actual restoration passed. [AC14 figures and script](TEST_CASES.md#m09a-service-checks-for-ac14)

`python3 scripts/check-doc-links.py`, `bash -n scripts/check-m02-native.sh`, `git diff --check` and a whitespace scan of new files passed. Migration files 0001–0010 match the M08 checkpoint byte for byte. Schema 11 and the M09a changes are uncommitted. Run `bash scripts/launch-m02-isolated.sh` for a fresh Linux review profile. macOS, Windows and installer bundles remain untested.

## M08 publication and CORR-01

The owner authorized the development checkpoint `Verify M08 returns, refunds and supported correction replay` for GitHub `main` on 17 December 2026. Full historical-correction acceptance remains open. The [CORR-01 register](CORR-01.md) records the five limitations, the supported subset, technical reasons, required implementation and open acceptance tests. The [roadmap checkpoint](ROADMAP.md#corr-01--mandatory-historical-correction-checkpoint) requires technical resolution and owner sign-off before final production release and real-data migration. Waived-obligation returns and damaged-stock disposition remain separately deferred under M08-01 and M08-04. The owner subsequently authorized M09a only.

The publication check reviewed the M08e evidence and added CORR-01 reference and business-date guidance to existing refusals. The database guards retain their rejection rules. Tests now check unchanged revisions when a paid dispatch, dependent opening or refunded return is challenged, when receipt cash is corrected after a refund, and when a backdated dispatch conflicts with later inventory. The rebuilt release displays a CORR-01 refusal when the operator attempts to void the refunded return and leaves the original revision intact. The backup and migration schema stays at version 10. [Open acceptance cases](TEST_CASES.md#corr-01-open-acceptance-cases)

The publication rerun of `VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000` and `CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline` exited 0 with 47 frontend and 117 Rust tests, lint, format, type checking, Clippy and both Linux builds. `bash scripts/check-m02-native.sh --m08d`, `bash scripts/check-m02-native.sh --m08e-receipt` and `bash scripts/check-m02-native.sh --m07e` all exited 0 on the rebuilt release, with the Linux environment variables shown in the M08e section below. The full rerun covered prior desktop and IPC workflows, the audit baselines, SQLite integrity and foreign keys, and the M07 independent live and snapshot reconciliation. Documentation links, whitespace and shell syntax passed. Local logs are under `src-tauri/target/m08-publication/`.

## M08e · Independent financial and inventory review

The owner authorized M08e only. Work from schema 10 and the verified M08d workspace. The seven approved return and correction treatments govern the review. The documented unsupported histories and deferred accounting treatments remain explicit acceptance boundaries.

1. Calculate the expected cash, credit, due, advance, margin and physical balances for protocol fixtures A–G from their synthetic inputs. Compare the results with the Rust account, ledger and stock projections and the persisted allocation and audit rows. Extend `src-tauri/tests/{m06_dispatch,m07_accounting}.rs` and the reproducible native fixtures for missing coverage under AC03 and AC06–13.
2. Check migration from schema 8, atomic rollback, stale and duplicate requests, snapshot and actual restore, and accepted versus unapproved changes to accounting or stock history. Inspect `src-tauri/src/db/{accounting,dispatch,returns,opening_inventory}/` under AC02–03 and AC15–16. Preserve the original fiscal references, records and allocation snapshots. Fix defects within the approved rules and capture their regressions.
3. Run the complete automated suite and full Linux desktop regression. Exercise the correction and manual-confirmation path in a synthetic native profile. Record exact commands, results, open cases, the isolated launch command and the deferred M15 owner acceptance.

The focused regressions reproduced two defects. Dispatch detail used the original advance after receipt replay. It now reads the signed replay effects and shows the effective application alongside the original when they differ. Stock snapshot verification rejected a legitimately confirmed return that caused a later carton shortage. It now checks the originating return, return void or dispatch cancellation request for the specific shortage approval, with the existing request and fingerprint verification retained. The new fixture verified that the unconfirmed write rolls back and the confirmed balance of −1 carton survives actual restore. No migration was added. [Independent calculations and coverage](TEST_CASES.md#m08e-independent-financial-and-inventory-checks).

`VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000` and `CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline` exited 0 on the final source. The first command ran 47 frontend tests, 117 Rust tests, format, lint, type checking, calendar and theme checks, Clippy and the unbundled Linux release build. The schema 8 migration and restore fixture preserved the original receipt and ordered allocation baseline byte for byte. Snapshot fixtures rejected altered return quantities, refund sources and replay margin, with the active records intact. They also exercised fiscal references, stale and repeat submissions and forced late rollback.

These native runs exited 0 on CachyOS Linux with WebKitGTK 2.54.4. The first legacy rerun was stopped when the carton verification fix superseded its build. The commands below use the final build and isolated synthetic profiles.

```sh
export GLF_M02_WINDOW_ATTEMPTS=150 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe
export GLF_M02_XVFB="$PWD/src-tauri/target/m08-verification/native-tools/usr/bin/Xvfb"
bash scripts/check-m02-native.sh --m08e-receipt
bash scripts/check-m02-native.sh --m08d
bash scripts/check-m02-native.sh --m07e
```

`--m08e-receipt` required a replacement and separate confirmation, compared the original and effective advance after a second correction, and preserved all three original receipt audit snapshots byte for byte. Read-only SQLite reconciliation after both corrections gave NPR 111,500 effective cash, NPR 2,500 waived, NPR 21,300 realised estimated margin and zero refunds. `--m08d` covered linked and legacy returns, unpacked and damaged intake, consent and refund, return void, dispatch reversal, ledger and stock refresh, history navigation, restart and the M08a IPC checks. `--m07e` passed the full earlier desktop and IPC regression, including both themes, mouse side buttons, keyboard navigation, opening accounts, carton and production workflows, and the independent M07 live and snapshot reconciliation. The local logs are in `src-tauri/target/m08e-verification/`.

`python3 scripts/check-doc-links.py`, shell syntax, `git diff --check` and the new-file whitespace check passed. The published migrations `0001`–`0008` still match `252ff05`. Schema 10 uses `0009_receipt_metadata_corrections.sql` and `0010_customer_returns.sql`. M08e changes are in the Rust accounting and stock projections and verifier, dispatch detail, the existing M06 and M07 Rust fixtures and the native runner.

Run `bash scripts/launch-m02-isolated.sh` from the repository root to inspect the supported workflows in a fresh Linux profile. With system Xvfb, omit `GLF_M02_XVFB` for the native tests. macOS, Windows and installer bundles remain untested. CAL-01 remains tracked. Waived returns and damage disposition remain deferred under M08-01 and M08-04. The [publication checkpoint and remaining release blockers](#m08-publication-and-corr-01) follow this review. Personal end-to-end acceptance remains at M15.

## M08b–M08d · Authorized sequence

The owner authorized M08b, M08c and M08d in sequence from the uncommitted M08a checkpoint. The existing service guards define which histories can be changed. The subsequent M08e review has a separate authorization and checkpoint above.

1. M08b uses schema 10, return read commands, `src/returns/` and existing workspace tabs to enter, review and inspect linked and legacy returns. AC04, AC09–10 and AC13 cover saved prices, archived variants, physical quantities and distinct credit effects.
2. M08c adds correction reviews to posted record tabs and adds cash refund entry and history. AC03 and AC11–13 cover current balances, explicit confirmation, immutable originals, manual replacements and rejected dependencies.
3. M08d extends current inventory and customer views with return and correction activity, using the existing Rust projections and refresh provider. AC07–08 and AC11–13 cover stock, margin, original references, audit and restart.

### M08b · Returns workspace

`src/returns/` adds linked and legacy entry, dispatch selection by reference, BS/AD date or article, archived variants, original and previously returned quantities, exact physical counts and separate cost and credit previews. Return history opens persistent read-only detail tabs. The native read commands use the existing schema 10 records and effective return quantities. Posting reuses the M08a transaction and revision-bound review.

The first frontend run caught the shell regression that still treated Returns as an upcoming module. The test now checks that Returns opens its real editor while preserving the future-module assertions. Two dispatch tests also caught a projection selecting article numbers from the wrong query. The final run of `VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000` exited 0 with 47 frontend and 113 Rust tests, lint, format, TypeScript, Clippy, Vite and the unbundled Linux release. `CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline` built the native IPC test executable.

`GLF_M02_WINDOW_ATTEMPTS=75 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe GLF_M02_XVFB="$(cat /tmp/glf-m08-native-xvfb.path)" bash scripts/check-m02-native.sh --m08b` exited 0 on CachyOS Linux. The fixture posted a linked damaged return and a legacy sellable return with unknown cost, checked that refunds remained at zero, and verified return search, original-reference detail tabs, draft protection and restart. Earlier native attempts resolved the missing Xvfb package and accessibility label differences. The successful run used a signature-verified Arch Xvfb package extracted under `/tmp`. The next subtask is M08c.

### M08c · Corrections and refunds

`src/corrections/` exposes the supported dispatch void and reversal, receipt method and note corrections, receipt cash corrections and voids, and eligible return voids. Previews show original references, stock or carton movement where applicable, balances, receipt cash, estimated realised margin and affected manual allocations. The correction history query reads the append-only records. The refund editor under Payments uses available amounts returned by the existing cash-source allocation logic and records the confirmed cash outflow separately. Searchable refund records link to the source return. Schema 10 remains the persisted format. The documented M08a replay limits still apply.

`VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000` and `CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline` exited 0 with 47 frontend and 113 Rust tests, formatting, lint, type checking, Clippy and both Linux builds. `GLF_M02_WINDOW_ATTEMPTS=75 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe GLF_M02_XVFB="$(cat /tmp/glf-m08-native-xvfb.path)" bash scripts/check-m02-native.sh --m08c` exited 0. It confirmed a return void, searched its audit history, recorded the NPR 20,000 cash refund, reopened the refund detail, and reversed a historical dispatch under a new linked reference. SQLite confirmed the original receipt totals throughout. M08d follows under the existing authorization.

### M08d · Inventory, ledger and audit integration

`src/inventory/article.tsx`, `src/opening/stock-adjustment.tsx` and the dispatch article view show effective returned and dispatched totals, split physical stock, and historical movements with original references and cancelled or voided status. The combined customer ledger and receipt history use the existing effective accounting projections. They show return credits, actual refunds, linked reversals and corrections, advances, due, known and unknown costs, and signed changes in estimated realised margin. Audit rows include the reason, business date and recorded UTC timestamp. Rust read contracts and regressions are in `src-tauri/src/db/{accounting,dispatch,returns}/` and `src-tauri/tests/{m06_dispatch,m07_accounting}.rs`. Schema 10 remains current and all seven approved treatments still apply.

`VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000` exited 0 with 47 frontend and 113 Rust tests, formatting, lint, TypeScript, Clippy, calendar and theme checks, and the Linux release build. `CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline` exited 0.

`GLF_M02_WINDOW_ATTEMPTS=75 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe GLF_M02_XVFB="$(cat /tmp/glf-m08-native-xvfb.path)" bash scripts/check-m02-native.sh --m08d` passed on CachyOS Linux in isolated synthetic profiles. The return fixture confirmed NPR 30,000 in credits, NPR 110,000 in original receipts, NPR 20,000 in actual refunds and NPR 90,000 in cash retained. It checked effective physical totals, the voided intake and its reason, original references, the reversal in the combined ledger, the corrected NPR 6 receipt beside its NPR 10 original and persisted data after restart. The same run passed the M08a native IPC fixture and SQLite integrity and foreign-key checks. Earlier runs needed the AT-SPI assertions adjusted for table roles and NPR digit grouping, then explicit window activation for the post-restart interaction. [Workspace verification fixtures](TEST_CASES.md#m08bm08d-workspace-checks).

The `--m07e` regression at 75 window attempts reached the M04 stock-tab reopen and timed out waiting for the accessibility tree. The captured screen showed the restored article and a separate reopen of its synthetic profile confirmed the heading and SQLite integrity. The resumed verification on 17 December passed the automated suite and both builds again. At 150 window attempts, the native regression passed the stock-tab reopen and reached the M06 customer ledger test. That test attempted to click a dispatch reference below the visible area after the M08d summary expanded. `scripts/fixtures/m06-workspace.sh` now focuses that reference before clicking it and retains the linked-record and restart assertions.

The 17 December runs below all exited 0 on CachyOS Linux with WebKitGTK 2.54.4. The full regression exercised the existing M01–M07 workflows, both themes, side-button navigation, keyboard and mouse entry, and restart. It reconciled all six M07 accounting cases in the live synthetic database and its snapshot and checked SQLite integrity and foreign keys. The local run logs are under `src-tauri/target/m08-verification/`.

```sh
export GLF_M02_WINDOW_ATTEMPTS=150 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe
export GLF_M02_XVFB="$PWD/src-tauri/target/m08-verification/native-tools/usr/bin/Xvfb"
bash scripts/check-m02-native.sh --m06e-only
bash scripts/check-m02-native.sh --m08d
bash scripts/check-m02-native.sh --m07e
```

Omit `GLF_M02_XVFB` when Xvfb is already installed in `PATH`. Run `bash scripts/launch-m02-isolated.sh` to inspect the Linux release in a fresh profile. The supported workflows are verified on Linux. macOS, Windows and installer bundles remain untested. The M08a limits on in-place dispatch edits and dependent historical replay still apply, along with the approved deferrals for waived obligations and damage disposition.

## M08a · Returns and correction service foundation

GitHub `main` and local `HEAD` both matched `252ff05ef99df2dfe264030fad46e5efa4afc195` at preflight. The published M07 migration `0008_receipt_audit.sql` seals original receipt and ordered allocation data. M08a retains those records and verification checks. The owner approved all seven preflight recommendations. [Approved M08 decisions](DECISIONS.md#m08a-owner-approval--2026-12-15).

1. For AC04, AC09–10 and AC13, use the immutable dispatch read in `src-tauri/src/db/dispatch/` for a typed linked-return preview of quantities, physical intake, original-price credit and estimated cost. Exercise archived variants and multiple lines with historical pricing.
2. For AC01–03, AC11–13 and AC15, add an append-only receipt method and note correction with a reason, revision-bound review, original reference and request replay. Use `src-tauri/src/db/accounting/`, migration `0009_receipt_metadata_corrections.sql`, and the existing local Tauri command boundary. Preserve the original cash, settlement and allocation data and carry them into snapshot verification.
3. For AC07–09, AC13 and AC16, use the existing physical replay to preview how suppressing a dispatch affects later shoe production and carton deductions. Check the D02 four-posting fixture and preserve downstream dispatch safeguards.
4. Extend the existing stock and accounting projections for approved linked and legacy returns and cash refunds. Replay affected historical corrections against their approved allocation policies and guard dependent movements. Verify AC06–13 and AC16 with isolated synthetic fixtures. Run native IPC, migration, snapshot and restore, rollback and regression checks. M08b–M08d require separate authorization after M08a is verified.

### Implementation checkpoint

The uncommitted checkpoint includes schema 10 via `0009_receipt_metadata_corrections.sql` and `0010_customer_returns.sql`. The published migrations 0001–0008 match the M07 checkpoint. `src-tauri/src/db/returns/` posts both approved intake paths, keeps unused return advances traceable to original receipts, and posts actual refunds separately. It also supports an original-reference return void when later customer activity has yet to depend on that return. `src-tauri/src/db/dispatch/corrections.rs` supports cancellation and linked reversal of an unallocated dispatch. The stock replay recomputes production and carton effects while retaining the original dispatch source. `src-tauri/src/db/accounting/` replays same-date historical receipt cash corrections and voids with manual allocation confirmation. The original M07 receipt and allocation snapshots survive these changes. [Schema and IPC](DATABASE.md#m08a-return-refund-and-replay-write-contracts) · [AC13 fixtures](TEST_CASES.md#m08a-service-checkpoint-checks).

Open acceptance work includes in-place dispatch edits, posted dispatch corrections that must reconcile existing allocations or returns, and changing opening balances after dependent customer activity. Receipt edits that alter the original effective date or involve earlier return or refund events need extended financial replay. Return voids after dependent customer events and corrections to a previously posted cash refund also need replay. The current service rejects histories whose dependent transactions it cannot reconcile. M08-01 and M08-04 deliberately defer waived-obligation returns and damaged recovery and write-off. CAL-01 remains open and final owner-operated acceptance remains deferred to M15.

### Verification of the implementation checkpoint

- `VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000` exited 0 with 47 frontend tests and 111 Rust tests, calendar and Obsidian checks, formatting, lint, type checking, Clippy, the Vite build and the unbundled Linux release. `CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline` built the development app. The final regression additions cover rejection of tampered return quantities in a structurally valid SQLite backup and voiding an erroneous cash receipt as an accounting correction. The final rerun of `cargo fmt --manifest-path src-tauri/Cargo.toml --all --check`, `CARGO_BUILD_JOBS=2 cargo clippy --manifest-path src-tauri/Cargo.toml --locked --offline --all-targets -- -D warnings` and `CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline` exited 0 with 113 Rust tests.
- `GLF_M02_WINDOW_ATTEMPTS=150 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe GLF_M02_XVFB=/tmp/glf-m07-publish-xvfb.IoZFzdJ8/usr/bin/Xvfb bash scripts/check-m02-native.sh --m08a-ipc` exited 0 on CachyOS Linux. It exercised a linked quote, a blocked waived-obligation return, damaged and legacy return posting, a separate cash refund, receipt metadata and cash corrections, dispatch reversal, return void, snapshots and restart. The fixture reconciled all effects in an isolated profile with SQLite integrity and foreign-key checks. The initial sandboxed native attempt could not create the X11 socket. The successful run used the locally approved execution outside that sandbox with isolated data.
- `GLF_M02_WINDOW_ATTEMPTS=150 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe GLF_M02_XVFB=/tmp/glf-m07-publish-xvfb.IoZFzdJ8/usr/bin/Xvfb bash scripts/check-m02-native.sh --m07e` exited 0 on the same release. Native regressions passed through M07, including both Obsidian themes, mouse side buttons, keyboard navigation, draft protection, restarts, and prior data workflows. The independent M07 reconciliation passed against the live synthetic image and its snapshot. Omit `GLF_M02_XVFB` when `Xvfb` is installed in `PATH`.
- The numeric acceptance fixtures verify the Rs. 19,000 paid and unpaid return credit, Rs. 15,000 cost reversal, Rs. 16,000 realised margin after full payment and Rs. 76,000 net retained cash after the separate refund. A stock replay void moved the one-carton deduction to the earlier production event and left 11 cartons and 10 unpacked pairs. The manual allocation fixture required a specific replacement plus confirmation, and restore preserved the original receipt and complete correction audit. The M07 schema 8 migration and restore tests compare the original sealed record and allocation snapshot byte for byte.
- `python3 scripts/check-doc-links.py` verified 138 links and anchors. `bash -n scripts/check-m02-native.sh`, `git diff --check`, the whitespace check for new files and `git diff --exit-code HEAD -- src-tauri/migrations/000[1-8]*` passed. The staging area is empty.

Run `bash scripts/launch-m02-isolated.sh` from the repository root for a fresh Linux profile. macOS, Windows and installer bundles remain untested. The M08a work was based on `252ff05`. Extending allocation replay to a historical dispatch replacement with dependent cash remains open under [CORR-01](CORR-01.md). The owner subsequently authorized M08b–M08d for the supported workflows.

## M07 · Owner approval and publication

On 15 December 2026 the owner approved M07 for continued development and authorized publishing the verified checkpoint to GitHub `main` as `Complete M07 customer payments, advances and realised margin`. The review matched AC11–12 to the independent reconciliation for FIFO, manual allocation, advances, waivers, unknown costs and signed cumulative rounding. The automated and native evidence also covers request replay, stale reviews, rollback, migration and staged restore. [M07e verification](#m07e--independent-accounting-and-release-review) · [Reconciliation fixtures](TEST_CASES.md#m07e-independent-reconciliation-and-release-checks).

The publication rerun of `VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000` exited 0 with 97 Rust and 47 frontend tests, formatting, lint, type checking, Clippy and both builds. The first attempt exited 143 during release compilation after the tests passed. The release passed separately with `CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true npm run tauri -- build --no-bundle`, then again in the full rerun.

`GLF_M02_WINDOW_ATTEMPTS=150 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe GLF_M02_XVFB=/tmp/glf-m07-publish-xvfb.IoZFzdJ8/usr/bin/Xvfb bash scripts/check-m02-native.sh --m07e` exited 0 on CachyOS x86_64 Linux with WebKitGTK 2.54.4. The native GUI and IPC regressions passed through M07. All six independent cases matched in the live and snapshot images, including audit snapshots, fiscal references, SQLite integrity and foreign keys. `python3 scripts/check-doc-links.py` verified 125 links and anchors, and `git diff --check` passed.

The checkpoint uses schema 8. Migration `0008_receipt_audit.sql` runs after schema 7 validation and a verified pre-migration backup. It records a baseline for existing receipts. New receipts seal their original amounts and ordered allocations in the posting transaction. Restore compares the audit baseline with the receipt and replays the allocation rules. Schema 7 backups have no pre-upgrade receipt-audit baseline. [Receipt audit and restore](DATABASE.md#m07e-receipt-audit-and-restore).

Unsafe backdates and changes to openings after receipt activity require later reconciliation. The printable ledger and “To current” remain scheduled for M11. macOS, Windows and installer bundles remain untested. CAL-01 remains tracked for M14. Owner-operated acceptance remains deferred to M15. M08 requires separate authorization.

## M07e · Independent accounting and release review

The owner authorized M07e only from the verified, uncommitted M07a–M07d worktree on `main` at `7ba45c2`.

1. Compare AC11–12 and D03–D04, D07–D08 against the documented receipt, dispatch, opening, scope and date rules. Independently reconcile fixtures A–F and stored running balances from synthetic SQLite records using exact rational arithmetic.
2. Exercise AC01–03, AC06, AC09–12 and AC15, including request replay, rollback, date guards, fiscal references, actual restore and logical snapshot integrity. Apply scoped fixes in the existing Rust accounting services and desktop components and test each regression.
3. Rebuild the Linux release and debug IPC executable, run the full automated and isolated M01–M07 native checks, and document exact results, limits and the proposed M07 checkpoint. Personal end-to-end acceptance remains scheduled for M15.

### Findings and fixes

- The opening projection treated a zero opening balance with known historical cost like a zero-total sale. The review reproduced an incorrect Rs. 27 loss. The projection now leaves zero openings neutral and still recognises the cost of an actual zero-total dispatch exactly once.
- Schema 7 could accept an altered but internally plausible receipt or a manual allocation moved between equivalent obligations. The new schema 8 audit migration seals the original receipt and ordered allocations in the write transaction. Staged restore checks the original snapshot as well as the reconstructed amounts. The upgrade preserves existing receipts and request replay and captures a baseline after validating the preceding schema. The new baseline cannot prove earlier values in a schema 7 image.
- A manual line could disappear from settlement review after moving the business date before its obligation. The editor now requires explicit removal or a date that keeps the entered allocations eligible. A frontend regression protects the other entered amounts when clearing those lines.

The independent native IPC fixture reconciled all six synthetic cases in both the live schema 8 file and its verified snapshot. `GLF_M02_WINDOW_ATTEMPTS=150 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe GLF_M02_XVFB=/tmp/glf-m07d-xvfb.jjaojUa1/usr/bin/Xvfb bash scripts/check-m02-native.sh --m07e-oracle` exited 0. The oracle matched every allocation, including its funding revision, target and margin. It checked 13 unique payment references and the immutable receipt audits.

`VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh --testTimeout=20000` exited 0 with 97 Rust and 47 frontend tests, formatting, lint, type checking, both builds, Clippy, the calendar and colour palette checks. The first pass stopped during type checking because the new test called a query on the keyboard input object. The rerun passed after correcting the test query. `CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline` also passed for the native IPC executable. [Expected amounts and reproduction](TEST_CASES.md#m07e-independent-reconciliation-and-release-checks).

### Final verification and handover

- `GLF_M02_WINDOW_ATTEMPTS=150 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe GLF_M02_XVFB=/tmp/glf-m07d-xvfb.jjaojUa1/usr/bin/Xvfb bash scripts/check-m02-native.sh --m07e` exited 0 on CachyOS x86_64 Linux with WebKitGTK 2.54.3. It exercised M01–M07 native regressions, both Obsidian themes, mouse side-button and keyboard navigation, payment draft protection, manual allocation, waiver consent, an advance hold followed by automatic application, linked details and filtered ledger and restart. It repeated the independent reconciliation on both SQLite images.
- The native ledger fixture reopened at revision 13 and reconciled Rs. 122,000 actual cash, Rs. 117,950 allocated, Rs. 4,050 available advance, Rs. 8,000 waived and Rs. 18,200 estimated realised gross margin. Its July 22 filter preserved Rs. 20,000 brought forward and displayed Rs. 12,000 in-period cash and Rs. 3,200 realised margin. SQLite integrity returned `ok` and the foreign-key query returned zero rows.
- The Rust cases verified populated schema 6 and schema 7 upgrades, intact references after actual restore and restart, exact split and signed rounding, cross-branch allocation order, concurrent receipt replay, stale review and unsafe date rejection, and rollback of stock, allocations, receipt audit and counters. Tampered backup tests preserved the live profile.
- `python3 scripts/check-doc-links.py`, script syntax checks, `git diff --check` and whitespace checks for all new source files passed. Migrations 0001–0006 match the published M06 checkpoint.

M07 was verified against the published M06 checkpoint at `7ba45c2`. Migration 0007 implements accounting and migration 0008 adds the receipt audit. The main implementation paths are `src-tauri/src/db/accounting/`, `src-tauri/src/db/dispatch/`, `src/payments/`, `src/dispatch/` and the typed native contracts. Launch an isolated Linux profile with `bash scripts/launch-m02-isolated.sh`. All verification used synthetic profiles.

Untested platforms are macOS, Windows and installer bundles. Unsafe backdates and changes to openings after receipt activity remain subject to M08 reconciliation. Owner-operated end-to-end acceptance remains scheduled for M15. CAL-01 remains tracked for M14.

## M07b–M07d · Authorized sequence

The owner authorized the three stages in order from the verified, uncommitted M07a foundation on `main` at `7ba45c2`. Schema 7 is the dependency.

1. M07b verified. Add Payments entry, searchable history, read-only receipt details and dispatch advance review. Reuse the customer picker, dated posting editor, tab history and revision-bound Rust allocation. Verify AC02–05 and AC11.
2. M07c verified. Use the same receipt form and M07a settlement service for explicit cash and waiver allocation. Verify AC03, AC05 and AC12 before proceeding.
3. M07d verified. Project dated account activity in Rust from the existing sources. Connect the customer account, payments and dispatch details. Verify AC04–06, AC09 and AC11–12, brought-forward balances and restart, then stop for M07e authorization.

### M07b verification

The Payments module adds dated FIFO and manual receipt entry, searchable history, and read-only receipt tabs. The customer and dispatch views display available advance. Dispatch preview shows the amount applied and remaining and supports an explicit override. Changes are in `src/payments/`, the existing date editor and workspace, and the scoped Rust receipt option and history reads. Schema remains 7.

- `npm run lint`, `npm run typecheck`, and `VITEST_MAX_WORKERS=2 npm test -- --testTimeout=20000` passed with all 43 frontend tests. The first concurrent run reached the five-second shell test timeout. The rerun retained its assertions and allowed more execution time.
- `CARGO_BUILD_JOBS=2 cargo clippy --manifest-path src-tauri/Cargo.toml --locked --offline --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline`, and the corresponding locked offline debug build passed. All 91 Rust tests passed. `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true npm run tauri -- build --no-bundle` passed.
- `GLF_M02_XVFB=/tmp/glf-m07-xvfb.AglyKmUG/usr/bin/Xvfb bash scripts/check-m02-native.sh --m07b-only` exited 0 with synthetic profiles. The Linux fixture posted Rs. 5,000 FIFO and Rs. 10,000 manual with Rs. 5,000 excess credit, protected a draft, filtered history, opened the original receipt, and checked SQLite integrity and foreign keys. The early native fixture assertions were adjusted to use the amounts and reference buttons exposed by WebKitGTK accessibility.


### M07c verification

The shared Payments editor now records per-obligation cash and waivers for settlements, including waiver-only entries. Review shows the known waiver effect and unknown exposure and requires affirmative confirmation. Search and immutable receipt details identify settlement type and the waived amount separately. Schema remains 7. The primary changes are in `src/payments/` and the Rust receipt preview.

- `npm run lint`, `npm run typecheck`, and `VITEST_MAX_WORKERS=2 npm test -- --testTimeout=20000` passed with all 44 frontend tests. The new case exercises an unknown-cost pure waiver, the consent gate and the exact write payload.
- `CARGO_BUILD_JOBS=2 cargo clippy --manifest-path src-tauri/Cargo.toml --locked --offline --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline`, the locked offline debug build, and `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true npm run tauri -- build --no-bundle` passed. All 91 Rust tests passed, including partial, full and unknown-cost waivers, cumulative rounding and below-cost cases.
- `GLF_M02_XVFB=/tmp/glf-m07-xvfb.AglyKmUG/usr/bin/Xvfb bash scripts/check-m02-native.sh --m07c-only` exited 0. The Linux fixture rejected an unconfirmed waiver at revision 10, then posted Rs. 7,000 actual cash and Rs. 3,000 waived against Rs. 10,000 remaining. It verified the Rs. 2,400 known waiver effect, Rs. 1,000 negative event margin, immutable settlement tab and SQLite integrity.


### M07d verification

The Customer account now shows lifetime and selected-period totals, a combined chronological ledger, and separate dispatch and payment histories. The ledger opens the original opening, dispatch or payment record. Dispatch detail links applied advances to the original receipt and shows the remaining obligation and realised estimate separately from its sales estimate. The projection runs in Rust under the existing schema 7. Implementation is in `src-tauri/src/db/accounting/activity.rs`, `src/dispatch/customer.tsx`, the dispatch detail and the scoped native contracts. Payment history includes the waived amount in its own column.

- `npm run format:check`, `npm run lint`, `npm run typecheck`, `VITEST_MAX_WORKERS=2 npm test -- --testTimeout=20000` and the isolated follow-up `VITEST_MAX_WORKERS=2 npm test -- --testTimeout=20000 src/dispatch/customer.test.tsx` passed. The final full suite passed all 46 tests, including shared BS/AD period presets, the original opening record link and the dispatch advance override visibility.
- `cargo fmt --manifest-path src-tauri/Cargo.toml --all --check`, `CARGO_BUILD_JOBS=2 cargo clippy --manifest-path src-tauri/Cargo.toml --locked --offline --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline`, the locked offline debug build and `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true npm run tauri -- build --no-bundle` passed. The suite passed all 92 Rust tests. The dated fixture uses fixed paisa expectations for brought-forward debt and advance, same-day ordering, unknown-cost opening allocations, zero-value loss and the original funding date.
- `GLF_M02_XVFB=/tmp/glf-m07d-xvfb.jjaojUa1/usr/bin/Xvfb bash scripts/check-m02-native.sh --m07d-only` exited 0. The Linux release refreshed the account after settlement, receipt and a dispatch that applied an advance. The July 22 filter showed Rs. 20,000 brought-forward advance, Rs. 12,000 actual cash and Rs. 3,200 estimated realised gross margin. The dispatch and payment views linked to the original records and the release reopened the dispatch after restart. SQLite confirmed Rs. 122,000 lifetime cash, Rs. 4,050 unused advance, Rs. 8,000 waived and Rs. 18,200 estimated realised gross margin, with integrity and foreign-key checks passing. Earlier fixture attempts reached the expected totals and were corrected to focus the adjacent view control and wait for restart activation.

The initial M06 multiline desktop rerun missed a quantity field after the advance control increased the form height. The dispatch editor now shows that control when the selected customer has available credit. The rebuilt release passed the full M07d, M07b and M07c focused native reruns using `GLF_M02_XVFB=/tmp/glf-m07d-xvfb.jjaojUa1/usr/bin/Xvfb bash scripts/check-m02-native.sh --m07d-only` and the corresponding `--m07b-only` and `--m07c-only` modes. The M06 regression also passed all its assertions with `GLF_M02_WINDOW_ATTEMPTS=150 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe GLF_M02_XVFB=/tmp/glf-m07d-xvfb.jjaojUa1/usr/bin/Xvfb bash scripts/check-m02-native.sh --m06e-only`. Earlier Xvfb attempts timed out waiting for WebKit accessibility after the negotiated price was saved. The final retry allowed more time for the same assertions and verified the compact dark-mode shortage workflow.

`python3 scripts/check-bs-calendar.py`, `python3 scripts/check-obsidian.py`, `python3 scripts/check-doc-links.py`, shell and JavaScript syntax, `git diff --check`, and new-file whitespace checks passed. All profiles were synthetic and isolated. macOS, Windows and installer bundles remain untested. Launch a separate Linux profile with `bash scripts/launch-m02-isolated.sh`. Changes remain uncommitted on `main` at `7ba45c2`. [Reproduce the checks](TEST_CASES.md#m07bm07d-workspace-and-ledger-checks).

## M07a · Customer accounting foundation

The owner authorized M07a only. The clean starting checkout matched GitHub `main` and `origin/main` at `7ba45c2`.

1. Add migration 0007 and a Rust accounting service under `src-tauri/src/db/`. Reuse opening accounts and dispatch obligations, fiscal references, the write transaction, request replay and D03 rounding. Keep cash, allocations, waivers, outstanding, available advances and estimated margins independently reconcilable. Verify AC02–03, AC06, AC11–12 and AC15.
2. Integrate advance application and account projection with M06 dispatch preview and posting. Preserve branch sharing, stock movements and zero-value losses. Add the typed local IPC contract without beginning payment screens. Verify AC04 and AC09–12.
3. Run synthetic service, migration, rollback, snapshot, actual restore, Linux IPC and regression checks. Update the schema, architecture and handover. Stop for M07b–M07d authorization.

Migration `0007_customer_accounting.sql` keeps the M04 opening and M06 dispatch obligation sources. It adds immutable receipt and allocation history with fiscal `P` references, FIFO and manual allocation, advances, settlement and waiver support, and exact D03 realised margin with a separate unknown-cost breakdown. The dispatch service previews and applies eligible advances in its existing stock and receivable transaction. A manual override can hold the advance or apply an explicit amount. The receipt write binds the review to the data revision and preserves its result on request replay. [Schema and IPC](DATABASE.md#m07a-customer-accounting).

Implementation and fixtures are in `src-tauri/src/db/accounting/`, `src-tauri/src/db/dispatch/`, `src-tauri/src/db/opening_inventory/accounts.rs`, `src-tauri/tests/m07_accounting.rs`, `src-tauri/src/db/tests.rs`, `src/native/accounting.ts` and `scripts/fixtures/m07a-ipc.js`. The main-window permission exposes the typed service commands. The changes are uncommitted on `main` at `7ba45c2`.

### M07a verification

- `VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh` exited 0. The final run passed 42 frontend tests, 91 Rust tests, formatting, lint, type checking, Vite, rustfmt, Clippy, calendar and palette checks, and built the native Linux release without bundling.
- The final Rust rerun used `CARGO_BUILD_JOBS=2 cargo clippy --manifest-path src-tauri/Cargo.toml --locked --offline --all-targets -- -D warnings` and `CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline`. Both exited 0 and all 91 Rust tests passed, including 12 accounting service cases and the legacy migration and restore fixture. The fixtures cover AC01–04, AC06, AC09–12 and AC15, including late rollback for receipts and dispatches with credit, request replay, stale reviews, actual restore, unknown costs and fiscal counters.
- `CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline` and the focused native `GLF_M02_XVFB=/tmp/glf-m07-xvfb.AglyKmUG/usr/bin/Xvfb bash scripts/check-m02-native.sh --m07a-only` exited 0. The fixture reconciled Rs. 125,000 sales, Rs. 110,000 actual cash, Rs. 5,000 waived, Rs. 10,000 outstanding and Rs. 19,000 estimated realised gross margin. The Rs. 20,000 receipt dated 21 July 2026 funded an allocation to the 22 July dispatch. SQLite reported `integrity_check=ok` and an empty foreign-key check. The initial sandboxed run could not bind the Xvfb Unix socket. The native rerun used an isolated Xvfb display and synthetic profiles with socket access.
- The full native `GLF_M02_XVFB=/tmp/glf-m07-xvfb.AglyKmUG/usr/bin/Xvfb bash scripts/check-m02-native.sh --m07a` run exited 0 on CachyOS x86_64 with WebKitGTK 2.54.3. It covered M01–M06 release workflows and M07a accounting IPC, including themes, keyboard and mouse side-button navigation, draft protection, restart, stock and account refresh, and SQLite checks. After making an omitted receipt allocation mode default to FIFO, the final rebuild and focused IPC rerun exited 0. It exercised omitted modes through Tauri and reopened the same accounting profile with the release binary at revision 10. SQLite integrity and foreign-key checks passed after reopening.

`python3 scripts/check-doc-links.py`, `bash -n scripts/check-m02-native.sh`, `node --check scripts/fixtures/m07a-ipc.js`, `git diff --check` and whitespace checks for the eight new files passed. The first TypeScript run exposed missing fields in the existing dispatch test fixture. The fixture now uses the extended typed contract and passes. Migrations 0001–0006 match the published checkpoint and the staging area is empty. Launch a separate Linux profile with `bash scripts/launch-m02-isolated.sh`.

M04 remains due-only for opening balances. Operational advances come from unapplied customer receipts. Confirmed backdates that preserve the established allocation history are supported. Changing a customer opening after receipt or waiver activity and backdates requiring reallocation are deferred to M08. The M07b payment workspace is the next smallest task after this checkpoint. macOS, Windows and installer bundles remain untested. [Reproduce the checks](TEST_CASES.md#m07a-customer-accounting-service-and-ipc-checks).

## M06 · Owner approval

On 5 December 2026 the owner approved M06 for continued development and authorized publication to GitHub `main` as `Complete M06 dispatch and receivables integration`. The publication review confirmed the M06 acceptance evidence below, including the three financial reconciliations, the 10, 0, 0, 1 carton sequence, migration, rollback and restore, and isolated Linux release and IPC verification. Personal end-to-end acceptance remains deferred to M15. The owner subsequently authorized M07a only.

## M06e · Comprehensive review

The owner authorized M06e only from the uncommitted M06a–M06d implementation on `main` at `4753743`. Schema 6 is the starting point.

1. Review AC09–10 and D01–D04, D06–D08 against dispatch entry, historical line snapshots, credit obligations and the canonical stock replay. Keep working M06a–M06d paths and add regressions for any defects found.
2. Independently reconcile the three 100-pair pricing cases and D02's four postings. Exercise AC01–04, AC06–10, AC12 and AC15 with isolated database, audit, rollback, migration, snapshot and restore fixtures.
3. Build the Linux release and debug IPC executable, run the automated suite and isolated native M01–M06 regressions, and document evidence, remaining limits and a proposed checkpoint commit. Stop after M06e.

### Review findings and corrections

- A draft kept the previous variant's overrides after the article or colour changed. Selling price overrides now follow the chosen customer and variant. Estimated cost overrides follow the variant. The stock review names both the article and colour so warnings are attributable when colour names repeat. The frontend regression reproduces the carried-over override and asserts the article on the reviewed stock row.
- The snapshot verifier accepted a structurally valid dispatch with the wrong default pricing source when the two potential sources had the same amount. Restore now verifies eligible parties and checks archived status, default price and cost provenance and default amounts against the master audit at the dispatch revision. Regression fixtures also verify rejection of an incorrect stock movement and a missing obligation, and prove the live profile survives each rejected restore.

### Reconciliation

Each 100-pair fixture opened at 200 sellable pairs and Rs. 50,000 due. The sale left 100 sellable pairs, recorded Rs. 75,000 estimated dispatch cost, preserved damaged stock, and created zero cash events and zero new carton usage. The Rs. 950 catalogue price reconciled to Rs. 95,000 revenue, Rs. 20,000 margin and Rs. 145,000 outstanding. The Rs. 900 negotiated default reconciled to Rs. 90,000, Rs. 15,000 and Rs. 140,000. The Rs. 700 one-time override reconciled to Rs. 70,000, an estimated loss of Rs. 5,000 and Rs. 120,000 outstanding. Catalogue price and cost changes, negotiated-price replacement, restart and actual snapshot restore preserved the original records.

The D02 sequence reconciled to **10, 0, 0, 1** new cartons and a final physical balance of 11 full cartons and zero unpacked pairs. Mixed dispatch preserved the remaining loose pairs, and the missing-carton shortage case retained 2 unrequested loose pairs while carrying a 20-pair shortage. The next 20 produced pairs cleared the shortage without consuming a carton. [Acceptance fixtures and reproduction](TEST_CASES.md#m06e-reconciliation-and-release-checks).

### Verification

- `VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh` and `CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline` exited 0. All 78 Rust and 42 frontend tests passed, including 10 dispatch integration tests. Formatting, lint, type checking, Clippy, calendar and palette checks, Vite and the unbundled Linux release build passed.
- `GLF_M02_XVFB=/tmp/glf-m06-xvfb.ZT6bClh4/usr/bin/Xvfb bash scripts/check-m02-native.sh --m06e-only` exited 0 on CachyOS x86_64 Linux with WebKitGTK 2.54.3. The focused run exercised multiline entry, search and read-only detail tabs, side-button navigation and draft protection, stock and account refresh, restart, negotiated pricing, invalid quantity and the 480 × 420 dark-mode review. It verified that a rejected confirmation leaves the revision unchanged and a confirmed shortage writes 6 deficit pairs and a Rs. 184,500 obligation for 205 pairs at Rs. 900. Resulting outstanding is Rs. 263,800. The final focused rerun also reopened the original Rs. 950 selling price and Rs. 750 estimated cost after the negotiated default changed. The fixture uses the locale's grouping for amounts over Rs. 100,000.
- `GLF_M02_XVFB=/tmp/glf-m06-xvfb.ZT6bClh4/usr/bin/Xvfb bash scripts/check-m02-native.sh --m06e` exited 0. The full run exercised the M01–M05 release regressions, M02 through M06 IPC and SQLite integrity checks, and the M06 dispatch, account and inventory workflows. Release checks covered both Obsidian themes, keyboard and mouse navigation, resizing, restart, draft protection, and the original carton sequence.
- `python3 scripts/check-doc-links.py`, `git diff --check`, shell syntax and new-file whitespace checks passed. Published migrations 0001–0005 matched `4753743`. The staging area is empty.

The review changed the dispatch editor and its frontend regression, Rust dispatch history verification and reconciliation cases, the native runner and fixtures, and the architecture, database, acceptance and status docs. Schema 6 remains the M06 checkpoint through `0006_dispatch.sql`. Launch a fresh Linux profile with `bash scripts/launch-m02-isolated.sh`. All tests used isolated synthetic data. macOS, Windows and installer bundles remain untested, and CAL-01 remains open.

## M06b–M06d · Authorized implementation

The owner authorized these stages in order. The starting worktree contains the verified, uncommitted M06a foundation. Schema 6 remains the dependency.

1. M06b is verified. Dispatches uses the shared picker and dated draft review, and Rust supplies the same pricing defaults for entry and posting. AC03, AC05 and AC09–10 passed for this stage.
2. M06c is verified. Dispatch history provides search, sorting, BS/AD period filters and immutable detail tabs. AC05 and AC09–10 passed, including default price isolation and internal cost visibility.
3. M06d is verified. Customer obligations and article dispatch views use the existing record tabs. AC05–10, stock and shared-ledger refresh and restart passed for this stage.

### M06b verification

- `npm run format:check`, `npm run lint` and `VITEST_MAX_WORKERS=2 npm test` passed with 40 frontend tests. The dispatch interaction test covered keyboard selection, default pricing, editing the reviewed draft, and posting only with the required shortage consent.
- Rust formatting, `CARGO_BUILD_JOBS=2 cargo clippy --manifest-path src-tauri/Cargo.toml --locked --offline --all-targets -- -D warnings` and `CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --test m06_dispatch` passed. The unbundled Linux release and debug build succeeded with the same commands as M06a.
- `GLF_M02_XVFB=/tmp/glf-m06-xvfb.ZT6bClh4/usr/bin/Xvfb bash scripts/check-m02-native.sh --m06b-only` exited 0. The release verified keyboard and mouse selection, a retained draft during side-button navigation, shortage review and cancellation, multiline entry, one-off pricing and exact inventory and due previews. SQLite verified one new posting of 21 pairs on two lines for Rs. 19,800. The runner now uses keyboard focus for the review action in the scrolled dialog and uses SQLite to verify posting after the dialog closes.

M06b changed `src/dispatch/`, the shared dated posting dialog and the local `dispatch_pricing` command. Schema remains 6 and the work is uncommitted.

### M06c verification

- `npm run typecheck`, `npm run lint`, and `VITEST_MAX_WORKERS=2 npm test -- src/dispatch src/production/period.test.tsx src/workspace/app.test.tsx` passed with 14 targeted frontend tests. Coverage includes dispatch search, exact revenue sort, custom date filtering and detail navigation. The reused period filter tests cover the week, month and year presets.
- Rust formatting and Clippy passed. `CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --test m06_dispatch` passed all 7 integration cases, including negotiated prices, one-time overrides, historic totals after price changes, inclusive history bounds and stable order.
- `GLF_M02_XVFB=/tmp/glf-m06-xvfb.ZT6bClh4/usr/bin/Xvfb bash scripts/check-m02-native.sh --m06c-only` exited 0 after rebuilding release and debug. The release showed the original price and cost snapshots in a read-only detail tab, followed mouse side-button history and reopened the selected dispatch after restart.

Changes are in `src/dispatch/`, the existing workspace tabs, `dispatch_history` IPC and the Rust history query. Customer defaults stay managed in the customer record. The dispatch detail keeps the internal cost and margin breakdown under its own heading. Schema remains 6.

### M06d implementation

`src/dispatch/customer.tsx` and `src/master/customers.tsx` add **View account** to the customer record. The account uses the existing opening due and dispatch obligations under one customer UUID. Cost and margin fields stay in the internal dispatch history and detail payloads. `src/dispatch/article.tsx` and `src/inventory/article.tsx` add all-time and period dispatch totals, totals by colour, and links to customers and dispatch details. The stock tally and count review now show shortages separately from physical stock. The shared workspace refresh reloads these views when a dispatch posts. Schema remains 6.

### M06d verification

- `VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh` exited 0 on the final source. All 42 frontend and 75 Rust tests passed, with frontend formatting, lint, types and Vite build, rustfmt, Clippy, calendar and palette checks, and the unbundled Linux release build. The Rust fixture verifies shared dues across branches, omission of cost and margin from the customer payload, and round-trip reconciliation of the same stock timeline. The frontend regression replaces the former inventory history placeholder assertion with separate dispatch and production totals and checks shortage clearance in the count preview.
- `CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline` passed for the debug IPC fixture. `GLF_M02_XVFB=/tmp/glf-m06-xvfb.ZT6bClh4/usr/bin/Xvfb bash scripts/check-m02-native.sh --m06d-only` exited 0. With the customer and article tabs already open, a 21-pair dispatch changed account outstanding from Rs. 59,500 to Rs. 79,300 and stock from 220 to 199 net sellable pairs (9 cartons and 19 loose pairs). The release opened the dispatch link, restored the dark theme and reopened the same values after restart.
- The final release rerun of `GLF_M02_XVFB=/tmp/glf-m06-xvfb.ZT6bClh4/usr/bin/Xvfb bash scripts/check-m02-native.sh --m06a` exited 0. It covered M01–M05 release workflows, including both Obsidian themes, keyboard and mouse navigation, resizing, catalogue and customer pricing, opening balances and physical counts, production and inventory refresh after correction and void. The M06a dispatch IPC fixture also passed again with carton use of 10, 0, 0, 1.
- `bash -n scripts/check-m02-native.sh`, `bash -n scripts/fixtures/m06-workspace.sh`, `python3 scripts/check-doc-links.py`, `git diff --check` and new-file whitespace checks passed. Published migrations 0001–0005 remain unchanged and the staging area is empty.

All verification used isolated synthetic databases. macOS, Windows and installer bundles remain untested. Use `bash scripts/launch-m02-isolated.sh` to launch a fresh Linux profile. Schema 6 and the M06a–M06d changes remain uncommitted on `main` at `4753743`. M06e is pending separate authorization.

M06b–M06d are complete. Change reasoning effort to Very High and authorize M06e.

## M06a · Dispatch database and services

The owner authorized M06a only. GitHub `main`, local `main` and `origin/main` matched at `4753743` before implementation. The working tree was clean.

1. Add migration 0006 and Rust dispatch services using M02 fiscal references, date validation, audit and request replay, M03 identities and prices, and M04 opening dues. Post a dispatch, its immutable line snapshots and any positive-value obligation atomically. Verify AC01–04, AC06, AC09–10 and AC15.
2. Extend the M04/M05 stock projection for dispatch movements and shortages under D01–D02 and D06. Verify AC07–09, including the four-posting sequence and guards against unreconciled changes to earlier production or counts.
3. Expose scoped Tauri IPC and exact typed contracts. Run isolated migration, snapshot, dispatch and M01–M05 regression checks. Record evidence here and stop for authorization before M06b.

Migration `0006_dispatch.sql` adds immutable dispatch lines, finished-stock movements and shared customer obligations. Rust code lives in `src-tauri/src/db/dispatch/` and the existing opening and production stock services. The typed dispatch commands and client contract use the local main-window capability. All effects commit through the existing event, reference, revision and request-replay transaction. The changes are uncommitted on `main`.

The synthetic service fixtures cover both carton capacities, repeated variants, detached delivery and collection locations, price and cost priority, preserved snapshots, zero-value estimated loss, counts and historical correction safeguards. The complete physical sequence posts 210 pairs, dispatches 10 unpacked pairs, and posts two batches of 10 pairs. The carton usage is **10, 0, 0, 1**. The final balance is 11 full cartons and zero unpacked pairs. The 100-pair accounting fixture leaves 100 pairs and increases outstanding from Rs. 50,000 to Rs. 145,000. It records Rs. 95,000 of revenue, Rs. 75,000 of estimated production cost and Rs. 20,000 of estimated gross margin.

Dates before later affected stock activity or customer obligations require historical reconciliation in M08. The current opening workflow provides dues, and M07 owns advance application. The dispatch entry interface, history workspace and account and inventory integration are the separately authorized M06b–M06d stages. [Database contract](DATABASE.md#m06a-dispatch-and-customer-obligations) · [Reproducible checks](TEST_CASES.md#m06a-dispatch-service-and-ipc-checks).

### M06a verification

- `CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --test m06_dispatch` passed all 7 dispatch integration tests. The upgrade test in the full Rust suite verifies rollback, upgrade of populated M05 data, the pre-migration backup and actual restore.
- The first `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh` run hit the existing 5-second workspace test timeout. The rerun with `VITEST_MAX_WORKERS=2 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh` passed the calendar and palette checks, frontend formatting, lint, types and build, 39 frontend tests, Rust formatting and Clippy, 75 Rust tests and the unbundled release build. Test assertions and timeouts stayed the same.
- `CARGO_BUILD_JOBS=2 cargo clippy --manifest-path src-tauri/Cargo.toml --locked --offline --all-targets -- -D warnings` and `CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline` passed on the final Rust source. `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true npm run tauri -- build --no-bundle` rebuilt the final Linux release. `CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline` built the debug app for the native IPC fixture.
- `GLF_M02_XVFB=/tmp/glf-m06-xvfb.ZT6bClh4/usr/bin/Xvfb bash scripts/check-m02-native.sh --m06a` exited 0 on CachyOS Linux. The isolated release passed M01–M05 navigation, both themes, mouse side buttons, draft protection, resize, restart, master-data, opening and production workflows. The dispatch fixture passed typed preview, insufficient-stock rejection, posting, request replay, detail reads, the four-posting sequence and snapshot creation. SQLite verified integrity, foreign keys, the dispatch stock movement and both the opening due and dispatch obligation. The test used a signature-verified Xvfb binary extracted to a temporary directory.
- `bash -n scripts/check-m02-native.sh`, `python3 scripts/check-doc-links.py`, `git diff --check` and new-file whitespace checks passed. Published migrations 0001–0005 matched `4753743`. The staging area is empty.

Technical verification used isolated synthetic databases. macOS, Windows and installer bundles remain untested. Open a fresh Linux profile with `bash scripts/launch-m02-isolated.sh`. M06b is the next unfinished task and requires explicit owner authorization and High reasoning.

M06a is complete. Change reasoning effort to High and authorize M06b–M06d.

## M05e · Comprehensive review

The owner authorized M05e only from the uncommitted M05a–M05d checkpoint on `main` at `c7b8472`.

1. Review R04 and D01–D02, D06, D07 and D09 against the Rust production, stock replay, schema, typed IPC and desktop flows. Verify AC07–08 and the automatic carton case of AC16 with independently calculated synthetic quantities.
2. Exercise AC01, AC03, AC04, AC06 and AC15 using the existing migration, request, audit, master and opening tests and a multi-step reconciliation fixture. Preserve stable identities, integer quantities and atomic effects. Correct scoped defects and add regression cases.
3. Run M01–M05 automated checks and the isolated Tauri Linux release and IPC suites with reproducible scripts. Record the final source, migration, launch command and deferred owner acceptance. Stop for owner review.

### Findings and corrections

- Switching calendars during a pending custom period replaced the typed dates with the last applied range. The filter now converts the typed dates with the existing Rust calendar service. It keeps the applied range until **Apply dates** and retains an invalid date for correction. [Period filter](../src/production/period.tsx).
- The review hid the individual quantities when the entry controls were replaced by the preview. Both departments now show the submitted article, colour and pairs in the confirmation, including the current lines before voiding. [Production editor](../src/production/editor.tsx).
- The two frontend regression assertions failed on the previous implementation and passed with these fixes. The expanded native fixture now checks cancellation before posting, three-line shoe entry, line expansion and reopening. Its first isolated pass reached the restart assertions and then failed the X11 input helper's focus guard when closing the reopened window. The fixture now activates that window before closing.

### Acceptance and reconciliation

The independent fixture checks AC07–08 and the automatic carton case of AC16 against expected usage in SQLite and balances from the public stock service. The 200 boxed pairs and 300 loose pairs each used 10 units of their own carton type. A separate boxed colour carried 10 unpacked pairs after producing 210, then used one more carton when 10 pairs were added. The opening's 5 unpacked red pairs also combined with 15 new red pairs. Editing the earlier blue production to 209 left 19 unpacked blue pairs and reduced later boxed usage from 2 to 1. Voiding that edited day preserved later production and restored boxed supply to 14. Posting 300 red pairs required 15 cartons and reached −1 only after confirmation. The positive balance of 15 against a minimum of 16 produced a low-stock indicator without a shortage confirmation. Upper production and the manual count kept their separate effects. Restart retained 825 shoe pairs, and restoring the earlier snapshot recovered 747 shoe pairs, 500 upper pairs, the earlier balances, masters, openings and request receipt. [Expected quantities and reproduction](TEST_CASES.md#m05e-independent-reconciliation-and-release-checks).

The AC01–06 and AC15 regressions covered schema 4 upgrade and rollback, exact dates and numbers, request conflicts and retry, immutable audit and stock history, archives, opening history, master records and photographs, and staged snapshot restoration. The approved loose-removal sequence was checked at the stock projection boundary. Its operational dispatch test remains scheduled for M06.

### Final technical gate

- `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh` exited 0 with 67 Rust tests and 39 frontend tests. Prettier, ESLint, TypeScript, rustfmt, Clippy with `-D warnings`, calendar and palette checks, Vite and the unbundled Linux release build passed.
- After extending the positive low-stock assertion, `CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline`, `CARGO_BUILD_JOBS=2 cargo clippy --manifest-path src-tauri/Cargo.toml --locked --offline --all-targets -- -D warnings` and `cargo fmt --manifest-path src-tauri/Cargo.toml --all --check` passed. The full Rust suite still has 67 cases.
- `CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline` passed for the development WebView.
- `GLF_M02_XVFB=/tmp/glf-m05-xvfb/usr/bin/Xvfb bash scripts/check-m02-native.sh --m05e` exited 0. The real release passed the shell regressions, keyboard and mouse navigation, side buttons, draft protection, both Obsidian themes, master and opening workflows, and SQLite integrity and foreign-key checks. The shoe profile cancelled a shortage without writing, then posted three lines, expanded the third, corrected the daily total, filtered it in BS and reopened the same profile. The upper profile posted and corrected a two-line record with unchanged stock movements. Inventory displayed the managed article photo and refreshed both finished stock and carton balances after a correction and void. Each synthetic profile also passed the typed IPC fixture.
- `python3 scripts/check-doc-links.py` checked 103 local links and anchors across 12 documents. Shell syntax, `git diff --check` and untracked source whitespace checks passed. Released migrations 0001–0004 matched `c7b8472`.

M05 adds migration `src-tauri/migrations/0005_production.sql`, the Rust production and stock services, local Tauri IPC, the React production and inventory workspaces, tests, scripts and documentation. M05e leaves schema 5 in place.

From the repository root, run `./src-tauri/target/release/good-luck-footwear-erp` for the tested Linux release or `bash scripts/launch-m02-isolated.sh` for a fresh test profile. macOS, Windows and installer bundles remain untested. Personal acceptance of entry, shortages, corrections, inventory and recovery in the integrated ERP remains scheduled for the M15 pilot. [Manual M05 checklist](DATABASE.md#manual-m05-workspace-checklist-on-linux).

### M05 owner approval and publication

The owner approved M05 for continued development after the technical verification above and authorized publishing the checkpoint `Complete M05 production and inventory integration` to GitHub `main`. The final checkpoint includes the verified production and inventory implementation, migration 0005, and the reproducible Linux verification scripts. Personal end-to-end acceptance remains scheduled for M15. M06 awaits separate authorization.

## M05b–M05d · Authorized sequence

The owner authorized the three workspace stages in order from the uncommitted M05a checkpoint on `main` at `c7b8472`. Schema 5 and the existing audited write boundary govern all three stages.

1. M05b uses `src/production/`, typed production IPC and the shared date and draft controls for the shoe ledger, multiline entry, filters, audited correction and separate shortage confirmation. Verify AC03, AC05, AC07 and the carton case of AC16.
2. M05c exposes upper production through the same workflow. Check department isolation against the ledger, finished stock and carton balances under AC07.
3. M05d extends Inventory, its article tabs and the existing Materials stock view with reconciled balances and history under AC05 and AC08. Verify refresh after posting, correction and void. Stop for separate M05e authorization.

### M05b · Shoe production verified

`src/production/` adds the shoe ledger, searchable article and colour inputs, optional manual totals, expandable daily lines, date filters, edits, voids and revision history. The shared dated review uses the Rust preview and separate shortage and backdate confirmations. The ledger defaults to BS, with AD available. Presets run through today's Nepal date. Weeks start on Sunday. Month and year start in the selected calendar. The migration remains 0005.

- `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh` passed 35 frontend tests, 65 Rust tests, formatting, lint, types, Clippy, calendar and theme checks, and the Linux release build. The workspace test now checks Production as an active module.
- `GLF_M02_XVFB=/tmp/glf-m05-xvfb/usr/bin/Xvfb bash scripts/check-m02-native.sh --m05b-only` passed. The isolated release posted 20 pairs with explicit carton confirmation, edited the same reference to 10 pairs, displayed the audit and filtered the period total to 10. SQLite integrity and foreign keys passed. Initial probe failures involved WebKitGTK's accessibility output and off-screen dialog controls. The final probe follows keyboard focus and checks ledger totals.

Next authorized task is M05c. The work remains uncommitted on `main` at `c7b8472`.

### M05c · Upper production verified

The Production department switch reuses the daily ledger, date filters, searchable multiline editor and correction audit. The upper form uses the upper service contract. Its review has no carton movements or shortage confirmation. Schema remains 5.

- `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh` passed 36 frontend tests, 65 Rust tests, formatting, lint, types, Clippy, calendar and theme checks, and the Linux release build.
- `GLF_M02_XVFB=/tmp/glf-m05-xvfb/usr/bin/Xvfb bash scripts/check-m02-native.sh --m05c-only` passed. Native input posted two upper lines totalling 40 pairs and corrected the same record to 45. The upper period reached 55 pairs and the shoe period remained at 210. The stock movement count remained 10. SQLite integrity and foreign keys passed.

Next authorized task is M05d. M05e requires separate authorization.

### M05d · Inventory integration verified

`src/inventory/` adds the packed-carton catalogue and per-article stock tabs. Detail shows separate packed, unpacked, sellable and damaged quantities, production totals by colour and period history. The existing opening and count tools supply the movement and correction history. Materials shows a carton deficit separately from the recommended minimum. The read-only `finished_stock_balances` command uses the existing stock projection. Schema remains 5.

- `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh` passed 66 Rust tests and 37 frontend tests, formatting, lint, types, Clippy, calendar and theme checks, and the Linux release build. After adding explicit date preset coverage, `npm run format:check && npm run lint && npm run typecheck && npm test` passed all 38 frontend tests.
- `CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline` passed for the native development WebView.
- `GLF_M02_XVFB=/tmp/glf-m05-xvfb/usr/bin/Xvfb bash scripts/check-m02-native.sh --m05d-only` passed. The release opened the catalogue and article detail. After a production correction, the existing detail tab showed 9 packed cartons and 190 produced pairs, and the open Materials view showed −9 cartons. Voiding the corrected source left 0 packed cartons, 10 produced pairs and a zero carton balance. The void remained accessible from its audit. SQLite integrity and foreign keys passed.

- `GLF_M02_XVFB=/tmp/glf-m05-xvfb/usr/bin/Xvfb bash scripts/check-m02-native.sh` passed the full Linux suite. The initial run found an obsolete native assertion that expected Production to be a placeholder. The final run verified the active Production module, the Reports placeholder, both Obsidian themes, keyboard and mouse navigation, draft protection, M03 master workflows, M04 opening and counts through the article tabs, the M02–M05a IPC fixture, and M05d refresh on edit and void.
- Shell syntax, `git diff --check`, untracked source whitespace and 76 documentation links and anchors passed. Released migrations 0001–0004 still match `c7b8472`. The staged diff is empty.

The release tests used isolated synthetic data on CachyOS Linux. macOS, Windows and installer bundles remain untested. Changes remain uncommitted on `main` at `c7b8472`. Run `bash scripts/launch-m02-isolated.sh` to open the release with a fresh test profile.

M05b–M05d are complete. Change reasoning effort to Very High and authorize M05e.

## M05a · Production services and inventory integration

The owner authorized M05a only. GitHub `main`, the local tracking branch and the clean starting tree matched the published M04 checkpoint `c7b8472`.

1. Use the M02 event/audit transaction, M03 article and carton relationships and M04 stock counts. Add migration 0005, a daily production service and a shared stock replay for AC07–08 and the carton-shortage case in AC16. Preserve physical packing, exact quantities, source identities and historical revisions.
2. Expose typed preview, posting and date-range queries through the local Tauri capability. Verify stale previews, shortage confirmation, atomic rollback and idempotency under AC03. Keep the existing workspace and count tools operational.
3. Verify migration/rollback and snapshot restoration under AC01 and AC15, then run the existing M01–M04 automated and isolated native regressions. Record results here and stop for the owner's reasoning change and authorization for M05b–M05d.

| Scope | Implementation |
|---|---|
| AC01 and AC15 · Schema and recovery | `src-tauri/migrations/0005_production.sql` advances SQLite to version 5. The populated version 4 upgrade and forced late failure preserve opening history, foreign keys and request replay. Snapshot verification replays production effects and rejects a structurally valid image with an altered carton deduction. |
| AC03, AC07–08 and AC16 · Production and reconciliation | `src-tauri/src/db/production/` validates daily shoe and upper records, revisions and date-range totals. `src-tauri/src/db/opening_inventory/stock/production.rs` reconciles production against the existing stock timeline and persists changed movements with their audit causes. Tests cover exact totals, both carton SKUs, unpacked carryover, separate damaged stock, opening and count interaction, stale previews, shortage confirmation, duplicate prevention, corrections, voids and upper isolation. |
| Typed IPC and existing stock views | `src-tauri/src/commands.rs`, `src-tauri/permissions/production.toml` and `src/native/production.ts` expose preview, posting and history to the local main window. `src/opening/` displays production movements and preserves signed material balances in stock summaries and count previews. Only actual openings can be selected for opening correction. |

The initial native run was blocked by sandbox socket binding. The host run passed existing release regressions and production IPC, then exposed an opening-correction filter that classified production as an opening. The UI predicate and regression test now distinguish production from openings. The native probe reads table cells and stock values through AT-SPI so it can verify the rendered history and negative balance.

- `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh` exited 0 on the rebuilt source. Calendar and palette verification, Prettier, ESLint, TypeScript, Vite, rustfmt, Clippy with `-D warnings`, 33 frontend tests, 65 Rust tests and the unbundled Linux release build passed. The initial migration runs exposed stale schema-version assertions and test expectations that omitted the six-place material format. The updated assertions exercise the same migration and exact-value checks under schema 5.
- `CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline` exited 0 for the native development WebView probe.
- `GLF_M02_XVFB=/tmp/glf-m05-xvfb/usr/bin/Xvfb bash scripts/check-m02-native.sh` exited 0 on the host using a signature-verified temporary Xvfb binary. The native regressions passed on the actual release, including both Obsidian themes, keyboard and mouse navigation, side buttons, draft protection, restart, master data and opening/count workflows. The development WebView passed all production IPC checks. SQLite verified the synthetic production ledger and its ten production movement rows with integrity `ok` and no foreign-key violations. The Linux release reopened the fixture, showed 10 packed cartons and 10 unpacked pairs after the correction, and displayed a carton balance of −10 with a separate minimum-stock warning.
- `bash -n scripts/check-m02-native.sh`, `git diff --check`, new-file whitespace checks and verification of 76 local documentation links and anchors passed. Released migrations 0001–0004 matched `c7b8472`. The staging area is empty.

All technical checks used isolated synthetic data. macOS, Windows and installer bundles remain untested. M05b–M05d own the production entry screens and expanded inventory workflows. The cross-module dispatch sequence remains an M06 integration case. The M05a changes are uncommitted on `main` at `c7b8472`. Use `bash scripts/launch-m02-isolated.sh` to open and reopen the tested release in a fresh profile. [Production contract](DATABASE.md#m05a-production-and-stock-reconciliation) · [Reproducible checks](TEST_CASES.md#m05a-executable-service-checks).

M05a is complete. Change reasoning effort to High and authorize M05b–M05d.

## M04a · Opening balances and inventory foundation

The owner authorized M04a only. GitHub `main`, local `main` and `origin/main` matched at `c7cb1d2` before implementation. The working tree was clean.

| Scope | Implementation and acceptance evidence |
|---|---|
| AC01, AC15 · Schema and recovery | Migration `0004_opening_inventory.sql` advances the database to schema 4. The populated schema 3 upgrade and restore tests retain the M03 photo, packing configuration, master audit and posted reference. A late failure rolls back the migration. Schema 4 restore verifies that each audited opening batch has all of its lines. |
| AC03, AC06 · Opening accounts and stock | `src-tauri/src/db/opening_inventory/` posts atomic batches and append-only corrections with exact paisa, pairs and millionths. Tests cover duplicate imports, concurrent retries, stale revisions, relationship constraints, zero versus unknown cost, and one shared customer opening. The inventory projection reconciles packed, unpacked and damaged stock, using both carton SKUs and preserving material units. Opening stock and count adjustments create no carton usage. |
| Typed IPC | `src-tauri/src/commands.rs`, `src-tauri/permissions/opening-inventory.toml`, `src-tauri/tauri.conf.json` and `src/native/opening-inventory.ts` expose opening writes, account history and stock to the local main window. The native fixture is `scripts/fixtures/m04a-ipc.js`. |

- `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh` exited 0 with 22 frontend and 52 Rust tests. Calendar and palette checks, Prettier, ESLint, TypeScript, Vite, rustfmt, Clippy with `-D warnings` and the unbundled Linux release build passed.
- `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true cargo build --manifest-path src-tauri/Cargo.toml --locked` exited 0 for the development WebView fixture.
- `GLF_M02_XVFB=/tmp/glf-m03-xvfb/usr/bin/Xvfb bash scripts/check-m02-native.sh` exited 0 on the host. On the actual Linux release it verified both Obsidian themes, keyboard and mouse navigation including side buttons, draft protection, restart, master-data workspaces and native PNG and JPEG selection. In the development WebView it exercised all thirteen commands, including opening replay and duplicate rejection, current packed and damaged stock, signed count adjustment, and correction of unknown historical cost to known zero. SQLite confirmed the expected opening and stock records, snapshot integrity and foreign keys. The first native run in the sandbox exited before opening a window because Xvfb could not bind its local sockets.
- `bash -n scripts/check-m02-native.sh`, `git diff --check`, new-file whitespace checks and 71 local documentation links and anchors passed. The staging area is empty.

All tests used isolated synthetic data. macOS, Windows and installer bundles were untested. Opening advance posting awaits owner confirmation of how legacy advances should be migrated. Operator workflows and their acceptance tests belong to M04b–M04d. M04e owns the comprehensive owner handover. Changes are uncommitted on `main` at `c7cb1d2`. [Opening decisions](DECISIONS.md#m04-owner-protocol--2026-12-03) · [Schema and reproduction commands](DATABASE.md#m04a-opening-accounts-and-inventory).

M04a stopped at the authorization gate recorded in the next section. [CAL-01](ROADMAP.md#cal-01--production-calendar-readiness) remains tracked for M14.

## M04b–M04d · Authorized execution plan

The owner authorized the three workspace stages in order. Each uses M04a schema 4, Rust services and typed IPC. AC06 covers the operations and AC03–05 cover writes, master links and workspace regressions.

1. M04b adds opening account entry, preview and audited history to Data & backups and both party details. Reuse the existing picker and draft-protected dialogs. Preserve the party UUID and collection location. Verify before M04c.
2. M04c adds batch opening stock and reconciliation in Inventory and Materials. Keep physical cartons, unpacked pairs and damaged pairs separate and use exact units. Verify before M04d.
3. M04d adds dated physical counts with revision checks, reasons and signed adjustment history. Verify and stop for M04e authorization.

### M04b · Opening accounts verified

AC06 opening receivables and payables are available from Data & backups and the customer and supplier detail pages. `src/opening/{accounts,posting}.tsx`, `src/master/editor.tsx` and `src/workspace/module-view.tsx` reuse the master picker, draft protection and M04a posting and history IPC. A preview shows the business date, amount, collection location and nullable historical customer cost. Corrections retain their source reference and reason. Opening advances await the separate migration decision already recorded. Schema remains 4.

- `npm run format:check`, `npm run typecheck`, `npm run lint`, `npm test` and `npm run build` passed. The 25 frontend cases include keyboard party selection, backdate confirmation, unknown and zero cost, preserved correction identity, supplier posting and retry with the same request ID. The shell test now treats Data & backups as an active module.
- `CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline` passed all 52 Rust tests, including opening-account, rollback and restore cases against real temporary SQLite databases.
- `git diff --check` passed. The scoped frontend workflow checks used jsdom. The final Linux run below verified both party workflows. macOS and Windows were untested.

Next authorized subtask is M04c opening inventory.

### M04c · Opening stock verified

Inventory and Materials → Stock levels use `src/opening/{stock,stock-fields}.tsx` for searchable master selection, current stock, and multi-line opening batches. The review lists each line and reconciles both carton modes, sellable and damaged pairs, or material totals by unit. The Rust batch protects against duplicates and partial writes. The frontend catches repeated selections and existing openings before offering confirmation. No migration after schema 4.

- `npm run format:check`, `npm run typecheck`, `npm run lint`, `npm test` and `npm run build` passed. The 27 frontend cases include a 10-carton boxed entry plus 10 unpacked pairs, a loose-mode line with 30 unpacked pairs that stays unpacked, separated damaged stock, fractional material stock, and duplicate prevention.
- `CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline` passed all 52 Rust tests, including stock arithmetic, separate carton SKUs, material precision, batch rollback and actual restore. `git diff --check` passed.
- Scoped frontend workflow verification used jsdom. The final Linux run below verified opening posts for finished and material stock. macOS and Windows were untested.

Next authorized subtask is M04d physical count adjustments and movement history.

### M04d · Physical counts and movement history verified

`src/opening/stock-adjustment.tsx` adds dated finished and material counts and audited opening stock corrections. The count preview reads the balance through the business date and shows prior, actual and signed adjustment quantities. The write uses that preview's stock revision. Separate minimum-stock warnings accompany the count review. Movement history shows source references, reasons and effective and originally posted adjustments. Actual counts use nonnegative physical quantities under the existing M04 rules. Schema remains 4.

- `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh` exited 0 with 30 frontend and 52 Rust tests, calendar and palette checks, formatting, lint, type checks, frontend build, rustfmt, Clippy and the unbundled Linux release build. The five stock frontend cases cover opening batches, material precision, count previews and correction history alongside the existing regressions.
- The first Linux runner attempts exposed an obsolete Inventory placeholder assertion and a profile layout that pushed the existing audit control below the viewport. Inventory now checks its stock heading in the fixture, Production supplies the placeholder assertion, and the opening section follows the existing profile audit. The seeded native smoke run passed customer dues and cost correction, supplier payable, finished opening and count, and exact material opening and count. Its SQLite verification confirmed no carton movements.

- `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true cargo build --manifest-path src-tauri/Cargo.toml --locked` passed for the development IPC fixture.
- `GLF_M02_XVFB=/tmp/glf-m03-xvfb/usr/bin/Xvfb bash scripts/check-m02-native.sh` exited 0 on the final release. It verified the M01–M03 shell, master data and photo regressions, keyboard and mouse navigation, both Obsidian themes, draft protection, and restart. The new M04 fixture exercised the customer opening and correction, supplier opening, a boxed opening and count, and a six-place material opening and count. SQLite verified the exact postings, signed deltas and zero carton movements. The development WebView passed the M02–M04a IPC suite.
- `bash -n scripts/check-m02-native.sh`, `bash -n scripts/fixtures/m04-workspace.sh`, `git diff --check`, new-file whitespace checks and 74 local documentation links and anchors passed. All changes are uncommitted on `main` at `c7cb1d2`. The staging area is empty.

The final run used isolated synthetic databases. macOS, Windows and installer bundles were untested. Legacy advance posting awaits the separate opening advance decision. M04e is the next task and requires explicit owner authorization and Very High reasoning. [Manual Linux workflow checklist](DATABASE.md#manual-m04-workspace-checklist-on-linux).

## M04e · Independent review and verification

The owner authorized M04e only. GitHub `main` matched the published M03 checkpoint `c7cb1d2`. Reviewed AC06 against the approved opening, account, packing, date and archive rules, with AC01–05 and AC15 for migration, arithmetic, atomicity, master-data relationships, native interaction and recovery.

### Findings and corrections

- Recovery accepted structurally valid images with a reattributed customer opening or a false count baseline. `src-tauri/src/db/opening_inventory/{accounts,stock,mod}.rs` now checks source relationships, verifies the location against the profile audit at posting and replays the recorded stock baselines. New integration tests reproduce both defects and verify rejection leaves the active image intact. Migration `0004_opening_inventory.sql` remains the only M04 migration.
- Calendar switching cleared an entered date. A preview prepared from defaults also lacked window-close protection. `src/opening/posting.tsx` now converts the typed date through Rust and `src/master/editor.tsx` protects an unposted preview. The frontend tests reproduce both defects and the native fixture verifies draft protection with a real window close.
- Customer selection and preview show PAN to distinguish identical business names. Stock correction preview now warns when a later count on the same business date will remain in effect. The account and stock tests exercise both cases.

### Reconciliation and verification

| Scope | Actual result |
|---|---|
| Financial and stock reconciliation after restore | One customer due of NPR 20,005.01 across two branches, attributed once to its recorded collection location, and one supplier payable of NPR 500.25. The corrected customer cost remained unknown, and the historical NPR 18,000.02 cost remained in audit. The boxed variant finished with 208 sellable and 3 damaged pairs, and the loose variant with 90 sellable and 1 damaged pair. The material finished at 0.934567 rolls. Boxed and loose carton supplies stayed at 50 and 27. The fixture contained one opening source and two count sources at the restored revision. |
| Migration and recovery | Upgraded and restored a populated schema 3 image with its photograph, master audit and posted reference. A forced late migration failure preserved schema 3. The mixed schema 4 restore preserved the photo, opening and count audit, reference and request replay through restart. The next count skipped the reference issued after the restored snapshot. Duplicate and partially failed postings were rejected atomically. |
| `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh` | Exited 0 with 32 frontend and 55 Rust tests. Calendar, palette, Prettier, ESLint, TypeScript, Vite, rustfmt, Clippy and the unbundled release build passed. The final `npm run format:check && npm run typecheck && npm run lint && npm test` rerun passed after adding the same-name selector assertion. |
| `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true cargo build --manifest-path src-tauri/Cargo.toml --locked` and `GLF_M02_XVFB=/tmp/glf-m03-xvfb/usr/bin/Xvfb bash scripts/check-m02-native.sh` | Both exited 0. The native Linux release passed the M01–M03 regressions, both Obsidian themes, keyboard and mouse-side navigation, draft protection, opening and count posts, date and duplicate validation, opening correction and restart. SQLite reconciled 208 boxed sellable pairs and 2 damaged, 90 loose sellable pairs and 1 damaged, the corrected boxed movement's −2 posted and −3 effective adjustments, and zero carton movements. The M02–M04a IPC suite passed. Early fixture runs exposed an off-screen confirmation button and an ambiguous SQL assertion. The rerun used keyboard confirmation and a qualified query. |

`bash -n` passed for the runner and M04 fixture. The M04e review checked `git diff --check`, untracked source whitespace, 83 local links and anchors and an empty staging area. The database, WAL, logs and build products are ignored. The full M04 diff from `c7cb1d2` includes 25 tracked files and 17 new source, migration, or test files.

Verification used isolated synthetic data on CachyOS Linux. macOS, Windows, installer bundles and physical power-loss behavior were untested. Opening advances await a migration decision. [CAL-01](ROADMAP.md#cal-01--production-calendar-readiness) remains a production prerequisite. The checklist is available for reproducing the M04 workflows and for the integrated acceptance at M15. [Manual acceptance checklist](DATABASE.md#manual-m04-workspace-checklist-on-linux).

### M04 publication and owner approval

The owner approved M04 for continued development, subject to successful technical verification, and authorized the checkpoint `Complete M04 opening balances and inventory foundation` on GitHub `main`. Final owner-operated acceptance is deferred to the integrated M15 pilot. Automated, native GUI, database integrity and regression gates still apply. M05 requires separate authorization.

- `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true bash scripts/check-m02.sh` and `CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true cargo build --manifest-path src-tauri/Cargo.toml --locked` exited 0 on the publication candidate. The automated suite passed all 32 frontend and 55 Rust tests, including migration, restore, reconciliation, invalid input and rollback, plus formatting, lint, type checks, Clippy and the unbundled Linux release build.
- `GLF_M02_XVFB=/tmp/glf-m03-xvfb/usr/bin/Xvfb bash scripts/check-m02-native.sh` exited 0 against the rebuilt release with isolated synthetic profiles. It passed the full M01–M04 native regressions, opening and correction workflows, restart, SQLite integrity and foreign-key checks, and IPC.
- The publication diff was reviewed against `c7cb1d2`. The published migration files 0001–0003 match M03. M04 adds migration 0004 and three local-only IPC commands. Source fingerprints matched the tested tree and documentation links and whitespace checks passed.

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

Resume at the first incomplete [M14b substage](#m14b--historical-reconciliation). The five correction gates and the calendar readiness gate remain open. The separately approved M08 and D09 business deferrals still apply. [CORR-01](CORR-01.md) · [CAL-01](ROADMAP.md#cal-01--production-calendar-readiness)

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
