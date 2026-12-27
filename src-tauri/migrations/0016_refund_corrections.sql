CREATE TABLE customer_refund_corrections (
    revision INTEGER PRIMARY KEY REFERENCES audit_log (revision) DEFERRABLE INITIALLY DEFERRED,
    refund_revision INTEGER NOT NULL REFERENCES customer_refunds (revision),
    cash_paisa INTEGER NOT NULL CHECK (cash_paisa >= 0),
    request TEXT NOT NULL CHECK (json_valid(request)),
    CHECK (refund_revision < revision)
) STRICT;

CREATE INDEX customer_refund_corrections_by_refund ON customer_refund_corrections (refund_revision, revision);

CREATE TABLE customer_refund_correction_sources (
    revision INTEGER NOT NULL REFERENCES customer_refund_corrections (revision),
    receipt_revision INTEGER NOT NULL REFERENCES customer_receipts (revision),
    cash_paisa INTEGER NOT NULL CHECK (cash_paisa > 0),
    PRIMARY KEY (revision, receipt_revision)
) STRICT;

CREATE INDEX customer_refund_correction_sources_by_receipt ON customer_refund_correction_sources (receipt_revision, revision);

CREATE VIEW customer_refund_versions AS
SELECT revision AS refund_revision, revision, cash_paisa FROM customer_refunds
UNION ALL SELECT refund_revision, revision, cash_paisa FROM customer_refund_corrections;

CREATE VIEW customer_refund_funding_versions AS
SELECT revision AS refund_revision, revision, receipt_revision, cash_paisa FROM customer_refund_sources
UNION ALL
SELECT c.refund_revision, c.revision, s.receipt_revision, s.cash_paisa
FROM customer_refund_correction_sources AS s JOIN customer_refund_corrections AS c USING (revision);

CREATE TRIGGER customer_refund_correction_no_update BEFORE UPDATE ON customer_refund_corrections
BEGIN SELECT RAISE(ABORT, 'refund correction history is immutable'); END;
CREATE TRIGGER customer_refund_correction_no_delete BEFORE DELETE ON customer_refund_corrections
BEGIN SELECT RAISE(ABORT, 'refund correction history is retained'); END;
CREATE TRIGGER customer_refund_correction_source_no_update BEFORE UPDATE ON customer_refund_correction_sources
BEGIN SELECT RAISE(ABORT, 'refund funding history is immutable'); END;
CREATE TRIGGER customer_refund_correction_source_no_delete BEFORE DELETE ON customer_refund_correction_sources
BEGIN SELECT RAISE(ABORT, 'refund funding history is retained'); END;

DROP TRIGGER customer_return_refund_event_guard;
CREATE TRIGGER customer_return_refund_event_guard BEFORE INSERT ON audit_log
WHEN EXISTS (
    SELECT 1 FROM posted_events AS e WHERE e.prefix IN ('RET', 'REF')
       AND (e.event_id = NEW.event_id AND e.created_revision <> NEW.revision
            OR e.event_id = (SELECT reverses_event_id FROM posted_events WHERE event_id = NEW.event_id))
)
AND NOT EXISTS (
    SELECT 1 FROM customer_return_voids AS v JOIN audit_log AS original ON original.revision = v.return_revision
    WHERE v.revision = NEW.revision AND NEW.action = 'void' AND original.event_id = NEW.event_id
        AND original.business_date = NEW.business_date
)
AND NOT EXISTS (
    SELECT 1 FROM customer_refund_corrections AS c JOIN audit_log AS original ON original.revision = c.refund_revision
    WHERE c.revision = NEW.revision AND original.event_id = NEW.event_id
        AND original.business_date = NEW.business_date
        AND ((NEW.action = 'edit' AND c.cash_paisa > 0) OR (NEW.action = 'void' AND c.cash_paisa = 0))
)
BEGIN SELECT RAISE(ABORT, 'return and refund corrections require reconciliation'); END;

DROP TRIGGER dispatch_allocation_replay_source;
CREATE TRIGGER dispatch_allocation_replay_source BEFORE INSERT ON dispatch_allocation_replay
WHEN NOT EXISTS (SELECT 1 FROM dispatch_edits WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM dispatch_cancellations WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_return_voids WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_refund_corrections WHERE revision = NEW.revision)
BEGIN SELECT RAISE(ABORT, 'missing historical allocation correction source'); END;

DROP TRIGGER customer_return_replay_source;
CREATE TRIGGER customer_return_replay_source BEFORE INSERT ON customer_return_replay
WHEN NOT EXISTS (SELECT 1 FROM dispatch_edits WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_receipt_financial_corrections WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_return_voids WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_refund_corrections WHERE revision = NEW.revision)
BEGIN SELECT RAISE(ABORT, 'missing historical return correction source'); END;
