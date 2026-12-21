pub(super) mod history;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    Database, EventAction, EventRequest, ReferencePrefix, WriteReceipt,
    opening_inventory::{
        Posting,
        stock::{InventoryTarget, StockItem, reconcile_production},
    },
    parse_revision,
    wages::{SettlementWarning, settlement_warning},
    write::correction_reason,
};
use crate::{Error, Result, values::Pairs};

pub use super::opening_inventory::stock::{CartonShortage, ProductionImpact};
pub use history::{ProductionHistory, ProductionQuery};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Department {
    Shoe,
    Upper,
}

impl Department {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Shoe => "shoe",
            Self::Upper => "upper",
        }
    }

    fn prefix(self) -> &'static str {
        match self {
            Self::Shoe => "SHOE",
            Self::Upper => "UPPER",
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProductionLine {
    pub article_id: Uuid,
    pub colour_id: Uuid,
    pub pairs: Pairs,
}

#[derive(Deserialize, Serialize)]
#[serde(
    tag = "operation",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ProductionChange {
    Post {
        total_pairs: Option<Pairs>,
        lines: Vec<ProductionLine>,
    },
    Edit {
        event_id: Uuid,
        expected_revision: String,
        reason: String,
        total_pairs: Option<Pairs>,
        lines: Vec<ProductionLine>,
    },
    Void {
        event_id: Uuid,
        expected_revision: String,
        reason: String,
    },
}

impl ProductionChange {
    fn action(&self, department: Department) -> Result<EventAction> {
        Ok(match self {
            Self::Post { .. } => EventAction::Post {
                prefix: ReferencePrefix::new(department.prefix())?,
            },
            Self::Edit {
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

    fn lines(&self) -> Result<(Pairs, &[ProductionLine])> {
        let (declared, lines) = match self {
            Self::Post { total_pairs, lines }
            | Self::Edit {
                total_pairs, lines, ..
            } => (total_pairs, lines),
            Self::Void { .. } => return Ok((Pairs::from_pairs(0), &[])),
        };
        if lines.is_empty() {
            return Err(Error::InvalidInput("Enter at least one production line."));
        }
        let mut total = Pairs::from_pairs(0);
        for line in lines {
            if line.pairs.pairs() <= 0 {
                return Err(Error::InvalidInput(
                    "Enter a positive number of pairs on every production line.",
                ));
            }
            total = total.checked_add(line.pairs)?;
        }
        if declared.is_some_and(|declared| declared != total) {
            return Err(Error::InvalidInput(
                "The daily total must equal the sum of the production lines.",
            ));
        }
        Ok((total, lines))
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProductionDraft {
    pub department: Department,
    pub business_date: String,
    pub change: ProductionChange,
}

impl ProductionDraft {
    fn request<P>(
        &self,
        request_id: Uuid,
        allow_backdate: bool,
        payload: P,
    ) -> Result<EventRequest<P>> {
        Ok(EventRequest {
            request_id,
            allow_backdate,
            payload,
            business_date: self.business_date.parse()?,
            action: self.change.action(self.department)?,
        })
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProductionWrite {
    pub request_id: Uuid,
    pub expected_data_revision: String,
    #[serde(default)]
    pub allow_backdate: bool,
    #[serde(default)]
    pub allow_carton_shortage: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub confirm_settled_correction: bool,
    pub draft: ProductionDraft,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductionPreview {
    pub data_revision: String,
    pub total_pairs: Pairs,
    pub stock: Option<ProductionImpact>,
    pub settlement_warning: Option<SettlementWarning>,
}

impl Database {
    pub fn preview_production(&self, draft: &ProductionDraft) -> Result<ProductionPreview> {
        let request = draft.request(Uuid::nil(), true, ())?;
        self.preview_event(&request, |tx, receipt| {
            save(tx, receipt, draft, None, false)
        })
    }

    pub fn write_production(&self, input: &ProductionWrite) -> Result<Posting> {
        let expected = parse_revision(&input.expected_data_revision)?;
        let request = input
            .draft
            .request(input.request_id, input.allow_backdate, input)?;
        let receipt = self.write_event(&request, |tx, receipt, _| {
            if receipt.revision - 1 != expected {
                return Err(Error::StaleRevision);
            }
            save(
                tx,
                receipt,
                &input.draft,
                Some(input.allow_carton_shortage),
                input.confirm_settled_correction,
            )?;
            Ok(())
        })?;
        let event = receipt.event.ok_or(Error::Storage)?;
        Ok(Posting {
            event_id: event.event_id,
            reference: event.reference,
            revision: receipt.revision.to_string(),
        })
    }

    pub fn production_history(&self, input: ProductionQuery) -> Result<ProductionHistory> {
        let db = self.connection()?;
        history::read(&db, input)
    }
}

fn save(
    db: &Connection,
    receipt: &WriteReceipt,
    draft: &ProductionDraft,
    confirm: Option<bool>,
    confirm_settled: bool,
) -> Result<ProductionPreview> {
    let event = receipt.event.as_ref().ok_or(Error::Storage)?;
    let (total, lines) = draft.change.lines()?;
    let previous = match &draft.change {
        ProductionChange::Post { .. } => None,
        ProductionChange::Edit {
            expected_revision, ..
        }
        | ProductionChange::Void {
            expected_revision, ..
        } => {
            let expected = parse_revision(expected_revision)?;
            let original_date: String = db.query_row(
                "SELECT a.business_date FROM production_writes AS p JOIN audit_log AS a USING (revision)
                 WHERE p.revision = ?1 AND p.department = ?2 AND a.event_id = ?3",
                params![expected, draft.department.name(), event.event_id.to_string()],
                |row| row.get(0),
            ).optional()?.ok_or(Error::EventUnavailable)?;
            if matches!(draft.change, ProductionChange::Void { .. })
                && draft.business_date != original_date
            {
                return Err(Error::InvalidInput(
                    "Void production using its current business date.",
                ));
            }
            Some(expected)
        }
    };
    let settlement_warning = previous
        .map(|revision| settlement_warning(db, revision))
        .transpose()?
        .flatten();
    if confirm.is_some() && settlement_warning.is_some() && !confirm_settled {
        return Err(Error::InvalidInput(
            "Review and confirm the effect on production settlement coverage.",
        ));
    }
    if !lines.is_empty() && db.query_row(
        "SELECT EXISTS (
            SELECT 1 FROM production_writes AS p JOIN audit_log AS a USING (revision)
            WHERE a.business_date = ?1 AND p.department = ?2 AND p.total_pairs > 0
                AND a.event_id <> ?3 AND a.revision = (SELECT max(revision) FROM audit_log WHERE event_id = a.event_id)
         )",
        params![draft.business_date, draft.department.name(), event.event_id.to_string()],
        |row| row.get::<_, bool>(0),
    )? {
        return Err(Error::ProductionDuplicate);
    }
    let revision = receipt.revision;
    db.execute(
        "INSERT INTO production_writes (revision, department, total_pairs, line_count, shortage_confirmed)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![revision, draft.department.name(), total.pairs(), i64::try_from(lines.len()).map_err(|_| Error::Overflow)?, confirm.unwrap_or(false) && draft.department == Department::Shoe],
    )?;
    let mut insert = db.prepare(
        "INSERT INTO production_lines
         (revision, position, article_id, colour_id, pairs, pairs_per_carton, carton_material_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?;
    for (index, line) in lines.iter().enumerate() {
        let target = InventoryTarget::Finished {
            colour_id: line.colour_id,
        };
        let (
            StockItem::Finished {
                article_id,
                packing,
                ..
            },
            archived,
        ) = target.resolve(db)?
        else {
            return Err(Error::Storage);
        };
        if article_id != line.article_id {
            return Err(Error::InvalidInput(
                "Select a colour belonging to the selected article.",
            ));
        }
        if archived && !db.query_row(
            "SELECT EXISTS (SELECT 1 FROM production_lines WHERE revision = ?1 AND colour_id = ?2)",
            params![previous, line.colour_id.to_string()],
            |row| row.get::<_, bool>(0),
        )? {
            return Err(Error::MasterUnavailable);
        }
        insert.execute(params![
            revision,
            i64::try_from(index + 1).map_err(|_| Error::Overflow)?,
            article_id.to_string(),
            line.colour_id.to_string(),
            line.pairs.pairs(),
            packing.pairs_per_carton,
            packing.carton_material_id.to_string()
        ])?;
    }
    let stock = if draft.department == Department::Shoe {
        Some(reconcile_production(db, revision, confirm)?)
    } else {
        None
    };
    Ok(ProductionPreview {
        data_revision: (revision - 1).to_string(),
        total_pairs: total,
        stock,
        settlement_warning,
    })
}

pub(super) fn verify_state(db: &Connection) -> Result<()> {
    history::verify(db)?;
    super::opening_inventory::stock::verify_reconciliations(db)
}
