mod activity;
pub use activity::PeriodMargin;
pub(super) use activity::{
    PeriodSums, activity_rows, financial_period, read_report, report_period,
};
mod corrections;
pub(in crate::db) mod date_corrections;
mod financial_corrections;
mod history;
mod ledger;
pub(super) mod return_effects;
mod verify;

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    Database, EventAction, EventRequest, ReferencePrefix, WriteReceipt, opening_inventory::Posting,
    parse_revision,
};
use crate::{
    Error, Result,
    calendar::{BusinessDate, CalendarDates},
    values::{Money, MoneyTotal},
};

pub(in crate::db) use activity::dispatch_effects;
pub use activity::{
    ActivityKind, ActivityRow, Balance, CustomerLedger, CustomerLedgerQuery,
    DispatchAccountEffects, PeriodTotals,
};
pub use corrections::{
    ReceiptMetadataCorrection, ReceiptMetadataDraft, ReceiptMetadataPreview, ReceiptMetadataWrite,
};
pub use date_corrections::{
    ReceiptDateCorrectionDraft, ReceiptDateCorrectionPreview, ReceiptDateCorrectionWrite,
};
pub(super) use financial_corrections::replay_relation;
pub(super) use financial_corrections::verify as verify_financial_corrections;
pub use financial_corrections::{
    AdvanceAmendment, AdvanceSource, CustomerReplay, ManualReplacement, ReceiptCashCorrectionDraft,
    ReceiptCashCorrectionPreview, ReceiptCashCorrectionWrite, ReturnCreditAmendment,
};
pub(in crate::db) use financial_corrections::{
    DispatchFundingReview, RevisedDispatch, record_dispatch_replay, replay_dispatch,
    replay_dispatch_cancellation, replay_new_dispatch, replay_opening, replay_refund_correction,
    replay_return_void, verify_dispatch_replay,
};
pub use history::{ReceiptHistoryQuery, ReceiptHistoryRow};
pub use ledger::{CustomerAccount, Obligation, ObligationKind};
pub(super) use verify::verify_state;

const PREFIX: &str = "P";
const ZERO: Money = Money::from_paisa(0);
const RECONCILE_DATE: &str = "This date would affect later customer accounting. Check the actual business date and the later dispatch, receipt, return and refund references. If the date is correct, keep the entry unposted for reconciliation under CORR-01.";

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReceiptDraft {
    pub customer_id: Uuid,
    pub business_date: String,
    pub cash: Money,
    pub method: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub allocation: AllocationMode,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(tag = "mode", rename_all = "camelCase", deny_unknown_fields)]
pub enum AllocationMode {
    #[default]
    Fifo,
    Manual {
        lines: Vec<AllocationInput>,
    },
    Settlement {
        lines: Vec<AllocationInput>,
    },
}

impl AllocationMode {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Fifo => "fifo",
            Self::Manual { .. } => "manual",
            Self::Settlement { .. } => "settlement",
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AllocationInput {
    pub obligation_id: Uuid,
    pub cash: Money,
    pub waiver: Money,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReceiptWrite {
    pub request_id: Uuid,
    pub expected_data_revision: String,
    #[serde(default)]
    pub allow_backdate: bool,
    #[serde(default)]
    pub confirm_waiver: bool,
    pub draft: ReceiptDraft,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Margin {
    pub known: MoneyTotal,
    pub unknown_cash: Money,
    pub unknown_waiver: Money,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Allocation {
    pub obligation_id: Uuid,
    pub reference: String,
    pub cash: Money,
    pub waiver: Money,
    pub outstanding_after: Money,
    pub realised_margin: Option<Money>,
    #[serde(skip)]
    waiver_margin: Money,
    #[serde(skip)]
    receipt_revision: Option<i64>,
    #[serde(skip)]
    target_revision: i64,
    #[serde(skip)]
    target_kind: ObligationKind,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptPreview {
    pub data_revision: String,
    pub dates: CalendarDates,
    pub customer_id: Uuid,
    pub actual_cash: Money,
    pub outstanding_before: Money,
    pub outstanding_after: Money,
    pub allocated_cash: Money,
    pub waived: Money,
    pub new_advance: Money,
    pub available_advance_after: Money,
    pub realised_margin: Margin,
    pub waiver_margin_effect: MoneyTotal,
    pub eligible_obligations: Vec<Obligation>,
    pub allocations: Vec<Allocation>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptRecord {
    pub posting: Posting,
    pub event_revision: String,
    pub effective_dates: CalendarDates,
    pub posted_at_utc: String,
    pub method: Option<String>,
    pub notes: Option<String>,
    pub allocation_mode: &'static str,
    pub accounting: ReceiptPreview,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptOptions {
    pub outstanding: Money,
    pub available_advance: Money,
    pub eligible_obligations: Vec<Obligation>,
}

impl ReceiptDraft {
    fn request<P>(
        &self,
        request_id: Uuid,
        allow_backdate: bool,
        payload: P,
    ) -> Result<EventRequest<P>> {
        Ok(EventRequest {
            request_id,
            business_date: self.business_date.parse()?,
            allow_backdate,
            action: EventAction::Post {
                prefix: ReferencePrefix::new(PREFIX)?,
            },
            payload,
        })
    }
}

impl Database {
    pub fn preview_customer_receipt(&self, draft: &ReceiptDraft) -> Result<ReceiptPreview> {
        let request = draft.request(Uuid::nil(), true, ())?;
        self.preview_event(&request, |tx, receipt| {
            validate_customer(tx, draft.customer_id)?;
            let preview = prepare(tx, receipt.revision, request.business_date, draft)?;
            save(tx, receipt.revision, draft, &preview)?;
            Ok(preview)
        })
    }

    pub fn write_customer_receipt(&self, input: &ReceiptWrite) -> Result<Posting> {
        let expected = parse_revision(&input.expected_data_revision)?;
        let request = input
            .draft
            .request(input.request_id, input.allow_backdate, input)?;
        let receipt = self.write_event(&request, |tx, receipt, request| {
            if receipt.revision - 1 != expected {
                return Err(Error::StaleRevision);
            }
            validate_customer(tx, input.draft.customer_id)?;
            let preview = prepare(tx, receipt.revision, request.business_date, &input.draft)?;
            if preview.waived > ZERO && !input.confirm_waiver {
                return Err(Error::InvalidInput(
                    "Review and confirm the debt waiver before posting.",
                ));
            }
            save(tx, receipt.revision, &input.draft, &preview)
        })?;
        posting(receipt)
    }

    pub fn customer_account(&self, customer_id: Uuid) -> Result<CustomerAccount> {
        let db = self.connection()?;
        validate_customer(&db, customer_id)?;
        ledger::account(&db, customer_id, None)
    }

    pub fn customer_ledger(&self, input: CustomerLedgerQuery) -> Result<CustomerLedger> {
        let db = self.connection()?;
        validate_customer(&db, input.customer_id)?;
        activity::read(&db, input)
    }

    pub fn receipt_options(
        &self,
        customer_id: Uuid,
        business_date: &str,
    ) -> Result<ReceiptOptions> {
        let date = business_date.parse::<BusinessDate>()?;
        let db = self.connection()?;
        validate_customer(&db, customer_id)?;
        let obligations = ledger::obligations(&db, customer_id, None)?;
        let outstanding = ledger::outstanding(&obligations)?;
        let funding = ledger::funding(&db, customer_id, None)?;
        Ok(ReceiptOptions {
            outstanding,
            available_advance: ledger::available(&funding)?,
            eligible_obligations: eligible_at(obligations, &date.to_string()),
        })
    }

    pub fn customer_receipt_history(
        &self,
        input: ReceiptHistoryQuery,
    ) -> Result<Vec<ReceiptHistoryRow>> {
        let db = self.connection()?;
        history::list(&db, input)
    }

    pub fn customer_receipt(&self, event_id: Uuid) -> Result<ReceiptRecord> {
        let db = self.connection()?;
        let revision = db
            .query_row(
                "SELECT r.revision FROM customer_receipts AS r JOIN audit_log AS a USING (revision)
             WHERE a.event_id = ?1",
                [event_id.to_string()],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(Error::EventUnavailable)?;
        let mut record = verify::read_receipt(&db, revision)?;
        let metadata = corrections::effective(&db, revision)?;
        record.method = metadata.method;
        record.notes = metadata.notes;
        let date = date_corrections::effective_date_expression(&db, "a", "1")?;
        let (date, current): (String, i64) = db.query_row(
            &format!(
                "SELECT {date}, (SELECT max(revision) FROM audit_log WHERE event_id=a.event_id)
                      FROM audit_log AS a WHERE a.revision=?1"
            ),
            [revision],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        record.effective_dates = date.parse::<BusinessDate>()?.calendars();
        record.event_revision = current.to_string();
        Ok(record)
    }
}

pub(super) fn posting(receipt: WriteReceipt) -> Result<Posting> {
    let event = receipt.event.ok_or(Error::Storage)?;
    Ok(Posting {
        event_id: event.event_id,
        reference: event.reference,
        revision: receipt.revision.to_string(),
    })
}

pub(super) fn validate_customer(db: &Connection, customer: Uuid) -> Result<()> {
    let exists: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM customers WHERE id = ?1)",
        [customer.to_string()],
        |row| row.get(0),
    )?;
    if !exists {
        return Err(Error::MasterUnavailable);
    }
    Ok(())
}

pub(super) fn normalized_text(value: Option<&str>, max: usize) -> Result<Option<&str>> {
    let value = value.map(str::trim).filter(|value| !value.is_empty());
    if value.is_some_and(|value| value.chars().count() > max || value.contains('\0')) {
        return Err(Error::InvalidInput(
            "Enter a payment method of at most 80 characters and notes of at most 500 characters.",
        ));
    }
    Ok(value)
}

fn prepare(
    db: &Connection,
    revision: i64,
    date: BusinessDate,
    draft: &ReceiptDraft,
) -> Result<ReceiptPreview> {
    let cash = draft.cash.nonnegative()?;
    let settlement = matches!(draft.allocation, AllocationMode::Settlement { .. });
    let method = normalized_text(draft.method.as_deref(), 80)?;
    normalized_text(draft.notes.as_deref(), 500)?;
    if cash > ZERO && method.is_none() {
        return Err(Error::InvalidInput(
            "Enter the method used for the cash received.",
        ));
    }
    if cash == ZERO && (!settlement || method.is_some()) {
        return Err(Error::InvalidInput(
            "Enter a positive receipt amount, or record a waiver without a payment method.",
        ));
    }
    let dates = date.calendars();
    let customer = draft.customer_id;
    let obligations = ledger::obligations(db, customer, Some(revision))?;
    let has_later_dispatch = obligations
        .iter()
        .any(|row| row.kind == ObligationKind::Dispatch && row.business_date > dates.ad);
    let funding = ledger::funding(db, customer, Some(revision))?;
    if later_accounting(db, customer, revision, &dates.ad)? {
        return Err(Error::InvalidInput(RECONCILE_DATE));
    }
    let eligible = eligible_at(obligations, &dates.ad);
    let eligible_due = ledger::outstanding(&eligible)?;
    let allocations = match &draft.allocation {
        AllocationMode::Fifo => fifo(&eligible, cash, revision)?,
        AllocationMode::Manual { lines } | AllocationMode::Settlement { lines } => {
            manual(&eligible, lines, settlement, revision)?
        }
    };
    let (allocated_cash, waived, realised_margin) = summarize(&allocations)?;
    let waiver_margin_effect = MoneyTotal::from_paisa(
        allocations
            .iter()
            .map(|row| i128::from(row.waiver_margin.paisa()))
            .sum(),
    );
    if settlement {
        if waived == ZERO || allocated_cash != cash {
            return Err(Error::InvalidInput(
                "Enter a positive waiver and allocate the full settlement payment to eligible debt.",
            ));
        }
    } else if allocated_cash != cash.min(eligible_due) {
        return Err(Error::InvalidInput(
            "Allocate the full eligible portion of the receipt. Only cash exceeding eligible debt becomes an advance.",
        ));
    }
    let new_advance = cash.checked_sub(allocated_cash)?;
    if has_later_dispatch && new_advance > ZERO {
        return Err(Error::InvalidInput(RECONCILE_DATE));
    }
    Ok(ReceiptPreview {
        data_revision: (revision - 1).to_string(),
        dates,
        customer_id: customer,
        actual_cash: cash,
        outstanding_before: eligible_due,
        outstanding_after: eligible_due
            .checked_sub(allocated_cash)?
            .checked_sub(waived)?,
        allocated_cash,
        waived,
        new_advance,
        available_advance_after: ledger::available(&funding)?.checked_add(new_advance)?,
        realised_margin,
        waiver_margin_effect,
        eligible_obligations: eligible,
        allocations,
    })
}

fn eligible_at(obligations: Vec<Obligation>, date: &str) -> Vec<Obligation> {
    obligations
        .into_iter()
        .filter(|row| row.business_date.as_str() <= date && row.outstanding > ZERO)
        .collect()
}

fn fifo(eligible: &[Obligation], cash: Money, revision: i64) -> Result<Vec<Allocation>> {
    let mut remaining = cash;
    let mut allocations = Vec::new();
    for row in eligible {
        if remaining == ZERO {
            break;
        }
        let applied = remaining.min(row.outstanding);
        allocations.push(row.allocate(Some(revision), applied, ZERO)?);
        remaining = remaining.checked_sub(applied)?;
    }
    Ok(allocations)
}

fn manual(
    eligible: &[Obligation],
    lines: &[AllocationInput],
    settlement: bool,
    revision: i64,
) -> Result<Vec<Allocation>> {
    let by_id: HashMap<_, _> = eligible.iter().map(|row| (row.event_id, row)).collect();
    let mut seen = HashSet::new();
    lines.iter().map(|line| {
        let row = by_id.get(&line.obligation_id).ok_or(Error::InvalidInput(
            "Select an unpaid obligation belonging to this customer and dated on or before this payment.",
        ))?;
        if !seen.insert(line.obligation_id) {
            return Err(Error::InvalidInput("Enter each obligation only once."));
        }
        let cash = line.cash.nonnegative()?;
        let waiver = line.waiver.nonnegative()?;
        if waiver > ZERO && !settlement {
            return Err(Error::InvalidInput("Record debt waivers through a settlement."));
        }
        row.allocate((cash > ZERO).then_some(revision), cash, waiver)
    }).collect()
}

fn summarize(allocations: &[Allocation]) -> Result<(Money, Money, Margin)> {
    let mut cash = ZERO;
    let mut waived = ZERO;
    let mut known = 0_i128;
    let mut unknown_cash = ZERO;
    let mut unknown_waiver = ZERO;
    for row in allocations {
        cash = cash.checked_add(row.cash)?;
        waived = waived.checked_add(row.waiver)?;
        if let Some(margin) = row.realised_margin {
            known += i128::from(margin.paisa());
        } else {
            unknown_cash = unknown_cash.checked_add(row.cash)?;
            unknown_waiver = unknown_waiver.checked_add(row.waiver)?;
        }
    }
    Ok((
        cash,
        waived,
        Margin {
            known: MoneyTotal::from_paisa(known),
            unknown_cash,
            unknown_waiver,
        },
    ))
}

fn later_accounting(db: &Connection, customer: Uuid, revision: i64, date: &str) -> Result<bool> {
    if crate::db::migration::version(db)? >= 10 {
        let later: bool = db.query_row(
            "SELECT EXISTS (
                SELECT 1 FROM customer_returns AS r JOIN audit_log AS a USING (revision)
                WHERE r.customer_id = ?1 AND r.revision < ?2 AND a.business_date > ?3
             ) OR EXISTS (
                SELECT 1 FROM customer_refunds AS f JOIN customer_returns AS r ON r.revision = f.return_revision
                JOIN audit_log AS a ON a.revision = f.revision
                WHERE r.customer_id = ?1 AND f.revision < ?2 AND a.business_date > ?3
             )", params![customer.to_string(), revision, date], |row| row.get(0),
        )?;
        if later {
            return Ok(true);
        }
    }
    let effective = date_corrections::effective_date_expression(db, "a", "c.revision < ?2")?;
    Ok(db.query_row(
        &format!(
            "SELECT EXISTS (
            SELECT 1 FROM customer_receipts AS r JOIN audit_log AS a USING (revision)
            WHERE r.customer_id = ?1 AND r.revision < ?2 AND {effective} > ?3
        ) OR EXISTS (
            SELECT 1 FROM customer_allocations AS x JOIN audit_log AS a USING (revision)
            WHERE x.customer_id = ?1 AND x.revision < ?2
                AND x.dispatch_revision = x.revision AND a.business_date > ?3
        )"
        ),
        params![customer.to_string(), revision, date],
        |row| row.get(0),
    )?)
}

fn save(
    db: &Connection,
    revision: i64,
    draft: &ReceiptDraft,
    preview: &ReceiptPreview,
) -> Result<()> {
    db.execute(
        "INSERT INTO customer_receipts (revision, customer_id, cash_paisa, method, notes, mode)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            revision,
            draft.customer_id.to_string(),
            draft.cash.paisa(),
            normalized_text(draft.method.as_deref(), 80)?,
            normalized_text(draft.notes.as_deref(), 500)?,
            draft.allocation.as_str()
        ],
    )?;
    save_allocations(db, revision, draft.customer_id, &preview.allocations)?;
    db.execute(
        "INSERT INTO customer_receipt_audit (revision, snapshot)
         SELECT revision, snapshot FROM customer_receipt_audit_state WHERE revision = ?1",
        [revision],
    )?;
    ledger::account(db, draft.customer_id, None)?;
    Ok(())
}

fn save_allocations(
    db: &Connection,
    revision: i64,
    customer: Uuid,
    allocations: &[Allocation],
) -> Result<()> {
    let customer = customer.to_string();
    let mut insert = db.prepare(
        "INSERT INTO customer_allocations
         (revision, position, customer_id, receipt_revision, opening_revision, dispatch_revision,
          cash_paisa, waiver_paisa, realised_margin_paisa) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
    )?;
    for (index, allocation) in allocations.iter().enumerate() {
        let (opening, dispatch) = match allocation.target_kind {
            ObligationKind::Opening => (Some(allocation.target_revision), None),
            ObligationKind::Dispatch => (None, Some(allocation.target_revision)),
        };
        insert.execute(params![
            revision,
            i64::try_from(index + 1).map_err(|_| Error::Overflow)?,
            customer,
            allocation.receipt_revision,
            opening,
            dispatch,
            allocation.cash.paisa(),
            allocation.waiver.paisa(),
            allocation.realised_margin.map(Money::paisa)
        ])?;
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdvanceApplication {
    pub receipt_id: Uuid,
    pub receipt_reference: String,
    pub receipt_date: String,
    pub cash: Money,
    pub realised_margin: Money,
}

pub(super) struct DispatchAdvances {
    pub applications: Vec<AdvanceApplication>,
    pub applied: Money,
    pub remaining: Money,
    effects: Vec<Allocation>,
}

impl DispatchAdvances {
    pub(super) fn save(&self, db: &Connection, revision: i64, customer: Uuid) -> Result<()> {
        save_allocations(db, revision, customer, &self.effects)?;
        ledger::account(db, customer, None)?;
        Ok(())
    }
}

pub(super) fn dispatch_advances(
    db: &Connection,
    customer: Uuid,
    mut target: Obligation,
    override_amount: Option<Money>,
) -> Result<DispatchAdvances> {
    let revision = target.revision;
    let funding = ledger::funding(db, customer, Some(revision))?;
    if later_accounting(db, customer, revision, &target.business_date)?
        || ledger::obligations(db, customer, Some(revision))?
            .iter()
            .any(|row| row.business_date > target.business_date)
    {
        return Err(Error::InvalidInput(RECONCILE_DATE));
    }
    let available = ledger::available(&funding)?;
    let limit = available.min(target.face);
    let applied = override_amount
        .map(Money::nonnegative)
        .transpose()?
        .unwrap_or(limit);
    if applied > limit {
        return Err(Error::InvalidInput(
            "Apply no more than the available advance or the dispatch value.",
        ));
    }
    let mut applications = Vec::new();
    let mut effects = Vec::new();
    let mut left = applied;
    for source in funding {
        if left == ZERO {
            break;
        }
        let cash = source.available.min(left);
        if cash == ZERO {
            continue;
        }
        let allocation = target.allocate(Some(source.revision), cash, ZERO)?;
        target.allocated_cash = target.allocated_cash.checked_add(cash)?;
        target.outstanding = allocation.outstanding_after;
        left = left.checked_sub(cash)?;
        applications.push(AdvanceApplication {
            receipt_id: source.event_id,
            receipt_reference: source.reference,
            receipt_date: source.business_date,
            cash,
            realised_margin: allocation.realised_margin.ok_or(Error::Storage)?,
        });
        effects.push(allocation);
    }
    Ok(DispatchAdvances {
        applications,
        applied,
        remaining: available.checked_sub(applied)?,
        effects,
    })
}

pub(super) fn dispatch_account(
    db: &Connection,
    customer: Uuid,
    before: Option<i64>,
) -> Result<CustomerAccount> {
    ledger::account(db, customer, before)
}

pub(super) fn guard_opening(db: &Connection, customer: Uuid) -> Result<()> {
    if crate::db::migration::version(db)? >= 10
        && db.query_row(
            "SELECT EXISTS (SELECT 1 FROM customer_return_obligation_effects
          WHERE customer_id = ?1 AND opening_revision IS NOT NULL)",
            [customer.to_string()],
            |row| row.get::<_, bool>(0),
        )?
    {
        return Err(Error::InvalidInput(
            "Return credits depend on this opening balance. Keep the opening as posted and record the opening and return references for reconciliation under CORR-01.",
        ));
    }
    if db.query_row(
        "SELECT EXISTS (SELECT 1 FROM customer_receipts WHERE customer_id = ?1)",
        [customer.to_string()],
        |row| row.get::<_, bool>(0),
    )? {
        return Err(Error::InvalidInput(
            "This customer already has receipts or waivers. Keep the opening as posted and record the opening and payment references for reconciliation under CORR-01.",
        ));
    }
    Ok(())
}
