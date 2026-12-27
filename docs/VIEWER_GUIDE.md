# Good Luck Footwear ERP Viewer

The viewer is for internal owner use. It opens a point-in-time export on the device where you select it. Keep using the desktop ERP to post, correct, or back up business records.

## Open, replace or clear an export

1. In the desktop ERP, open **Data & backups**. For Excel, select **Export now**, wait for the export to report ready, and locate the workbook in the configured export folder. For SQLite, select **Create SQLite transfer snapshot** and use the standalone file in the backup location shown by the ERP. Use original Excel workbook format 2 or 3, or a standalone SQLite transfer snapshot using schema 12 or 22, up to 48 MiB. For an unsupported file version, create a fresh export from a supported desktop version. [Format and resource limits](DATABASE.md#m13a-viewer-input-compatibility)
2. Transfer a copy using a trusted local method, such as a directly connected drive or a nearby device-to-device transfer. On an iPhone, save a local copy in Files under **On My iPhone** so the file picker can open it without a cloud download. On another computer, put the file in a folder you can access from the browser. Verify the destination before transferring.
3. Open the viewer and select **Open Excel file** or **Open SQLite snapshot**. Select the saved file. Under **Data**, check the revision and the export date where available. SQLite snapshots carry the revision and recorded posting times. Their export timestamp and restore generation appear as unavailable. For M14 files, use **Reports → Correction history** to compare recorded values with corrected values. Open a dispatch from **Sales and dispatches** to compare line versions under the same reference.
4. To use more recent records, create a fresh export on the desktop, transfer it, and select **Replace file**. If validation fails, the previous export stays loaded. Check **Data** after a successful replacement.
5. Select **Data** and then **Clear data** to remove the loaded records from the viewer. Closing or reloading the viewer also discards them. Use your device's file manager to remove any transferred copies you no longer require.
6. To prepare for offline use, open the viewer online and wait for **Offline reopening is ready on this browser**. Keep the original export accessible locally. Reopen the viewer and select that file while offline. The cache holds the app, worker, font, icons and SQLite WASM. Browser cache eviction or site-data clearing can require opening the app online again. When **An app update is ready** appears, close all viewer tabs and reopen it when ready to reselect your file. [Service worker lifecycle](https://developer.mozilla.org/en-US/docs/Web/API/Service_Worker_API/Using_Service_Workers)
7. The exported files are unencrypted and contain confidential business records, including PAN, transaction details, costs and notes. Limit copies to trusted devices and transfer channels. Avoid public links, shared folders and sending exports to people who only need a customer-facing statement.

On iPhone Safari, you can use the Share menu and **Add to Home Screen**, then enable **Open as Web App** if offered. Open it while connected to allow that app context to prepare its offline cache, then test reopening it with a synthetic file before relying on it. Desktop browser emulation and Chromium offline testing are complete for M13d. Physical iPhone acceptance remains at M15. [Apple Safari guide](https://support.apple.com/en-lamr/guide/iphone/iphea86e5236/ios)

## Run locally

From the repository root, `npm run viewer:dev` runs the development UI. To test the same offline assets and security headers as the static build, use the production preview.

```sh
npm run viewer:build
npm run viewer:preview -- --host 127.0.0.1 --port 4174 --strictPort
```

Open the localhost URL printed by Vite. The production service worker requires HTTPS or a local secure context such as localhost. Opening the HTML directly from disk does not provide offline installation. [Service worker requirements](https://developer.mozilla.org/en-US/docs/Web/API/Service_Worker_API/Using_Service_Workers)

## Static hosting for a separately approved release

`npm run viewer:build` creates the deployable directory at `viewer/dist/`. Serve that directory as one static release over HTTPS. Cloudflare Pages static hosting supports the generated `_headers` file. On an equivalent host, apply those headers to both the document and application assets, including JavaScript workers and the WASM response. Serve WASM as `application/wasm`. Keep `sw.js` at the root of the site's intended path and keep `Cache-Control: no-cache` on it so the browser checks for updates. Publish the app assets together and use a dedicated origin or directory with a trailing slash. [Cloudflare Pages static headers](https://developers.cloudflare.com/pages/configuration/headers/)

The content security policy allows same-origin application scripts, worker files, fonts and WASM compilation. It allows locally embedded PNG photos through object URLs and restricts remote script, frame, form and object loading. Only the application's build output belongs on the static host. Keep exports, SQLite files, backups, profiles, and reports on the user's devices. [WebAssembly CSP directive](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Content-Security-Policy/script-src#unsafe_webassembly_execution)
