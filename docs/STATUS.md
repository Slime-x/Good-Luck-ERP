# Persistent project status

Last updated 1 December 2026. **M00 completed and verified on CachyOS Linux. M01–M15 are not started.** The checkpoint contains documentation. Application code, migrations, export schema and application tests start in their planned milestones.

## Current checkpoint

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

M01 starts after separate owner authorization. Use its [roadmap scope](ROADMAP.md) and [development command matrix](ARCHITECTURE.md#development-and-verification-commands). Confirm the proposed stock-handling details, exceptional return rules and supplier advance allocation policy in their dependent milestones.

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
