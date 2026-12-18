use chrono::DateTime;

use super::*;
use crate::db::write::fingerprint;

pub(in crate::db) fn verify_state(db: &Connection) -> Result<()> {
    verify(db).map_err(|_| Error::InvalidSnapshot)
}

fn verify(db: &Connection) -> Result<()> {
    let mut query = db.prepare(
        "SELECT a.revision, e.event_id, e.prefix, a.business_date, a.action, a.reason,
                w.request_id, w.fingerprint, w.posted_at_utc, p.request, s.request
         FROM audit_log AS a LEFT JOIN posted_events AS e USING (event_id)
         JOIN write_requests AS w USING (revision)
         LEFT JOIN wage_payments AS p USING (revision)
         LEFT JOIN wage_settlements AS s USING (revision)
         WHERE e.prefix IN ('WAGE', 'WSET') OR p.revision IS NOT NULL OR s.revision IS NOT NULL
         ORDER BY a.revision",
    )?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let revision: i64 = row.get(0)?;
        let event_id: String = row.get(1)?;
        let prefix: String = row.get(2)?;
        let date: String = row.get(3)?;
        let action: String = row.get(4)?;
        let reason: Option<String> = row.get(5)?;
        let request_id: String = row.get(6)?;
        let digest: Vec<u8> = row.get(7)?;
        let posted_at = DateTime::parse_from_rfc3339(&row.get::<_, String>(8)?)
            .map_err(|_| Error::InvalidSnapshot)?;
        let request: String = match (prefix.as_str(), row.get(9)?, row.get(10)?) {
            (PAYMENT_PREFIX, Some(request), None) | (SETTLEMENT_PREFIX, None, Some(request)) => {
                request
            }
            _ => return Err(Error::InvalidSnapshot),
        };
        let input: WageWrite = serde_json::from_str(&request)?;
        if !input.confirmed
            || input.request_id.to_string() != request_id
            || input.expected_data_revision != (revision - 1).to_string()
            || input.draft.business_date.to_string() != date
            || fingerprint(&(REQUEST_KIND, &input))?[..] != digest
        {
            return Err(Error::InvalidSnapshot);
        }
        input
            .draft
            .business_date
            .validate_posting(posted_at.with_timezone(&Utc), input.allow_backdate)?;
        let (expected, effect) = prepare(db, &input.draft, revision)?;
        match expected {
            EventAction::Post { .. } if action == "post" && reason.is_none() => {}
            EventAction::Edit {
                event_id: id,
                reason: expected,
                ..
            } if action == "edit"
                && event_id == id.to_string()
                && reason.as_deref() == Some(&expected) => {}
            EventAction::Void {
                event_id: id,
                reason: expected,
                ..
            } if action == "void"
                && event_id == id.to_string()
                && reason.as_deref() == Some(&expected) => {}
            _ => return Err(Error::InvalidSnapshot),
        }
        verify_effect(db, revision, prefix.as_str(), effect)?;
    }
    Ok(())
}

fn verify_effect(db: &Connection, revision: i64, prefix: &str, effect: WageEffect) -> Result<()> {
    let matches = match effect {
        WageEffect::Payment {
            department,
            previous,
            replacement,
        } if prefix == PAYMENT_PREFIX => {
            let effective = replacement.is_some();
            let payment = replacement
                .or_else(|| previous.map(|row| row.payment))
                .ok_or(Error::InvalidSnapshot)?;
            let (from, through) = payment
                .covered_period
                .as_ref()
                .map_or((None, None), |period| {
                    (
                        Some(period.from_date.to_string()),
                        Some(period.through_date.to_string()),
                    )
                });
            db.query_row(
                "SELECT department = ?2 AND amount_paisa = ?3 AND payment_type = ?4
                        AND notes IS ?5 AND covered_from IS ?6 AND covered_through IS ?7
                 FROM wage_payments WHERE revision = ?1",
                params![
                    revision,
                    department.name(),
                    if effective { payment.amount.paisa() } else { 0 },
                    payment.payment_type.name(),
                    payment.notes,
                    from,
                    through
                ],
                |row| row.get(0),
            )?
        }
        WageEffect::Settlement {
            department,
            payment,
            production,
            ..
        } if prefix == SETTLEMENT_PREFIX => {
            let payment_revision = payment
                .map(|row| parse_revision(&row.source.posting.revision))
                .transpose()?;
            let header: bool = db.query_row(
                "SELECT department = ?2 AND payment_revision IS ?3 FROM wage_settlements WHERE revision = ?1",
                params![revision, department.name(), payment_revision],
                |row| row.get(0),
            )?;
            let mut expected = production
                .iter()
                .map(|row| parse_revision(&row.source.posting.revision))
                .collect::<Result<Vec<_>>>()?;
            expected.sort_unstable();
            let mut query = db.prepare(
                "SELECT production_revision FROM wage_settlement_coverage
                 WHERE settlement_revision = ?1 ORDER BY production_revision",
            )?;
            let covered = query
                .query_map([revision], |row| row.get(0))?
                .collect::<rusqlite::Result<Vec<i64>>>()?;
            header && covered == expected
        }
        _ => false,
    };
    if !matches {
        return Err(Error::InvalidSnapshot);
    }
    Ok(())
}
