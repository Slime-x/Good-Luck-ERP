# M00 setup and environment preflight

Inspected and verified on 1 December 2026. The approved setup is complete on CachyOS. See the [verification record](STATUS.md#verification-evidence) for command results and the [decision register](DECISIONS.md#owner-approval-and-corrections--2026-12-01) for owner approval.

## Verified environment

| Area | Installed and verified |
|---|---|
| Desktop and build tools | CachyOS `x86_64`, kernel `7.3.5-2-cachyos`, KDE/Wayland, Git 2.56.1, GCC/G++ 16.2.1, binutils 2.47, Make 4.4.1, `pkg-config` 3.0.11 and `base-devel`. |
| JavaScript | Node.js 24.22.3, npm and npx 12.2.3. An offline npm script ran successfully with Node 24. |
| Rust | Rustup 1.29.3, stable `x86_64-unknown-linux-gnu`, Rust and Cargo 1.100.1, rustfmt 1.11.0 and Clippy 0.1.100. Offline format, lint and compile/test probes passed. |
| Linux native libraries | WebKitGTK and JavaScriptCoreGTK 2.54.3 through their 4.1 interfaces, GTK 3.24.52, GLib 2.90.2, librsvg 2.63.4 and OpenSSL 4.1.0. A C probe compiled, linked, and ran against the installed libraries. |
| SQLite | SQLite 3.54.1. The in-memory check verified integer totals, transaction commit, integrity and foreign-key enforcement. |

Frontend dependencies, Tauri crates and project integration are M01 work. SQLite application integration starts in M02. The native probe exercised installed libraries without launching a Tauri window.

## Initial inventory before installation

The workspace terminal sees CachyOS Linux (rolling, Arch-based), `x86_64`, kernel `7.2.7-1-cachyos`, with KDE and a Wayland socket available. Git and shell inspection work from this checkout. `hostnamectl` could not access the system bus from the managed terminal. A desktop session was detected through environment variables and the socket. No native ERP window exists to exercise.

| Area | Found | Setup needed |
|---|---|---|
| Git and C build tools | Git 2.56.0, `base-devel`, GCC/G++ 16.2.1, Make 4.4.1, GNU linker, `pkg-config` 3.0.7, `curl`, `wget`, `file`, and Python 3.14.8. A temporary C program compiled, linked to SQLite and ran. | Keep the installed tools. |
| Tauri's Linux webview | GTK 3, GLib, OpenSSL, and librsvg are visible via `pkg-config`. WebKitGTK 4.1 is missing in both `pacman -Q` and `pkg-config`. | Add the `webkit2gtk-4.1` system package. It renders the React interface inside the desktop window and supplies build metadata and libraries. Pacman resolves its dependencies. |
| Native desktop extras | The Tauri Arch guide also lists `xdotool`, `appmenu-gtk-module` and `libappindicator-gtk3`. The first two are available but missing. The configured repository lists `libappindicator` as the provider and replacement for `libappindicator-gtk3`. Ayatana's indicator library is installed separately. | Start with the standard Tauri webview and in-app menus. Recheck `xdotool`/`libxdo` if the chosen Tauri features need native edit menus, `appmenu-gtk-module` for global GTK menus, and `libappindicator` for tray support or packaging if needed. The M01 build will verify the chosen feature set. [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/), [Tauri crate features](https://docs.rs/crate/tauri/latest/features), [Arch package](https://archlinux.org/packages/extra/x86_64/libappindicator/). |
| JavaScript tooling | `node`, `npm`, and `npx` are absent from `PATH`, and the usual user-level Node install directories were absent. Cached package metadata lists `nodejs-lts-krypton` 24.22.0 and `npm` 12.2.1. | Add Node 24 LTS and npm. npm supplies `npx`. The cached npm release supports Node 24.15 and later in the 24 series. [Node release status](https://nodejs.org/en/about/previous-releases), [npm 12.2.1 metadata](https://github.com/npm/cli/blob/v12.2.1/package.json). |
| Rust tooling | `rustup`, `rustc`, `cargo`, `rustfmt`, and `cargo-clippy` are absent from `PATH`, and the usual user-level Rust toolchain directories were absent. The configured repository offers `rustup`. | Add `rustup`, then download stable Rust for this account. Its default profile supplies the compiler, standard library, Cargo, formatter and Clippy. [Arch `rustup` package](https://archlinux.org/packages/extra/x86_64/rustup/), [Rustup profiles](https://rust-lang.github.io/rustup/concepts/profiles.html). |
| Project tooling | There are no npm or Cargo manifests. React, React DOM, TypeScript, their relevant type packages, Vite/React plugin, styling and test tools, and Tauri CLI/API/Rust crates will be repository dependencies. | Codex installs these into the project at M01 and records exact resolved versions in lockfiles. Use one local Tauri CLI through npm. No global React, TypeScript, or Tauri CLI setup is required. [Tauri project setup](https://v2.tauri.app/start/create-project/), [TypeScript setup](https://www.typescriptlang.org/download/). |
| SQLite | SQLite CLI, `sqlite3.h`, `pkg-config` metadata, and the linkable system library are already present at SQLite 3.54.0. An in-memory query returned version `3.54.0`, foreign-key setting `1` and sum `225`. | Keep the CLI for diagnostics. At M02 use `rusqlite` with bundled SQLite and its backup feature so the ERP has a reproducible engine. There is no separate SQLite server to configure. [rusqlite features](https://docs.rs/crate/rusqlite/latest/features). |

The local package index resolved all four proposed setup packages and their dependencies in print-only mode. Versions from that index are observations and can change when refreshed. The planned baseline uses npm and Cargo. CMake, pnpm, Corepack, a separate global `cargo-tauri`, and AppImage packaging tools are outside the initial launch prerequisites. FUSE 2 is already present. Recheck package-specific tooling at M14 when choosing and testing release formats. macOS and Windows were untested. When their builds are in scope, check the macOS Xcode Command Line Tools and the Windows MSVC C++ build tools plus WebView2 on the respective machines. The later mobile deliverable is a browser viewer. [Tauri prerequisites by OS](https://v2.tauri.app/start/prerequisites/).

## After approval

The owner approved the exact Pacman command below. The Codex terminal reached the `sudo` password prompt, so the owner completed installation and Rust configuration in Konsole. The commands here document how to reproduce the setup on a fresh CachyOS system after approval. Use Konsole for the administrator step and enter your password there. The terminal typically shows no characters while you type it.

1. **System packages.** `sudo` runs Pacman with administrator privileges. `-Syu` refreshes the package list and performs a **full CachyOS system update** as it installs the named development packages. `--needed` skips packages that are already current. Review Pacman's proposed changes before answering its confirmation prompt. If the system update includes the kernel, follow CachyOS guidance to reboot and reopen your terminal before the checks. [CachyOS update guidance](https://wiki.cachyos.org/configuration/post_install_setup/).

   ```bash
   sudo pacman -Syu --needed webkit2gtk-4.1 nodejs-lts-krypton npm rustup
   ```

2. **Rust for your account.** After the system command succeeds, use the regular terminal as your own user. This downloads the stable Rust compiler and Cargo and selects them for your account. The default Rustup profile includes the formatter and linter. [Rust stable releases](https://blog.rust-lang.org/releases/), [Rustup profiles](https://rust-lang.github.io/rustup/concepts/profiles.html).

   ```bash
   rustup default stable
   ```

3. **Verify setup.** Run the following, or ask Codex to verify from the same workspace terminal. Expect Node `v24.x`, a reported npm version, a stable Rust compiler with Cargo, formatter and Clippy versions, and three library versions in the order shown. If a command fails, share the failing command and its error text so Codex can diagnose it.

   ```bash
   node --version
   npm --version
   npx --version
   rustup --version
   rustup show active-toolchain
   rustc --version
   cargo --version
   cargo fmt --version
   cargo clippy --version
   pkg-config --modversion webkit2gtk-4.1 gtk+-3.0 sqlite3
   ```

If `rustup --version` aborts with `bad error on write fd: Operation not permitted` in the managed terminal, repeat the read-only check in Konsole. M00 observed that error in the restricted terminal, then successfully verified Rustup and its default toolchain outside the sandbox. The Rust build checks passed in the managed terminal.

The project [command matrix](ARCHITECTURE.md#development-and-verification-commands) applies from M01 onward after separate owner authorization.
