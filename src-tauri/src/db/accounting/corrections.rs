use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{BusinessDate, CalendarDates, Error, Money, Posting, Result, normalized_text, posting};
use crate::db::{
    Database, EventAction, EventRequest, parse_revision, revision,
    write::{append_event, correction_reason, fingerprint, receipt},
};

const REQUEST_KIND: &str = "receipt_metadata_correction";

#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReceiptMetadata {
    pub method: Option<String>,
    pub notes: Option<String>,
}

impl ReceiptMetadata {
    fn normalized(&self) -> Result<Self> {
        Ok(Self {
            method: normalized_text(self.method.as_deref(), 80)?.map(str::to_owned),
            notes: normalized_text(self.notes.as_deref(), 500)?.map(str::to_owned),
        })
    }

    fn validate_for_cash(&self, cash: Money) -> Result<()> {
        if self.method.is_some() != (cash.paisa() > 0) {
            return Err(Error::InvalidInput(
                "Enter a payment method only when the original receipt recorded cash.",
            ));
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReceiptMetadataDraft {
    pub event_id: Uuid,
    pub reason: String,
    pub metadata: ReceiptMetadata,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReceiptMetadataWrite {
    pub request_id: Uuid,
    pub expected_data_revision: String,
    pub expected_receipt_revision: String,
    pub confirmed: bool,
    pub draft: ReceiptMetadataDraft,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptMetadataPreview {
    pub data_revision: String,
    pub receipt: Posting,
    pub dates: CalendarDates,
    pub actual_cash: Money,
    pub reason: String,
    pub before: ReceiptMetadata,
    pub after: ReceiptMetadata,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptMetadataCorrection {
    pub revision: String,
    pub recorded_at_utc: String,
    pub reason: String,
    pub before: ReceiptMetadata,
    pub after: ReceiptMetadata,
}

struct CurrentMetadata {
    receipt_revision: i64,
    revision: i64,
    event_revision: i64,
    reference: String,
    business_date: BusinessDate,
    actual_cash: Money,
    metadata: ReceiptMetadata,
}

fn current(db: &Connection, id: Uuid) -> Result<CurrentMetadata> {
    let (original, revision, reference, date, cash, method, notes, event_revision) = db
        .query_row(
            "SELECT r.revision, m.revision, e.reference, a.business_date, r.cash_paisa, m.method, m.notes,
                   (SELECT max(revision) FROM audit_log WHERE event_id=e.event_id)
             FROM customer_receipts AS r JOIN audit_log AS a USING (revision)
             JOIN posted_events AS e USING (event_id)
             JOIN effective_customer_receipt_metadata AS m ON m.receipt_revision = r.revision
             WHERE a.event_id = ?1",
            [id.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get::<_, String>(3)?,
                      row.get(4)?, row.get(5)?, row.get(6)?, row.get(7)?)),
        )
        .optional()?
        .ok_or(Error::EventUnavailable)?;
    Ok(CurrentMetadata {
        receipt_revision: original,
        revision,
        event_revision,
        reference,
        business_date: date.parse()?,
        actual_cash: Money::from_paisa(cash),
        metadata: ReceiptMetadata { method, notes },
    })
}

fn validate(current: &CurrentMetadata, proposed: &ReceiptMetadata) -> Result<()> {
    proposed.validate_for_cash(current.actual_cash)?;
    if *proposed == current.metadata {
        return Err(Error::InvalidInput(
            "Change the method or notes before confirming.",
        ));
    }
    Ok(())
}

impl Database {
    pub fn preview_receipt_metadata_correction(
        &self,
        draft: &ReceiptMetadataDraft,
    ) -> Result<ReceiptMetadataPreview> {
        let db = self.connection()?;
        let current = current(&db, draft.event_id)?;
        let after = draft.metadata.normalized()?;
        validate(&current, &after)?;
        Ok(ReceiptMetadataPreview {
            data_revision: revision(&db)?.to_string(),
            receipt: Posting {
                event_id: draft.event_id,
                reference: current.reference,
                revision: current.revision.to_string(),
            },
            dates: current.business_date.calendars(),
            actual_cash: current.actual_cash,
            reason: correction_reason(&draft.reason)?.to_owned(),
            before: current.metadata,
            after,
        })
    }

    pub fn write_receipt_metadata_correction(
        &self,
        input: &ReceiptMetadataWrite,
    ) -> Result<Posting> {
        if !input.confirmed {
            return Err(Error::InvalidInput(
                "Review and confirm the receipt correction.",
            ));
        }
        let id = input.draft.event_id;
        let data_revision = parse_revision(&input.expected_data_revision)?;
        let previous = parse_revision(&input.expected_receipt_revision)?;
        let reason = correction_reason(&input.draft.reason)?;
        let metadata = input.draft.metadata.normalized()?;
        let write = self.write_and_read(
            input.request_id,
            &(REQUEST_KIND, id, data_revision, previous, reason, &metadata),
            time::OffsetDateTime::now_utc,
            |tx, revision, _| {
                if revision - 1 != data_revision {
                    return Err(Error::StaleRevision);
                }
                let current = current(tx, id)?;
                if current.revision != previous {
                    return Err(Error::StaleRevision);
                }
                validate(&current, &metadata)?;
                tx.execute(
                    "INSERT INTO customer_receipt_metadata_corrections
                       (revision, receipt_revision, previous_revision, method, notes)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        revision,
                        current.receipt_revision,
                        previous,
                        metadata.method,
                        metadata.notes
                    ],
                )?;
                append_event(
                    tx,
                    revision,
                    &EventRequest {
                        request_id: input.request_id,
                        business_date: current.business_date,
                        allow_backdate: true,
                        action: EventAction::Edit {
                            event_id: id,
                            expected_revision: current.event_revision,
                            reason: reason.to_owned(),
                        },
                        payload: (),
                    },
                )
            },
            receipt,
        )?;
        posting(write)
    }

    pub fn receipt_metadata_history(
        &self,
        event_id: Uuid,
    ) -> Result<Vec<ReceiptMetadataCorrection>> {
        let db = self.connection()?;
        let current = current(&db, event_id)?;
        let mut query = db.prepare(
            "SELECT c.revision, w.posted_at_utc, a.reason,
                    CASE WHEN p.revision IS NULL THEN r.method ELSE p.method END,
                    CASE WHEN p.revision IS NULL THEN r.notes ELSE p.notes END, c.method, c.notes
             FROM customer_receipt_metadata_corrections AS c JOIN audit_log AS a USING (revision)
             JOIN write_requests AS w USING (revision)
             JOIN customer_receipts AS r ON r.revision = c.receipt_revision
             LEFT JOIN customer_receipt_metadata_corrections AS p ON p.revision = c.previous_revision
             WHERE c.receipt_revision = ?1 ORDER BY c.revision",
        )?;
        let rows = query.query_map([current.receipt_revision], |row| {
            Ok(ReceiptMetadataCorrection {
                revision: row.get::<_, i64>(0)?.to_string(),
                recorded_at_utc: row.get(1)?,
                reason: row.get(2)?,
                before: ReceiptMetadata {
                    method: row.get(3)?,
                    notes: row.get(4)?,
                },
                after: ReceiptMetadata {
                    method: row.get(5)?,
                    notes: row.get(6)?,
                },
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

pub(super) fn effective(db: &Connection, original: i64) -> Result<ReceiptMetadata> {
    Ok(db.query_row(
        "SELECT method, notes FROM effective_customer_receipt_metadata WHERE receipt_revision = ?1",
        [original],
        |row| {
            Ok(ReceiptMetadata {
                method: row.get(0)?,
                notes: row.get(1)?,
            })
        },
    )?)
}

pub(super) fn verify(db: &Connection, version: u32) -> Result<()> {
    let date_correction = if version >= 20 {
        "AND NOT EXISTS (SELECT 1 FROM customer_receipt_date_corrections
                         WHERE revision=a.revision AND receipt_revision=r.revision)"
    } else {
        ""
    };
    let sql = if version < 9 {
        "SELECT EXISTS (
            SELECT 1 FROM customer_receipts AS r JOIN audit_log AS original USING (revision)
            JOIN audit_log AS a USING (event_id) WHERE a.revision <> r.revision
        )"
        .to_owned()
    } else {
        format!(
            "SELECT EXISTS (
            SELECT 1 FROM customer_receipts AS r JOIN audit_log AS original USING (revision)
            JOIN audit_log AS a USING (event_id)
            LEFT JOIN customer_receipt_metadata_corrections AS c ON c.revision = a.revision
            WHERE a.revision <> r.revision AND c.receipt_revision IS NOT r.revision
            {date_correction}
        )"
        )
    };
    if db.query_row(&sql, [], |row| row.get::<_, bool>(0))? {
        return Err(Error::InvalidSnapshot);
    }
    if version < 9 {
        return Ok(());
    }

    let mut query = db.prepare(
        "SELECT c.revision, c.previous_revision, c.method, c.notes, r.cash_paisa, a.reason,
                original.event_id, w.fingerprint, a.action = 'edit'
                    AND a.event_id = original.event_id AND a.business_date = original.business_date,
                coalesce(lag(c.revision) OVER history, r.revision),
                lag(c.method, 1, r.method) OVER history, lag(c.notes, 1, r.notes) OVER history
         FROM customer_receipt_metadata_corrections AS c JOIN audit_log AS a USING (revision)
         JOIN write_requests AS w USING (revision)
         JOIN customer_receipts AS r ON r.revision = c.receipt_revision
         JOIN audit_log AS original ON original.revision = r.revision
         WINDOW history AS (PARTITION BY c.receipt_revision ORDER BY c.revision)",
    )?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let revision: i64 = row.get(0)?;
        let previous: i64 = row.get(1)?;
        let after = ReceiptMetadata {
            method: row.get(2)?,
            notes: row.get(3)?,
        };
        let before = ReceiptMetadata {
            method: row.get(10)?,
            notes: row.get(11)?,
        };
        let reason: String = row.get(5)?;
        let id = crate::db::opening_inventory::uuid_column(row, 6)?;
        after.validate_for_cash(Money::from_paisa(row.get(4)?))?;
        if !row.get::<_, bool>(8)?
            || previous != row.get::<_, i64>(9)?
            || before == after
            || after.normalized()? != after
            || correction_reason(&reason)? != reason
            || row.get::<_, Vec<u8>>(7)?
                != fingerprint(&(REQUEST_KIND, id, revision - 1, previous, &reason, &after))?
        {
            return Err(Error::InvalidSnapshot);
        }
    }
    Ok(())
}
