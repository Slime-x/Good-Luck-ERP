use rusqlite::Connection;
use serde_json::{Value, json};

use super::{posting, refunds};
use crate::{
    Error, Result,
    calendar::BusinessDate,
    db::{opening_inventory::uuid_column, write::fingerprint},
    values::Money,
};

pub(in crate::db) fn verify(db: &Connection) -> Result<()> {
    verify_inner(db).map_err(|_| Error::InvalidSnapshot)
}

fn verify_inner(db: &Connection) -> Result<()> {
    let refund_corrections = if crate::db::migration::version(db)? >= 16 {
        "AND NOT EXISTS (SELECT 1 FROM customer_refund_corrections
            WHERE revision = a.revision AND refund_revision = e.created_revision)"
    } else {
        ""
    };
    let missing = db.query_row(
        &format!("SELECT EXISTS (
            SELECT 1 FROM posted_events AS e WHERE
                (e.prefix = 'RET' AND NOT EXISTS (SELECT 1 FROM customer_returns WHERE revision = e.created_revision))
                OR (e.prefix = 'REF' AND NOT EXISTS (SELECT 1 FROM customer_refunds WHERE revision = e.created_revision))
        ) OR EXISTS (
            SELECT 1 FROM posted_events AS e WHERE e.prefix IN ('RET', 'REF')
            AND (e.reverses_event_id IS NOT NULL OR EXISTS (
                SELECT 1 FROM audit_log AS a WHERE a.event_id = e.event_id AND a.revision <> e.created_revision
                   AND NOT EXISTS (SELECT 1 FROM customer_return_voids AS v
                       WHERE v.revision = a.revision AND v.return_revision = e.created_revision AND a.action = 'void')
                   {refund_corrections}
            ))
        )"),
        [],
        |row| row.get::<_, bool>(0),
    )?;
    if missing {
        return Err(Error::InvalidSnapshot);
    }

    let mut query = db.prepare(
        "SELECT r.revision, r.customer_id, r.dispatch_revision, r.request, a.business_date,
                e.prefix, e.created_revision, w.request_id, w.fingerprint
         FROM customer_returns AS r JOIN audit_log AS a USING (revision)
         JOIN posted_events AS e USING (event_id) JOIN write_requests AS w USING (revision)
         ORDER BY r.revision",
    )?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let revision: i64 = row.get(0)?;
        let customer = uuid_column(row, 1)?;
        let input: posting::CustomerReturnWrite = serde_json::from_str(&row.get::<_, String>(3)?)?;
        let date: BusinessDate = input.draft.business_date.parse()?;
        let request = posting::request(input.request_id, input.allow_backdate, date, &input)?;
        if !input.confirmed
            || input.expected_data_revision != (revision - 1).to_string()
            || input.draft.customer_id != customer
            || date.to_string() != row.get::<_, String>(4)?
            || row.get::<_, String>(5)? != posting::PREFIX
            || row.get::<_, i64>(6)? != revision
            || uuid_column(row, 7)? != input.request_id
            || row.get::<_, Vec<u8>>(8)? != fingerprint(&("event", &request))?
        {
            return Err(Error::InvalidSnapshot);
        }
        let plan = posting::prepare(db, revision, date, &input.draft)?;
        if row.get::<_, Option<i64>>(2)? != plan.dispatch_revision {
            return Err(Error::InvalidSnapshot);
        }
        check_rows(
            db,
            revision,
            "SELECT json_group_array(json_array(
            position, dispatch_position, colour_id, packed_pairs, unpacked_pairs, damaged_pairs,
            credit_paisa, cost_per_pair_paisa
        ) ORDER BY position) FROM customer_return_lines WHERE revision = ?1",
            plan.lines.iter().enumerate().map(|(index, line)| {
                json!([
                    index + 1,
                    line.dispatch_position,
                    line.colour_id,
                    line.packed_pairs.pairs(),
                    line.unpacked_pairs.pairs(),
                    line.damaged_pairs.pairs(),
                    line.credit.paisa(),
                    line.historical_cost_per_pair.map(Money::paisa)
                ])
            }),
        )?;
        check_rows(
            db,
            revision,
            "SELECT json_group_array(json_array(
            position, customer_id, opening_revision, dispatch_revision, credit_paisa,
            cost_reversal_paisa, realised_margin_paisa
        ) ORDER BY position) FROM customer_return_obligation_effects WHERE revision = ?1",
            plan.accounting
                .obligations
                .iter()
                .enumerate()
                .map(|(index, effect)| {
                    json!([
                        index + 1,
                        customer,
                        effect.target.opening,
                        effect.target.dispatch,
                        effect.credit.paisa(),
                        effect.cost_reversal.paisa(),
                        effect.realised_margin.map(Money::paisa)
                    ])
                }),
        )?;
        check_rows(
            db,
            revision,
            "SELECT json_group_array(json_array(
            position, customer_id, receipt_revision, opening_revision, dispatch_revision, cash_paisa
        ) ORDER BY position) FROM customer_return_cash_effects WHERE revision = ?1",
            plan.accounting
                .cash_reallocations
                .iter()
                .enumerate()
                .map(|(index, effect)| {
                    json!([
                        index + 1,
                        customer,
                        effect.receipt_revision,
                        effect.target.opening,
                        effect.target.dispatch,
                        effect.cash.paisa()
                    ])
                }),
        )?;
        check_rows(
            db,
            revision,
            "SELECT json_group_array(json_array(
            receipt_revision, cash_paisa
        ) ORDER BY receipt_revision) FROM customer_return_advances WHERE revision = ?1",
            plan.accounting
                .advances
                .iter()
                .map(|(receipt, cash)| json!([receipt, cash.paisa()])),
        )?;
    }

    let mut query = db.prepare(
        "SELECT f.revision, f.return_revision, f.cash_paisa, f.request, a.business_date, e.prefix,
                e.created_revision, w.request_id, w.fingerprint
         FROM customer_refunds AS f JOIN audit_log AS a USING (revision)
         JOIN posted_events AS e USING (event_id) JOIN write_requests AS w USING (revision)
         ORDER BY f.revision",
    )?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let revision: i64 = row.get(0)?;
        let input: refunds::RefundWrite = serde_json::from_str(&row.get::<_, String>(3)?)?;
        let date: BusinessDate = input.draft.business_date.parse()?;
        let request = refunds::request(input.request_id, input.allow_backdate, date, &input)?;
        if !input.confirmed
            || input.expected_data_revision != (revision - 1).to_string()
            || input.draft.amount.paisa() != row.get::<_, i64>(2)?
            || date.to_string() != row.get::<_, String>(4)?
            || row.get::<_, String>(5)? != refunds::PREFIX
            || row.get::<_, i64>(6)? != revision
            || uuid_column(row, 7)? != input.request_id
            || row.get::<_, Vec<u8>>(8)? != fingerprint(&("event", &request))?
        {
            return Err(Error::InvalidSnapshot);
        }
        let mut plan = refunds::prepare(db, revision, date, &input.draft)?;
        if plan.return_revision != row.get::<_, i64>(1)? {
            return Err(Error::InvalidSnapshot);
        }
        plan.sources.sort_by_key(|(receipt, _)| *receipt);
        check_rows(
            db,
            revision,
            "SELECT json_group_array(json_array(
            receipt_revision, cash_paisa
        ) ORDER BY receipt_revision) FROM customer_refund_sources WHERE revision = ?1",
            plan.sources
                .iter()
                .map(|(receipt, cash)| json!([receipt, cash.paisa()])),
        )?;
    }
    super::voids::verify(db)?;
    super::refund_corrections::verify(db)
}

fn check_rows(
    db: &Connection,
    revision: i64,
    sql: &str,
    expected: impl Iterator<Item = Value>,
) -> Result<()> {
    let actual: String = db.query_row(sql, [revision], |row| row.get(0))?;
    if serde_json::from_str::<Vec<Value>>(&actual)? != expected.collect::<Vec<_>>() {
        return Err(Error::InvalidSnapshot);
    }
    Ok(())
}
