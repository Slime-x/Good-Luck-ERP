CREATE TABLE dispatch_stock_reconciliations (
    revision INTEGER NOT NULL REFERENCES audit_log (revision),
    dispatch_revision INTEGER NOT NULL,
    colour_id TEXT NOT NULL,
    packed_pairs INTEGER NOT NULL CHECK (packed_pairs <= 0),
    unpacked_pairs INTEGER NOT NULL,
    shortage_pairs INTEGER NOT NULL CHECK (shortage_pairs >= 0),
    PRIMARY KEY (revision, dispatch_revision, colour_id),
    FOREIGN KEY (dispatch_revision, colour_id) REFERENCES dispatch_stock_movements (revision, colour_id),
    CHECK (dispatch_revision < revision)
) STRICT;

CREATE INDEX dispatch_stock_reconciliations_by_dispatch ON dispatch_stock_reconciliations (dispatch_revision, colour_id, revision);

CREATE TRIGGER dispatch_stock_reconciliation_source BEFORE INSERT ON dispatch_stock_reconciliations
WHEN NOT EXISTS (SELECT 1 FROM dispatch_edits WHERE revision=NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM dispatch_cancellations WHERE revision=NEW.revision)
BEGIN SELECT RAISE(ABORT, 'missing approved dispatch stock reconciliation source'); END;

CREATE TRIGGER dispatch_stock_reconciliation_no_update BEFORE UPDATE ON dispatch_stock_reconciliations
BEGIN SELECT RAISE(ABORT, 'historical dispatch deductions are immutable'); END;
CREATE TRIGGER dispatch_stock_reconciliation_no_delete BEFORE DELETE ON dispatch_stock_reconciliations
BEGIN SELECT RAISE(ABORT, 'historical dispatch deductions are retained'); END;
