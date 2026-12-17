# Good Luck Footwear ERP

Local desktop workspace for Good Luck Footwear. M01 provides the sidebar, tabs, module search and Obsidian light and dark themes. M02 adds the local SQLite and recovery foundation. M03 provides the catalogue, materials, locations, customers and suppliers. M04 adds opening accounts, opening inventory and audited physical counts. M05 adds shoe and upper production, carton reconciliation and article stock tabs.

The M08 development checkpoint covers the verified returns, refunds and supported correction workflows. Final production release and real-data migration are blocked by the open [CORR-01 historical correction register](docs/CORR-01.md).

## Launch on Linux

From the repository root with the [Linux prerequisites](docs/M00_SETUP.md) installed, run `npm ci` once to install the locked frontend dependencies. The next two commands build and open the app with its assets bundled locally.

```bash
npm run tauri -- build --no-bundle
./src-tauri/target/release/good-luck-footwear-erp
```

For live frontend editing, run `npm run tauri -- dev`. Tauri CLI 2.13.0 may try to fetch a media plugin when running this development command on Linux. For a dependency-cached development launch that skips the CLI download step, run `npm run dev` and, in a second terminal, `cargo run --manifest-path src-tauri/Cargo.toml --locked`.

## Manual M01 checklist

1. Open Catalogue, Inventory and Production from the sidebar. Confirm each page matches its selected tab. Open Inventory twice and confirm it shares one tab.
2. Click a tab to switch and its close button to close. With a tab focused, test the arrow keys and Delete. Cycle with Ctrl+Tab and Ctrl+Shift+Tab, then close the active tab with Ctrl+W. Overview stays open.
3. Press Ctrl+K, type a module name or a term such as `backups`, and press Enter. Open the picker again and press Esc to dismiss it. Use Tab to check that keyboard focus is visible.
4. Switch themes from the top bar and with Ctrl+Shift+L. Close and reopen the same executable and confirm it restores the theme and open tabs.
5. Resize the window down and back up. Confirm the module picker remains reachable when the sidebar hides, the page scrolls vertically, and the selected tab remains reachable as more tabs open.

See the [verification commands](docs/ARCHITECTURE.md#development-and-verification-commands) and [Linux results](docs/STATUS.md).

See the [M02 database guide and manual verification checklist](docs/DATABASE.md#manual-m02-checklist-on-linux). The checklist launches an isolated Linux profile.

See the [M03 manual acceptance checklist](docs/DATABASE.md#manual-m03-acceptance-on-linux) for master data, photographs and recovery.

Use the [M04 manual acceptance checklist](docs/DATABASE.md#manual-m04-workspace-checklist-on-linux) to review opening accounts, stock and corrections in an isolated Linux profile.

The [M05 production and inventory checklist](docs/DATABASE.md#manual-m05-workspace-checklist-on-linux) covers both departments, packing, corrections and carton shortages. [M05 technical evidence](docs/STATUS.md#m05e--comprehensive-review).
