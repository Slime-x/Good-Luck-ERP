# ERP architecture and implementation plan

M00 plan and implementation through M07e, 8 December 2026. The owner approved Tauri 2, React, TypeScript, Rust, SQLite, Vite, Tailwind CSS and shadcn-style components. This plan follows the [requirements](REQUIREMENTS.md), [roadmap](ROADMAP.md), [acceptance cases](TEST_CASES.md), and [owner-approved decisions](DECISIONS.md#owner-approval-and-corrections--2026-12-01). See [setup and preflight](M00_SETUP.md) for the CachyOS dependency checks.

## One desktop app and one database

React and TypeScript render the Tauri desktop window. A small set of typed Tauri commands hands requests to Rust. Rust validates each request and performs all writes through one database service. SQLite remains authoritative. The release bundles the frontend assets for offline work. The later static viewer opens exported files locally and has read-only projections. It shares golden fixtures with the desktop to check that both paths produce the same results.

The approved M14a architecture extends this service boundary to reconcile effective history in business-date and immutable-sequence order. The audit covers input versions, downstream effects, review binding, recovery and reader compatibility. [M14 reconciliation contract](M14A_AUDIT.md#proposed-reconciliation-contract) · [Implementation status](STATUS.md#m14b--historical-reconciliation)

```mermaid
flowchart LR
    UI[React desktop UI] --> IPC[Typed Tauri commands]
    IPC --> Core[Rust domain services]
    Core --> DB[(Local SQLite)]
    DB --> Jobs[Rust snapshot and export jobs]
    Jobs --> Files[Local XLSX or SQLite snapshot files]
    Files --> Viewer[Static read-only viewer opened by the user]
```

| Proposed location | Responsibility |
|---|---|
| `src/` | Desktop shell, feature views, accessibility, form drafts, Tailwind CSS tokens, shadcn-style shared components and typed command calls. Use the bundled frontend and a local-only development entry point. |
| `src-tauri/src/` | Typed command boundary, shared money/quantity/date types and Rust modules for catalogue/parties, stock/production, dispatch/customer accounts, wages, suppliers/materials, reporting and export. Commands call the same services exercised by domain tests. |
| `src-tauri/migrations/` | Forward SQLite migrations, starting at M02. Use the application-managed local data path for the live database, including master-data photographs, and desktop preferences. Keep synthetic fixtures in the test tree, with temporary databases created by tests. |
| `viewer/` from M13 | Static code with bounded, versioned XLSX/SQLite import, local validation and parity tests against desktop read projections. Use synthetic fixtures for hosting tests. |

## Schema concept and invariants

The groups below describe ownership and relationships. Add tables and migrations with their own milestones so existing data can upgrade incrementally.

| Starts | Data and invariants |
|---|---|
| M02 | Schema versions, versioned fiscal settings, reference counters, committed data revision, request IDs and audit. Business date is canonical AD, with separately recorded posting timestamp and an immutable sequence for same-date ordering. References remain unique per type/fiscal numbering policy and persist through edits. Verify the BS conversion source, supported range and fiscal boundary fixtures before exposing the calendar. |
| M03–M04 | Articles with immutable packing mode/capacity and a matching big-carton SKU, colours, costs/prices, materials, suppliers, customers, branches, collection locations and opening entries. Movements point to their source. Opening finished stock distinguishes packed and unpacked counts. Opening stock and dues stay distinguishable from regular activity. Keep customer and supplier ledgers distinct. |
| M05–M06 | Production headers with effective daily uniqueness per department, production lines and material/finished-stock movement streams. Dispatch lines preserve variant, packing mode, capacity, carton SKU, quantity, cost and price snapshots. Dispatch creates the customer obligation and stock changes atomically. Effective movements derive packed, unpacked, damaged and shortage quantities. Replayed production uses the unpacked stock available after prior effective transactions. |
| M07 | Receipts, waivers and allocations extend the opening and dispatch obligation sources. Each allocation preserves its funding source and business date. Rust projects receivables, advances, actual cash and estimated margin from immutable history. |
| M08 | Linked returns, refunds and corrections use the same obligations and preserve the original cash events. Replay and preview dependent changes before committing corrections. |
| M09–M10 | Department cash payments and explicit production coverage. Material purchases and manual consumption join the existing stock timeline. Supplier balances use opening dues, purchase payables, cash payments and dated allocations, with explicit application of advances to purchases. |
| M11–M13 | Rust report projections shared by internal exports and viewer parity fixtures. Customer-facing outputs have a deliberately limited data model. Safe snapshot/backup uses a consistent SQLite image with a revision. Backup and restore also handle managed photos/settings. |

- Use one Rust write entry point. Validate input and obtain a write transaction before checking dependent state. Parameterize SQL, enable foreign keys on every connection, enforce unique and checked constraints, and commit relationships, movements, allocations, reference counters, audit and revision together. A retry with the same request ID and input returns the original successful result. Reject reuse of an ID with different input. A failed operation leaves the previous committed state intact.
- Use integer paisa, integer pairs and bounded scaled decimals for materials. Choose and record precision and bounds by M02 for exact arithmetic, then verify units when materials are introduced. Use checked intermediate arithmetic for calculations and lossless decimal strings across IPC where JavaScript integers could lose precision. Preserve null for unknown estimates and treat business rounding rules as tested domain rules.
- Keep immutable internal IDs and append-only audit with effective revisions, voids and linked reversals. Replay effective events in business-date and immutable-sequence order where dependent balances or carton use must change. Require confirmation when replay changes a manually selected allocation. Keep stock, margin and balances derived from their source events.
- Process export jobs after commit from a consistent snapshot. A failed or locked export leaves the prior usable export and committed data available. Prevent an older export from overwriting a newer revision. Before migration, take a consistent backup. For restore, verify a staged copy with SQLite integrity and foreign-key checks before replacing active data.

## Customer accounting

The accounting service uses the customer UUID shared by all delivery branches. Dispatch retains its original revenue and estimated cost. The customer balance projection applies receipt and waiver allocations to the existing dispatch and opening sources. The receipt records actual cash, while the allocation carries the change in outstanding debt and estimated realised margin. Dispatch applies prior advances in its existing write transaction and continues to recognise a zero-value dispatch loss once.

Receipt previews and posts run the same Rust allocation routine under the database transaction. Previews roll back their temporary effects. Posts check the preview revision, issue the fiscal reference and commit the receipt, allocations and audit together. Restore replays accounting at each posting revision before checking the resulting balances. The application uses exact paisa and D03 cumulative rounding, with a separate breakdown for allocated cash and waivers on unknown-cost openings. [Accounting schema and IPC](DATABASE.md#m07a-customer-accounting).

The customer account exposes lifetime and selected-period totals, with distinct payment, dispatch and combined ledger views. Rust orders the effective events, applies the stored allocation effects and computes balances brought forward. The desktop uses the shared BS/AD period filter and links ledger rows to the original transaction. [Ledger read contract](DATABASE.md#m07d-customer-ledger).

Committed receipts include an immutable audit snapshot of their original payment and allocation details. Backup verification compares that snapshot before replaying accounting rules. Zero opening balances keep their supplied historical cost for audit. Only operational zero-total dispatches recognise an estimated loss. [Receipt audit and restoration](DATABASE.md#m07e-receipt-audit-and-restore).

Receipt method and note edits append a revision to the existing receipt identity. The original receipt and allocations remain the sources for cash, due, advance and margin projections. The effective metadata is a projection of the original receipt and its correction history. Snapshot verification checks the M07 original-record baseline and the correction history. [Receipt metadata correction contract](DATABASE.md#m08a-linked-return-quote-and-receipt-metadata-corrections).

## Packing and stock rules

The owner approved tracking packed and unpacked stock separately and removing shipped loose pairs from the production remainder. Opening and count rules apply from M04, production from M05, and mixed dispatch and confirmed finished-stock shortages from M06a. Return and cross-module correction rules remain for M08.

| Event | Physical stock handling |
|---|---|
| Opening stock and physical counts | Enter full cartons and unpacked pairs separately per article-colour, with damaged pairs separate. Require the physical split even when unpacked pairs could fill cartons. Record the counted quantities and the signed adjustment with a reason. Opening and physical counts create no additional carton consumption. |
| Finished production | Cover any recorded shortage with incoming pairs first. Add remaining new pairs to that variant's unpacked stock. Form as many full cartons as fit the article's fixed capacity and consume that many units of its matching big-carton SKU. Keep the remainder available for later production or dispatch. Upper production changes neither stock nor cartons. If the carton SKU would go negative, show the proposed deduction and request confirmation before committing production. |
| Dispatch of cartons and loose pairs | Reserve the entered full cartons from packed stock first. Fulfil loose pairs from unpacked stock, then open the minimum number of existing cartons to supply any remaining loose pairs. Move the leftovers from opened cartons to unpacked stock. The dispatch neither consumes a new carton nor credits a previously consumed carton back to supplies. If there are enough pairs but insufficient full cartons in the requested form, show the split and ask the operator to correct the stock count or change the dispatch quantities. D06 permits warned sell-through of existing archived stock only. |
| Confirmed negative finished stock | If total stock is insufficient, preview the planned movement from existing stock and the shortage. Track unfulfilled pairs as a separate shortage after confirmation. Keep physical carton and unpacked counts nonnegative. Net sellable pairs equal packed pairs plus unpacked pairs minus shortage. If a requested carton is missing, count its missing pairs as shortage and keep any remaining loose stock that was not part of the loose request. Cover shortages oldest first when finished production adds new pairs. |
| Returns and historical corrections | For sellable returns, default to unpacked pairs and allow an explicit intact-carton count when physically received. A damaged return affects only damaged stock. A return records the physical quantities that came back. Clear an existing shortage through new production or an audited count reconciliation if the count resolves it. Returns add no carton consumption. When an edit, void, reversal or backdate affects prior stock, replay by business date and immutable sequence. Preview changed packing and carton material deltas, validate later dispatches, and commit the effects together. Reject a correction that would leave an unreconciled dispatch. |

In the approved boxed example, producing 210 pairs yields 10 full cartons and 10 unpacked pairs. Dispatching those 10 leaves 10 full cartons and zero unpacked pairs. Production of 10 more carries 10 unpacked pairs forward without using a carton. Production of the next 10 reaches 11 full cartons and zero unpacked pairs. Across those postings, only 11 units of the boxed-carton SKU are used. [Packing acceptance cases](TEST_CASES.md#packing-stock-and-material-case-details).

M06a attaches an immutable finished-stock movement to each posted dispatch and colour. The M04 stock timeline applies it directly and the M05 production replay validates it against the physical stock at that point. Production uses new pairs to clear the variant's accumulated shortage before adding to the unpacked remainder. Same-day operations follow immutable event sequence. Backdated dispatches that precede later effective movements for a selected colour or a later obligation for the customer require M08 reconciliation. Existing production and count corrections can replay when the dispatch movement remains valid with the saved approvals. [Dispatch database contract](DATABASE.md#m06a-dispatch-and-customer-obligations).

The dispatch workspace uses the shared picker, dated draft protection and post confirmation. A one-time selling price applies to the selected customer and variant. An estimated cost override applies to the selected variant. Changing those selections clears the corresponding override, and the stock review identifies each variant by article and colour. History and stock views use the production workspace's period control for BS and AD. A posted dispatch opens by event UUID in the existing record tabs. **View account** switches the customer tab to a projection without internal estimates. Article history reads dispatch lines grouped by their actual colour and source. A successful post triggers the existing workspace data refresh across open tabs. [Typed IPC](DATABASE.md#typed-ipc).

The linked-return quote reuses the immutable dispatch detail and accepts explicit intake counts. It computes the requested credit and passes sellable and damaged cost estimates separately to clients. Posting checks effective quantities already returned and reconciles eligible debt, original-cash allocations and stock in the same transaction. A refund draws only from unused cash-backed advances from the selected return. Receipt cash corrections replay allocation history from the existing business sources and record signed differences with the original entries retained. [M08a write contracts](DATABASE.md#m08a-return-refund-and-replay-write-contracts).

The physical dispatch-void preview replays the existing inventory and production sources with one dispatch omitted. It identifies the affected production rows and shows carton balance and shortage effects. Downstream dispatches retain the existing physical-deduction checks. The preview has no write effects. [Dispatch stock replay](DATABASE.md#m08a-linked-return-quote-and-receipt-metadata-corrections).

The Returns workspace and posted-record correction dialogs use revision-bound previews and the shared draft and confirmation controls. The inventory and customer views read the same effective stock and financial projections. Their history links use the existing persistent record tabs. The shared data refresh provider reloads visible and open views after a committed write. [Read contracts](DATABASE.md#m08bm08d-return-and-correction-reads).

## Tool versions

`package-lock.json` and `src-tauri/Cargo.lock` record the exact desktop dependencies. `rust-toolchain.toml` pins Rust 1.100.1 with rustfmt and Clippy. The Linux JavaScript baseline is Node 24.22.3 and npm 12.2.3.

| Part | M01 implementation |
|---|---|
| Frontend | React and React DOM 19.3.1, TypeScript 6.0.3, Vite 8.4.0 with React plugin 6.3.0, and Tailwind CSS 4.3.5. Local shadcn-style primitives use shared theme tokens, class variants and native HTML controls. Inter and its SIL Open Font License notice are bundled with the app. |
| Checks | ESLint 10.16.0 with TypeScript and React Hooks rules, Prettier, Vitest 5.1.2 with Testing Library and jsdom, and Rust formatting, Clippy and unit tests. |
| Desktop | The project-local Tauri CLI, Tauri crate and Wry runtime are on Tauri 2.13.0. The native project uses the host WebKitGTK and GTK on Linux. |
| Database at M02 | `rusqlite` 0.43.0 with bundled SQLite 3.54.1 and the Backup API. [Database foundation](DATABASE.md) · [rusqlite features](https://docs.rs/crate/rusqlite/0.43.0/features). |

## M01 desktop workspace

- `src/workspace/modules.ts` defines the sidebar groups, tab labels, module search and empty screens from a shared module catalogue. Opening balances, exports, backups and recovery appear under Data & backups. The later viewer is a separate product.
- `src/workspace/app.tsx` and `tab-strip.tsx` coordinate module selection, accessible tab and panel focus, and shortcuts. Overview stays open. Closing the active tab selects its right neighbour, then its left neighbour if needed. Narrow windows use the module picker when the sidebar is hidden.
- `src/workspace/preferences.ts` stores theme and the list of open module IDs in WebView local storage. The first theme follows the system. These preferences are scoped to the WebView origin, so the development and release executables have separate preferences. Malformed or obsolete tab preferences recover to supported IDs.
- `src/components/ui/` holds the shared button, dialog, keycap and empty state. `src/styles.css` defines Tailwind theme tokens, focus styling and breakpoints. Obsidian light and dark share the semantic token names and use their respective neutral accents for focus, primary actions and selection markers.
- `src-tauri/src/main.rs` creates one native window and limits navigation to the development origin or the bundled Tauri origins. It denies additional windows. The M01 configuration granted zero native capabilities and applied a release Content Security Policy for local bundled assets. M02 adds a local-only database capability and its IPC endpoint. The app has no plugins. Vite binds to `127.0.0.1:1420` and serves the development policy, including loopback hot reload.
- Shell fixtures use synthetic module IDs and local preferences in `src/workspace/app.test.tsx`. The test bootstrap is in `src/test/`.

## M02 database foundation

The Tauri setup opens the managed SQLite database before starting the shell. The Rust database service owns schema migrations, writes, fiscal issuance, audit, revision and recovery. The renderer sees an error page if startup fails. Five scoped M02 commands serve database health, dates, fiscal settings and snapshots. See the [schema and migration history](DATABASE.md#schema-and-migration-history), [backup and restore design](DATABASE.md#snapshot-and-restoration) and [manual verification](DATABASE.md#manual-m02-checklist-on-linux).

## M03a master-data foundation

The Rust service shares the M02 transaction, audit, revision and request replay infrastructure. Schema 3 uses typed relational references for catalogue, supplies and parties. Revisioned master records are separate from posted events, so catalogue and profile changes consume neither fiscal references nor business dates. Stable IDs and archived records give later stock and ledger features durable foreign keys. The article's fixed carton mapping, price defaults and colour cost override are available to later posting services. Those services will preserve the values used at posting time.

Managed product photographs are bounded, normalized SQLite blobs. Catalogue revisions and their photo references travel together in the same snapshot and restore. The owner staged M03a for schema and services, M03b–M03d for workspace integration and M03e for full workflow and native GUI verification. [Schema and typed IPC contract](DATABASE.md#m03a-master-data).

## M03 master-data workspace

The existing sidebar and module picker open Catalogue, Materials, Locations, Customers and Suppliers. Article, customer and supplier detail pages use the existing tab strip. Workspace preferences store validated record IDs alongside module IDs. Record labels resolve from SQLite after restart. Each open panel retains its in-session list controls and scroll position.

The workspace reducer tracks successful page activations in session history. Alt+Left, Alt+Right and the standard mouse side buttons traverse the same history. A previously closed destination can reopen by its existing ID. A new activation after Back clears the forward branch. Modal dialogs consume history shortcuts and preserve their drafts. Open tabs and the active destination continue to persist as preferences, while each session starts with fresh visit history. [UI Events mouse button definitions](https://www.w3.org/TR/uievents/event-algo.html#calculate-mouseevent-button-attribute).

The shared editor uses revision-checked writes and keeps text and image input in memory while editing. Dirty forms confirm discard inside the editor and intercept the native window close request. The local main window subscribes to close events and can close after confirmation. A successful write refreshes open master queries. Searchable selectors preserve a chosen relationship during an abandoned search and use stable IDs for saves. Inline location creation commits a reusable location explicitly before selecting it in the parent form.

Catalogue files enter through the browser file picker. PNG bytes go to Rust for validation and normalization. Supported JPEG frames are dimension-checked before browser decoding and converted locally to PNG. Photo previews use revocable Blob URLs, allowed narrowly by the image policy. Exact values remain strings across forms, IPC and renderers. Region and unit labels come from their shared records. An editor keeps the revision from the record that populated its fields, so a later query refresh cannot apply an old draft to a newer revision.

## M04a opening and stock foundation

The opening and inventory service uses the same immediate write transaction as posted references, audit and request replay. An opening batch may include account and stock lines. Any rejected line rolls back the entire batch, including the reference counter. Corrections reference the original opening event and append a replacement for the identified master item. Inventory corrections record their own events with a reason, counted quantities and the quantities from which the original adjustment was calculated.

The stock service folds effective movements by business date and immutable event sequence. Opening quantities and physical counts set the observed stock level at their positions in that order. Replaying after a backdated count or opening correction reconciles later movement deltas against the new sequence and retains the original posted deltas for audit. [Opening schema and IPC contract](DATABASE.md#m04a-opening-accounts-and-inventory).

## M04b–M04d opening and stock workspaces

Data & backups uses the same opening account editor and history as the customer and supplier detail pages. Inventory and Materials → Stock levels share searchable selectors, a stock view, an opening batch editor and adjustment history. Each batch belongs to its workspace and shows all its lines and reconciled totals together. Material totals group by unit. Finished quantities use integer arithmetic and show the physical carton split, unpacked sellable pairs and damaged pairs.

The transaction dialogs share the master editor's draft protection, including native window close protection. They default to BS, validate dates through the existing Rust calendar commands and show both calendars in the preview. Confirmation submits the reviewed typed payload. A retry of that preview keeps its request ID. Physical-count previews take the balance through the selected date and submit that projection's stock revision. Opening corrections use the source event's revision. Reconciliation stays in Rust. The UI shows both effective and originally posted adjustments when they differ. [Linux workflow checklist](DATABASE.md#manual-m04-workspace-checklist-on-linux).

Date switching converts a typed value through Rust before changing its calendar label. Draft protection covers unposted previews prepared from default values. Customer opening selection and preview display the PAN to distinguish accounts with identical names. Backup verification reconstructs historical count baselines and matches customer collection attribution to the master audit at posting. [Schema and recovery checks](DATABASE.md#snapshot-and-restoration).

## M05a production service

The production service uses the same event, audit and request transaction as M04. The effective shoe production revision contributes one additive finished movement per article-colour and a material movement for each carton SKU used. The shared stock projection applies those effects between physical observations. Replaying a correction derives new packing from the effective unpacked stock at each production event. The service appends changed downstream effects and preserves their original source. Preview and posting perform the same reconciliation under the database lock. Preview rolls back the staged transaction. Posting checks the reviewed data revision before committing the production, stock effects and audit together.

The stock delta operation checks the physical buckets independently. The M06 dispatch service can use this same timeline to apply unpacked removals before subsequent production and validate earlier corrections against later commitments. M09 links settlement coverage to the reviewed revision of the stable production event and uses the latest audit revision to distinguish current production from historical coverage. [Production schema and IPC contract](DATABASE.md#m05a-production-and-stock-reconciliation).

## M05 production and inventory workspaces

Shoes and uppers use the same daily ledger, line editor, period controls and audited posting review. The department determines the Rust preview and posting effects. The Inventory catalogue reads current packed cartons by colour. Its article stock tabs combine physical balances from the existing stock projection with effective shoe production totals and history. The stock tabs reuse the M04 opening and count workflows. Successful production and count writes refresh open ledgers, catalogue cards, article stock and material views through the shared data revision notification.

## Milestone dependencies and acceptance

| Checkpoint | Dependency and result to verify |
|---|---|
| M00 → M01 | Verify the development prerequisites and obtain separate owner authorization to start M01. M01 adds the frontend and native scaffold, local-only permissions, Git ignores and locked builds, and verifies Linux launch and shell UX. Confirm only the M01 shell portion of AC05 here. |
| M02 → M04 | Build the storage/typed command foundation on M01 using the approved fiscal policy (AC01–03, AC15). Model fixed packing and separate carton SKUs in M03 (AC04–05). Use those services for opening counts and packing split reconciliation in M04 (AC06). |
| M05 → M08 | M05 implements finished-production carton usage and split stock (AC07–08). M06 posts stock plus the canonical customer obligation and verifies the complete production-dispatch-production remainder example (AC07, AC09–10). M07 adds receipts, advances and settlements to the same service and completes advance application in dispatch (AC11–12). M08 depends on these services for returns and correction replay (AC13). |
| M09 → M12 | Build wage coverage on production (AC14), and supplier/material receipts, payments and advances on the existing stock and payable foundations (AC16). Build report and print projections from the effective ledgers (AC17–18), then connect exports and recovery UI to snapshots and revisions (AC19–20). |
| M13 → M15 | Verify viewer parity with exported fixtures (AC21). Package and run release checks on Linux and each available target OS (AC22). Reconcile an owner-run synthetic pilot and a separate restore before approved opening-data import (AC23). |

## Development and verification commands

Run these commands from the repository root. Cargo selects the pinned project toolchain. npm uses project-local tools. All app checks use synthetic data.

| Purpose | Command |
|---|---|
| Install the project's locked frontend packages in an existing scaffold | `npm ci` |
| Open the actual desktop app in development | `npm run tauri -- dev` |
| Check frontend formatting | `npm run format:check` |
| Check frontend lint, types and tests | `npm run lint`, `npm run typecheck`, `npm test` |
| Build frontend assets | `npm run build` |
| Check Rust formatting and lint | `cargo fmt --manifest-path src-tauri/Cargo.toml --all --check`, `cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings` |
| Run Rust tests | `cargo test --manifest-path src-tauri/Cargo.toml --locked` |
| Build release executable without installing a desktop package | `npm run tauri -- build --no-bundle` |
| Build the selected packages, after platform prerequisites are verified | `npm run tauri -- build` at M14 |

For M01, use the [Linux launch and walkthrough](../README.md#launch-on-linux). Later manual checks cover synthetic transaction totals, customer-safe print, export/viewer parity and a restore into a separate test copy. Record each observed result in [project status](STATUS.md).

## M09a department wage projections

The Rust wage service issues wage cash and coverage as separate audited events. Exact payment versions and production revisions let payment periods, production periods and settlement activity answer different questions. The existing production review renders the affected coverage before edit or void. Its write retains the same stock and carton reconciliation and requires explicit acknowledgment of the settlement effect. [Wage schema and correction contracts](DATABASE.md#m09a-department-wage-payments-and-settlements)

The date-filtered financial projection uses the same accounting activity calculation as the customer period ledger for sales-based and realised estimated margin. It reports shoe, upper and packing cash outflows separately and identifies returned pairs with missing historical cost in the period. The packing-adjusted realised estimate subtracts only effective packing payments within the selected payment dates and carries the original unknown-cash and unknown-waiver amounts. Dispatch cost snapshots remain the source for estimated production cost. [D10](DECISIONS.md#owner-approval-and-corrections--2026-12-01)

## M09b–M09d wage workspaces

Shoes and Uppers use one workspace with separate payment and coverage reviews. A payment can be linked from a later confirmed settlement. Packing uses that same payment service and adds an optional covered period. Payment detail tabs show effective cash, original versions, corrections and the relevant settlement links.

Production reads include the settlement recorded against each displayed revision and the unpaid quantity for the queried production period. The ledger shows current status beside the existing compact production lines. Audit views retain the coverage of superseded revisions. Settlement history filters by the settlement event date and the cash summaries filter by the effective payment date.

Overview reads the Rust period financial projection, including the separate actual wage payments and the packing-adjusted realised estimate. The same data-refresh provider reloads production, wage, audit and financial reads after an accepted write. Both production and finance reuse the existing BS/AD period filter. [Wage schema and semantics](DATABASE.md#m09a-department-wage-payments-and-settlements)


### Supplier and material posting

The same Rust write boundary commits supplier, stock and audit effects. A purchase line is the movement source for a material receipt. A manual consumption line is the source for a manual deduction. The existing stock projection and production replay read both alongside openings, counts and the separate automatic carton usage for each packing SKU. Low-stock alerts read the projected stock against the catalogue minimum independently of shortage confirmation.

Purchases and effective opening dues are supplier obligations. Cash payments fund FIFO or manual allocations. An explicit advance application links a previously posted payment revision to a purchase revision. Supplier transactions feed the payable and cash projections. Sales-based and realised estimated margins continue to use their existing customer and wage sources. [Schema and IPC](DATABASE.md#m10a-supplier-and-material-transactions)


Materials and supplier profiles share the transaction editor, period filters, draft guard and revision-based refresh. The underlying stock workspace handles material counts, observations and movement history. Overview reads supplier obligations, available advances and active material alerts from one consistent Rust projection. Existing supplier debt and advances remain visible in the totals after a supplier is archived.

The payment editor preserves drafted manual allocations when a changed business date makes an obligation unavailable. It blocks the preview until the operator clears those selections or chooses a date that admits them. The supplier ledger displays opening dues in the same calendar as its other effective dates. [Verification cases](TEST_CASES.md#m10e-independent-verification)

## M11a reporting reads

The Rust reporting module reads SQLite on a separate read-only connection in a deferred transaction. It pins a WAL snapshot at the first revision read and performs business projections on Tauri's blocking pool. Customer activity contributes cash, returns, waivers, dated margin effects and balance windows from the same service as the existing account ledger. Supplier reports use the effective obligations and allocations validated by the payable service. Stock reports reuse physical replay, and wage summaries share the existing explicit coverage and payment-date projections. No report totals are persisted. [Database and IPC contracts](DATABASE.md#m11a-report-contract-version-1)

## M11b–M11d reporting workspace and documents

Overview and Reports reuse the workspace tabs, guarded entry dialogs and the shared data refresh. Overview reads current balances and dated activity from one report snapshot. Report links carry the selected period and calendar. Reports apply search, collection filters, exact balance sorting and pagination to the projected rows. The global ledger command uses the same read transaction for period resolution, effective rows and display names.

The print path builds a dedicated customer statement model or an internal tabular model before layout. One A4 layout drives the preview, PNG page rasterization and PDF export. The pinned jsPDF dependency is loaded with the PDF renderer. The WebView canvas handles PNG and Unicode shaping for PDF text runs that require fallback fonts. English and numeric PDF text is selectable. All rendering runs locally and uses a white page independent of the selected theme. [jsPDF project documentation](https://github.com/parallax/jsPDF)

The scoped Rust file command accepts generated PDF or PNG bytes and writes them in a new report folder under the application-local data directory. It stages all files before publishing the folder, enforces size and count limits and uses fixed filenames. Layout and export have no transaction effects. [Database and IPC contracts](DATABASE.md#m11a-report-contract-version-1)

M11e resolves the current fiscal year and date bounds inside the reporting snapshot. Dispatch effectiveness and production coverage travel with their list reads. Supplier list reads batch header, line and allocation queries. Customer activity uses immutable sequence for same-day order, and matching balances remain exact across all pages. The renderer caches text measurements, yields between layout chunks, and cancels stale preview layouts when the orientation changes or the dialog closes. PDF and PNG encoding normally run in a local Web Worker that receives the paginated document. It has no database access. The same renderer falls back to the WebView if worker encoding is unavailable. [Independent verification](M11E_VERIFICATION.md)

## M12a export publication and recovery

The shared Rust write transaction sends a best-effort, bounded wakeup after commit. Rejected writes and idempotent replays return through the existing paths. Workbook reads pin a separate read-only WAL transaction. The worker computes M11 report projections in that view, releases it, then encodes and reopens the staged XLSX on its own thread. A verified file is atomically replaced in the managed destination. Replacement failure preserves the primary file and attempts a versioned alternate. The worker retries from a fresh view and schedules a catch-up after startup.

The local profile owns a stable database UUID and a restore generation. The same guard protects read-view capture and final publication against restore activation. The Rust restore service verifies a separate image, carries forward fiscal reference-counter high-water marks and saves a verified safety snapshot. It persists the next generation before using the SQLite backup API to replace the active image in one transaction. An interruption can leave a generation gap. Startup exports the database SQLite makes available after recovery.

Recovery copies use the existing SQLite backup API, integrity checks, foreign-key checks and domain verification. A managed recovery folder publishes only after its database and manifest are complete and synced. Product photos and fiscal configuration already reside in SQLite. The typed desktop capability queues workbook export and creates and verifies local backups. Restore activation stays in the Rust service pending the guided workflow. [Artifact formats and command contracts](DATABASE.md#m12a-artifact-contracts)

## M12b–M12d desktop delivery and recovery

The Data & backups workspace exposes workbook delivery, recovery copies, transfer snapshots, and guided restore. Report cells come from the M11 projections in one read transaction. Raw business records come from a fixed allowlist with stable relationship keys. Export folder and batch delay are local settings. Workbook failure reports delivery status and retries without joining the business write path.

Local backups are verified before publication. External delivery checks a persisted destination marker, copies the verified image and settings into a staging directory, verifies the destination bytes, and publishes the version. Automatic rotation applies to the app's automatic versions and keeps the newly verified copy. Manual, safety and legacy migration snapshots have separate protection.

Restore prepares a private staged image and a verified safety bundle before displaying the confirmation. A one-use token binds the confirmation to the staged bytes and the active database identity, generation, schema and revision. The final readiness check and activation run through the existing Rust database connection and preserve fiscal counter high-water marks. A restore in progress excludes backup rotation, and the generation guard excludes publication of old workbook jobs. The UI checks for open transaction drafts before preparation and confirmation, then reloads the workspace on the restored generation. Overview displays observed artifact results through typed status reads.

## M13a static viewer import path

`viewer/vite.config.ts` builds the React entry, import worker and bundled WASM into `viewer/dist/`. The build serves static application assets without Tauri, remote runtime libraries or a server-side database. The main thread sends a browser File handle to the worker. The worker validates the file, builds typed read-only records and projects business totals. The main thread receives metadata and summary values. A successful import replaces the previous worker. A failed or cancelled attempt releases only the pending worker. Clear data releases the current dataset.

The XLSX and SQLite adapters share generated schema 12 and schema 22 contracts and an exact-integer model. Workbook table validation uses parameter values in a disposable SQLite database with known schema definitions. SQLite inputs use a read-only in-memory connection and fixed application queries. Both paths feed the same financial, account, production and stock projections. The published M12 fixture compares native workbook and transfer data against the independent reporting expectations. The M14c fixture uses corrections from a migrated copy of that baseline. [Import contract](DATABASE.md#m13a-viewer-input-compatibility) · [Verification](STATUS.md#m14c--desktop-correction-and-reader-integration)

## M13b–M13d report workspace and local app cache

The static React viewer shares the desktop Obsidian palette and bundled Inter font. The worker keeps the imported dataset and serves typed summaries and report pages. Exact integer sorting, search, period resolution and pagination stay in the worker. The browser renders the current page of text and creates and revokes a local object URL for the selected SQLite photo. Replace and Clear release the old worker as described above. A theme preference is the only business-independent setting stored by the page.

The production build emits an application cache manifest into its service worker. The cache key includes the deployment scope and a digest of the emitted application assets. The service worker handles only allowlisted same-origin GET paths and checks that the complete build is available before installation finishes. A failed install removes its own incomplete cache. A waiting update activates when the old tabs close. Reopening uses the existing registration, and the page initiates explicit refresh checks while online. The HTTPS host can use the emitted static CSP headers to allow local WASM compilation and block unrelated sources. [Deployment and offline use](VIEWER_GUIDE.md)
