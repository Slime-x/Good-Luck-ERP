pub(super) mod history;
mod verify;

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{
    Database, EventAction, EventRequest, ReferencePrefix,
    accounting::{self, normalized_text, posting},
    opening_inventory::Posting,
    parse_revision,
    production::Department,
    revision,
    write::{append_event, correction_reason, receipt},
};
use crate::{
    Error, Result,
    calendar::{BusinessDate, CalendarDates},
    values::{Money, Pairs},
};

pub(super) use history::settlement_warning;
pub use history::{
    DepartmentCash, DepartmentSummary, FinancialSummary, PaymentHistoryQuery, PaymentHistoryRow,
    PaymentRecord, ProductionWageRow, SettlementRecord, SettlementSummary, SettlementWarning,
    WagePeriodQuery,
};
pub(super) use verify::verify_state;

const PAYMENT_PREFIX: &str = "WAGE";
const SETTLEMENT_PREFIX: &str = "WSET";
const REQUEST_KIND: &str = "department_wages";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum WageDepartment {
    Shoe,
    Upper,
    Packing,
}

impl WageDepartment {
    fn name(self) -> &'static str {
        match self {
            Self::Shoe => "shoe",
            Self::Upper => "upper",
            Self::Packing => "packing",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PaymentType {
    Ordinary,
    Partial,
    Advance,
}

impl PaymentType {
    fn name(self) -> &'static str {
        match self {
            Self::Ordinary => "ordinary",
            Self::Partial => "partial",
            Self::Advance => "advance",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WagePeriod {
    pub from_date: Option<BusinessDate>,
    pub through_date: Option<BusinessDate>,
}

impl WagePeriod {
    fn validate(&self) -> Result<()> {
        if matches!((self.from_date, self.through_date), (Some(a), Some(b)) if a > b) {
            return Err(Error::InvalidInput("The start date is after the end date."));
        }
        Ok(())
    }

    fn bounds(&self) -> (Option<String>, Option<String>) {
        (
            self.from_date.map(|date| date.to_string()),
            self.through_date.map(|date| date.to_string()),
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CoveredPeriod {
    pub from_date: BusinessDate,
    pub through_date: BusinessDate,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PaymentDetails {
    pub amount: Money,
    pub payment_type: PaymentType,
    pub notes: Option<String>,
    pub covered_period: Option<CoveredPeriod>,
}

impl PaymentDetails {
    fn normalized(&self, department: WageDepartment) -> Result<Self> {
        if self.amount.paisa() <= 0 {
            return Err(Error::InvalidInput(
                "Enter a positive actual payment amount.",
            ));
        }
        if let Some(period) = &self.covered_period
            && (department != WageDepartment::Packing || period.from_date > period.through_date)
        {
            return Err(Error::InvalidInput(
                "Enter a valid covered period for packing.",
            ));
        }
        Ok(Self {
            notes: normalized_text(self.notes.as_deref(), 500)?.map(str::to_owned),
            ..self.clone()
        })
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(
    tag = "mode",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum CoverageSelection {
    Records { event_ids: Vec<Uuid> },
    Period { period: CoveredPeriod },
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(
    tag = "operation",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum WageChange {
    Payment {
        department: WageDepartment,
        payment: PaymentDetails,
    },
    CorrectPayment {
        event_id: Uuid,
        expected_revision: String,
        reason: String,
        payment: PaymentDetails,
    },
    ReversePayment {
        event_id: Uuid,
        expected_revision: String,
        reason: String,
    },
    Settle {
        department: Department,
        selection: CoverageSelection,
        payment_id: Option<Uuid>,
    },
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WageDraft {
    pub business_date: BusinessDate,
    pub change: WageChange,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WageWrite {
    pub request_id: Uuid,
    pub expected_data_revision: String,
    pub confirmed: bool,
    #[serde(default)]
    pub allow_backdate: bool,
    pub draft: WageDraft,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WagePreview {
    pub data_revision: String,
    pub dates: CalendarDates,
    pub effect: WageEffect,
}

#[derive(Debug, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum WageEffect {
    Payment {
        department: WageDepartment,
        previous: Option<history::PaymentVersion>,
        replacement: Option<PaymentDetails>,
    },
    Settlement {
        department: Department,
        payment: Option<history::PaymentVersion>,
        production: Vec<ProductionWageRow>,
        total_pairs: Pairs,
    },
}

fn prepare(db: &Connection, draft: &WageDraft, at: i64) -> Result<(EventAction, WageEffect)> {
    let date = draft.business_date;
    Ok(match &draft.change {
        WageChange::Payment {
            department,
            payment,
        } => (
            EventAction::Post {
                prefix: ReferencePrefix::new(PAYMENT_PREFIX)?,
            },
            WageEffect::Payment {
                department: *department,
                previous: None,
                replacement: Some(payment.normalized(*department)?),
            },
        ),
        WageChange::CorrectPayment {
            event_id,
            expected_revision,
            reason,
            payment,
        } => {
            let (expected_revision, previous) =
                correction_target(db, *event_id, expected_revision, at)?;
            let department = previous.department;
            let replacement = payment.normalized(department)?;
            if replacement == previous.payment && date.to_string() == previous.source.business_date
            {
                return Err(Error::InvalidInput("Change the payment before confirming."));
            }
            (
                EventAction::Edit {
                    event_id: *event_id,
                    expected_revision,
                    reason: correction_reason(reason)?.to_owned(),
                },
                WageEffect::Payment {
                    department,
                    previous: Some(previous),
                    replacement: Some(replacement),
                },
            )
        }
        WageChange::ReversePayment {
            event_id,
            expected_revision,
            reason,
        } => {
            let (expected_revision, previous) =
                correction_target(db, *event_id, expected_revision, at)?;
            if date.to_string() != previous.source.business_date {
                return Err(Error::InvalidInput(
                    "Reverse the erroneous payment on its current payment date.",
                ));
            }
            (
                EventAction::Void {
                    event_id: *event_id,
                    expected_revision,
                    reason: correction_reason(reason)?.to_owned(),
                },
                WageEffect::Payment {
                    department: previous.department,
                    previous: Some(previous),
                    replacement: None,
                },
            )
        }
        WageChange::Settle {
            department,
            selection,
            payment_id,
        } => {
            let payment = payment_id
                .map(|id| history::payment_at(db, id, at))
                .transpose()?;
            if payment.as_ref().is_some_and(|payment| {
                payment.reversed
                    || payment.department.name() != department.name()
                    || payment.source.business_date > date.to_string()
            }) {
                return Err(Error::InvalidInput(
                    "Select an effective payment from the same department on or before the settlement date.",
                ));
            }
            let production = history::select_coverage(db, *department, selection, date, at)?;
            let total_pairs = production
                .iter()
                .try_fold(Pairs::from_pairs(0), |total, row| {
                    total.checked_add(row.pairs)
                })?;
            (
                EventAction::Post {
                    prefix: ReferencePrefix::new(SETTLEMENT_PREFIX)?,
                },
                WageEffect::Settlement {
                    department: *department,
                    payment,
                    production,
                    total_pairs,
                },
            )
        }
    })
}

fn correction_target(
    db: &Connection,
    event_id: Uuid,
    expected: &str,
    at: i64,
) -> Result<(i64, history::PaymentVersion)> {
    let expected = parse_revision(expected)?;
    let previous = history::payment_at(db, event_id, at)?;
    if previous.reversed {
        return Err(Error::EventUnavailable);
    }
    if previous.source.posting.revision != expected.to_string() {
        return Err(Error::StaleRevision);
    }
    Ok((expected, previous))
}

impl Database {
    pub fn preview_wage(&self, draft: &WageDraft) -> Result<WagePreview> {
        let db = self.connection()?;
        draft
            .business_date
            .validate_posting(OffsetDateTime::now_utc(), true)?;
        let current = revision(&db)?;
        let (_, effect) = prepare(&db, draft, current.checked_add(1).ok_or(Error::Overflow)?)?;
        Ok(WagePreview {
            data_revision: current.to_string(),
            dates: draft.business_date.calendars(),
            effect,
        })
    }

    pub fn write_wage(&self, input: &WageWrite) -> Result<Posting> {
        if !input.confirmed {
            return Err(Error::InvalidInput(
                "Review and confirm the wage transaction.",
            ));
        }
        let expected = parse_revision(&input.expected_data_revision)?;
        let receipt = self.write_and_read(
            input.request_id,
            &(REQUEST_KIND, input),
            OffsetDateTime::now_utc,
            |tx, revision, now| {
                if revision - 1 != expected {
                    return Err(Error::StaleRevision);
                }
                input
                    .draft
                    .business_date
                    .validate_posting(now, input.allow_backdate)?;
                let (action, effect) = prepare(tx, &input.draft, revision)?;
                append_event(
                    tx,
                    revision,
                    &EventRequest {
                        request_id: input.request_id,
                        business_date: input.draft.business_date,
                        allow_backdate: input.allow_backdate,
                        action,
                        payload: (),
                    },
                )?;
                save(tx, revision, effect, &serde_json::to_string(input)?)
            },
            receipt,
        )?;
        posting(receipt)
    }
}

fn save(db: &Connection, revision: i64, effect: WageEffect, request: &str) -> Result<()> {
    match effect {
        WageEffect::Payment {
            department,
            previous,
            replacement,
        } => {
            let effective = replacement.is_some();
            let payment = replacement
                .or_else(|| previous.map(|row| row.payment))
                .ok_or(Error::Storage)?;
            let (from, through) = payment
                .covered_period
                .as_ref()
                .map_or((None, None), |period| {
                    (
                        Some(period.from_date.to_string()),
                        Some(period.through_date.to_string()),
                    )
                });
            db.execute(
                "INSERT INTO wage_payments VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    revision,
                    department.name(),
                    if effective { payment.amount.paisa() } else { 0 },
                    payment.payment_type.name(),
                    payment.notes,
                    from,
                    through,
                    request
                ],
            )?;
        }
        WageEffect::Settlement {
            department,
            payment,
            production,
            ..
        } => {
            let payment_revision = payment
                .map(|row| parse_revision(&row.source.posting.revision))
                .transpose()?;
            db.execute(
                "INSERT INTO wage_settlements VALUES (?1, ?2, ?3, ?4)",
                params![revision, department.name(), payment_revision, request],
            )?;
            let mut insert = db.prepare("INSERT INTO wage_settlement_coverage VALUES (?1, ?2)")?;
            for row in production {
                insert.execute(params![
                    parse_revision(&row.source.posting.revision)?,
                    revision
                ])?;
            }
        }
    }
    Ok(())
}
