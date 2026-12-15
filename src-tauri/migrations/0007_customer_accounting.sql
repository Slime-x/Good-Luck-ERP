-- Existing dispatches predate operational receipts. NULL means automatic on new posts.
ALTER TABLE dispatches ADD COLUMN advance_override_paisa INTEGER DEFAULT -1
    CHECK (advance_override_paisa >= -1);

CREATE TABLE customer_accounting_start (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    prior_revision INTEGER NOT NULL CHECK (prior_revision >= 0)
) STRICT;
INSERT INTO customer_accounting_start SELECT singleton, revision FROM data_state;

CREATE UNIQUE INDEX dispatch_obligation_owner ON dispatch_obligations (dispatch_revision, customer_id);

CREATE TABLE customer_receipts (
    revision INTEGER PRIMARY KEY REFERENCES audit_log (revision),
    customer_id TEXT NOT NULL REFERENCES customers (id),
    cash_paisa INTEGER NOT NULL CHECK (cash_paisa >= 0),
    method TEXT CHECK (length(method) BETWEEN 1 AND 80),
    notes TEXT CHECK (length(notes) BETWEEN 1 AND 500),
    mode TEXT NOT NULL CHECK (mode IN ('fifo', 'manual', 'settlement')),
    UNIQUE (revision, customer_id),
    CHECK ((cash_paisa > 0) = (method IS NOT NULL)),
    CHECK (cash_paisa > 0 OR mode = 'settlement')
) STRICT;

CREATE INDEX customer_receipts_by_customer ON customer_receipts (customer_id, revision);

CREATE TABLE customer_allocations (
    revision INTEGER NOT NULL REFERENCES audit_log (revision),
    position INTEGER NOT NULL CHECK (position > 0),
    customer_id TEXT NOT NULL REFERENCES customers (id),
    receipt_revision INTEGER,
    opening_revision INTEGER,
    dispatch_revision INTEGER,
    cash_paisa INTEGER NOT NULL CHECK (cash_paisa >= 0),
    waiver_paisa INTEGER NOT NULL CHECK (waiver_paisa >= 0),
    realised_margin_paisa INTEGER,
    PRIMARY KEY (revision, position),
    FOREIGN KEY (receipt_revision, customer_id) REFERENCES customer_receipts (revision, customer_id),
    FOREIGN KEY (opening_revision, customer_id) REFERENCES opening_accounts (revision, party_id),
    FOREIGN KEY (dispatch_revision, customer_id)
        REFERENCES dispatch_obligations (dispatch_revision, customer_id),
    CHECK ((opening_revision IS NULL) <> (dispatch_revision IS NULL)),
    CHECK ((cash_paisa > 0) = (receipt_revision IS NOT NULL)),
    CHECK (cash_paisa > 0 OR waiver_paisa > 0),
    CHECK (receipt_revision <= revision AND opening_revision <= revision AND dispatch_revision <= revision)
) STRICT;

CREATE INDEX customer_allocations_by_receipt ON customer_allocations (receipt_revision, revision);
CREATE INDEX customer_allocations_by_dispatch ON customer_allocations (dispatch_revision, revision);
CREATE INDEX customer_allocations_by_opening ON customer_allocations (customer_id, opening_revision, revision);
CREATE INDEX customer_allocations_by_customer ON customer_allocations (customer_id, revision);

CREATE TRIGGER customer_receipt_source BEFORE INSERT ON customer_receipts
WHEN NOT EXISTS (
    SELECT 1 FROM audit_log AS a JOIN posted_events AS e USING (event_id)
    WHERE a.revision = NEW.revision AND a.action = 'post' AND e.prefix = 'P'
)
BEGIN SELECT RAISE(ABORT, 'invalid customer receipt source'); END;

CREATE TRIGGER customer_allocation_source BEFORE INSERT ON customer_allocations
WHEN NOT (
    EXISTS (
        SELECT 1 FROM customer_receipts AS r
        WHERE r.revision = NEW.revision AND r.customer_id = NEW.customer_id
            AND (NEW.receipt_revision IS NULL OR NEW.receipt_revision = r.revision)
            AND (NEW.waiver_paisa = 0 OR r.mode = 'settlement')
    ) OR (
        NEW.dispatch_revision IS NEW.revision AND NEW.receipt_revision < NEW.revision
            AND NEW.waiver_paisa = 0
    )
)
OR EXISTS (
    SELECT 1 FROM audit_log AS a, audit_log AS b WHERE a.revision = NEW.revision
        AND b.revision IN (NEW.receipt_revision, NEW.opening_revision, NEW.dispatch_revision)
        AND b.business_date > a.business_date
)
OR (NEW.opening_revision IS NOT NULL AND NOT EXISTS (
    SELECT 1 FROM opening_accounts AS o WHERE o.revision = NEW.opening_revision
        AND o.party_id = NEW.customer_id AND o.balance_kind = 'due'
        AND o.revision = (SELECT max(revision) FROM opening_accounts WHERE party_id = o.party_id)
))
BEGIN SELECT RAISE(ABORT, 'invalid customer allocation source'); END;

CREATE TRIGGER customer_allocation_limits BEFORE INSERT ON customer_allocations
WHEN NEW.cash_paisa > (
    SELECT cash_paisa FROM customer_receipts WHERE revision = NEW.receipt_revision
) - (
    SELECT coalesce(sum(cash_paisa), 0) FROM customer_allocations WHERE receipt_revision = NEW.receipt_revision
)
OR NEW.cash_paisa > coalesce(
    (SELECT face_paisa FROM dispatch_obligations WHERE dispatch_revision = NEW.dispatch_revision),
    (SELECT amount_paisa FROM opening_accounts WHERE revision = NEW.opening_revision AND party_id = NEW.customer_id)
) - NEW.waiver_paisa - (
    SELECT coalesce(sum(cash_paisa + waiver_paisa), 0) FROM customer_allocations
    WHERE dispatch_revision = NEW.dispatch_revision
       OR (opening_revision = NEW.opening_revision AND customer_id = NEW.customer_id)
)
BEGIN SELECT RAISE(ABORT, 'customer allocation exceeds its source or obligation'); END;

CREATE TRIGGER customer_opening_with_receipts BEFORE INSERT ON opening_accounts
WHEN NEW.party_kind = 'customer' AND EXISTS (
    SELECT 1 FROM customer_receipts WHERE customer_id = NEW.party_id
)
BEGIN SELECT RAISE(ABORT, 'customer opening requires receipt reconciliation'); END;

CREATE TRIGGER customer_receipt_event_no_change BEFORE INSERT ON audit_log
WHEN EXISTS (
    SELECT 1 FROM customer_receipts AS r JOIN audit_log AS a USING (revision)
    WHERE a.event_id = NEW.event_id
       OR a.event_id = (SELECT reverses_event_id FROM posted_events WHERE event_id = NEW.event_id)
)
BEGIN SELECT RAISE(ABORT, 'customer receipt corrections require reconciliation'); END;

CREATE TRIGGER customer_receipt_no_update BEFORE UPDATE ON customer_receipts
BEGIN SELECT RAISE(ABORT, 'customer receipts are immutable'); END;
CREATE TRIGGER customer_receipt_no_delete BEFORE DELETE ON customer_receipts
BEGIN SELECT RAISE(ABORT, 'customer receipt history is retained'); END;
CREATE TRIGGER customer_allocation_no_update BEFORE UPDATE ON customer_allocations
BEGIN SELECT RAISE(ABORT, 'customer allocations are immutable'); END;
CREATE TRIGGER customer_allocation_no_delete BEFORE DELETE ON customer_allocations
BEGIN SELECT RAISE(ABORT, 'customer allocation history is retained'); END;
CREATE TRIGGER customer_accounting_start_no_update BEFORE UPDATE ON customer_accounting_start
BEGIN SELECT RAISE(ABORT, 'customer accounting start is immutable'); END;
CREATE TRIGGER customer_accounting_start_no_delete BEFORE DELETE ON customer_accounting_start
BEGIN SELECT RAISE(ABORT, 'customer accounting start is retained'); END;
