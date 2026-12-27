# M14d hardening and release preparation

Verified as a local development checkpoint on CachyOS Linux x86-64. The candidate uses schema 22, workbook format 3 and `com.goodluckfootwear.erp`. All fixtures are synthetic and outputs remain local. [Scope and checkpoint status](STATUS.md#m14d--security-performance-and-local-release-packages)

## Security results

| Finding | Treatment and evidence |
| --- | --- |
| RustSec 0650, 0649 and 0659 | The refreshed RustSec scan reproduced all three against the published `serde_json` 1.0.154 lock. Cargo resolved the compatible 1.0.157 patch for the application and Tauri. The candidate scan reported zero vulnerabilities. [0650](https://rustsec.org/advisories/RUSTSEC-2026-0650.html) · [0649](https://rustsec.org/advisories/RUSTSEC-2026-0649.html) · [0659](https://rustsec.org/advisories/RUSTSEC-2026-0659.html) |
| RustSec 0543 | The app removed its direct `chrono` 0.4.45 usage in favor of `time` 0.3.55, already used by the locked dependency graph. The lockfile still records `chrono` as an optional dependency of `serde_with`. `cargo tree --locked --offline --target all -i chrono` found no active dependents. The unfiltered audit still emits the maintenance warning. Check the feature graph if future work activates it. [Chrono advisory](https://rustsec.org/advisories/RUSTSEC-2026-0543.html) |
| Desktop and viewer npm graph | `npm audit --json` and `npm audit --omit=dev --json` queried the shared npm lock and reported zero advisories. The production viewer artifact inventory is checked separately. |
| Recovery inputs | Unix opens for snapshot and metadata files use no-follow and nonblocking flags, then validate the opened descriptor. Inventory hashing is bounded and verifies byte count. A regression checks rejected linked recovery settings and special files. Cross-platform paths still use filesystem and descriptor checks. |
| IPC and SQL | The sole local `main` capability allows typed domain operations plus narrow event and window permissions. Desktop CSP restricts origin, navigation and new windows. Historical writes still use the existing single database write boundary. Fixed SQL and parameters carry user data. Generated import SQL uses known tables and fields. |
| Exports, imports and logs | Recovery checks exact filenames, formats, hashes, bounds, foreign keys and logical history before activation. XLSX checks part names, resource budgets, XML and typed records. The SQLite viewer validates its header, schema catalog, integrity and references before projecting read-only data. Managed output uses temporary files and atomic publication. Abrupt termination can leave local staging debris. Shared errors avoid dumping input records. |

### Reproduce security scans

Use Cargo Audit 0.22.2 with RustSec advisory database revision `bc59f0e1a3b483937cc168f612e1fee83e0216ec` to repeat this snapshot, or record a fresh advisory revision for a new review. The Linux GNU archive SHA-256 is `ab28a1bdb54db4d5d8ad5981cf1f959410370b3d28250dbd35f6a44248620e39` from the upstream release asset metadata. [Scanner release](https://github.com/rustsec/rustsec/releases/tag/cargo-audit/v0.22.2)

```sh
cargo-audit audit --no-fetch --stale --db /path/to/advisory-db --file src-tauri/Cargo.lock --json
cargo tree --manifest-path src-tauri/Cargo.toml --locked --offline --target all -i chrono
npm audit --json
npm audit --omit=dev --json
python3 scripts/check-m14d-artifacts.py viewer/dist src-tauri/target/m14d-verification/packages/*.pkg.tar.zst
```

## Synthetic workload

Measurements use the local Ryzen 3 3200G, four logical CPUs, 7.2 GiB addressable RAM, CachyOS kernel `7.3.7-2-cachyos`, WebKitGTK 2.54.4 and GTK 3.24.52. This is a desktop under ordinary concurrent load. Process memory figures are sampled proportional set size for the application and its child processes. The standard fixture creates 240 customers, 4,800 dispatches, 960 receipts, 576 purchases and 60 upper-production days. The historical correction increased one sale by NPR 1.00, preserved its reference and cash receipts and yielded a corrected total due of NPR 19,201.00. The large workbook and transfer match 38,167 raw and audit rows across 72 sheets.

| Operation | Measured result |
| --- | --- |
| Seed the workload | 125.86 s through revision 6735 |
| Rust sales and customer activity | Sales 42.25 ms median. Activity 225.91 ms median, 238.84 ms max and 3,071,351-byte report payload. Seven reads. |
| Historical correction, optimized Rust build | Preview 127.05 ms, reviewed commit 217.50 ms. |
| Full SQLite transfer and recovery creation before statement caching | 149.09 s for the transfer and 161.09 s for the recovery bundle. Both ran the complete verification. |
| SQLite transfer after statement caching | 124.81 s on an isolated copy of revision 6736, compared with 149.09 s in the first run. The two runs shared the host with different background activity. |
| Recovery bundle verification | 141.67 s to stage and verify the large bundle. The opt-in workload passed in 584.22 s overall, excluding compilation. |
| Automatic Excel publication | 1.23 s from starting the export worker through ready status at revision 6736. |
| Native large customer ledger | 1,366.0 ms IPC read, 17.0 ms to format and sort, 651.0 ms to lay out 5,760 rows and render the first preview page. |
| Native report encoding | 620.0 ms for the 300-row PDF, 5,024.0 ms for the full 262-page PDF and 690.0 ms for three PNG pages. The observed GUI timer gap peaked at 202.0 ms during the full PDF. The document fixture process tree sampled 556.4 MiB peak PSS. |
| Current correction viewer pair | Chromium opened XLSX in 2.71 s at 466.8 MiB sampled PSS and SQLite in 0.80 s at 483.9 MiB. The browser network sample had nine local asset GET requests. Ten application assets were cached. No IndexedDB database or session storage was created. |
| Large correction viewer pair | Chromium opened the 1,972,245-byte workbook in 4.31 s at 627.7 MiB sampled PSS, and the 9,715,712-byte SQLite image in 1.43 s at 689.0 MiB. |
| Small mixed correction fixture | The return-dependent dispatch preview and commit took 45 ms and 50 ms in the native WebView. Supplier, consumption and refund previews and writes also passed. |
| Installed desktop startup | Fresh profile to Overview in 579 ms at 269.1 MiB sampled PSS. Restart in 653 ms at 267.6 MiB. Startup with migration of the populated schema 12 fixture to schema 22 took 927 ms. Measurements use Xvfb and the host runtime with warm OS caches. |

Historical IPC now runs the blocking work outside Tauri's async worker. Snapshot checks reuse prepared statements for repeated stock reads instead of recompiling the same SQL at each historical revision. They keep every original reconciliation and verification pass. A large transfer or recovery job can take several minutes. Wait for the ready state before copying the artifact or closing the app.

```sh
GLF_M14D_PERF=1 CARGO_BUILD_JOBS=2 cargo test --release --manifest-path src-tauri/Cargo.toml --locked --offline --test m11_reporting_perf -- --ignored --nocapture
GLF_M14D_RECHECK_PROFILE=/path/to/synthetic-copy CARGO_BUILD_JOBS=2 \
  cargo test --release --manifest-path src-tauri/Cargo.toml --locked --offline --test m11_reporting_perf -- --ignored --nocapture
bash scripts/check-m02-native.sh --m14d-documents /path/to/erp-v0022-r6736-transfer.sqlite3
python3 viewer/tests/m14c-browser.py /path/to/workload/database --workload
```

## Automated and native verification

The standard Rust run passed 172 tests and skipped the one opt-in workload, which passed in its separate release-mode run. Desktop Vitest passed 65 tests in 28 files. Viewer Vitest ran all eight tests with both fixture generations, with zero skips. Formatter, ESLint, TypeScript, Clippy with warnings denied, calendar mapping and contrast checks, viewer contract generation and both production builds passed. The desktop Vite build emitted its chunk-size warning. The native correction fixture independently matched 575 rows across the workbook, SQLite transfer, recovery image and active database at revision 111. Chromium reopened from the asset cache with its network disabled and imported both current formats offline.

```sh
VITEST_MAX_WORKERS=2 npm test -- --testTimeout=20000
npm run format:check
npm run lint
npm run viewer:lint
npm run typecheck
CARGO_BUILD_JOBS=2 cargo test --manifest-path src-tauri/Cargo.toml --locked --offline
CARGO_BUILD_JOBS=2 cargo clippy --manifest-path src-tauri/Cargo.toml --locked --offline --all-targets -- -D warnings
GLF_VERIFY_FIXTURES=1 GLF_M13_FIXTURE="$PWD/src-tauri/target/m14c-verification/legacy" \
  GLF_M14C_FIXTURE="$PWD/src-tauri/target/m14d-verification/corrections" npm run viewer:test
python3 scripts/check-bs-calendar.py
python3 scripts/check-obsidian.py
python3 viewer/generate-contract.py --check
python3 scripts/check-doc-links.py
git diff --check
```

## Platform preparation and reproducing local artifacts

Use the repository's pinned Node, npm and Rust toolchains, `npm ci --ignore-scripts`, the checked-in lockfiles, and the Linux dependencies in [M00 setup](M00_SETUP.md). Only the local native build and static viewer enter the artifacts. The Pacman wrapper places the executable, existing project icon and desktop entry under `/usr`. It has no user data or uninstall scripts. The development package version is `0.1.0-2`, with `0.1.0-1` reserved for the rebuilt published M13 source at `91c8e36`. Keep the prior test package on isolated profiles because it carries the published dependency versions.

```sh
bash scripts/build-m14d-linux.sh
CARGO_BUILD_JOBS=2 cargo build --manifest-path src-tauri/Cargo.toml --locked --offline
bash scripts/package-m14d-pacman.sh src-tauri/target/release/good-luck-footwear-erp 2 src-tauri/target/m14d-verification/packages
npm run viewer:build
```

To run the package drill, use the old package built from `91c8e36`, the candidate `0.1.0-2` package and the synthetic M13 transfer from [M14c verification](M14C_VERIFICATION.md#reproduce-the-automated-and-native-checks). The root, Pacman database, logs, profile and input copy are all isolated. This profile uses local unsigned packages, and the disposable package database bypasses dependency resolution to use the installed CachyOS runtime libraries. The host package policy is separate.

```sh
GLF_M02_WINDOW_ATTEMPTS=120 LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe \
  bash scripts/check-m02-native.sh --m14d-install /path/to/m13.pkg.tar.zst /path/to/m14d.pkg.tar.zst /path/to/erp-v0012-r101-transfer.sqlite3
tar --sort=name --mtime=@1798156800 --owner=0 --group=0 --numeric-owner --format=ustar -C viewer/dist -cf - . | gzip -n > good-luck-footwear-viewer-m14d.tar.gz
```

The release build remaps checkout and Cargo registry paths to neutral locations. The package step uses `makepkg`, a fixed staging path, a fixed `SOURCE_DATE_EPOCH` and explicit zstd options. `makepkg` 7.1.0, fakeroot 1.37.2 and zstd 1.5.7 built the local packages. Repeating packaging with the same ELF input and distribution toolchain tests archive reproducibility. A separate native compiler rebuild can have toolchain differences. The package upgrade drill uses a disposable Pacman root and validates runtime linkage against the CachyOS host. The Tauri Pacman bundler failed while copying a GStreamer plugin on this build host. The local package recipe packages the locked Tauri ELF and uses the host runtime libraries. AppImage, Debian, RPM, DMG and NSIS installers have no verification evidence in this stage.

The Apple Silicon preparation uses `src-tauri/tauri.macos.conf.json`, the project icon in ICNS format, macOS 13 or later as a candidate minimum and the `aarch64-apple-darwin` target. Verify on a suitable macOS host with Xcode tools. Use `npm run tauri -- build --target aarch64-apple-darwin --bundles dmg --no-sign -- --locked` for a local unsigned candidate. Signing, notarization, first launch and upgrade are acceptance steps on that host. The Windows preparation uses `src-tauri/tauri.windows.conf.json`, current-user NSIS and the bundled offline WebView2 installer. Use `npm run tauri -- build --target x86_64-pc-windows-msvc --bundles nsis --no-sign -- --locked` in a Windows environment with Visual C++ tools. Verify the offline installation, update and data persistence there. [Tauri macOS DMGs](https://v2.tauri.app/distribute/dmg/) · [Tauri Windows installers](https://v2.tauri.app/distribute/windows-installer/)

For hosting, expand the verified viewer artifact on an HTTPS static host after separate approval. Use the supplied `_headers` as the policy on all routes and preserve `sw.js` and application asset paths. Check `application/wasm`, service worker scope and `Cache-Control` on the deployed host. Business workbook, SQLite, archive and report files stay on trusted devices. [Static hosting steps](VIEWER_GUIDE.md#static-hosting-for-a-separately-approved-release)

The static archive reproduced byte for byte after another viewer production build. The release inventory check scans Git filenames and common credential markers, checks the local Tauri capability and CSP, and allowlists the static and native package payloads. Backup hashes verify the files against their manifest. Keep the recovery folder on owner-controlled storage. Package checksums protect the local distribution copies against corruption. Platform signing remains a separate release step.

### Local artifact inventory and installation outcome

The final remapped package was installed twice in the isolated Pacman root. The update from the rebuilt M13 package migrated a populated schema-12 fixture with revision 101. The saved fiscal policies, photograph bytes, posted identities, dispatch history and receipt allocations matched the original image. The UI theme persisted. The installed app produced a manual recovery bundle and restored it through the confirmation dialog. Removing the package left the database and backup manifest byte-identical. A clean install created schema 22 at revision 0 and launched twice. A separate native release run verified historical corrections and restoration at revision 111.

The local deliverables and `SHA256SUMS` are in `src-tauri/target/m14d-verification/packages/`. The upgrade-only M13 package and its checksum are in `src-tauri/target/m14d-verification/baseline/`. Logs and the freshly regenerated `corrections` and large `workload` pairs are in the same verification directory.

| Artifact | SHA-256 |
| --- | --- |
| `good-luck-footwear-erp-0.1.0-2-x86_64.pkg.tar.zst` | `c75697ecdb3651dba18df859973fb86d3c121e90cec2d0e6f4dd4c031c2a63af` |
| `good-luck-footwear-viewer-m14d.tar.gz` | `931dc362097c1772e2777214986b202734ef4ccfa72214063f3a5a4e4bc25453` |

## Owner use and release gates

Use the [owner guide](OWNER_GUIDE.md) for local data, packaging, posting and recovery. CAL-01 and CORR-01 remain open. Local artifacts use development provenance and the previously approved business deferrals carry forward.
