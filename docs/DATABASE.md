# M02 database foundation

[Architecture](ARCHITECTURE.md) · [Owner decisions](DECISIONS.md#m02-foundation-choices--2026-12-01) · [Verification](STATUS.md#m02--database-foundation)

## Managed storage

The desktop resolves Tauri's `app_local_data_dir()` and opens its `database/erp.sqlite3` file. On Linux this is `${XDG_DATA_HOME:-$HOME/.local/share}/com.goodluckfootwear.erp/database/erp.sqlite3`. The database directory contains the active file, SQLite-managed WAL and shared-memory sidecars, an OS-locked `instance.lock` and the `backups/` directory. A second ERP instance with the same path receives an actionable startup error. A failed database open stops the shell from starting. Desktop preferences continue to use the WebView's existing storage.

Rust configures each connection with foreign keys, recursive triggers, a five-second busy timeout, full synchronous mode and trusted-schema disabled. The live connection uses WAL mode. A mutex serializes writes and maintenance within the app. The snapshot reader uses its own read-only connection and a pinned read transaction. Operating-system locks and SQLite recovery release the database after a process exits.

## Schema and migration history

| Migration | Effect |
|---|---|
| `0001_foundation.sql` | Creates the migration ledger, revision singleton, committed request records, initial fiscal policy, reference counters, posted event identities and audit. Uses strict typing, check constraints, foreign keys and unique IDs and references. |
| `0002_immutable_history.sql` | Adds date and event-history indexes. Database triggers enforce append-only requests, posted identities, audit and fiscal policy versions. Reference counters can only advance. |

The SQLite application ID is `0x474C4645` and the current `PRAGMA user_version` is **2**. Startup compares known schema objects and migration entries with the built-in migrations. An unrelated, altered or newer schema is rejected. A recognized old schema passes integrity, foreign-key and foundation consistency checks, then gets a verified pre-migration backup. All pending migrations run in a single immediate transaction. DDL, data changes and version markers roll back together on error. A clean database applies migrations 1 and 2 atomically and starts at revision `0`. Extend the schema by appending migrations. Keep released migration files available and immutable.

## Dates, fiscal policies and exact values

- Store the validated Gregorian business date as `YYYY-MM-DD` and the actual posting time as RFC 3339 UTC. Compare future business dates with today's date at Nepal's UTC+05:45 offset. Backdated writes require an explicit confirmation flag. Future business modules validate and reconcile affected effects inside their write transaction.
- Conversion accepts **2063-01-01 through 2083-12-30 BS** and **2006-04-14 through 2027-04-13 AD**, inclusive. Unsupported dates return `dateOutOfRange` with both ranges and an update instruction for later dates. Invalid days inside the range receive a separate field error. [Calendar evidence and update procedure](#calendar-evidence-and-updates)
- Fiscal policy version 1 starts on Shrawan 1 (BS month 4, day 1). A new custom recurring BS month and day must exist in every supported year. Saved versions remain readable and restorable after a calendar extension. If a saved boundary is absent in the fiscal year being posted, reference issuance stops with `fiscalBoundaryUnavailable` and asks for a valid policy. The active policy applies when issuing a new reference, including for confirmed backdates. Posted identities preserve their policy, full BS fiscal start year and reference. Numbering is separate per type prefix and displayed suffix. If a new policy reuses a suffix, counting continues in that namespace. A four-digit minimum allows numbers above `9999` to keep their full value.
- Money uses signed `i64` paisa, shoe movement quantities use signed `i64` whole pairs, and material movement quantities use signed `i64` millionths of the unit. Call the nonnegative validators for amounts or counts governed by that constraint. Decimal input is parsed exactly and rejects excess precision, exponents, separators and overflow. Multiplication and proportional arithmetic use checked operations or bounded `i128` intermediates. Rounding to paisa is nearest with ties away from zero.
- The D03 primitive computes total estimated realised margin from cumulative cash and waiver. Later payment workflows use the change between rounded cumulative totals to avoid split-payment drift. Missing cost returns unknown. On a zero-total obligation with known cost, the estimate is the negative cost. Large integers, revision IDs and exact decimals travel as strings wherever JavaScript precision would be insufficient.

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
| `audit_log` | One immutable row per write, with action, effective business date, event and reason, or the new fiscal policy version. |
| `schema_migrations` | Installed ordered migration versions, names and UTC application timestamps. |

`Database::write_event` begins an immediate transaction and checks request replay before applying business rules. It returns the same receipt for an identical committed request and rejects a conflicting reuse of the UUID. Callers use deterministic typed serialization for request fingerprints. Under the transaction, Rust validates posting rules, writes the event and audit, and runs the feature's effect callback. Committing advances the revision alongside the effects. A rejected callback rolls everything back, including counters. Corrections check the expected event revision to prevent overwriting a newer change. Edit and void append audit rows to the same identity. A reversal issues a new reference and links it to the target. Feature queries order effective dates from audit by date and immutable sequence. The foundation records identity and history. Business effect tables and correction replay belong to the feature milestones.

## Snapshot and restoration

- A snapshot uses SQLite's online Backup API against a committed view. Rust verifies the copy, converts it to a stand-alone SQLite file, syncs it and publishes a new file such as `erp-v0002-r7-<uuid>.sqlite3` without overwriting an existing file. The file declares its exact schema and data revision. The same path writes pre-migration and pre-restore recovery copies. [SQLite Online Backup API](https://www.sqlite.org/backup.html)
- `Database::restore_snapshot` accepts a canonical filename in the app's own backup directory. It limits input to 4 GiB and checks the stand-alone SQLite header. It copies the input into private staging, verifies the known schema, application ID, migration ledger, file metadata, `integrity_check`, `foreign_key_check` and foundation state. A recognized old image upgrades in staging.
- The writer remains locked during restore. Before replacement, the active database is snapshotted for recovery, and the verified staging image carries forward the highest issued reference numbers from the active image. This avoids reissuing a previously posted reference after restoring older records. SQLite replaces the destination in one transaction. Errors or interrupted replacement leave the prior active data available. Successful restore recovers the saved records and revision. Newer requests exist only in the pre-restore recovery copy, and a future export workflow must refresh outputs after restore.
- M02 recovery is an internal Rust service and an executable synthetic restore drill. The backup and recovery workspace remains an empty state. Restore UI, external-drive scheduling, managed photos/settings and export integration are M12 work.

## Typed IPC

`src/native/database.ts` wraps `database_status`, `convert_date`, `get_fiscal_policy`, `set_fiscal_policy` and `create_database_snapshot`. The capability applies only to the local main window. Commands use Serde structs and return safe errors with `code` and `message`. Large counters are strings. No renderer command accepts SQL, file paths, posting requests or restore requests. The release CSP allows bundled assets and the local IPC endpoint. The successful startup health check leaves the M01 shell surface intact.

## Manual M02 checklist on Linux

1. Run `CARGO_BUILD_JOBS=2 bash scripts/check-m02.sh` from the repository root after `npm ci`. It runs the offline calendar and palette checks, formatting, lint, types, unit and integration tests, and frontend and native builds. Use `CARGO_NET_OFFLINE=true` once Cargo dependencies are cached.
2. Run `bash scripts/launch-m02-isolated.sh`. It creates and prints a fresh profile under `/tmp`. Confirm the Overview opens, use the mouse and Ctrl+K to open modules, cycle tabs from the keyboard, switch both Obsidian themes and resize. Close the window, press Enter in the terminal and confirm the same profile restores the theme and tabs.
3. In the printed profile, verify `data/com.goodluckfootwear.erp/database/erp.sqlite3` exists. With the release closed, run `sqlite3 -readonly` on that isolated file with `PRAGMA user_version; PRAGMA integrity_check; PRAGMA foreign_key_check; SELECT revision FROM data_state;`. Expect schema `2`, integrity `ok`, no foreign-key rows and revision `0`.
4. Run `cargo test --manifest-path src-tauri/Cargo.toml --locked ac15_ -- --nocapture` to exercise a live snapshot, old recovery copy upgrade, restores and failed replacement using isolated databases. Run `ac01_`, `ac02_` or `ac03_` in place of `ac15_` for migration, exact values/calendar/references or write-atomicity checks.
5. For native IPC verification, build the debug executable with `cargo build --manifest-path src-tauri/Cargo.toml --locked`. Run `bash scripts/check-m02-native.sh` with Xvfb, AT-SPI and its headers, X11/XTest headers, D-Bus, a C compiler, SQLite CLI, Python, ripgrep and curl available. The probe uses a temporary profile and loopback port 1420. If your binaries are in another location, set `GLF_M02_XVFB` or `GLF_M02_ATSPI_REGISTRY`. The script verifies release startup, the second-instance error, both Obsidian themes, keyboard focus, mouse and keyboard navigation, resize, reopening, every enabled IPC command and the generated snapshot. Close any Vite dev server using port 1420 before running it.
