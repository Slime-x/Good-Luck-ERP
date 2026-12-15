use std::sync::Arc;

use good_luck_footwear_erp::{
    Error,
    calendar::{BusinessDate, Calendar, CalendarDates, supported_dates},
    db::{
        Database, DatabaseStatus, FiscalPolicy, Snapshot,
        accounting::{
            CustomerAccount, CustomerLedger, CustomerLedgerQuery, ReceiptDraft,
            ReceiptHistoryQuery, ReceiptHistoryRow, ReceiptOptions, ReceiptPreview, ReceiptRecord,
            ReceiptWrite,
        },
        dispatch::{
            ArticleDispatch, CustomerDispatchView, DispatchDraft, DispatchHistoryRow,
            DispatchPreview, DispatchPricing, DispatchPricingQuery, DispatchRange, DispatchRecord,
            DispatchWrite,
        },
        master::{MasterHistory, MasterList, MasterRecord, MasterWrite, Photograph},
        opening_inventory::{
            FinishedBalance, InventoryState, OpeningAccount, OpeningInventoryWrite, Posting,
            StockQuery,
        },
        production::{
            ProductionDraft, ProductionHistory, ProductionPreview, ProductionQuery, ProductionWrite,
        },
    },
};
use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;

pub struct Storage(pub Result<Arc<Database>, CommandError>);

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
