#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod report_files;

use std::{sync::Arc, time::Duration};

use good_luck_footwear_erp::{
    Error,
    db::{Database, artifacts::ExportWorker},
};
use tauri::{Manager, Url, WebviewWindowBuilder};

fn allow_navigation(url: &Url, development_url: Option<&Url>) -> bool {
    if !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    if let Some(development_url) = development_url {
        return url.origin() == development_url.origin();
    }

    // Tauri uses the custom protocol on Linux/macOS and an HTTP(S) origin on Windows.
    matches!(
        (url.scheme(), url.host_str(), url.port()),
        ("tauri", Some("localhost"), None) | ("http" | "https", Some("tauri.localhost"), None)
    )
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::database_status,
            commands::convert_date,
            commands::calendar_coverage,
            commands::get_fiscal_policy,
            commands::set_fiscal_policy,
            commands::create_database_snapshot,
            commands::artifact_export_status,
            commands::queue_artifact_export,
            commands::configure_artifact_export,
            commands::artifact_backup_status,
            commands::recovery_workspace,
            commands::configure_recovery_backups,
            commands::save_recovery_theme,
            commands::create_recovery_backup,
            commands::verify_recovery_backup,
            commands::prepare_recovery_restore,
            commands::confirm_recovery_restore,
            commands::cancel_recovery_restore,
            commands::list_master,
            commands::get_master,
            commands::write_master,
            commands::master_history,
            commands::get_master_photo,
            commands::write_opening_inventory,
            commands::opening_account_history,
            commands::inventory_stock,
            commands::finished_stock_balances,
            commands::preview_production,
            commands::write_production,
            commands::production_history,
            commands::preview_supplier_material,
            commands::write_supplier_material,
            commands::supplier_balance,
            commands::supplier_material_history,
            commands::material_stock_levels,
            commands::materials_overview,
            commands::reporting_summary,
            commands::reporting_global_ledger,
            commands::save_report_files,
            commands::reporting_customer_ledger,
            commands::reporting_supplier_ledger,
            commands::reporting_inventory_ledger,
            commands::preview_wage,
            commands::write_wage,
            commands::wage_payment_history,
            commands::wage_payment_record,
            commands::wage_settlement_record,
            commands::wage_settlement_history,
            commands::wage_department_summary,
            commands::wage_financial_summary,
            commands::preview_dispatch,
            commands::write_dispatch,
            commands::dispatch_record,
            commands::dispatch_pricing,
            commands::dispatch_history,
            commands::customer_dispatches,
            commands::article_dispatches,
            commands::preview_customer_receipt,
            commands::write_customer_receipt,
            commands::customer_receipt,
            commands::customer_account,
            commands::customer_ledger,
            commands::customer_receipt_options,
            commands::customer_receipt_history,
            commands::quote_linked_return,
            commands::return_dispatch_quantities,
            commands::customer_return_history,
            commands::article_returns,
            commands::customer_return_record,
            commands::refundable_returns,
            commands::customer_refund_history,
            commands::correction_history,
            commands::preview_customer_return,
            commands::write_customer_return,
            commands::preview_customer_refund,
            commands::write_customer_refund,
            commands::preview_customer_return_void,
            commands::write_customer_return_void,
            commands::preview_dispatch_void_stock,
            commands::preview_dispatch_cancellation,
            commands::write_dispatch_cancellation,
            commands::preview_receipt_metadata_correction,
            commands::write_receipt_metadata_correction,
            commands::receipt_metadata_history,
            commands::preview_receipt_cash_correction,
            commands::write_receipt_cash_correction,
            commands::historical::preview_dispatch_edit,
            commands::historical::write_dispatch_edit,
            commands::historical::dispatch_versions,
            commands::historical::preview_historical_dispatch,
            commands::historical::write_historical_dispatch,
            commands::historical::preview_receipt_date_correction,
            commands::historical::write_receipt_date_correction,
            commands::historical::preview_refund_correction,
            commands::historical::write_refund_correction,
            commands::historical::refund_correction_sources,
            commands::historical::preview_customer_opening_correction,
            commands::historical::write_customer_opening_correction,
            commands::historical::preview_supplier_opening_correction,
            commands::historical::write_supplier_opening_correction,
            commands::historical::preview_historical_supplier_correction,
            commands::historical::write_historical_supplier_correction,
        ])
        .setup(|app| {
            let database = app
                .path()
                .app_local_data_dir()
                .map_err(|_| Error::Storage)
                .and_then(|path| Database::open(&path.join("database")))
                .map(Arc::new)
                .map_err(commands::CommandError::from);
            let exports = database
                .as_ref()
                .map_err(Clone::clone)
                .and_then(|database| {
                    ExportWorker::start(database, Duration::from_millis(750)).map_err(Into::into)
                });
            if let Ok(database) = &database {
                let _ = database.start_backup_schedule();
            }
            app.manage(commands::ArtifactExports(exports));
            app.manage(commands::Storage(database));

            let config = app.config();
            let development_url = if tauri::is_dev() {
                config.build.dev_url.clone()
            } else {
                None
            };
            WebviewWindowBuilder::from_config(app, &config.app.windows[0])?
                .on_navigation(move |url| allow_navigation(url, development_url.as_ref()))
                .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to run Good Luck Footwear ERP");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packaged_assets_are_allowed_on_tauri_origins() {
        for url in [
            "tauri://localhost/",
            "http://tauri.localhost/",
            "https://tauri.localhost/",
        ] {
            assert!(allow_navigation(&Url::parse(url).unwrap(), None), "{url}");
        }
    }

    #[test]
    fn packaged_app_rejects_external_and_local_file_navigation() {
        for url in [
            "https://example.com/",
            "http://127.0.0.1:1420/",
            "tauri://external/",
            "https://tauri.localhost.example.com/",
            "http://tauri.localhost:1420/",
            "http://someone@tauri.localhost/",
            "file:///tmp/example.html",
            "data:text/plain,example",
        ] {
            assert!(!allow_navigation(&Url::parse(url).unwrap(), None), "{url}");
        }
    }

    #[test]
    fn development_is_limited_to_the_configured_origin() {
        let dev = Url::parse("http://127.0.0.1:1420/").unwrap();
        assert!(allow_navigation(
            &dev.join("#overview").unwrap(),
            Some(&dev)
        ));
        assert!(!allow_navigation(
            &Url::parse("http://127.0.0.1:1421/").unwrap(),
            Some(&dev)
        ));
        assert!(!allow_navigation(
            &Url::parse("https://example.com/").unwrap(),
            Some(&dev)
        ));
    }
}
