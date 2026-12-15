CREATE VIEW customer_receipt_audit_state AS
SELECT r.revision,
    json_object(
        'customerId', r.customer_id, 'cashPaisa', r.cash_paisa, 'method', r.method,
        'notes', r.notes, 'mode', r.mode, 'eventId', e.event_id, 'reference', e.reference,
        'businessDate', a.business_date, 'postedAtUtc', w.posted_at_utc,
        'allocations', json((
            SELECT json_group_array(json_array(
                x.position, x.receipt_revision, x.opening_revision, x.dispatch_revision,
                x.cash_paisa, x.waiver_paisa, x.realised_margin_paisa
            ) ORDER BY x.position)
            FROM customer_allocations AS x WHERE x.revision = r.revision
        ))
    ) AS snapshot
FROM customer_receipts AS r JOIN audit_log AS a USING (revision)
JOIN posted_events AS e USING (event_id) JOIN write_requests AS w USING (revision);

CREATE TABLE customer_receipt_audit (
    revision INTEGER PRIMARY KEY REFERENCES customer_receipts (revision),
    snapshot TEXT NOT NULL CHECK (json_valid(snapshot))
) STRICT;

-- Upgrade runs the schema 7 accounting checks before recording its audit baseline.
INSERT INTO customer_receipt_audit SELECT revision, snapshot FROM customer_receipt_audit_state;

CREATE TRIGGER customer_receipt_audit_source BEFORE INSERT ON customer_receipt_audit
WHEN NEW.snapshot IS NOT (
    SELECT snapshot FROM customer_receipt_audit_state WHERE revision = NEW.revision
)
BEGIN SELECT RAISE(ABORT, 'invalid receipt audit snapshot'); END;

CREATE TRIGGER customer_receipt_audit_no_update BEFORE UPDATE ON customer_receipt_audit
BEGIN SELECT RAISE(ABORT, 'receipt audit snapshots are immutable'); END;

CREATE TRIGGER customer_receipt_audit_no_delete BEFORE DELETE ON customer_receipt_audit
BEGIN SELECT RAISE(ABORT, 'receipt audit snapshots are retained'); END;

CREATE TRIGGER customer_receipt_allocation_sealed BEFORE INSERT ON customer_allocations
WHEN EXISTS (SELECT 1 FROM customer_receipt_audit WHERE revision = NEW.revision)
BEGIN SELECT RAISE(ABORT, 'posted receipt allocations are sealed'); END;
