# Good Luck Footwear ERP owner guide

## Install or update on CachyOS

Use the x86-64 Pacman package and its published checksum after approving the release. From the download folder, check the package against the accompanying `SHA256SUMS`. Close the ERP before installing. Use the exact package filename supplied with the release.

```sh
sha256sum --ignore-missing --check SHA256SUMS
sudo pacman -U ./good-luck-footwear-erp-0.1.0-2-x86_64.pkg.tar.zst
```

Open **Good Luck Footwear ERP** from the application menu. For an update, first use **Data & backups → Backup now** and confirm that the local backup completed. Keep a verified copy on a separate drive before installing the new package over the previous version. On first launch, allow the app to finish checking and, if needed, migrating the database. Check the dashboard, one known customer, inventory and one report. Keep the pre-update backup separately, especially if returning to an older version that cannot open a newer database schema.

Use `sudo pacman -R good-luck-footwear-erp` to remove the application package. Your local profile and recovery copies are separate from the installed files. Leave the profile in place if you intend to reinstall or recover it. The current M14e packages are local candidates for synthetic verification.

## Know where the data lives

Open **Data & backups** to see the actual database, export and recovery locations. The normal Linux database is `~/.local/share/com.goodluckfootwear.erp/database/erp.sqlite3`. When `XDG_DATA_HOME` is set, the profile is under that directory. Application binaries and icons live under `/usr` with the Pacman package. Move records via the app's backup and restore commands. A live database can have matching WAL and SHM files, so a direct copy of the main file while the app is running may miss transactions.

On future macOS and Windows builds, check the displayed location before inspecting or copying a profile. The platform conventions are `~/Library/Application Support` on macOS and `%LOCALAPPDATA%` on Windows, then the app identifier and `database` folder. M14d platform preparation does not establish installer or runtime support on those systems.

## Excel and the mobile viewer

After a posting, the app refreshes its workbook in the background. Check **Data & backups** for the completed revision and workbook path. Select **Export now** for a fresh attempt. If the spreadsheet application locks the main file, close that file, export again and check the reported latest revision and path. Workbook edits are local to the edited copy. Use the desktop app for authoritative changes.

To view locally on mobile, use the approved viewer address once it is available. On the desktop, generate either the Excel workbook or **Create SQLite transfer snapshot**. The app shows when it is creating and verifying the transfer. A large history can take several minutes. Continue working and copy the file once the app reports that it saved the transfer. The saved revision identifies the data captured when the copy began. Transfer it locally to a trusted device. Open the viewer and select **Open Excel file** or **Open SQLite snapshot**, then check the revision under **Data**. The website opens original format-2/schema-12 or format-3/schema-22 exports up to 48 MiB. It holds the loaded dataset in the open session. Select **Clear data** when finished. To prepare for offline use, open the viewer while online and wait for its offline-ready notice. Keep a local copy of the export for the next offline session. The device's file picker, exports and backup copies still need the owner's access controls. [Viewer guide](VIEWER_GUIDE.md)

## Back up and restore

1. In **Data & backups**, set the automatic interval and number of automatic versions to keep. The initial values are 24 hours and 14 automatic versions while the app runs. Set the external destination to a folder on a separate drive. The app creates and identifies its own **Good Luck Footwear Recovery** subfolder.
2. Use **Backup now** before an update, a move to another computer or a particularly important batch. Check local status and external delivery separately. Keep the recovery folder together with its marker, complete backup folders and manifests. Store the drive securely and verify a recovery copy before depending on it.
3. After computer failure, install a compatible build, connect the recovery drive and choose the parent folder of **Good Luck Footwear Recovery** in **Data & backups**. Select the external backup, review its date, revision and compatibility, and complete the confirmation by typing `RESTORE`. The app checks the staged image and makes a safety backup of the current profile. If the backup cannot verify, choose an earlier verified recovery version. A standalone SQLite snapshot can also be reviewed from the managed `backups` folder. Keep the original source file or drive copy separate throughout.
4. After recovery, verify the dashboard, several known transactions and photographs. Compare the revision and recreate a workbook from the recovered ERP. Recheck the automatic schedule and external destination on the replacement computer. The recovery bundle carries the database and saved theme. Transfer snapshots omit the separate settings file.

## Correct an old posting

Open the affected original record and use its correction action. Enter the documented reason and proof where requested. Compare the effective dates, quantities and before/after balances. Expand the impact report for downstream records. A changed manual allocation, named advance instruction, historical cost or exact stock shortage needs the stated approval. Review again if the app reports a stale preview. Actual customer or supplier cash movements stay in the original cash history. The mistaken refund action applies to a documented entry error. Keep recovery copies and supporting factory documents before making major corrections. [Correction paths and review](M14C_VERIFICATION.md#operator-paths)

## Calendar and support limits

Calendar coverage is displayed in **Overview** and business-date entry once the final supported day is within 90 Nepal calendar days. This candidate supports through **2083-12-30 BS / 13 April 2027 AD**. Back up before applying a later approved calendar build and verify the new last date. Older records use their saved original dates. Posting outside coverage is rejected. CAL-01 and CORR-01 remain open pending release acceptance and owner sign-off.

The M14e local candidate was installed on CachyOS Linux x86-64. The viewer was tested in Linux Chromium, Firefox and WebKit at desktop and phone sizes. Other Linux distributions, macOS, Windows, physical iPhone and Android browsers and installer signatures require their own release checks. The approved deferrals still cover returns against waived obligations, damaged-stock disposition and complex supplier returns or refunds. [Release verification](M14E_VERIFICATION.md#platform-evidence-and-release-gates)
