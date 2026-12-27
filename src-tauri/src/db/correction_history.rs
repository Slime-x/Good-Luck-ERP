use rusqlite::params;
use serde::Serialize;
use uuid::Uuid;

use super::{
    Database,
    opening_inventory::{Source, source},
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CorrectionHistoryRow {
    pub source: Source,
    pub operation: String,
    pub effective_cash: Option<crate::values::Money>,
}

impl Database {
    pub fn correction_history(&self, event_id: Uuid) -> crate::Result<Vec<CorrectionHistoryRow>> {
        let db = self.connection()?;
        let mut query = db.prepare(
            "WITH target AS (
                SELECT event_id, created_revision AS revision FROM posted_events WHERE event_id = ?1
             ), changes AS (
                SELECT c.revision, 'dispatch' AS kind, NULL AS cash, NULL AS reason
                FROM dispatch_cancellations AS c JOIN audit_log AS original ON original.revision = c.dispatch_revision
                JOIN target ON target.event_id = original.event_id
                UNION ALL
                SELECT v.revision, 'return', NULL, NULL
                FROM customer_return_voids AS v JOIN target ON target.revision = v.return_revision
                UNION ALL
                SELECT DISTINCT x.revision, 'returnReplay', NULL, NULL
                FROM customer_return_replay AS x JOIN target ON target.revision = x.return_revision
                WHERE NOT EXISTS (SELECT 1 FROM customer_return_voids AS v
                    WHERE v.revision = x.revision AND v.return_revision = x.return_revision)
                UNION ALL
                SELECT c.revision, 'metadata', NULL, NULL
                FROM customer_receipt_metadata_corrections AS c JOIN target ON target.revision = c.receipt_revision
                UNION ALL
                SELECT c.revision, CASE WHEN c.is_void THEN 'receiptVoid' ELSE 'receiptEdit' END,
                    c.cash_paisa, json_extract(c.request, '$.draft.reason')
                FROM customer_receipt_financial_corrections AS c JOIN target ON target.revision = c.receipt_revision
                UNION ALL
                SELECT c.revision, 'dispatchEdit', NULL, NULL
                FROM dispatch_edits AS c JOIN audit_log AS audit USING (revision) JOIN target USING (event_id)
                UNION ALL
                SELECT c.revision, 'receiptDate', NULL, NULL
                FROM customer_receipt_date_corrections AS c JOIN target ON target.revision = c.receipt_revision
                UNION ALL
                SELECT c.revision, CASE WHEN c.cash_paisa = 0 THEN 'refundVoid' ELSE 'refundEdit' END,
                    c.cash_paisa, NULL
                FROM customer_refund_corrections AS c JOIN target ON target.revision = c.refund_revision
             )
             SELECT e.event_id, e.reference, a.revision, a.revision, a.business_date, w.posted_at_utc,
                coalesce(a.reason, c.reason), CASE c.kind WHEN 'dispatch' THEN a.action
                    WHEN 'return' THEN a.action ELSE c.kind END, c.cash
             FROM changes AS c JOIN audit_log AS a USING (revision)
             JOIN posted_events AS e USING (event_id) JOIN write_requests AS w USING (revision)
             ORDER BY a.revision",
        )?;
        let rows = query.query_map(params![event_id.to_string()], |row| {
            Ok(CorrectionHistoryRow {
                source: source(row, 0)?,
                operation: row.get(7)?,
                effective_cash: row
                    .get::<_, Option<i64>>(8)?
                    .map(crate::values::Money::from_paisa),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
