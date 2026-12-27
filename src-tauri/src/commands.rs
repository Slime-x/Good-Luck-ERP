pub mod historical;

use std::sync::Arc;

use good_luck_footwear_erp::{
    Error,
    calendar::{BusinessDate, Calendar, CalendarCoverage, CalendarDates, supported_dates},
    db::{
        Database, DatabaseStatus, FiscalPolicy, Snapshot,
        accounting::{
            CustomerAccount, CustomerLedger, CustomerLedgerQuery, ReceiptCashCorrectionDraft,
            ReceiptCashCorrectionPreview, ReceiptCashCorrectionWrite, ReceiptDraft,
            ReceiptHistoryQuery, ReceiptHistoryRow, ReceiptMetadataCorrection,
            ReceiptMetadataDraft, ReceiptMetadataPreview, ReceiptMetadataWrite, ReceiptOptions,
            ReceiptPreview, ReceiptRecord, ReceiptWrite,
        },
        artifacts::{
            ArtifactMetadata, BackupManifest, BackupStatus, BackupTheme, BackupWorkspace,
            ExportSettings, ExportStatus, ExportWorker, RestorePreview, RestoreResult,
            RestoreSelection,
        },
        correction_history::CorrectionHistoryRow,
        dispatch::{
            ArticleDispatch, CustomerDispatchView, DispatchCancellationDraft,
            DispatchCancellationPreview, DispatchCancellationWrite, DispatchDraft,
            DispatchHistoryRow, DispatchPreview, DispatchPricing, DispatchPricingQuery,
            DispatchRange, DispatchRecord, DispatchVoidStockPreview, DispatchWrite,
        },
        master::{MasterHistory, MasterList, MasterRecord, MasterWrite, Photograph},
        opening_inventory::{
            FinishedBalance, InventoryState, MaterialStockLevel, OpeningAccount,
            OpeningInventoryWrite, Posting, StockQuery,
        },
        production::{
            ProductionDraft, ProductionHistory, ProductionPreview, ProductionQuery, ProductionWrite,
        },
        reporting::{
            CustomerReport, CustomerReportQuery, GlobalLedger, GlobalLedgerQuery, InventoryReport,
            InventoryReportQuery, ReportPeriod, ReportSnapshot, ReportSummary, SupplierReport,
            SupplierReportQuery,
        },
        returns::{
            ArticleReturnRow, CustomerReturnDraft, CustomerReturnPreview, CustomerReturnWrite,
            LinkedReturnDraft, LinkedReturnQuote, RefundDraft, RefundOption, RefundPreview,
            RefundRecord, RefundWrite, ReturnHistoryRow, ReturnRecord, ReturnVoidDraft,
            ReturnVoidPreview, ReturnVoidWrite,
        },
        suppliers::{
            MaterialsOverview, Preview as SupplierMaterialPreview, SupplierBalance,
            SupplierMaterialDraft, SupplierMaterialRecord, SupplierMaterialWrite, SupplierQuery,
            TransactionQuery,
        },
        wages::{
            DepartmentSummary, FinancialSummary, PaymentHistoryQuery, PaymentHistoryRow,
            PaymentRecord, SettlementRecord, SettlementSummary, WageDraft, WagePeriod,
            WagePeriodQuery, WagePreview, WageWrite,
        },
    },
};
use serde::{Deserialize, Serialize};
use tauri::{Manager, State};
use uuid::Uuid;

pub struct Storage(pub Result<Arc<Database>, CommandError>);
pub struct ArtifactExports(pub Result<ExportWorker, CommandError>);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    code: &'static str,
    message: String,
}

type CommandResult<T> = Result<T, CommandError>;

impl From<Error> for CommandError {
    fn from(error: Error) -> Self {
        Self {
            code: error.code(),
            message: error.to_string(),
        }
    }
}

impl Storage {
    fn database(&self) -> CommandResult<&Arc<Database>> {
        self.0.as_ref().map_err(Clone::clone)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    #[serde(flatten)]
    database: DatabaseStatus,
    first_date: CalendarDates,
    last_date: CalendarDates,
}

#[tauri::command]
pub async fn database_status(storage: State<'_, Storage>) -> CommandResult<Status> {
    let database = storage.database()?.status()?;
    let (first_date, last_date) = supported_dates();
    Ok(Status {
        database,
        first_date,
        last_date,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConvertDate {
    calendar: Calendar,
    date: String,
}

#[tauri::command]
pub fn convert_date(input: ConvertDate) -> CommandResult<CalendarDates> {
    Ok(BusinessDate::parse(input.calendar, &input.date)?.calendars())
}

#[tauri::command]
pub fn calendar_coverage() -> CalendarCoverage {
    good_luck_footwear_erp::calendar::calendar_coverage(time::OffsetDateTime::now_utc())
}

#[tauri::command]
pub async fn get_fiscal_policy(storage: State<'_, Storage>) -> CommandResult<FiscalPolicy> {
    Ok(storage.database()?.fiscal_policy()?)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetFiscalPolicy {
    request_id: String,
    expected_version: String,
    start_month: u32,
    start_day: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PolicyChange {
    data_revision: String,
    policy_version: String,
}

#[tauri::command]
pub async fn set_fiscal_policy(
    storage: State<'_, Storage>,
    input: SetFiscalPolicy,
) -> CommandResult<PolicyChange> {
    let request_id = Uuid::parse_str(&input.request_id)
        .map_err(|_| Error::InvalidInput("Use a UUID for the request ID."))?;
    let expected = input
        .expected_version
        .parse::<i64>()
        .ok()
        .filter(|value| *value > 0 && value.to_string() == input.expected_version)
        .ok_or(Error::InvalidInput("Use a positive fiscal policy version."))?;
    let result = storage.database()?.change_fiscal_policy(
        request_id,
        expected,
        input.start_month,
        input.start_day,
    )?;
    let version = result.fiscal_policy_version.ok_or(Error::Storage)?;
    Ok(PolicyChange {
        data_revision: result.revision.to_string(),
        policy_version: version.to_string(),
    })
}

#[tauri::command]
pub async fn create_database_snapshot(storage: State<'_, Storage>) -> CommandResult<Snapshot> {
    let database = Arc::clone(storage.database()?);
    Ok(
        tauri::async_runtime::spawn_blocking(move || database.create_snapshot())
            .await
            .map_err(|_| Error::Storage)??,
    )
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactExportStatus {
    current: Option<ArtifactMetadata>,
    export: ExportStatus,
    settings: ExportSettings,
    directory: std::path::PathBuf,
}

#[tauri::command]
pub async fn artifact_export_status(
    storage: State<'_, Storage>,
    exports: State<'_, ArtifactExports>,
) -> CommandResult<ArtifactExportStatus> {
    let worker = exports.0.as_ref().map_err(Clone::clone)?;
    let (settings, directory) = worker.settings(storage.database()?)?;
    let export = worker.status()?;
    let database = Arc::clone(storage.database()?);
    let current = tauri::async_runtime::spawn_blocking(move || database.artifact_metadata().ok())
        .await
        .map_err(|_| Error::Storage)?;
    Ok(ArtifactExportStatus {
        current,
        export,
        settings,
        directory,
    })
}

#[tauri::command]
pub async fn configure_artifact_export(
    storage: State<'_, Storage>,
    exports: State<'_, ArtifactExports>,
    settings: ExportSettings,
) -> CommandResult<()> {
    Ok(exports
        .0
        .as_ref()
        .map_err(Clone::clone)?
        .configure(storage.database()?, settings)?)
}

#[tauri::command]
pub fn queue_artifact_export(exports: State<'_, ArtifactExports>) -> CommandResult<()> {
    Ok(exports.0.as_ref().map_err(Clone::clone)?.queue()?)
}

#[tauri::command]
pub async fn artifact_backup_status(storage: State<'_, Storage>) -> CommandResult<BackupStatus> {
    Ok(storage.database()?.backup_status()?)
}

#[tauri::command]
pub async fn recovery_workspace(storage: State<'_, Storage>) -> CommandResult<BackupWorkspace> {
    let database = Arc::clone(storage.database()?);
    Ok(
        tauri::async_runtime::spawn_blocking(move || database.backup_workspace())
            .await
            .map_err(|_| Error::Storage)??,
    )
}

#[tauri::command]
pub async fn configure_recovery_backups(
    storage: State<'_, Storage>,
    interval_hours: u32,
    retain_automatic: usize,
    external: Option<std::path::PathBuf>,
) -> CommandResult<()> {
    let database = Arc::clone(storage.database()?);
    Ok(tauri::async_runtime::spawn_blocking(move || {
        database.configure_backup(interval_hours, retain_automatic, external)
    })
    .await
    .map_err(|_| Error::Storage)??)
}

#[tauri::command]
pub async fn save_recovery_theme(
    storage: State<'_, Storage>,
    theme: BackupTheme,
) -> CommandResult<()> {
    Ok(storage.database()?.save_recovery_theme(theme)?)
}

#[tauri::command]
pub async fn create_recovery_backup(storage: State<'_, Storage>) -> CommandResult<BackupManifest> {
    let database = Arc::clone(storage.database()?);
    Ok(
        tauri::async_runtime::spawn_blocking(move || database.create_recovery_backup())
            .await
            .map_err(|_| Error::Storage)??,
    )
}

#[tauri::command]
pub async fn verify_recovery_backup(
    storage: State<'_, Storage>,
    backup_id: Uuid,
) -> CommandResult<BackupManifest> {
    let database = Arc::clone(storage.database()?);
    Ok(
        tauri::async_runtime::spawn_blocking(move || database.verify_recovery_backup(backup_id))
            .await
            .map_err(|_| Error::Storage)??,
    )
}

#[tauri::command]
pub async fn prepare_recovery_restore(
    storage: State<'_, Storage>,
    selection: RestoreSelection,
) -> CommandResult<RestorePreview> {
    let database = Arc::clone(storage.database()?);
    Ok(
        tauri::async_runtime::spawn_blocking(move || database.prepare_recovery_restore(selection))
            .await
            .map_err(|_| Error::Storage)??,
    )
}

#[tauri::command]
pub async fn confirm_recovery_restore(
    storage: State<'_, Storage>,
    token: Uuid,
    confirmation: String,
) -> CommandResult<RestoreResult> {
    let database = Arc::clone(storage.database()?);
    Ok(tauri::async_runtime::spawn_blocking(move || {
        database.confirm_recovery_restore(token, &confirmation)
    })
    .await
    .map_err(|_| Error::Storage)??)
}

#[tauri::command]
pub async fn cancel_recovery_restore(
    storage: State<'_, Storage>,
    token: Uuid,
) -> CommandResult<()> {
    Ok(storage.database()?.cancel_recovery_restore(token)?)
}

#[tauri::command]
pub async fn list_master(
    storage: State<'_, Storage>,
    input: MasterList,
) -> CommandResult<Vec<MasterRecord>> {
    Ok(storage.database()?.list_master(input)?)
}

#[tauri::command]
pub async fn get_master(storage: State<'_, Storage>, id: Uuid) -> CommandResult<MasterRecord> {
    Ok(storage.database()?.read_master(id)?)
}

#[tauri::command]
pub async fn write_master(
    storage: State<'_, Storage>,
    input: MasterWrite,
) -> CommandResult<MasterRecord> {
    let database = Arc::clone(storage.database()?);
    Ok(
        tauri::async_runtime::spawn_blocking(move || database.write_master(&input))
            .await
            .map_err(|_| Error::Storage)??,
    )
}

#[tauri::command]
pub async fn master_history(
    storage: State<'_, Storage>,
    id: Uuid,
) -> CommandResult<Vec<MasterHistory>> {
    Ok(storage.database()?.master_history(id)?)
}

#[tauri::command]
pub async fn get_master_photo(storage: State<'_, Storage>, id: Uuid) -> CommandResult<Photograph> {
    Ok(storage.database()?.read_photograph(id)?)
}

#[tauri::command]
pub async fn write_opening_inventory(
    storage: State<'_, Storage>,
    input: OpeningInventoryWrite,
) -> CommandResult<Posting> {
    let database = Arc::clone(storage.database()?);
    Ok(
        tauri::async_runtime::spawn_blocking(move || database.write_opening_inventory(&input))
            .await
            .map_err(|_| Error::Storage)??,
    )
}

#[tauri::command]
pub async fn opening_account_history(
    storage: State<'_, Storage>,
    id: Uuid,
) -> CommandResult<Vec<OpeningAccount>> {
    Ok(storage.database()?.opening_account_history(id)?)
}

#[tauri::command]
pub async fn inventory_stock(
    storage: State<'_, Storage>,
    input: StockQuery,
) -> CommandResult<InventoryState> {
    Ok(storage.database()?.inventory_stock(input)?)
}

#[tauri::command]
pub async fn finished_stock_balances(
    storage: State<'_, Storage>,
    colour_ids: Vec<Uuid>,
) -> CommandResult<Vec<FinishedBalance>> {
    let database = Arc::clone(storage.database()?);
    Ok(
        tauri::async_runtime::spawn_blocking(move || database.finished_stock_balances(&colour_ids))
            .await
            .map_err(|_| Error::Storage)??,
    )
}

#[tauri::command]
pub async fn preview_production(
    storage: State<'_, Storage>,
    input: ProductionDraft,
) -> CommandResult<ProductionPreview> {
    let database = Arc::clone(storage.database()?);
    Ok(
        tauri::async_runtime::spawn_blocking(move || database.preview_production(&input))
            .await
            .map_err(|_| Error::Storage)??,
    )
}

#[tauri::command]
pub async fn write_production(
    storage: State<'_, Storage>,
    input: ProductionWrite,
) -> CommandResult<Posting> {
    let database = Arc::clone(storage.database()?);
    Ok(
        tauri::async_runtime::spawn_blocking(move || database.write_production(&input))
            .await
            .map_err(|_| Error::Storage)??,
    )
}

#[tauri::command]
pub async fn production_history(
    storage: State<'_, Storage>,
    input: ProductionQuery,
) -> CommandResult<ProductionHistory> {
    Ok(storage.database()?.production_history(input)?)
}

#[tauri::command]
pub async fn preview_dispatch(
    storage: State<'_, Storage>,
    input: DispatchDraft,
) -> CommandResult<DispatchPreview> {
    let database = Arc::clone(storage.database()?);
    Ok(
        tauri::async_runtime::spawn_blocking(move || database.preview_dispatch(&input))
            .await
            .map_err(|_| Error::Storage)??,
    )
}

#[tauri::command]
pub async fn write_dispatch(
    storage: State<'_, Storage>,
    input: DispatchWrite,
) -> CommandResult<Posting> {
    let database = Arc::clone(storage.database()?);
    Ok(
        tauri::async_runtime::spawn_blocking(move || database.write_dispatch(&input))
            .await
            .map_err(|_| Error::Storage)??,
    )
}

#[tauri::command]
pub async fn dispatch_record(
    storage: State<'_, Storage>,
    event_id: Uuid,
) -> CommandResult<DispatchRecord> {
    Ok(storage.database()?.dispatch_record(event_id)?)
}

#[tauri::command]
pub async fn dispatch_pricing(
    storage: State<'_, Storage>,
    input: DispatchPricingQuery,
) -> CommandResult<DispatchPricing> {
    Ok(storage.database()?.dispatch_pricing(input)?)
}

#[tauri::command]
pub async fn dispatch_history(
    storage: State<'_, Storage>,
    input: DispatchRange,
) -> CommandResult<Vec<DispatchHistoryRow>> {
    Ok(storage.database()?.dispatch_history(input)?)
}

#[tauri::command]
pub async fn customer_dispatches(
    storage: State<'_, Storage>,
    customer_id: Uuid,
) -> CommandResult<CustomerDispatchView> {
    Ok(storage.database()?.customer_dispatches(customer_id)?)
}

#[tauri::command]
pub async fn article_dispatches(
    storage: State<'_, Storage>,
    article_id: Uuid,
) -> CommandResult<Vec<ArticleDispatch>> {
    Ok(storage.database()?.article_dispatches(article_id)?)
}

#[tauri::command]
pub async fn preview_customer_receipt(
    storage: State<'_, Storage>,
    input: ReceiptDraft,
) -> CommandResult<ReceiptPreview> {
    Ok(storage.database()?.preview_customer_receipt(&input)?)
}

#[tauri::command]
pub async fn write_customer_receipt(
    storage: State<'_, Storage>,
    input: ReceiptWrite,
) -> CommandResult<Posting> {
    Ok(storage.database()?.write_customer_receipt(&input)?)
}

#[tauri::command]
pub async fn customer_receipt(
    storage: State<'_, Storage>,
    event_id: Uuid,
) -> CommandResult<ReceiptRecord> {
    Ok(storage.database()?.customer_receipt(event_id)?)
}

#[tauri::command]
pub async fn customer_account(
    storage: State<'_, Storage>,
    customer_id: Uuid,
) -> CommandResult<CustomerAccount> {
    Ok(storage.database()?.customer_account(customer_id)?)
}

#[tauri::command]
pub async fn customer_receipt_options(
    storage: State<'_, Storage>,
    customer_id: Uuid,
    business_date: String,
) -> CommandResult<ReceiptOptions> {
    Ok(storage
        .database()?
        .receipt_options(customer_id, &business_date)?)
}

#[tauri::command]
pub async fn customer_receipt_history(
    storage: State<'_, Storage>,
    input: ReceiptHistoryQuery,
) -> CommandResult<Vec<ReceiptHistoryRow>> {
    Ok(storage.database()?.customer_receipt_history(input)?)
}

#[tauri::command]
pub async fn customer_ledger(
    storage: State<'_, Storage>,
    input: CustomerLedgerQuery,
) -> CommandResult<CustomerLedger> {
    Ok(storage.database()?.customer_ledger(input)?)
}

#[tauri::command]
pub async fn quote_linked_return(
    storage: State<'_, Storage>,
    input: LinkedReturnDraft,
) -> CommandResult<LinkedReturnQuote> {
    Ok(storage.database()?.quote_linked_return(&input)?)
}

#[tauri::command]
pub async fn preview_customer_return(
    storage: State<'_, Storage>,
    input: CustomerReturnDraft,
) -> CommandResult<CustomerReturnPreview> {
    Ok(storage.database()?.preview_customer_return(&input)?)
}

#[tauri::command]
pub async fn write_customer_return(
    storage: State<'_, Storage>,
    input: CustomerReturnWrite,
) -> CommandResult<Posting> {
    Ok(storage.database()?.write_customer_return(&input)?)
}

#[tauri::command]
pub async fn preview_customer_refund(
    storage: State<'_, Storage>,
    input: RefundDraft,
) -> CommandResult<RefundPreview> {
    Ok(storage.database()?.preview_customer_refund(&input)?)
}

#[tauri::command]
pub async fn write_customer_refund(
    storage: State<'_, Storage>,
    input: RefundWrite,
) -> CommandResult<Posting> {
    Ok(storage.database()?.write_customer_refund(&input)?)
}

#[tauri::command]
pub async fn preview_customer_return_void(
    storage: State<'_, Storage>,
    input: ReturnVoidDraft,
) -> CommandResult<ReturnVoidPreview> {
    Ok(storage.database()?.preview_customer_return_void(&input)?)
}

#[tauri::command]
pub async fn write_customer_return_void(
    storage: State<'_, Storage>,
    input: ReturnVoidWrite,
) -> CommandResult<Posting> {
    Ok(storage.database()?.write_customer_return_void(&input)?)
}

#[tauri::command]
pub async fn preview_dispatch_void_stock(
    storage: State<'_, Storage>,
    event_id: Uuid,
) -> CommandResult<DispatchVoidStockPreview> {
    Ok(storage.database()?.preview_dispatch_void_stock(event_id)?)
}

#[tauri::command]
pub async fn preview_dispatch_cancellation(
    storage: State<'_, Storage>,
    input: DispatchCancellationDraft,
) -> CommandResult<DispatchCancellationPreview> {
    Ok(storage.database()?.preview_dispatch_cancellation(&input)?)
}

#[tauri::command]
pub async fn write_dispatch_cancellation(
    storage: State<'_, Storage>,
    input: DispatchCancellationWrite,
) -> CommandResult<Posting> {
    Ok(storage.database()?.write_dispatch_cancellation(&input)?)
}

#[tauri::command]
pub async fn preview_receipt_metadata_correction(
    storage: State<'_, Storage>,
    input: ReceiptMetadataDraft,
) -> CommandResult<ReceiptMetadataPreview> {
    Ok(storage
        .database()?
        .preview_receipt_metadata_correction(&input)?)
}

#[tauri::command]
pub async fn write_receipt_metadata_correction(
    storage: State<'_, Storage>,
    input: ReceiptMetadataWrite,
) -> CommandResult<Posting> {
    Ok(storage
        .database()?
        .write_receipt_metadata_correction(&input)?)
}

#[tauri::command]
pub async fn receipt_metadata_history(
    storage: State<'_, Storage>,
    event_id: Uuid,
) -> CommandResult<Vec<ReceiptMetadataCorrection>> {
    Ok(storage.database()?.receipt_metadata_history(event_id)?)
}

#[tauri::command]
pub async fn preview_receipt_cash_correction(
    storage: State<'_, Storage>,
    input: ReceiptCashCorrectionDraft,
) -> CommandResult<ReceiptCashCorrectionPreview> {
    Ok(storage
        .database()?
        .preview_receipt_cash_correction(&input)?)
}

#[tauri::command]
pub async fn write_receipt_cash_correction(
    storage: State<'_, Storage>,
    input: ReceiptCashCorrectionWrite,
) -> CommandResult<Posting> {
    Ok(storage.database()?.write_receipt_cash_correction(&input)?)
}

#[tauri::command]
pub async fn return_dispatch_quantities(
    storage: State<'_, Storage>,
    event_id: Uuid,
) -> CommandResult<Vec<good_luck_footwear_erp::values::Pairs>> {
    Ok(storage.database()?.return_dispatch_quantities(event_id)?)
}

#[tauri::command]
pub async fn customer_return_history(
    storage: State<'_, Storage>,
    customer_id: Option<Uuid>,
) -> CommandResult<Vec<ReturnHistoryRow>> {
    Ok(storage.database()?.customer_return_history(customer_id)?)
}

#[tauri::command]
pub async fn customer_return_record(
    storage: State<'_, Storage>,
    event_id: Uuid,
) -> CommandResult<ReturnRecord> {
    Ok(storage.database()?.customer_return_record(event_id)?)
}

#[tauri::command]
pub async fn refundable_returns(
    storage: State<'_, Storage>,
    customer_id: Uuid,
) -> CommandResult<Vec<RefundOption>> {
    Ok(storage.database()?.refundable_returns(customer_id)?)
}

#[tauri::command]
pub async fn customer_refund_history(
    storage: State<'_, Storage>,
    event_id: Option<Uuid>,
    customer_id: Option<Uuid>,
) -> CommandResult<Vec<RefundRecord>> {
    Ok(storage
        .database()?
        .customer_refund_history(event_id, customer_id)?)
}

#[tauri::command]
pub async fn correction_history(
    storage: State<'_, Storage>,
    event_id: Uuid,
) -> CommandResult<Vec<CorrectionHistoryRow>> {
    Ok(storage.database()?.correction_history(event_id)?)
}

#[tauri::command]
pub async fn article_returns(
    storage: State<'_, Storage>,
    article_id: Uuid,
) -> CommandResult<Vec<ArticleReturnRow>> {
    Ok(storage.database()?.article_returns(article_id)?)
}

#[tauri::command]
pub async fn preview_wage(
    storage: State<'_, Storage>,
    input: WageDraft,
) -> CommandResult<WagePreview> {
    let database = Arc::clone(storage.database()?);
    Ok(
        tauri::async_runtime::spawn_blocking(move || database.preview_wage(&input))
            .await
            .map_err(|_| Error::Storage)??,
    )
}

#[tauri::command]
pub async fn write_wage(storage: State<'_, Storage>, input: WageWrite) -> CommandResult<Posting> {
    let database = Arc::clone(storage.database()?);
    Ok(
        tauri::async_runtime::spawn_blocking(move || database.write_wage(&input))
            .await
            .map_err(|_| Error::Storage)??,
    )
}

#[tauri::command]
pub async fn wage_payment_history(
    storage: State<'_, Storage>,
    input: PaymentHistoryQuery,
) -> CommandResult<Vec<PaymentHistoryRow>> {
    let database = Arc::clone(storage.database()?);
    Ok(
        tauri::async_runtime::spawn_blocking(move || database.wage_payment_history(input))
            .await
            .map_err(|_| Error::Storage)??,
    )
}

#[tauri::command]
pub async fn wage_payment_record(
    storage: State<'_, Storage>,
    input: Uuid,
) -> CommandResult<PaymentRecord> {
    let database = Arc::clone(storage.database()?);
    Ok(
        tauri::async_runtime::spawn_blocking(move || database.wage_payment_record(input))
            .await
            .map_err(|_| Error::Storage)??,
    )
}

#[tauri::command]
pub async fn wage_settlement_record(
    storage: State<'_, Storage>,
    input: Uuid,
) -> CommandResult<SettlementRecord> {
    let database = Arc::clone(storage.database()?);
    Ok(
        tauri::async_runtime::spawn_blocking(move || database.wage_settlement_record(input))
            .await
            .map_err(|_| Error::Storage)??,
    )
}

#[tauri::command]
pub async fn wage_settlement_history(
    storage: State<'_, Storage>,
    input: WagePeriodQuery,
) -> CommandResult<Vec<SettlementSummary>> {
    let database = Arc::clone(storage.database()?);
    Ok(
        tauri::async_runtime::spawn_blocking(move || database.wage_settlement_history(input))
            .await
            .map_err(|_| Error::Storage)??,
    )
}

#[tauri::command]
pub async fn wage_department_summary(
    storage: State<'_, Storage>,
    input: WagePeriodQuery,
) -> CommandResult<DepartmentSummary> {
    let database = Arc::clone(storage.database()?);
    Ok(
        tauri::async_runtime::spawn_blocking(move || database.wage_department_summary(input))
            .await
            .map_err(|_| Error::Storage)??,
    )
}

#[tauri::command]
pub async fn wage_financial_summary(
    storage: State<'_, Storage>,
    input: WagePeriod,
) -> CommandResult<FinancialSummary> {
    let database = Arc::clone(storage.database()?);
    Ok(
        tauri::async_runtime::spawn_blocking(move || database.wage_financial_summary(input))
            .await
            .map_err(|_| Error::Storage)??,
    )
}

#[tauri::command]
pub async fn preview_supplier_material(
    storage: State<'_, Storage>,
    input: SupplierMaterialDraft,
) -> CommandResult<SupplierMaterialPreview> {
    let database = Arc::clone(storage.database()?);
    tauri::async_runtime::spawn_blocking(move || database.preview_supplier_material(&input))
        .await
        .map_err(|_| Error::Storage)?
        .map_err(Into::into)
}

#[tauri::command]
pub async fn write_supplier_material(
    storage: State<'_, Storage>,
    input: SupplierMaterialWrite,
) -> CommandResult<Posting> {
    let database = Arc::clone(storage.database()?);
    tauri::async_runtime::spawn_blocking(move || database.write_supplier_material(&input))
        .await
        .map_err(|_| Error::Storage)?
        .map_err(Into::into)
}

#[tauri::command]
pub async fn supplier_balance(
    storage: State<'_, Storage>,
    input: SupplierQuery,
) -> CommandResult<SupplierBalance> {
    let database = Arc::clone(storage.database()?);
    tauri::async_runtime::spawn_blocking(move || database.supplier_balance(input))
        .await
        .map_err(|_| Error::Storage)?
        .map_err(Into::into)
}

#[tauri::command]
pub async fn supplier_material_history(
    storage: State<'_, Storage>,
    input: TransactionQuery,
) -> CommandResult<Vec<SupplierMaterialRecord>> {
    let database = Arc::clone(storage.database()?);
    tauri::async_runtime::spawn_blocking(move || database.supplier_material_history(input))
        .await
        .map_err(|_| Error::Storage)?
        .map_err(Into::into)
}

#[tauri::command]
pub async fn material_stock_levels(
    storage: State<'_, Storage>,
) -> CommandResult<Vec<MaterialStockLevel>> {
    let database = Arc::clone(storage.database()?);
    tauri::async_runtime::spawn_blocking(move || database.material_stock_levels())
        .await
        .map_err(|_| Error::Storage)?
        .map_err(Into::into)
}

#[tauri::command]
pub async fn materials_overview(storage: State<'_, Storage>) -> CommandResult<MaterialsOverview> {
    let database = Arc::clone(storage.database()?);
    tauri::async_runtime::spawn_blocking(move || database.materials_overview())
        .await
        .map_err(|_| Error::Storage)?
        .map_err(Into::into)
}

#[tauri::command]
pub async fn reporting_summary(
    storage: State<'_, Storage>,
    period: ReportPeriod,
) -> CommandResult<ReportSnapshot<ReportSummary>> {
    let database = Arc::clone(storage.database()?);
    tauri::async_runtime::spawn_blocking(move || database.reporting_summary(period))
        .await
        .map_err(|_| Error::Storage)?
        .map_err(Into::into)
}

#[tauri::command]
pub async fn reporting_customer_ledger(
    storage: State<'_, Storage>,
    input: CustomerReportQuery,
) -> CommandResult<ReportSnapshot<CustomerReport>> {
    let database = Arc::clone(storage.database()?);
    tauri::async_runtime::spawn_blocking(move || database.reporting_customer_ledger(input))
        .await
        .map_err(|_| Error::Storage)?
        .map_err(Into::into)
}

#[tauri::command]
pub async fn reporting_supplier_ledger(
    storage: State<'_, Storage>,
    input: SupplierReportQuery,
) -> CommandResult<ReportSnapshot<SupplierReport>> {
    let database = Arc::clone(storage.database()?);
    tauri::async_runtime::spawn_blocking(move || database.reporting_supplier_ledger(input))
        .await
        .map_err(|_| Error::Storage)?
        .map_err(Into::into)
}

#[tauri::command]
pub async fn reporting_inventory_ledger(
    storage: State<'_, Storage>,
    input: InventoryReportQuery,
) -> CommandResult<ReportSnapshot<InventoryReport>> {
    let database = Arc::clone(storage.database()?);
    tauri::async_runtime::spawn_blocking(move || database.reporting_inventory_ledger(input))
        .await
        .map_err(|_| Error::Storage)?
        .map_err(Into::into)
}

#[tauri::command]
pub async fn reporting_global_ledger(
    storage: State<'_, Storage>,
    input: GlobalLedgerQuery,
) -> CommandResult<ReportSnapshot<GlobalLedger>> {
    let database = Arc::clone(storage.database()?);
    tauri::async_runtime::spawn_blocking(move || database.reporting_global_ledger(input))
        .await
        .map_err(|_| Error::Storage)?
        .map_err(Into::into)
}

#[tauri::command]
pub async fn save_report_files(
    app: tauri::AppHandle,
    input: crate::report_files::ReportFiles,
) -> CommandResult<crate::report_files::SavedReport> {
    let root = app
        .path()
        .app_local_data_dir()
        .map_err(|_| Error::Storage)?
        .join("reports");
    tauri::async_runtime::spawn_blocking(move || crate::report_files::save(&root, input))
        .await
        .map_err(|_| Error::Storage)?
        .map_err(Into::into)
}
