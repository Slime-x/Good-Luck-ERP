CREATE TABLE customer_receipt_date_corrections (
    revision INTEGER PRIMARY KEY REFERENCES audit_log (revision) DEFERRABLE INITIALLY DEFERRED,
    receipt_revision INTEGER NOT NULL REFERENCES customer_receipts (revision),
    request TEXT NOT NULL CHECK (json_valid(request)),
    CHECK (receipt_revision < revision)
) STRICT;

CREATE INDEX customer_receipt_date_corrections_by_receipt ON customer_receipt_date_corrections (receipt_revision, revision);

CREATE TRIGGER customer_receipt_date_correction_no_update BEFORE UPDATE ON customer_receipt_date_corrections
BEGIN SELECT RAISE(ABORT, 'receipt date corrections are immutable'); END;
CREATE TRIGGER customer_receipt_date_correction_no_delete BEFORE DELETE ON customer_receipt_date_corrections
BEGIN SELECT RAISE(ABORT, 'receipt date correction history is retained'); END;

DROP TRIGGER customer_receipt_event_no_change;
CREATE TRIGGER customer_receipt_event_no_change BEFORE INSERT ON audit_log
WHEN EXISTS (
    SELECT 1 FROM customer_receipts AS r JOIN audit_log AS a USING (revision)
    WHERE a.event_id = NEW.event_id
       OR a.event_id = (SELECT reverses_event_id FROM posted_events WHERE event_id = NEW.event_id)
)
AND NOT EXISTS (
    SELECT 1 FROM customer_receipt_metadata_corrections AS c
    JOIN audit_log AS original ON original.revision = c.receipt_revision
    WHERE c.revision = NEW.revision AND NEW.action = 'edit'
        AND original.event_id = NEW.event_id AND original.business_date = NEW.business_date
)
AND NOT EXISTS (
    SELECT 1 FROM customer_receipt_date_corrections AS c JOIN audit_log AS original ON original.revision = c.receipt_revision
    WHERE c.revision = NEW.revision AND NEW.action = 'edit' AND original.event_id = NEW.event_id
)
BEGIN SELECT RAISE(ABORT, 'customer receipt corrections require reconciliation'); END;

DROP TRIGGER dispatch_allocation_replay_source;
CREATE TRIGGER dispatch_allocation_replay_source BEFORE INSERT ON dispatch_allocation_replay
WHEN NOT EXISTS (SELECT 1 FROM dispatch_edits WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM dispatch_cancellations WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_return_voids WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_refund_corrections WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_opening_reconciliations WHERE revision = NEW.revision AND customer_id = NEW.customer_id)
 AND NOT EXISTS (SELECT 1 FROM customer_receipt_date_corrections AS c JOIN customer_receipts AS r ON r.revision=c.receipt_revision
                 WHERE c.revision=NEW.revision AND r.customer_id=NEW.customer_id)
BEGIN SELECT RAISE(ABORT, 'missing historical allocation correction source'); END;

DROP TRIGGER dispatch_advance_amendment_source;
CREATE TRIGGER dispatch_advance_amendment_source BEFORE INSERT ON dispatch_advance_amendments
WHEN NOT EXISTS (SELECT 1 FROM dispatch_edits WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM dispatch_cancellations WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_opening_reconciliations WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_receipt_date_corrections WHERE revision = NEW.revision)
BEGIN SELECT RAISE(ABORT, 'missing historical advance amendment source'); END;

DROP TRIGGER customer_return_replay_source;
CREATE TRIGGER customer_return_replay_source BEFORE INSERT ON customer_return_replay
WHEN NOT EXISTS (SELECT 1 FROM dispatch_edits WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_receipt_financial_corrections WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_return_voids WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_refund_corrections WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_opening_reconciliations WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_receipt_date_corrections WHERE revision = NEW.revision)
BEGIN SELECT RAISE(ABORT, 'missing historical return correction source'); END;
