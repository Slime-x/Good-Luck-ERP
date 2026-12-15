# ERP database foundation

[Architecture](ARCHITECTURE.md) · [Owner decisions](DECISIONS.md) · [M07a verification](STATUS.md#m07a--customer-accounting-foundation)

## Managed storage

The desktop resolves Tauri's `app_local_data_dir()` and opens its `database/erp.sqlite3` file. On Linux this is `${XDG_DATA_HOME:-$HOME/.local/share}/com.goodluckfootwear.erp/database/erp.sqlite3`. The database directory contains the active file, SQLite-managed WAL and shared-memory sidecars, an OS-locked `instance.lock` and the `backups/` directory. A second ERP instance with the same path receives an actionable startup error. A failed database open stops the shell from starting. Desktop preferences continue to use the WebView's existing storage.

Rust configures each connection with foreign keys, recursive triggers, a five-second busy timeout, full synchronous mode and trusted-schema disabled. The live connection uses WAL mode. A mutex serializes writes and maintenance within the app. The snapshot reader uses its own read-only connection and a pinned read transaction. Operating-system locks and SQLite recovery release the database after a process exits.

## Schema and migration history

| Migration | Effect |
|---|---|
| `0001_foundation.sql` | Creates the migration ledger, revision singleton, committed request records, initial fiscal policy, reference counters, posted event identities and audit. Uses strict typing, check constraints, foreign keys and unique IDs and references. |
| `0002_immutable_history.sql` | Adds date and event-history indexes. Database triggers enforce append-only requests, posted identities, audit and fiscal policy versions. Reference counters can only advance. |
| `0003_master_data.sql` | Adds master entities, normalized detail tables, two fixed carton SKUs and managed photographs. Extends the audit table for master writes and reinstates its immutability triggers after copying existing audit rows. |
| `0004_opening_inventory.sql` | Adds opening accounts, opening and count stock movements, and the line manifest for each posting. The existing event, audit, revision and request tables own the posting identity and history. |
| `0005_production.sql` | Adds daily production revisions, ordered production lines and reconciled stock movements. Copies M04 inventory history into a compatible table that accepts a signed material baseline for physical counts after confirmed carton shortages. |
| `0006_dispatch.sql` | Adds dispatch sources, line snapshots, finished-stock movements and customer obligations. Adds shortage deltas to production movements and the preceding shortage to finished-stock count history. Existing movement effects default to zero shortage. |
| `0007_customer_accounting.sql` | Adds immutable customer receipts and allocations. Dispatches store the advance policy used at posting. Existing dispatches retain their original obligations and snapshots. |
| `0008_receipt_audit.sql` | Captures immutable receipt audit snapshots and seals their original allocations. Restore compares the stored audit with the receipt, then verifies the accounting effects. |

The SQLite application ID is `0x474C4645` and the current `PRAGMA user_version` is **8**. Startup compares known schema objects and migration entries with the built-in migrations. An unrelated, altered or newer schema is rejected. A recognized old schema passes integrity, foreign-key and foundation consistency checks, then gets a verified pre-migration backup. All pending migrations run in a single immediate transaction. DDL, data changes and version markers roll back together on error. A clean database applies migrations 1–8 atomically and starts at revision `0`. Extend the schema by appending migrations. Keep released migration files available and immutable.

## Dates, fiscal policies and exact values

- Store the validated Gregorian business date as `YYYY-MM-DD` and the actual posting time as RFC 3339 UTC. Compare future business dates with today's date at Nepal's UTC+05:45 offset. Backdated writes require an explicit confirmation flag. Future business modules validate and reconcile affected effects inside their write transaction.
- Conversion accepts **2063-01-01 through 2083-12-30 BS** and **2006-04-14 through 2027-04-13 AD**, inclusive. Unsupported dates return `dateOutOfRange` with both ranges and an update instruction for later dates. Invalid days inside the range receive a separate field error. [Calendar evidence and update procedure](#calendar-evidence-and-updates)
- Fiscal policy version 1 starts on Shrawan 1 (BS month 4, day 1). A new custom recurring BS month and day must exist in every supported year. Saved versions remain readable and restorable after a calendar extension. If a saved boundary is absent in the fiscal year being posted, reference issuance stops with `fiscalBoundaryUnavailable` and asks for a valid policy. The active policy applies when issuing a new reference, including for confirmed backdates. Posted identities preserve their policy, full BS fiscal start year and reference. Numbering is separate per type prefix and displayed suffix. If a new policy reuses a suffix, counting continues in that namespace. A four-digit minimum allows numbers above `9999` to keep their full value.
- Money uses signed `i64` paisa, shoe movement quantities use signed `i64` whole pairs, and material movement quantities use signed `i64` millionths of the unit. Call the nonnegative validators for amounts or counts governed by that constraint. Decimal input is parsed exactly and rejects excess precision, exponents, separators and overflow. Multiplication and proportional arithmetic use checked operations or bounded `i128` intermediates. Rounding to paisa is nearest with ties away from zero.
- The D03 primitive computes total estimated realised margin from cumulative cash and waiver. Receipt and advance application events use the change between rounded cumulative totals to avoid split-payment drift. Missing cost returns unknown. A zero-total dispatch with known cost recognises that cost as a loss. A zero opening balance has no realised effect. Large integers, revision IDs and exact decimals travel as strings wherever JavaScript precision would be insufficient.

## Calendar evidence and updates

The review added 18 historical years. The 2063–2080 BS rows are marked as consensus by the pinned sambat source, and 2081–2083 are recorded there as checked against published panchangs. The pinned rows agree with go-bs v0.7.0 on all 252 historical month lengths. Nepal Telecommunications Authority month spans, the Office of the President’s 2074 New Year message, the Sanskritik Sansthan fiscal report and Nepal Embassy date pairs independently corroborate selected AD anchors and month boundaries. [Pinned sambat table](https://github.com/rjach/sambat/blob/32014630fb0fd63937736f4fe3b9d81d519b0d17/data/calendar.csv) · [sambat evidence](https://rjach.github.io/sambat/explanation/calendar-data.html) · [go-bs comparison table](https://github.com/suprimkhatri77/go-bs/blob/v0.7.0/data.go) · [NTA 2063 anchor](https://nta.gov.np/v1/uploads/contents/MIS-2063-Baishakh.pdf) · [NTA month reports](https://old.nta.gov.np/mispdf) · [2074 presidential message](https://president.gov.np/the-right-honorable-presidents-message-on-the-occasion-of-new-year-2074/) · [2080 fiscal-year report](https://sanskritiksansthan.gov.np/media-file/application/2025/05/1747372403-kWJuR.pdf#page=7) · [Nepal Embassy calendar](https://eg.nepalembassy.gov.np/pages/holidays/)

The owner approved M02 with this range. Coverage through 2100 BS remains pending reliable source data. The committee's 2084 notice solicits submissions for approval. The pinned go-bs future rows give 367 days for 2087 and 364 for 2096. The upstream historical source also marks 2062 BS as disputed, so continuous coverage begins at 2063 BS. [Calendar committee’s 2084 notice](https://npns.gov.np/content/18/notice-regarding-publication-of-panchang/) · [Calendar committee’s notices](https://npns.gov.np/category/notice/) · [Future candidate data](https://github.com/suprimkhatri77/go-bs/blob/v0.7.0/data.go)

[CAL-01](ROADMAP.md#cal-01--production-calendar-readiness) tracks the production warning and operator update procedure. M02 implements date validation and the verified offline table. M14 will verify the warning and update workflow before production deployment.

### Add a verified year

1. Get the approved panchang or equivalent authoritative calendar evidence. Record its edition, the source for all twelve month lengths, the AD equivalent of Baisakh 1, and independent AD date pairs near month and fiscal boundaries.
2. Add the adjacent year and its explicit Gregorian anchor to `src-tauri/src/calendar/data.rs`. Preserve previous rows and anchors. Run `python3 scripts/check-bs-calendar.py` for chronology, annual lengths and overlap integrity. When adding approved coverage, extend the frozen verification range to include the new rows after the existing digest has passed. Add fixture cases for the new coverage limits and dated milestones.
3. Rerun `scripts/check-m02.sh` and the native probe. Verify round trips, fiscal starts, range errors, and a restore from a prior release that includes a saved fiscal setting. Review the dataset attribution and release notes.
4. Publish the calendar data with the app release. Adding calendar rows requires no schema migration or rewrite of Gregorian business dates, audit dates, posted fiscal years, reference numbers or counters. A correction to a previously published mapping requires a separate review of affected dates. Opening a database with newer calendar dates requires a release that covers them.

To reproduce this review's upstream comparison, download the pinned `calendar.csv` and `data.go` linked above and run `python3 scripts/check-bs-calendar.py --sambat PATH_TO_CALENDAR_CSV --go-bs PATH_TO_DATA_GO`. The regular check uses the frozen rows offline.

## Atomic write and audit contract

| Table | Ownership |
|---|---|
| `data_state` | One committed data revision. |
| `write_requests` | Revision, request UUID, SHA-256 digest of the typed request and actual UTC timestamp. |
| `fiscal_policies` | Immutable recurring boundary versions and creation revisions. |
| `reference_counters` | Highest number issued for each prefix and suffix. |
| `posted_events` | Stable UUID, immutable sequence, initial business date, posted reference, originating revision, policy and linked reversal target if applicable. |
| `audit_log` | One immutable row per write, with the event change, fiscal policy version or master-record change. |
| `schema_migrations` | Installed ordered migration versions, names and UTC application timestamps. |

`Database::write_event` begins an immediate transaction and checks request replay before applying business rules. It returns the same receipt for an identical committed request and rejects a conflicting reuse of the UUID. Callers use deterministic typed serialization for request fingerprints. Under the transaction, Rust validates posting rules, writes the event and audit, and runs the feature's effect callback. Committing advances the revision alongside the effects. A rejected callback rolls everything back, including counters. Corrections check the expected event revision to prevent overwriting a newer change. Edit and void append audit rows to the same identity. A reversal issues a new reference and links it to the target. Feature queries order effective dates from audit by date and immutable sequence. The foundation records identity and history. Business effect tables and correction replay belong to the feature milestones.

## M03a master data

| Tables | Relationships and invariants |
|---|---|
| `master_entities` | Shared UUID, entity kind, archive state and latest audit revision. Each normalized detail table has a kind-checked foreign key to this identity. Only the three migration-owned supply rows have baseline revision `0` in IPC. |
| `material_units`, `materials` | Custom units and material names with an exact minimum stocking threshold in millionths. The migration seeds the carton unit and two distinct big-carton material SKUs without consuming a data revision. A built-in SKU may change its display name or threshold. Its ID, carton mode, carton unit and availability are fixed. |
| `articles`, `article_colours` | Unique article numbers, size range text, default cost and selling price in paisa. An article defaults to boxed. SQLite derives 20 or 30 pairs per carton and requires the matching built-in material SKU. Packing is immutable after creation. An article's colours have their own IDs, names, optional cost overrides and optional photographs. |
| `locations`, `customers` | One location row owns each region. The customer has one collection location and a unique exactly nine-digit ASCII PAN stored as text. A regional read follows the location relationship, so changes to the location's region apply immediately. Later customer ledgers link to customer identity. |
| `customer_branches`, `customer_phones`, `customer_article_prices` | A branch belongs to one customer and links to its own location. Phone text preserves leading zeros and punctuation. One active price per customer and article. An archived price retains its old identity and another price can be assigned to the same pair. |
| `suppliers` | A supplier has a required name and one of the business, individual or miscellaneous types. PAN, phone, contact details and location are optional. Supplier PAN is stored as supplied text after trimming. |
| `master_photos` | Immutable static PNG blobs addressed by UUID and deduplicated by SHA-256 of the normalized bytes. Both a current article or colour and its audit records can point to a blob. |

Each create, update and archive commits its data, full before/after audit record, request fingerprint and data revision in one immediate transaction. An update or archive checks the expected record revision. A replay of the original request returns the original audit result even after subsequent edits. Audit snapshots include references to the prior photo through the earlier revisions. Historical reads use the same stable record IDs. Active lists hide archived records and hide colours, branches, phones and customer prices when their parent is archived. The direct ID read and explicitly inclusive lists retain those records. Archiving a shared location or unit leaves existing links intact and prevents new assignments to it. Article numbers and customer PANs remain reserved while the corresponding record is archived.

Names used as duplicate keys for locations, articles, units and colours are trimmed, whitespace-collapsed and lowercased in Rust. Location region values are East, West, Others and Not Given. An omitted region defaults to Not Given for a new location and preserves the region during an update. Full profile updates replace optional text fields when omitted. Future transactions should take the business snapshots specified in R02 and R05. Material posting must keep the measurement of existing quantities stable when a material unit changes or is renamed. M03a stores the unit identity and audits its changes.

### Managed photograph lifecycle

- The write contract accepts a static PNG as Base64. Rust decodes and re-encodes pixels, strips supplied metadata, caps incoming and stored PNG bytes at 8 MiB, and caps dimensions at 4096 pixels per side and 8 million total pixels. Reads accept only a photo UUID and return its managed bytes. The catalogue accepts PNG and supported JPEG files. The editor converts JPEG to PNG locally before calling Rust.
- Replacing or removing a photo preserves its earlier blob and references for audit. Upload, record changes and audit roll back together. A snapshot captures the photo bytes and all references in the same SQLite view. There is no companion directory to reconcile during restore.
- The existing SQLite snapshot cap is 4 GiB. Retained image versions contribute to that total. M12 must account for growth when designing backup scheduling, capacity reporting and external-drive copies. If a managed snapshot exceeds the cap, the snapshot operation fails and does not replace any existing backup.

## Snapshot and restoration

- A snapshot uses SQLite's online Backup API against a committed view. Rust verifies the copy, converts it to a stand-alone SQLite file, syncs it and publishes a new file such as `erp-v0005-r7-<uuid>.sqlite3` without overwriting an existing file. The file declares its exact schema and data revision. The same path writes pre-migration and pre-restore recovery copies. [SQLite Online Backup API](https://www.sqlite.org/backup.html)
- `Database::restore_snapshot` accepts a canonical filename in the app's own backup directory. It limits input to 4 GiB and checks the stand-alone SQLite header. It copies the input into private staging, verifies the known schema, application ID, migration ledger, file metadata, `integrity_check`, `foreign_key_check` and foundation state. A recognized old image upgrades in staging.
- The writer remains locked during restore. Before replacement, the active database is snapshotted for recovery, and the verified staging image carries forward the highest issued reference numbers from the active image. This avoids reissuing a previously posted reference after restoring older records. SQLite replaces the destination in one transaction. Errors or interrupted replacement leave the prior active data available. Successful restore recovers the saved records and revision. Newer requests exist only in the pre-restore recovery copy, and a future export workflow must refresh outputs after restore.
- M02 recovery is an internal Rust service and an executable synthetic restore drill. The backup and recovery workspace remains an empty state. Restore UI, external-drive scheduling, settings backup and export integration are M12 work. Schema 3 SQLite snapshots already include managed product photos and their history.

Schema 3 backup verification also checks the master detail rows against their latest typed audit records, validates the before/after history and the normalized duplicate keys, and checks the SHA-256 digest of every managed photograph. The migration-owned carton unit and both carton SKU identities are required. Logical corruption can fail these checks even when SQLite reports a structurally valid file.

Schema 4 verifies the line count and source of each opening, correction and count. Recovery checks each customer opening's collection location against the master audit at the posting revision and checks that a correction preserves its original event and location. It also replays each item's stock history in commit order and checks the recorded baseline of each count against the business-date projection that existed when it was posted. This preserves the distinction between posted and effective adjustments when an earlier opening is later corrected. These checks complement SQLite integrity and foreign-key checks. Upgrading a populated schema 3 writes the verified schema 3 image to the existing backup directory before applying `0004`. Restoring that image upgrades it in staging and preserves issued reference counters.

## M04a opening accounts and inventory

| Table | Invariants |
|---|---|
| `opening_inventory_writes` | One immutable line manifest per opening or count audit revision. An opening batch can contain up to 1,000 customer, supplier and stock lines in one transaction. |
| `opening_accounts` | One original per customer UUID or supplier UUID. A customer opening records the designated collection location at posting. Corrections preserve that location and the stable source. Amounts are integer paisa. Historical customer cost is a nullable total in paisa. The schema distinguishes due and advance, and posting currently accepts approved opening dues. |
| `inventory_movements` | One original opening per registered article-colour or material UUID, with append-only opening replacements and physical counts. A finished movement preserves the article, fixed capacity and matching carton material UUID. A material movement references the exact unit identity. A count records the observed quantities, the prior quantities used to compute the signed adjustment, and a reason. |

The service uses the existing fiscal event references with `OPEN` for opening batches and `COUNT` for count adjustments. An opening correction appends one replacement line to the original event and preserves its reference. The latest revision of that line is effective. An optimistic check on the event revision guards the edit, including edits to a different line in the same batch. Counts have their own source events and check the target's latest stock revision. Dates are validated by the existing Nepal business-date rules. The posting timestamp and UUID reside in the existing write and event records.

Packed finished stock is stored as whole pairs in multiples of the snapshotted carton capacity. Unpacked and damaged pairs are separately supplied counts. Packed cartons equal packed pairs divided by capacity. Net sellable pairs equal packed pairs plus unpacked pairs minus recorded shortages. Damaged pairs remain a separate quantity. Historical finished cost is optional per-pair NPR. Null preserves an unknown estimate and zero represents a known estimate. Material counts use exact millionths. Changing a material's unit identity after a movement is rejected because its quantities were measured in that unit. Unit label edits remain valid.

The stock projection orders effective openings, counts, production and dispatch by business date and immutable source sequence. A later physical count remains the recorded actual quantity when an earlier movement changes. Each history row returns the posted delta and, for effective rows, the reconciled delta against the preceding effective stock. A through-date query includes the entire selected business day. For a fresh count, preview that date's quantity and submit its `stockRevision` with the new physical quantities. First openings use active masters. Counts, corrections and historical reads can use archived masters.

Each opening or count records actual quantities for its registered stock identity. Later production may have different carton usage when replayed against a revised physical observation. Opening dues preserve legacy obligations separately from cash, operational purchases and sales. All original lines, corrections, request fingerprints, source references and counts travel together in a SQLite snapshot.

## M05a production and stock reconciliation

| Table | Invariants |
|---|---|
| `production_writes` | One immutable header per production audit revision. Each department has at most one effective record per Gregorian business date. Corrections retain the original event identity and reference. Voids append a header with zero lines. The header records explicit carton-shortage confirmation. |
| `production_lines` | Exact positive integer pairs in the original line order, with article and colour IDs, fixed carton capacity and mapped material SKU. The lines sum to the header total. Multiple lines for one variant are preserved individually. The service combines their pairs when calculating that variant's physical packing. |
| `production_stock_movements` | Signed deltas for finished and carton stock, keyed by production source revision, target identity and reconciliation revision. A correction can append a new movement for an affected later production source. It records a zero when the prior movement ceases to apply. |

Shoe references use `SHOE` and upper references use `UPPER`. Posting and correction use the M02 event, request fingerprint, optimistic revision and audit transaction. New variants on a production revision require active article and colour records. A correction may retain an archived variant from the preceding revision. Upper production has zero inventory effects. The append-only history preserves the actor's correction reason, original dates, individual lines and effective status.

The stock service orders effective production and M04 observations by business date and immutable event sequence. When shoe production runs, it adds new pairs to that colour's physically unpacked sellable pairs. Integer division by the fixed capacity gives newly formed cartons and the remaining unpacked pairs. Previously packed and damaged quantities stay separate. A physical count sets the actual stock at its position in the timeline. An opening establishes a starting position before operations for its target. Neither observation consumes cartons directly. If an earlier observation changes later carton use, the difference is attached to the production movement and the audit revision that reconciled it.

A carton deduction is an exact integral number of units represented in millionths. Finished stock, historical count differences, cumulative material balances and totals use checked integer arithmetic. A newly created or worsened negative carton balance during production replay requires explicit confirmation. A stock observation that would cause that shortage is rejected with a reconciliation message. A physical count after a confirmed deficit can record an actual nonnegative quantity with a signed adjustment. Low-stock status compares the projected balance with its independent recommended minimum.

Snapshot verification checks the daily uniqueness and source history, exact line totals, eligibility at posting and append-only stock effects against replay. It also verifies each physical count's baseline against the stock movements known when the count posted, including a confirmed material deficit. Schema 4 is backed up before upgrade and is restorable through the existing staging path.

## M06a dispatch and customer obligations

| Table | Invariants |
|---|---|
| `dispatches` | One immutable header linked to its `D` post audit revision. The customer UUID owns the account. An optional delivery branch must belong to that customer. Totals store exact pairs and paisa. The header records required archive and shortage confirmations. |
| `dispatch_lines` | Ordered snapshots of article and colour IDs, fixed carton capacity and material SKU, entered cartons and loose pairs, selling price and estimated cost per pair, price and cost sources, and archive status at posting. The source revision and line position identify each line. |
| `dispatch_stock_movements` | One immutable finished-stock effect per dispatch and colour. The canonical stock service combines repeated lines for a variant and records signed changes to packed and unpacked pairs and any added shortage. Stock history links the change to its dispatch event and reference. |
| `dispatch_obligations` | Exactly one positive face amount per positive-value dispatch, keyed by the source revision and bound to its customer UUID and posted revenue. M07 can allocate to that stable source without modifying the face amount. |

The selling price resolves an explicit override, then the active customer price, then the catalogue. Estimated cost resolves an explicit override, then the colour cost, then the article cost. Zero is a valid price or cost. Checked arithmetic calculates revenue and estimated cost from the converted pairs. Their difference is estimated gross margin and may be negative. A zero-value dispatch records its estimated loss on the dispatch business date under D03 and creates neither a receivable nor a cash event. Positive values are posted on credit. The M06 outstanding projection combined the effective opening due and dispatch face amounts across every branch. Schema 7 deducts cash allocations and waivers from those same obligations. The designated collection location stays on the customer and in the opening history. Schema 5 supports opening dues. Schema 6 returned a reserved opening-advance field. M04 posts opening dues only. Schema 7 retains that field for compatibility and projects available advances from operational cash receipts.

Preview uses the same validation and calculation as posting and rolls back its provisional audit and counter. Posting checks the global preview revision and required warnings inside the immediate transaction. A repeated request returns its committed receipt. Backdating requires confirmation. A date before a later stock movement for any selected colour or a later opening or dispatch obligation for the customer requires historical reconciliation in M08. Choose a date at or after the affected activity for an ordinary posting. Earlier production and count changes are allowed when replay preserves each posted dispatch's deductions and shortage approval. The service rejects changes that would alter those effects. A production movement can clear a shortage, and an audited physical count reconciles it to the counted stock.

Snapshot verification reconciles the dispatch audit source, ordered lines, exact totals, obligations and stock effects. It checks customer and delivery branch eligibility, the archived variant marker, and the financial default sources and values against the master audit state at posting. Explicit overrides stay on their posted line snapshots. Stock replay verifies dispatch deductions alongside earlier and later production and counts. Schema 5 upgrades preserve the old history and take a restorable pre-migration snapshot.

## Typed IPC

`src/native/database.ts` wraps `database_status`, `convert_date`, `get_fiscal_policy`, `set_fiscal_policy` and `create_database_snapshot`. The capability applies only to the local main window. Commands use Serde structs and return safe errors with `code` and `message`. Large counters are strings. `src/native/master.ts` wraps `list_master`, `get_master`, `write_master`, `master_history` and `get_master_photo` under the main window's separate master-data permission. List accepts a known kind, an optional parent filter for child records and an archive flag. Writes accept one tagged create, update or archive operation. Returned money is an exact NPR string, material thresholds are exact six-place strings, and revision strings remain lossless in JavaScript. The release CSP allows bundled assets and the local IPC endpoint. The successful startup health check leaves the M01 shell surface intact.

`src/native/opening-inventory.ts` adds `write_opening_inventory`, `opening_account_history` and `inventory_stock` under the local main window's opening-inventory permission. The write accepts a typed `open`, `correctOpening` or `count` operation. Exact NPR, pair, carton, material and revision values travel as strings. The stock response includes the fixed packing or material unit, quantity, revision, movements and current threshold for materials. SQL, filesystem paths and snapshot restoration are outside the IPC contract.

`src/native/production.ts` wraps `preview_production`, `write_production` and `production_history` under the local main window's production permission.

- Preview takes the proposed `post`, `edit` or `void` change, department and AD business date. It returns exact daily pairs, the data revision, changed stock movements by source, resulting balances and any carton shortages. The preview rolls back its staged write and counter changes.
- Posting takes the draft, preview revision, request UUID and separate flags for backdating and carton shortage confirmation. Edits and voids also take the last event revision and a reason. If data has changed since preview, repeat the review. A retry with the same committed request UUID and input returns its original receipt.
- History accepts a department and optional inclusive AD date range, article, colour and event filters. It returns exact totals for the effective matching lines, all entered lines of each matching day and the source audit. The returned BS business date is derived using the bundled verified conversion. `includeHistory` includes superseded and void revisions. Query an event without article or colour filters to include a line-free void revision.
- `inventory_stock` includes production rows with a null `counted` field, the original posted adjustment, the currently effective adjustment and any revision that restated it. An unaffected physical opening or count retains its previous shape and semantics.
- `finished_stock_balances` accepts the colour UUIDs on the visible catalogue page or article detail tab. It returns exact packed-carton, unpacked, sellable and damaged quantities from the same stock projection as `inventory_stock`. Article detail calls production history with the article UUID and counts only matching lines in that article's production totals.

The posting review shows the submitted article, colour and quantities for both departments. It shows the current lines when voiding a record. Switching calendars while editing a custom period converts the pending dates and preserves the applied filter until the operator uses **Apply dates**.

`src/native/dispatch.ts` wraps `preview_dispatch`, `write_dispatch` and `dispatch_record` under the local main window's dispatch permission. Preview returns AD and BS dates, line snapshots, stock before and after, shortages, and the customer's current and resulting due. Posting accepts the preview revision, request UUID and separate backdate, archive sell-through and stock-shortage confirmations. The detail command reads the original posted line snapshots, source and confirmations by event UUID. The responses containing costs and margins are internal to the ERP.

`dispatch_pricing` quotes the active customer and colour before quantities are entered. Preview and posting use the same Rust pricing function with the transaction-specific overrides. `dispatch_history` accepts inclusive AD date bounds and returns summaries in business-date and immutable event order. The list and record views use persisted financial snapshots. Current master names label their stable customer, branch, article and colour IDs. The detail tab presents estimated costs and margins under **Internal cost and margin**.

`customer_dispatches` returns the shared account and a sales history projection with dates, references, branches, quantities and revenue. The response omits internal estimates. The current outstanding comes from the effective opening and the canonical dispatch obligations. `article_dispatches` aggregates posted pairs by dispatch and colour for the selected article. These reads back the existing customer and inventory tabs. Posting uses the shared workspace data refresh so already-open account, inventory, production and dispatch queries reload from committed state.

## Manual M05 workspace checklist on Linux

Personal acceptance of the integrated workflows is scheduled for M15. The M05 checks below can be reproduced with synthetic records in an isolated profile opened by `bash scripts/launch-m02-isolated.sh`.

1. In Catalogue, create a boxed article with two colours and a loose article with one colour. In Materials → Stock levels, open 11 boxed cartons and 10 loose cartons on an earlier supported business date.
2. In Production → Shoes, post 210 pairs of one boxed colour and 300 loose pairs on the same day. Review the individual lines and the two carton SKU deductions. In Inventory, expect 10 cartons for each produced colour. The boxed article stock tab also shows 10 unpacked pairs. The other boxed colour remains at zero.
3. On the next day post 10 pairs of the same boxed colour. Confirm that it reaches 11 packed cartons and that the boxed supply reaches zero. On a later day preview 20 boxed pairs. Cancel the shortage confirmation once and check that no record or balance changes. Repeat and confirm to record the production and a boxed-carton balance of −1.
4. Post an upper record and verify that only the upper totals change. Switch weeks, months and calendars. Enter a custom range, change calendars and check that the dates convert before pressing **Apply dates**.
5. Correct or void an earlier shoe record with a reason. Review the proposed downstream carton movements and check the refreshed article stock and Materials tabs. Review the earlier revision in **History**. For a void, enable **Show voided records**.
6. Record a physical count with damaged stock and a reason. Check the movement history and confirm production totals stay the same. Reopen the isolated profile and verify the ledger, stock and tab selection.

## Manual M02 checklist on Linux

1. Run `CARGO_BUILD_JOBS=2 bash scripts/check-m02.sh` from the repository root after `npm ci`. It runs the offline calendar and palette checks, formatting, lint, types, unit and integration tests, and frontend and native builds. Use `CARGO_NET_OFFLINE=true` once Cargo dependencies are cached.
2. Run `bash scripts/launch-m02-isolated.sh`. It creates and prints a fresh profile under `/tmp`. Confirm the Overview opens, use the mouse and Ctrl+K to open modules, cycle tabs from the keyboard, switch both Obsidian themes and resize. Close the window, press Enter in the terminal and confirm the same profile restores the theme and tabs.
3. In the printed profile, verify `data/com.goodluckfootwear.erp/database/erp.sqlite3` exists. With the release closed, run `sqlite3 -readonly` on that isolated file with `PRAGMA user_version; PRAGMA integrity_check; PRAGMA foreign_key_check; SELECT revision FROM data_state;`. Expect schema `8`, integrity `ok`, no foreign-key rows and revision `0`.
4. Run `cargo test --manifest-path src-tauri/Cargo.toml --locked ac15_ -- --nocapture` to exercise a live snapshot, old recovery copy upgrade, restores and failed replacement using isolated databases. Run `ac01_`, `ac02_` or `ac03_` in place of `ac15_` for migration, exact values/calendar/references or write-atomicity checks.
5. For native IPC verification, build the debug executable with `cargo build --manifest-path src-tauri/Cargo.toml --locked`. Run `bash scripts/check-m02-native.sh` with Xvfb, AT-SPI and its headers, X11/XTest headers, D-Bus, a C compiler, SQLite CLI, Python, ripgrep, curl and ImageMagick available. The probe uses a temporary profile and loopback port 1420. If your binaries are in another location, set `GLF_M02_XVFB` or `GLF_M02_ATSPI_REGISTRY`. The script verifies release startup, the second-instance error, both Obsidian themes, keyboard focus, mouse and keyboard navigation, resize, reopening, all M02–M05a commands, the generated snapshot and the master-data and opening workspace interactions. It also reopens the production fixture in the release and verifies its stock history and negative carton balance. Close any Vite dev server using port 1420 before running it.

## Manual M03 acceptance on Linux

From the repository root, build the release and open a profile that uses synthetic data. The script prints its profile path and offers to reopen the same profile after the first close.

```bash
npm run tauri -- build --no-bundle
bash scripts/launch-m02-isolated.sh
```

1. **Materials.** Add a custom unit and a material with minimum `1.234567`. Select the unit with keyboard autocomplete and change its label from Measurement units. Confirm the catalogue follows the unit label, search by material or unit, and check both big-carton SKUs. A minimum with seven fractional digits should be rejected.
2. **Catalogue.** Add a boxed article and a loose article. Confirm respective capacities of 20 and 30 pairs, distinct carton SKUs, and fixed packing in the article editor. Try a duplicate article number. Add colours with an inherited cost and a zero or nonzero override. Import a synthetic PNG on an article and a different JPEG on a colour, then check the colour photo, article fallback, and restart. Archive a colour and the article. In the archived catalogue, search for the colour name and open the retained article.
3. **Locations and customers.** Create a customer with a fictional nine-digit PAN beginning with zero. Try a duplicate and an invalid PAN. Create a location inline, reuse it for a branch and try creating it again with different case and spacing. Add another branch and multiple textual phones. Set and then update a customer-specific price. Change the shared location's region in Locations. Confirm the customer and branch views reflect the new region while the customer still has one collection location. Edit the profile and inspect Audit history.
4. **Suppliers.** Add a supplier with a name and type, leaving contact information blank. Edit it to set a phone, contact details and a shared location. Search or filter the list, archive the supplier, and find the retained profile using Archived status.
5. **Workspace.** Switch themes using the button and Ctrl+Shift+L. Use Ctrl+K, Ctrl+Tab and Ctrl+W to navigate. Visit several modules and details, then step backward and forward using the mouse side buttons and Alt+Left/Right. Open a new destination after stepping backward and confirm the old forward branch is gone. Edit a profile, cancel, keep editing and try the native window close. Confirm the open draft prompts before exit. At compact width, confirm keyboard and pointer access to the form and tabs. Reopen the same profile and confirm saved records, detail tabs and theme.
6. **Recovery.** Run `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --test m03_master` for the isolated restore and rollback cases. The managed SQLite snapshots contain the photos. Run the full native probe from the [Linux checklist](#manual-m02-checklist-on-linux) for release, IPC and photo coverage, or pass `--review-only` for the native photo and archive drill.

The older 4 GiB snapshot cap still applies. CAL-01 tracks calendar coverage before production. macOS, Windows and installer bundles require platform verification.

## Manual M04 workspace checklist on Linux

From the repository root, build and launch with an isolated profile.

```bash
npm run tauri -- build --no-bundle
bash scripts/launch-m02-isolated.sh
```

1. Create synthetic customer and supplier profiles. Give the customer two branches and one designated collection location. In **Data & backups**, find the customer by PAN or name and enter NPR 20,000.01 with cost blank. Verify the selected PAN, amount and collection location in the preview. Switch a typed business date between BS and AD and confirm that both represent the same day. Confirm the backdate if prompted.
2. On the customer detail page, confirm the one opening shows **Unknown** cost. Correct it to NPR 0.00 with a reason. Confirm the reference and recorded location persist and the previous version remains visible. Post a supplier payable of NPR 500.25 from the supplier detail page.
3. In **Inventory**, enter 10 boxed cartons, 10 unpacked sellable pairs and 2 damaged pairs for a boxed variant. Expect 200 packed pairs, 210 sellable pairs and 212 physical pairs. Add a loose-mode variant with 2 full cartons and 30 unpacked pairs. Expect 60 packed pairs and 90 sellable pairs for that variant. Confirm the totals in the preview, try a repeated opening for one variant and verify it is rejected.
4. In **Materials → Stock levels**, post `1.234567` of a custom-unit material. Check the displayed unit and minimum. Record its actual count as `0.934567` with a reason and check the signed difference is `-0.300000`. Verify the two carton SKUs independently and confirm that the finished inventory operations leave their quantities unchanged.
5. Record a boxed physical count on a later business date with 10 cartons, 8 unpacked pairs and 2 damaged pairs. Confirm the adjustment is `-2` unpacked pairs and sellable stock is 208 pairs. Correct the earlier opening to 11 unpacked pairs. The later actual count stays at 208 sellable pairs, while its effective change becomes `-3`. Verify the posted `-2`, the reasons, the source references and the superseded opening in history.
6. Leave a preview unposted, try to close the native window and choose **Keep editing**. Check that the preview stays open. Confirm both Obsidian themes, keyboard tab navigation, Alt+Left/Right and mouse side buttons. Close and reopen using the isolated launcher and reopen the stock and account views to verify persistence.
7. Run the recovery drill below to restore a separate synthetic database. It checks the published schema upgrade, the preserved M03 photograph, reconciled opening accounts and counts, audit references, replay, and rejection of structurally valid backups with logically corrupted history.

```bash
CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline --test m04_opening_inventory
CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline ac01_ac15_m04_
```

The complete release and IPC verification uses `scripts/check-m02.sh` and `scripts/check-m02-native.sh` with the Linux prerequisites above. The native runner creates isolated profiles and checks exact balances, adjustments, restart and zero carton usage.

## M07a customer accounting

| Storage | Invariants |
|---|---|
| `customer_receipts` | One immutable event per fiscal `P` reference and customer UUID. Positive cash requires a payment method. A pure waiver uses a settlement event with zero cash. Optional notes and allocation mode are preserved. Audit, event and request records supply the business date, posting time, sequence and revision. |
| `customer_allocations` | Each row identifies one opening due or dispatch obligation, with customer-scoped foreign keys. Cash points to its original receipt. An advance application posts under the new dispatch revision. Each row stores separate cash, waiver and nullable realised margin delta. Database triggers enforce source validity, source and target limits, and immutability. |
| `dispatches.advance_override_paisa` | `NULL` applies available advances automatically. An explicit nonnegative amount applies exactly that amount, including zero to hold all credit. The value `-1` identifies dispatches already present at upgrade. |
| `customer_accounting_start` | The immutable preceding data revision distinguishes legacy dispatches from dispatches whose advance policies are part of posting. |

The Rust projection reads the effective opening due and positive dispatch obligations. Outstanding is face less allocated cash and waivers. Available advance is receipt cash less all allocations funded by that receipt. Actual cash, sales revenue, estimated production cost, estimated gross margin at dispatch and estimated realised gross margin have separate totals. Opening dues contribute to debt and their own realised estimate. A missing opening cost leaves the affected margin null, with separate totals for affected cash and waiver. Zero-total dispatches contribute their known estimated loss once through the dispatch record. Posted amounts and current debt and advance balances use checked `i64` paisa. Read-only lifetime sums use bounded `i128` paisa and retain exact NPR strings across IPC.

FIFO is the default and orders unpaid obligations through the receipt business date by date and immutable event sequence. Manual allocation chooses eligible obligations and allocates the same eligible total as FIFO. Excess cash remains available as credit. Settlement lists cash and waiver against each affected obligation, requires explicit waiver confirmation and allocates the entire settlement cash to eligible debt. Advance application draws from unused receipts by date and sequence. Each realised margin delta uses the difference between rounded cumulative D03 results, including previous allocations and waivers.

Confirmed backdated receipts can clear eligible debt before a later dispatch if they create no advance and the account has no later receipt, waiver or advance application. Dispatch checks later stock, obligations and accounting activity. Customer opening writes after receipt or waiver activity require M08 reconciliation.

The local `src/native/accounting.ts` contract exposes `preview_customer_receipt`, `write_customer_receipt`, `customer_receipt` and `customer_account`. The review returns balances and eligible obligations as of the business date. The write uses the global revision, request UUID and separate backdate and waiver confirmations. Receipt detail reconstructs the original review at the posting revision. Dispatch preview includes the amount and source receipts of an advance application. Dispatch posts stock, obligation, advance allocations, reference and audit in its existing transaction.

Migration 0007 preserves M06 snapshots and request fingerprints and takes a verified schema 6 backup. Restore verifies source and date eligibility, cumulative rounding deltas and reconciliation before replacing active data. Restore preserves newer issued fiscal counters. [Acceptance fixtures](TEST_CASES.md#m07a-customer-accounting-service-and-ipc-checks).

## M07b payment reads

`customer_receipt_options` returns current outstanding and available advance plus the unpaid obligations eligible on the chosen AD business date. It uses the same eligibility predicate as posting. `customer_receipt_history` accepts optional customer and inclusive AD date bounds and lists immutable receipt identities newest first by business date and sequence. The Payments workspace uses the dated review and shared draft safeguards. Its detail tab reads the original posting review. Dispatch review shows available, applied and remaining credit. The dispatch editor accepts the explicit advance amount defined in M07a when the selected customer has available credit.

## M07c settlement review

The Payments workspace uses the same revision-bound receipt preview and posting commands for settlements. It sends cash and waiver separately per obligation. Pure waivers use zero cash and omit the payment method. Before posting, the operator confirms the exact debt amount to waive. The review shows the known waiver margin effect as the rounded margin after the full settlement less the rounded margin after the cash portion alone. Unknown-cost waiver exposure stays in the separate unknown breakdown. The recorded event delta and schema 7 are unchanged.

## M07d customer ledger

`customer_ledger` takes a customer UUID and optional inclusive AD dates. It returns lifetime totals from the canonical account service and a period projection from effective opening balances, immutable dispatches and posted receipts. It reads each stored allocation and realised margin delta on its own posting date. A zero-value dispatch contributes its existing estimated cost loss once. Opening dues add a charge and stay outside dispatch revenue and gross margin.

Rows are ordered by business date and immutable sequence. Running outstanding adds charges and deducts allocated cash and waivers. Running advance adds actual receipt cash and deducts allocations funded by it. Both amounts may be positive after an explicit advance hold. Values before the selected start build the brought-forward balances. The selected period shows cash on receipt dates and margin on allocation dates. Advance application on a dispatch cannot create a second cash receipt.

Dispatch detail adds the current receivable effects and the source receipt links for advances applied at dispatch. The existing price and cost snapshots remain the source for sales and estimated margin. The customer uses one account across branches. Schema remains 7.

## M07e receipt audit and restore

A receipt transaction seals a canonical snapshot of the customer, receipt identity, date, cash, method, notes, allocation mode and ordered allocation effects after posting the receipt and its allocations. The audit snapshot commits with the request, fiscal counter, ledger effects and revision. An advance can still be allocated by a later dispatch under that dispatch's own revision.

Schema 7 upgrades validate the existing accounting history and take a pre-migration backup before recording its audit baseline. Schema 8 restore verifies SQLite integrity, foreign keys, the immutable audit snapshot and allocation replay before replacing the active database. This detects a changed receipt amount or a different manual target even when both histories independently reconcile. The new audit baseline provides no earlier evidence for a change already present in a schema 7 snapshot. [M07e verification](STATUS.md#m07e--independent-accounting-and-release-review).
