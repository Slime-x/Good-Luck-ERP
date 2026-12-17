CREATE TABLE customer_receipt_metadata_corrections (
    revision INTEGER PRIMARY KEY REFERENCES audit_log (revision) DEFERRABLE INITIALLY DEFERRED,
    receipt_revision INTEGER NOT NULL REFERENCES customer_receipts (revision),
    previous_revision INTEGER NOT NULL REFERENCES audit_log (revision),
    method TEXT CHECK (length(method) BETWEEN 1 AND 80),
    notes TEXT CHECK (length(notes) BETWEEN 1 AND 500),
    CHECK (receipt_revision <= previous_revision AND previous_revision < revision),
    UNIQUE (receipt_revision, previous_revision)
) STRICT;

CREATE VIEW effective_customer_receipt_metadata AS
SELECT r.revision AS receipt_revision,
    coalesce(c.revision, r.revision) AS revision,
    CASE WHEN c.revision IS NULL THEN r.method ELSE c.method END AS method,
    CASE WHEN c.revision IS NULL THEN r.notes ELSE c.notes END AS notes
FROM customer_receipts AS r
LEFT JOIN customer_receipt_metadata_corrections AS c ON c.revision = (
    SELECT max(revision) FROM customer_receipt_metadata_corrections WHERE receipt_revision = r.revision
);

CREATE TRIGGER receipt_metadata_correction_source BEFORE INSERT ON customer_receipt_metadata_corrections
WHEN EXISTS (SELECT 1 FROM audit_log WHERE revision = NEW.revision)
OR NOT EXISTS (
    SELECT 1 FROM effective_customer_receipt_metadata AS m JOIN customer_receipts AS r
        ON r.revision = m.receipt_revision
    WHERE r.revision = NEW.receipt_revision AND m.revision = NEW.previous_revision
        AND (r.cash_paisa > 0) = (NEW.method IS NOT NULL)
        AND (m.method IS NOT NEW.method OR m.notes IS NOT NEW.notes)
)
BEGIN SELECT RAISE(ABORT, 'invalid receipt metadata correction'); END;

CREATE TRIGGER receipt_metadata_correction_no_update BEFORE UPDATE ON customer_receipt_metadata_corrections
BEGIN SELECT RAISE(ABORT, 'receipt metadata corrections are immutable'); END;
CREATE TRIGGER receipt_metadata_correction_no_delete BEFORE DELETE ON customer_receipt_metadata_corrections
BEGIN SELECT RAISE(ABORT, 'receipt metadata correction history is retained'); END;

-- Preserve the receipt event guard. Admit only a same-date edit backed by a typed correction.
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
BEGIN SELECT RAISE(ABORT, 'customer receipt corrections require reconciliation'); END;
