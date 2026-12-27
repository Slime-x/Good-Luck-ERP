use rusqlite::{Connection, params};

use super::{
    Allocation, AllocationInput, AllocationMode, BusinessDate, Error, Money, Obligation,
    ObligationKind, PREFIX, Posting, ReceiptDraft, ReceiptRecord, Result, ZERO, corrections,
    dispatch_advances, ledger, normalized_text, prepare,
};
use crate::db::opening_inventory::uuid_column;

pub(super) fn read_receipt(db: &Connection, revision: i64) -> Result<ReceiptRecord> {
    let (customer, cash, method, notes, mode, date, posting, posted_at_utc) = db.query_row(
        "SELECT r.customer_id, r.cash_paisa, r.method, r.notes, r.mode, a.business_date,
                e.event_id, e.reference, w.posted_at_utc
         FROM customer_receipts AS r JOIN audit_log AS a USING (revision)
         JOIN posted_events AS e USING (event_id) JOIN write_requests AS w USING (revision)
         WHERE r.revision = ?1",
        [revision],
        |row| {
            Ok((
                uuid_column(row, 0)?,
                Money::from_paisa(row.get(1)?),
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                Posting {
                    event_id: uuid_column(row, 6)?,
                    reference: row.get(7)?,
                    revision: revision.to_string(),
                },
                row.get(8)?,
            ))
        },
    )?;
    if normalized_text(method.as_deref(), 80)? != method.as_deref()
        || normalized_text(notes.as_deref(), 500)? != notes.as_deref()
    {
        return Err(Error::InvalidSnapshot);
    }
    let allocation = match mode.as_str() {
        "fifo" => AllocationMode::Fifo,
        "manual" | "settlement" => {
            let mut query = db.prepare(
                "SELECT a.event_id, x.cash_paisa, x.waiver_paisa
                 FROM customer_allocations AS x JOIN audit_log AS a
                    ON a.revision = coalesce(x.opening_revision, x.dispatch_revision)
                 WHERE x.revision = ?1 ORDER BY x.position",
            )?;
            let rows = query.query_map([revision], |row| {
                Ok(AllocationInput {
                    obligation_id: uuid_column(row, 0)?,
                    cash: Money::from_paisa(row.get(1)?),
                    waiver: Money::from_paisa(row.get(2)?),
                })
            })?;
            let lines = rows.collect::<rusqlite::Result<_>>()?;
            if mode == "manual" {
                AllocationMode::Manual { lines }
            } else {
                AllocationMode::Settlement { lines }
            }
        }
        _ => return Err(Error::InvalidSnapshot),
    };
    let date: BusinessDate = date.parse()?;
    let draft = ReceiptDraft {
        customer_id: customer,
        business_date: date.to_string(),
        cash,
        method,
        notes,
        allocation,
    };
    let accounting = prepare(db, revision, date, &draft)?;
    verify_allocations(db, revision, &customer.to_string(), &accounting.allocations)?;
    Ok(ReceiptRecord {
        event_revision: revision.to_string(),
        effective_dates: date.calendars(),
        posting,
        posted_at_utc,
        method: draft.method,
        notes: draft.notes,
        allocation_mode: draft.allocation.as_str(),
        accounting,
    })
}

pub(in crate::db) fn verify_state(db: &Connection) -> Result<()> {
    verify(db).map_err(|_| Error::InvalidSnapshot)
}

fn verify(db: &Connection) -> Result<()> {
    let version = crate::db::migration::version(db)?;
    if version >= 8
        && db.query_row(
            "SELECT EXISTS (
                SELECT 1 FROM customer_receipt_audit_state AS expected
                LEFT JOIN customer_receipt_audit AS audit USING (revision)
                WHERE audit.snapshot IS NOT expected.snapshot
            )",
            [],
            |row| row.get::<_, bool>(0),
        )?
    {
        return Err(Error::InvalidSnapshot);
    }
    corrections::verify(db, version)?;
    super::date_corrections::verify(db)?;

    let current = crate::db::revision(db)?;
    let prior: i64 = db.query_row(
        "SELECT prior_revision FROM customer_accounting_start WHERE singleton = 1",
        [],
        |row| row.get(0),
    )?;
    let reviewed_opening = if version >= 17 {
        "AND NOT EXISTS (SELECT 1 FROM customer_opening_reconciliations AS c
            WHERE c.revision = o.revision AND c.customer_id = o.party_id)"
    } else {
        ""
    };
    let inconsistent: bool = db.query_row(
        &format!(
            "SELECT EXISTS (
            SELECT 1 FROM posted_events AS e LEFT JOIN customer_receipts AS r
                ON r.revision = e.created_revision
            WHERE e.prefix = ?2 AND e.created_revision > ?1 AND r.revision IS NULL
        ) OR EXISTS (
            SELECT 1 FROM customer_receipts AS r JOIN audit_log AS a USING (revision)
            LEFT JOIN posted_events AS e USING (event_id)
            WHERE a.action <> 'post' OR e.prefix IS NOT ?2 OR e.created_revision IS NOT r.revision
                OR r.revision <= ?1
                OR EXISTS (SELECT 1 FROM posted_events WHERE reverses_event_id = e.event_id)
                OR EXISTS (SELECT 1 FROM opening_accounts AS o
                    WHERE o.party_id = r.customer_id AND o.revision > r.revision {reviewed_opening})
                OR NOT EXISTS (SELECT 1 FROM audit_log
                    WHERE master_id = r.customer_id AND revision < r.revision)
        ) OR EXISTS (
            SELECT 1 FROM dispatches AS d JOIN audit_log AS original USING (revision)
            WHERE original.action = 'post' AND (d.revision <= ?1) <> (advance_override_paisa IS -1)
        ) OR EXISTS (
            SELECT 1 FROM customer_allocations AS x
            LEFT JOIN customer_receipts AS r USING (revision)
            LEFT JOIN dispatches AS d USING (revision)
            WHERE r.revision IS NULL AND (d.revision IS NULL OR d.revision <= ?1)
        )"
        ),
        params![prior, PREFIX],
        |row| row.get(0),
    )?;
    if inconsistent || prior > current {
        return Err(Error::InvalidSnapshot);
    }

    let mut receipts = db.prepare("SELECT revision FROM customer_receipts ORDER BY revision")?;
    for revision in receipts.query_map([], |row| row.get(0))? {
        read_receipt(db, revision?)?;
    }
    let ordinary_dispatch = if version >= 21 {
        "AND NOT EXISTS (SELECT 1 FROM historical_dispatch_posts WHERE revision=d.revision)"
    } else {
        ""
    };
    let mut dispatches = db.prepare(&format!(
        "SELECT d.revision, d.customer_id, d.revenue_paisa, d.estimated_cost_paisa,
                d.advance_override_paisa, a.business_date, e.event_id, e.reference
         FROM dispatches AS d JOIN audit_log AS a USING (revision)
         JOIN posted_events AS e USING (event_id) WHERE d.revision > ?1 AND a.action = 'post'
         {ordinary_dispatch} ORDER BY d.revision",
    ))?;
    let mut rows = dispatches.query([prior])?;
    while let Some(row) = rows.next()? {
        let customer = uuid_column(row, 1)?;
        let face = Money::from_paisa(row.get(2)?);
        let target = Obligation {
            revision: row.get(0)?,
            event_id: uuid_column(row, 6)?,
            reference: row.get(7)?,
            business_date: row.get(5)?,
            kind: ObligationKind::Dispatch,
            face,
            estimated_cost: Some(Money::from_paisa(row.get(3)?)),
            allocated_cash: ZERO,
            waived: ZERO,
            outstanding: face,
        };
        let revision = target.revision;
        let plan = dispatch_advances(
            db,
            customer,
            target,
            row.get::<_, Option<i64>>(4)?.map(Money::from_paisa),
        )?;
        verify_allocations(db, revision, &customer.to_string(), &plan.effects)?;
    }
    let mut customers = db.prepare(
        "SELECT customer_id FROM dispatches UNION SELECT customer_id FROM customer_receipts
         UNION SELECT party_id FROM opening_accounts WHERE party_kind = 'customer'",
    )?;
    for customer in customers.query_map([], |row| uuid_column(row, 0))? {
        ledger::account(db, customer?, None)?;
    }
    Ok(())
}

fn verify_allocations(
    db: &Connection,
    revision: i64,
    customer: &str,
    expected: &[Allocation],
) -> Result<()> {
    let mut query = db.prepare(
        "SELECT position, customer_id, receipt_revision, opening_revision, dispatch_revision,
                cash_paisa, waiver_paisa, realised_margin_paisa
         FROM customer_allocations WHERE revision = ?1 ORDER BY position",
    )?;
    let mut rows = query.query([revision])?;
    for (index, line) in expected.iter().enumerate() {
        let row = rows.next()?.ok_or(Error::InvalidSnapshot)?;
        let (opening, dispatch) = match line.target_kind {
            ObligationKind::Opening => (Some(line.target_revision), None),
            ObligationKind::Dispatch => (None, Some(line.target_revision)),
        };
        if row.get::<_, i64>(0)? != i64::try_from(index + 1).map_err(|_| Error::Overflow)?
            || row.get::<_, String>(1)? != customer
            || row.get::<_, Option<i64>>(2)? != line.receipt_revision
            || row.get::<_, Option<i64>>(3)? != opening
            || row.get::<_, Option<i64>>(4)? != dispatch
            || row.get::<_, i64>(5)? != line.cash.paisa()
            || row.get::<_, i64>(6)? != line.waiver.paisa()
            || row.get::<_, Option<i64>>(7)? != line.realised_margin.map(Money::paisa)
        {
            return Err(Error::InvalidSnapshot);
        }
    }
    if rows.next()?.is_some() {
        return Err(Error::InvalidSnapshot);
    }
    Ok(())
}
