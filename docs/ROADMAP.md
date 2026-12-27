# Milestone roadmap — execute sequentially

Each milestone is a bounded task, not a single enormous prompt. If a milestone is too large, split it into independently testable subtasks (M07a, M07b etc.) in STATUS.md. Do not proceed until dependency milestones are verified and owner accepts the checkpoint. Tests accompany each milestone. A later phase must reuse earlier services, not create a parallel implementation.

| ID | Scope and deliverable | Acceptance gate |
|---|---|---|
| M00 | Inspect the repo, reconcile owner decisions and acceptance cases, write the architecture and setup plan, and verify the CachyOS development prerequisites after the approved setup. | Owner decisions recorded and tools verified from the workspace. Separate owner authorization before M01. |
| M01 | Scaffold one Tauri/React/TS/Rust app; lint/typecheck/test/build scripts, lockfiles, test fixture structure, Git ignore, local-only permissions. Create polished shared shell (sidebar/tabs/theme, navigation, shortcuts, empty states) and owner review. | Launch on Linux, switch theme, navigate, no real data, baseline tests. Untested OS explicitly recorded. |
| M02 | SQLite infrastructure: managed data directory, connection and migrations, transactions, money/quantity/date primitives, fiscal references, audit, revision, backup/restore foundation, typed IPC. Schema incrementally versioned with docs. | AC01–03 and AC15 foundations; no duplicate refs, rollback, restore and migration tests. |
| M03 | Master data: articles, colours, photos, costs, fixed packing mode and matching distinct carton SKUs, locations/regions, customers/branches/phones, customer prices, materials and suppliers. Shared autocomplete/validation. | AC04–05; fixed mode/capacity and correct SKU mappings, persistence and archive rules, keyboard entry; no orphaned data. |
| M04 | Opening migration and inventory movement foundation, customer/supplier opening accounts, split packed/unpacked finished stock, material opening stock, stock corrections and damaged bucket. Preview and reconcile inputs. | AC06; opening counts separate from production/sales, no carton consumption, unknown costs explicit; repeat import safe. |
| M05 | Finished and upper production, daily rows with expandable lines, full-carton consumption from the matching SKU and unpacked carryover, material shortage confirmation, editing/voiding, stock views and detail tabs. | AC07–08 and the automatic carton shortage case from AC16. Atomic production, stock and carton movements. Upper production has no finished stock impact. Prepare paid edit policy. |
| M06 | Dispatch entry with multi-lines, defaults/override, credit, negative stock confirmation, transactional postings and history. Integrate the existing receivable and packing stock services, including mixed dispatch and removal of shipped unpacked pairs. | AC09–10 and the full D02 sequence in AC07. Preserve historical snapshots. Prevent duplicate dispatch and new carton consumption from dispatch. |
| M07 | Receipts, FIFO/manual allocations, advance application (including dispatch integration), combined ledger, settlement/waiver, realised margin and opening balance handling. Follow the M07 stage gates below. | AC11–12; financial invariants, exact rounding, unknown cost, no double cash. |
| M08 | Returns and corrections: sellable/damaged, linked original costs/prices, paid/unpaid scenarios, refund/advance, edits/voids/reversals and backdating across production/dispatch/payments. Replay packing, stock and ledgers together. Resolve exceptional return rules before implementing the affected cases. | Verified subset approved for continued development. The original AC13 historical scope remains open in [CORR-01](CORR-01.md). |
| M09 | Department wages (manual cash and explicit settlement coverage), upper/shoe unpaid filters, packing monthly payments. | AC14; no wage rates calculated or double deduction. |
| M10 | Material purchases, supplier payables, partial payments and advances, manual consumption, explicit material-shortage confirmation, independent low-stock alerts, and opening data linkage. Use the approved D09 allocation rules and defer complex supplier returns and unsupported adjustments. | AC16; purchase modes, decimal quantities, unknown costs in total-only mode, and consistent payable, advance and actual cash amounts. |
| M11 | Reporting/dashboard: global ledgers, regional balances, filters, BS/AD, “To current”, internal/customer-safe report models, PDF/PNG A4. | AC17–18; actual exported outputs inspected; no sensitive info leaks. |
| M12 | XLSX raw+readable exports, debounced post-commit revisions, snapshot export, locked file retry, backup scheduling/external drive and restore UI. | AC19–20; export failure independent from DB, stable snapshots, actual restore drill. |
| M13 | Separate static viewer (local XLSX/SQLite import, validation, shared golden read projections, mobile responsive tables/cards, offline if supported). No app editing API or server. | AC21; same totals both formats, no network uploads, test mobile separately. |
| M14 | Historical correction audit and implementation, calendar and correction UI integration, hardening and packaging, then independent release verification. Build and test on each platform with suitable evidence. | Original AC13, AC22, [CAL-01](#cal-01--production-calendar-readiness) and signed-off [CORR-01 resolution](#corr-01--mandatory-historical-correction-checkpoint). Reproducible install, update and restore with data preserved. |
| M15 | Owner-operated pilot with dummy data, manual paper reconciliation, then controlled opening-data migration after explicit approval. | AC23, all blocking bugs fixed, verified backups, rollback/export plan and owner sign-off. The [CORR-01 checkpoint](#corr-01--mandatory-historical-correction-checkpoint) must be signed off before any real-data migration. |

M01 is the first implementation milestone and requires separate owner authorization after M00 verification. Do not implement future phases simply because their tables might be needed. Add extension points only when justified; migrate without breaking earlier data. Every phase includes integration checks as applicable.


### M10 staged checkpoints

M10a delivers migration 0012, the transactional domain and typed IPC. M10b covers purchase entry and history. M10c covers supplier accounts, payments, applications and their corrections. M10d covers material consumption, stock movements, alerts and Overview integration. M10e independently reconciles the complete implementation across Linux desktop and restored synthetic data. Stop after M10a for owner review and separate authorization at High reasoning, and after M10d for separate M10e authorization at Very High reasoning. [M10 handover](STATUS.md#m10e--independent-verification) · [M10e report](M10E_VERIFICATION.md)

## M03 stage gates

- M03a covers migration, transactional master-data services, typed IPC and schema verification.
- With renewed owner authorization and High reasoning, complete M03b (materials and catalogue), M03c (locations, customers and pricing) and M03d (suppliers and workspace integration) in order. Verify and document each before advancing.
- With renewed owner authorization and Very High reasoning, M03e reviews the entire milestone and verifies the native workflows and regressions before owner review. M04 and publishing require separate approval.

## M04 stage gates

- M04a covers schema 4, Rust services, typed IPC and foundation verification for opening accounts and stock.
- With renewed owner authorization and High reasoning, complete and verify M04b opening accounts, M04c opening inventory and M04d stock corrections in sequence. Record each checkpoint in status.
- M04e reviews the milestone and runs the complete technical verification before publication. The owner approved continued development and publication once those gates pass. Final owner-operated acceptance is deferred to the integrated M15 pilot. M05 requires separate authorization. [M04 publication record](STATUS.md#m04-publication-and-owner-approval).

## M05 stage gates

- M05a covers schema 5, transactional shoe and upper production, stock reconciliation, typed IPC and foundation verification.
- With renewed owner authorization and High reasoning, verify M05b shoe production, M05c upper production and M05d inventory integration in sequence. Record each checkpoint in status and stop after M05d.
- With renewed owner authorization and Very High reasoning, perform the M05e comprehensive review. Publication and M06 require separate owner approval.

## M06 stage gates

- M06a covers schema 6, dispatch posting, stock and obligation services, typed IPC and foundation verification. Stop for owner review after verification.
- With renewed authorization and High reasoning, verify M06b dispatch entry, M06c customer pricing and sales history, and M06d inventory and account integration in order. Record each checkpoint in status and stop after M06d.
- With renewed authorization and Very High reasoning, conduct M06e review and verification. Publication and M07 require separate approval. Owner-operated acceptance remains scheduled for M15.

## M07 stage gates

- M07a covers schema 7, Rust customer accounting, advance application in dispatch, typed IPC and foundation verification. Stop after the verified checkpoint.
- With renewed authorization and High reasoning, verify M07b payments and advances, M07c settlements and waivers, and M07d customer ledgers and realised margin in order. Update status after each stage and stop after M07d.
- With renewed authorization and Very High reasoning, perform M07e independent-style financial review and comprehensive verification. Publication and M08 require separate approval. Owner-operated acceptance remains scheduled for M15.

## M11 stage gates

- M11a builds the read-only reporting contract and verifies the shared projections. The owner authorized this stage from published M10. Stop and request High reasoning before proceeding.
- M11b is the Overview dashboard. M11c is global ledgers and regional reporting. M11d is offline customer-safe and internal A4 reports in PDF and PNG. Verify each stage and stop after M11d to request Very High reasoning.
- M11e requires separate authorization for independent reconciliation, rendered document inspection, native regression and performance evidence. AC17 and AC18 close with that review. M12 requires explicit authorization.
- M11e is verified on Linux. The owner approved M11 as a development checkpoint for GitHub `main`. CAL-01 and CORR-01 remain mandatory production release requirements, and owner-operated acceptance remains at M15. [Checkpoint approval](STATUS.md#m11-development-checkpoint-approval)

## CORR-01 · Mandatory historical correction checkpoint

Verify and close every item in [CORR-01](CORR-01.md) before final production release and before any real-data migration. Record independent financial and inventory reconciliation, successful implementation tests, safe refusals, regression and restore evidence, and owner sign-off in `STATUS.md`. Publishing the supported M08 development checkpoint leaves this gate open. M15 remains the owner-operated acceptance and real-data authorization gate.

## CAL-01 · Production calendar readiness

The owner approved M02 with exact coverage through 2083-12-30 BS (2027-04-13 AD). Extend that range toward 2100 BS as authoritative data becomes available. Add only verified, contiguous years. Dates outside the supported range remain unsupported. Calendar coverage beyond M02 is a production release requirement. Unrelated development milestones can proceed under their own approvals.

M14 delivers and verifies CAL-01 before production deployment. The release gate requires all of the following.

- Confirm the bundled calendar covers the planned production posting dates and review the next verified extension before deploying near the current end date.
- Implement a clear warning before coverage expires, based on the Nepal business date. Show the last supported date in BS and AD and tell the operator how to update. Test behavior before and during the warning period, at expiry and after an update.
- Document and test the safe calendar update through a versioned release. Verify source evidence, preserve existing calendar rows and transaction dates, take a pre-update backup, and demonstrate installation and recovery on a separate test copy. [Calendar evidence and maintainer procedure](DATABASE.md#calendar-evidence-and-updates)

## M12 stage gates

- M12a delivers revision-bound snapshots, background workbook publication and retry, backup verification, staged recovery and typed status for R10, AC19 and AC20. Stop after verification and request High reasoning.
- With renewed authorization and High reasoning, verify M12b automatic Excel exports with the comprehensive raw and readable sheets, M12c local and external backup management, and M12d guided restore and Overview integration in sequence. Stop after M12d and request Very High reasoning.
- M12e completed the separately authorized synthetic artifact reconciliation, disaster-recovery, native and performance review on Linux. The owner approved M12 as a development checkpoint for GitHub `main`. M13 requires separate authorization. [M12e verification report](M12E_VERIFICATION.md) · [M12a handover](STATUS.md#m12a--export-and-recovery-foundation)

### M13 controlled viewer stages

1. M13a covers schema-12 SQLite and workbook-format-2 imports, worker isolation, validation, exact read-only projections and shared desktop golden fixtures. The owner approved this completed stage and authorized M13b–M13d in sequence. [R10 and AC21 evidence](M13A_VERIFICATION.md)
2. M13b covers the responsive Obsidian interface, local import and snapshot status. M13c covers the owner-facing report screens and navigation.
3. M13d covers offline application assets, static-host integration and usage instructions. M13e covers independent release, platform, network, storage and parity verification.

## M14 controlled release stages

1. M14a audits the complete published ERP and proposes the historical replay design and release acceptance matrix. Stop for owner review and approval of new business policy.
2. M14b implements the approved Rust and SQLite correction engine, with distinct dispatch, customer finance, returns/refunds, opening and joint inventory/supplier checkpoints. Verify each before proceeding. Stop after M14b.
3. M14c delivers CAL-01 subject to verified contiguous source data, the Obsidian correction review workflow and desktop, recovery, export and viewer integration. Verify and stop.
4. M14d delivers separately authorized security hardening, performance, packages and platform tests, owner documentation and local static viewer artifacts. Verify and stop.
5. M14e independently verifies CORR-01, CAL-01, AC22 and the full regression across the claimed platforms, with an evidence report and owner sign-off gate. Stop before further publication, deployment or M15.

[Audit, decisions and acceptance matrix](M14A_AUDIT.md) · [Independent review](M14E_VERIFICATION.md)
