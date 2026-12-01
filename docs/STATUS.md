# Persistent project status

Last updated 1 December 2026. **M00 is verified at `92a1bd0`. M01 is verified on CachyOS Linux and approved by the owner, including both Obsidian themes. M02–M15 are not started.**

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

M01 is complete. M02 awaits separate owner authorization. The release launch was verified in KDE Wayland, and the automated interaction and resize checks used isolated X11 with WebKitGTK. The [manual Linux checklist](../README.md#manual-m01-checklist) reproduces the shell walkthrough. macOS, Windows and installer packages are untested.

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
