mod historical;
pub(super) mod ledger;
mod opening_corrections;
pub(super) mod records;

use std::collections::BTreeSet;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{
    Database, EventAction, EventRequest, ReferencePrefix, WriteReceipt,
    accounting::normalized_text,
    opening_inventory::{Posting, stock},
    parse_revision,
    write::{append_event, correction_reason, receipt},
};
use crate::{
    Error, Result,
    calendar::{BusinessDate, CalendarDates},
    values::{MaterialQuantity, Money},
};

pub use historical::{HistoricalSupplierDraft, HistoricalSupplierPreview, HistoricalSupplierWrite};
pub(super) use ledger::guard_opening;
pub use ledger::replay::{SupplierAllocationChange, SupplierManualReplacement, SupplierReplay};
pub use ledger::{Advance, MaterialsOverview, Obligation, SupplierBalance, SupplierQuery};
pub use opening_corrections::{
    SupplierOpeningCorrectionDraft, SupplierOpeningCorrectionPreview,
    SupplierOpeningCorrectionWrite,
};
pub(super) use records::verify_state;
pub use records::{Allocation, MaterialLine, SupplierMaterialRecord, TransactionQuery};

const REQUEST_KIND: &str = "supplierMaterial";
const MAX_LINES: usize = 1000;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Purchase,
    Payment,
    AdvanceApplication,
    Consumption,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Purchase => "purchase",
            Self::Payment => "payment",
            Self::AdvanceApplication => "advanceApplication",
            Self::Consumption => "consumption",
        }
    }

    fn prefix(self) -> &'static str {
        match self {
            Self::Purchase => "MPUR",
            Self::Payment => "SPAY",
            Self::AdvanceApplication => "SADV",
            Self::Consumption => "MUSE",
        }
    }

    fn from_name(value: &str) -> Result<Self> {
        [
            Self::Purchase,
            Self::Payment,
            Self::AdvanceApplication,
            Self::Consumption,
        ]
        .into_iter()
        .find(|kind| kind.name() == value)
        .ok_or(Error::InvalidSnapshot)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QuantityLine {
    pub material_id: Uuid,
    pub unit_id: Uuid,
    pub quantity: MaterialQuantity,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PurchaseLine {
    pub material_id: Uuid,
    pub unit_id: Uuid,
    pub quantity: MaterialQuantity,
    pub unit_price: Option<Money>,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "mode", rename_all = "camelCase", deny_unknown_fields)]
pub enum Pricing {
    Individual,
    TotalOnly { total: Money },
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AllocationInput {
    pub obligation_id: Uuid,
    pub amount: Money,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(tag = "mode", rename_all = "camelCase", deny_unknown_fields)]
pub enum AllocationMode {
    #[default]
    Fifo,
    Manual {
        allocations: Vec<AllocationInput>,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Transaction {
    Purchase {
        supplier_id: Uuid,
        pricing: Pricing,
        lines: Vec<PurchaseLine>,
        notes: Option<String>,
    },
    Payment {
        supplier_id: Uuid,
        amount: Money,
        method: String,
        notes: Option<String>,
        #[serde(default)]
        allocation: AllocationMode,
    },
    AdvanceApplication {
        supplier_id: Uuid,
        payment_id: Uuid,
        purchase_id: Uuid,
        amount: Money,
        notes: Option<String>,
    },
    Consumption {
        lines: Vec<QuantityLine>,
        notes: Option<String>,
    },
}

impl Transaction {
    fn identity(&self) -> (Kind, Option<Uuid>) {
        match *self {
            Self::Purchase { supplier_id, .. } => (Kind::Purchase, Some(supplier_id)),
            Self::Payment { supplier_id, .. } => (Kind::Payment, Some(supplier_id)),
            Self::AdvanceApplication { supplier_id, .. } => {
                (Kind::AdvanceApplication, Some(supplier_id))
            }
            Self::Consumption { .. } => (Kind::Consumption, None),
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(
    tag = "operation",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Change {
    Post {
        transaction: Transaction,
    },
    Correct {
        event_id: Uuid,
        expected_revision: String,
        reason: String,
        transaction: Transaction,
    },
    Void {
        event_id: Uuid,
        expected_revision: String,
        reason: String,
    },
}

impl Change {
    fn action(&self) -> Result<EventAction> {
        Ok(match self {
            Self::Post { transaction } => EventAction::Post {
                prefix: ReferencePrefix::new(transaction.identity().0.prefix())?,
            },
            Self::Correct {
                event_id,
                expected_revision,
                reason,
                ..
            } => EventAction::Edit {
                event_id: *event_id,
                expected_revision: parse_revision(expected_revision)?,
                reason: correction_reason(reason)?.to_owned(),
            },
            Self::Void {
                event_id,
                expected_revision,
                reason,
            } => EventAction::Void {
                event_id: *event_id,
                expected_revision: parse_revision(expected_revision)?,
                reason: correction_reason(reason)?.to_owned(),
            },
        })
    }

    fn replacement(&self) -> Option<&Transaction> {
        match self {
            Self::Post { transaction } | Self::Correct { transaction, .. } => Some(transaction),
            Self::Void { .. } => None,
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SupplierMaterialDraft {
    pub business_date: BusinessDate,
    pub change: Change,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SupplierMaterialWrite {
    pub request_id: Uuid,
    pub expected_data_revision: String,
    #[serde(default)]
    pub allow_backdate: bool,
    #[serde(default)]
    pub confirm_shortage: bool,
    pub draft: SupplierMaterialDraft,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub data_revision: String,
    pub dates: CalendarDates,
    pub transaction: SupplierMaterialRecord,
    pub stock: stock::MaterialImpact,
    pub supplier_before: Option<SupplierBalance>,
    pub supplier_after: Option<SupplierBalance>,
}

#[derive(Debug, PartialEq, Eq)]
struct Effect {
    kind: Kind,
    supplier: Option<Uuid>,
    amount: Option<Money>,
    pricing: Option<&'static str>,
    method: Option<String>,
    notes: Option<String>,
    lines: Vec<MaterialLine>,
    allocations: Vec<Allocation>,
}

fn prepare(
    db: &Connection,
    draft: &SupplierMaterialDraft,
    revision: i64,
    event_id: Uuid,
    sequence: i64,
) -> Result<Effect> {
    prepare_material(db, draft, revision, event_id, sequence, false)
}

fn prepare_material(
    db: &Connection,
    draft: &SupplierMaterialDraft,
    revision: i64,
    event_id: Uuid,
    sequence: i64,
    historical: bool,
) -> Result<Effect> {
    let previous = match &draft.change {
        Change::Post { .. } => None,
        Change::Correct {
            expected_revision, ..
        }
        | Change::Void {
            expected_revision, ..
        } => {
            let previous = records::current(db, event_id, revision - 1)?;
            if previous.source.posting.revision != *expected_revision {
                return Err(Error::StaleRevision);
            }
            if previous.action == "void" {
                return Err(Error::EventUnavailable);
            }
            if !historical && previous.source.business_date != draft.business_date.to_string() {
                return Err(Error::SupplierDependency(
                    "Keep the original business date when correcting or voiding this record.",
                ));
            }
            Some(previous)
        }
    };
    let replacement = draft.change.replacement();
    let (kind, supplier) = replacement
        .map(Transaction::identity)
        .or_else(|| previous.as_ref().map(|row| (row.kind, row.supplier_id)))
        .ok_or(Error::Storage)?;
    if previous
        .as_ref()
        .is_some_and(|row| (row.kind, row.supplier_id) != (kind, supplier))
    {
        return Err(Error::InvalidInput(
            "Keep the transaction type and supplier when correcting a record.",
        ));
    }
    if let Some(id) = supplier {
        records::supplier_exists(
            db,
            id,
            revision,
            kind == Kind::Purchase && previous.is_none(),
        )?;
        if !historical {
            ledger::guard_later_finance(db, id, revision, draft.business_date, sequence)?;
        }
    }
    let mut effect = Effect {
        kind,
        supplier,
        amount: None,
        pricing: None,
        method: None,
        notes: None,
        lines: Vec::new(),
        allocations: Vec::new(),
    };
    let mut materials = BTreeSet::new();
    let mut add_line = |material, unit, quantity, price: Option<Money>, consumption| {
        records::check_material(db, material, unit, revision)?;
        if !materials.insert(material) || quantity <= MaterialQuantity::from_millionths(0) {
            return Err(Error::InvalidInput(
                "Enter positive quantities and select each material only once.",
            ));
        }
        let line_amount = price
            .map(|price| price.nonnegative()?.checked_times_material(quantity))
            .transpose()?;
        let quantity = if consumption {
            MaterialQuantity::from_millionths(-quantity.millionths())
        } else {
            quantity
        };
        effect.lines.push(MaterialLine {
            material_id: material,
            unit_id: unit,
            quantity,
            unit_price: price,
            line_amount,
        });
        Ok(())
    };
    let notes = match replacement {
        Some(Transaction::Purchase {
            pricing,
            lines,
            notes,
            ..
        }) => {
            line_count(lines.len())?;
            let individual = matches!(pricing, Pricing::Individual);
            for line in lines {
                if line.unit_price.is_some() != individual {
                    return Err(Error::InvalidInput(
                        "Enter all unit prices in individual mode and leave them empty in total-only mode.",
                    ));
                }
                add_line(
                    line.material_id,
                    line.unit_id,
                    line.quantity,
                    line.unit_price,
                    false,
                )?;
            }
            let total = match pricing {
                Pricing::Individual => effect
                    .lines
                    .iter()
                    .try_fold(Money::from_paisa(0), |total, line| {
                        total.checked_add(line.line_amount.ok_or(Error::Storage)?)
                    })?,
                Pricing::TotalOnly { total } => total.nonnegative()?,
            };
            effect.amount = Some(total);
            effect.pricing = Some(if individual {
                "individual"
            } else {
                "totalOnly"
            });
            notes
        }
        Some(Transaction::Consumption { lines, notes }) => {
            line_count(lines.len())?;
            for line in lines {
                add_line(line.material_id, line.unit_id, line.quantity, None, true)?;
            }
            notes
        }
        Some(Transaction::Payment {
            supplier_id,
            amount,
            method,
            notes,
            allocation,
        }) => {
            let amount = positive_amount(*amount)?;
            if !historical {
                let account = ledger::load(
                    db,
                    *supplier_id,
                    revision - 1,
                    Some((draft.business_date, sequence)),
                    Some(event_id),
                )?;
                effect.allocations = account.payment(event_id, revision, amount, allocation)?;
            }
            effect.amount = Some(amount);
            effect.method = Some(
                normalized_text(Some(method), 80)?
                    .ok_or(Error::InvalidInput("Enter the supplier payment method."))?
                    .to_owned(),
            );
            notes
        }
        Some(Transaction::AdvanceApplication {
            supplier_id,
            payment_id,
            purchase_id,
            amount,
            notes,
        }) => {
            let amount = positive_amount(*amount)?;
            if !historical {
                let account = ledger::load(
                    db,
                    *supplier_id,
                    revision - 1,
                    Some((draft.business_date, sequence)),
                    Some(event_id),
                )?;
                effect.allocations =
                    vec![account.apply_advance(*payment_id, *purchase_id, amount)?];
            }
            effect.amount = Some(amount);
            notes
        }
        None => return Ok(effect),
    };
    effect.notes = normalized_text(notes.as_deref(), 500)?.map(str::to_owned);
    Ok(effect)
}

fn line_count(count: usize) -> Result<()> {
    if !(1..=MAX_LINES).contains(&count) {
        return Err(Error::InvalidInput(
            "Enter between 1 and 1000 material lines.",
        ));
    }
    Ok(())
}

fn positive_amount(amount: Money) -> Result<Money> {
    if amount.paisa() <= 0 {
        return Err(Error::InvalidInput("Enter an amount greater than zero."));
    }
    Ok(amount)
}

fn event_request(
    draft: &SupplierMaterialDraft,
    request_id: Uuid,
    allow_backdate: bool,
) -> Result<EventRequest<()>> {
    Ok(EventRequest {
        request_id,
        business_date: draft.business_date,
        allow_backdate,
        action: draft.change.action()?,
        payload: (),
    })
}

fn posting(receipt: WriteReceipt) -> Result<Posting> {
    let event = receipt.event.ok_or(Error::Storage)?;
    Ok(Posting {
        event_id: event.event_id,
        reference: event.reference,
        revision: receipt.revision.to_string(),
    })
}

impl Database {
    pub fn preview_supplier_material(&self, draft: &SupplierMaterialDraft) -> Result<Preview> {
        let request = event_request(draft, Uuid::nil(), true)?;
        self.preview_event(&request, |tx, receipt| {
            let event = receipt.event.as_ref().ok_or(Error::Storage)?;
            let revision = receipt.revision;
            let effect = prepare(tx, draft, revision, event.event_id, event.sequence)?;
            records::save(
                tx,
                revision,
                &effect,
                &serde_json::json!({ "draft": draft }).to_string(),
            )?;
            let stock = stock::reconcile_material_transaction(tx, revision)?;
            let balances = |at| {
                effect
                    .supplier
                    .map(|id| ledger::load(tx, id, at, None, None)?.summary())
                    .transpose()
            };
            Ok(Preview {
                data_revision: (revision - 1).to_string(),
                dates: draft.business_date.calendars(),
                transaction: records::at_revision(tx, revision)?,
                stock,
                supplier_before: balances(revision - 1)?,
                supplier_after: balances(revision)?,
            })
        })
    }

    pub fn write_supplier_material(&self, input: &SupplierMaterialWrite) -> Result<Posting> {
        let expected = parse_revision(&input.expected_data_revision)?;
        let request = event_request(&input.draft, input.request_id, input.allow_backdate)?;
        let receipt = self.write_and_read(
            input.request_id,
            &(REQUEST_KIND, input),
            OffsetDateTime::now_utc,
            |tx, revision, now| {
                if expected != revision - 1 {
                    return Err(Error::StaleRevision);
                }
                input
                    .draft
                    .business_date
                    .validate_posting(now, input.allow_backdate)?;
                append_event(tx, revision, &request)?;
                let event = receipt(tx, revision)?.event.ok_or(Error::Storage)?;
                let effect = prepare(tx, &input.draft, revision, event.event_id, event.sequence)?;
                records::save(tx, revision, &effect, &serde_json::to_string(input)?)?;
                let stock = stock::reconcile_material_transaction(tx, revision)?;
                if !input.confirm_shortage && !stock.shortages.is_empty() {
                    return Err(Error::MaterialShortage);
                }
                Ok(())
            },
            receipt,
        )?;
        posting(receipt)
    }
}
