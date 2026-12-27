use std::sync::Arc;

use good_luck_footwear_erp::{
    Error,
    db::{
        accounting::{
            ReceiptDateCorrectionDraft, ReceiptDateCorrectionPreview, ReceiptDateCorrectionWrite,
        },
        dispatch::{
            DispatchEditDraft, DispatchEditPreview, DispatchEditWrite, DispatchRecord,
            HistoricalDispatchDraft, HistoricalDispatchPreview, HistoricalDispatchWrite,
        },
        opening_inventory::{
            CustomerOpeningCorrectionDraft, CustomerOpeningCorrectionPreview,
            CustomerOpeningCorrectionWrite, Posting,
        },
        returns::{
            RefundCorrectionDraft, RefundCorrectionPreview, RefundCorrectionSource,
            RefundCorrectionWrite,
        },
        suppliers::{
            HistoricalSupplierDraft, HistoricalSupplierPreview, HistoricalSupplierWrite,
            SupplierOpeningCorrectionDraft, SupplierOpeningCorrectionPreview,
            SupplierOpeningCorrectionWrite,
        },
    },
};
use tauri::State;
use uuid::Uuid;

use super::{CommandResult, Storage};

macro_rules! correction_commands {
    ($(($preview:ident, $draft:ty, $result:ty, $write:ident, $input:ty)),+ $(,)?) => {$(
        #[tauri::command]
        pub async fn $preview(storage: State<'_, Storage>, input: $draft) -> CommandResult<$result> {
            let database = Arc::clone(storage.database()?);
            tauri::async_runtime::spawn_blocking(move || database.$preview(&input))
                .await
                .map_err(|_| Error::Storage)?
                .map_err(Into::into)
        }

        #[tauri::command]
        pub async fn $write(storage: State<'_, Storage>, input: $input) -> CommandResult<Posting> {
            let database = Arc::clone(storage.database()?);
            tauri::async_runtime::spawn_blocking(move || database.$write(&input))
                .await
                .map_err(|_| Error::Storage)?
                .map_err(Into::into)
        }
    )+};
}

correction_commands!(
    (
        preview_dispatch_edit,
        DispatchEditDraft,
        DispatchEditPreview,
        write_dispatch_edit,
        DispatchEditWrite
    ),
    (
        preview_historical_dispatch,
        HistoricalDispatchDraft,
        HistoricalDispatchPreview,
        write_historical_dispatch,
        HistoricalDispatchWrite
    ),
    (
        preview_receipt_date_correction,
        ReceiptDateCorrectionDraft,
        ReceiptDateCorrectionPreview,
        write_receipt_date_correction,
        ReceiptDateCorrectionWrite
    ),
    (
        preview_refund_correction,
        RefundCorrectionDraft,
        RefundCorrectionPreview,
        write_refund_correction,
        RefundCorrectionWrite
    ),
    (
        preview_customer_opening_correction,
        CustomerOpeningCorrectionDraft,
        CustomerOpeningCorrectionPreview,
        write_customer_opening_correction,
        CustomerOpeningCorrectionWrite
    ),
    (
        preview_supplier_opening_correction,
        SupplierOpeningCorrectionDraft,
        SupplierOpeningCorrectionPreview,
        write_supplier_opening_correction,
        SupplierOpeningCorrectionWrite
    ),
    (
        preview_historical_supplier_correction,
        HistoricalSupplierDraft,
        HistoricalSupplierPreview,
        write_historical_supplier_correction,
        HistoricalSupplierWrite
    ),
);

#[tauri::command]
pub async fn dispatch_versions(
    storage: State<'_, Storage>,
    event_id: Uuid,
) -> CommandResult<Vec<DispatchRecord>> {
    Ok(storage.database()?.dispatch_versions(event_id)?)
}

#[tauri::command]
pub async fn refund_correction_sources(
    storage: State<'_, Storage>,
    event_id: Uuid,
) -> CommandResult<Vec<RefundCorrectionSource>> {
    Ok(storage.database()?.refund_correction_sources(event_id)?)
}
