CREATE TABLE dispatch_allocation_replay (
    revision INTEGER NOT NULL REFERENCES audit_log (revision),
    position INTEGER NOT NULL CHECK (position > 0),
    event_revision INTEGER NOT NULL REFERENCES audit_log (revision),
    customer_id TEXT NOT NULL REFERENCES customers (id),
    receipt_revision INTEGER,
    opening_revision INTEGER,
    dispatch_revision INTEGER REFERENCES dispatches (revision),
    cash_paisa INTEGER NOT NULL,
    waiver_paisa INTEGER NOT NULL,
    realised_margin_paisa INTEGER,
    PRIMARY KEY (revision, position),
    FOREIGN KEY (receipt_revision, customer_id) REFERENCES customer_receipts (revision, customer_id),
    FOREIGN KEY (opening_revision, customer_id) REFERENCES opening_accounts (revision, party_id),
    CHECK ((opening_revision IS NULL) <> (dispatch_revision IS NULL)),
    CHECK (event_revision <= revision)
) STRICT;

CREATE INDEX dispatch_allocation_replay_by_event ON dispatch_allocation_replay (event_revision, revision);
CREATE INDEX dispatch_allocation_replay_by_receipt ON dispatch_allocation_replay (receipt_revision, revision);


CREATE TRIGGER dispatch_allocation_replay_source BEFORE INSERT ON dispatch_allocation_replay
WHEN NOT EXISTS (SELECT 1 FROM dispatch_edits WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM dispatch_cancellations WHERE revision = NEW.revision)
BEGIN SELECT RAISE(ABORT, 'missing dispatch correction source'); END;

CREATE TRIGGER dispatch_allocation_replay_no_update BEFORE UPDATE ON dispatch_allocation_replay
BEGIN SELECT RAISE(ABORT, 'dispatch allocation history is immutable'); END;
CREATE TRIGGER dispatch_allocation_replay_no_delete BEFORE DELETE ON dispatch_allocation_replay
BEGIN SELECT RAISE(ABORT, 'dispatch allocation history is retained'); END;

CREATE VIEW customer_allocation_changes AS
SELECT * FROM customer_allocation_replay
UNION ALL SELECT * FROM dispatch_allocation_replay;

DROP VIEW effective_customer_allocations;
CREATE VIEW effective_customer_allocations AS
SELECT revision, position, customer_id, receipt_revision, opening_revision, dispatch_revision,
    cash_paisa, waiver_paisa, realised_margin_paisa
FROM customer_allocations
UNION ALL
SELECT x.revision, x.position, x.customer_id, x.receipt_revision, x.opening_revision,
    x.dispatch_revision, x.cash_paisa, 0, NULL
FROM customer_return_cash_effects AS x
UNION ALL
SELECT v.revision, x.position, x.customer_id, x.receipt_revision, x.opening_revision,
    x.dispatch_revision, -x.cash_paisa, 0, NULL
FROM customer_return_cash_effects AS x JOIN customer_return_voids AS v ON v.return_revision = x.revision
UNION ALL
SELECT revision, position, customer_id, receipt_revision, opening_revision, dispatch_revision,
    cash_paisa, waiver_paisa, realised_margin_paisa
FROM customer_allocation_changes;

CREATE TABLE dispatch_advance_amendments (
    revision INTEGER NOT NULL REFERENCES audit_log (revision),
    dispatch_id TEXT NOT NULL REFERENCES posted_events (event_id),
    instruction TEXT NOT NULL CHECK (json_valid(instruction)),
    PRIMARY KEY (revision, dispatch_id)
) STRICT;

CREATE INDEX dispatch_advance_amendments_by_event ON dispatch_advance_amendments (dispatch_id, revision);

CREATE TRIGGER dispatch_advance_amendment_source BEFORE INSERT ON dispatch_advance_amendments
WHEN NOT EXISTS (SELECT 1 FROM dispatch_edits WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM dispatch_cancellations WHERE revision = NEW.revision)
BEGIN SELECT RAISE(ABORT, 'missing dispatch correction source'); END;

CREATE TRIGGER dispatch_advance_amendment_no_update BEFORE UPDATE ON dispatch_advance_amendments
BEGIN SELECT RAISE(ABORT, 'dispatch advance instruction history is immutable'); END;
CREATE TRIGGER dispatch_advance_amendment_no_delete BEFORE DELETE ON dispatch_advance_amendments
BEGIN SELECT RAISE(ABORT, 'dispatch advance instruction history is retained'); END;
