CREATE TABLE customer_opening_reconciliations (
    revision INTEGER PRIMARY KEY REFERENCES opening_inventory_writes (revision),
    prior_revision INTEGER NOT NULL,
    customer_id TEXT NOT NULL REFERENCES customers (id),
    request TEXT NOT NULL CHECK (json_valid(request)),
    FOREIGN KEY (prior_revision, customer_id) REFERENCES opening_accounts (revision, party_id),
    FOREIGN KEY (revision, customer_id) REFERENCES opening_accounts (revision, party_id) DEFERRABLE INITIALLY DEFERRED,
    CHECK (prior_revision < revision)
) STRICT;

CREATE TRIGGER customer_opening_reconciliation_no_update BEFORE UPDATE ON customer_opening_reconciliations
BEGIN SELECT RAISE(ABORT, 'customer opening reconciliation is immutable'); END;
CREATE TRIGGER customer_opening_reconciliation_no_delete BEFORE DELETE ON customer_opening_reconciliations
BEGIN SELECT RAISE(ABORT, 'customer opening reconciliation history is retained'); END;

DROP TRIGGER customer_opening_with_receipts;
CREATE TRIGGER customer_opening_with_receipts BEFORE INSERT ON opening_accounts
WHEN NEW.party_kind = 'customer' AND EXISTS (
    SELECT 1 FROM customer_receipts WHERE customer_id = NEW.party_id
)
AND NOT EXISTS (SELECT 1 FROM customer_opening_reconciliations WHERE revision = NEW.revision AND customer_id = NEW.party_id)
BEGIN SELECT RAISE(ABORT, 'customer opening requires receipt reconciliation'); END;

DROP TRIGGER customer_opening_with_returns;
CREATE TRIGGER customer_opening_with_returns BEFORE INSERT ON opening_accounts
WHEN EXISTS (
    SELECT 1 FROM customer_return_obligation_effects AS x
    WHERE x.opening_revision IS NOT NULL AND x.customer_id = NEW.party_id
        AND NOT EXISTS (SELECT 1 FROM customer_return_voids AS v WHERE v.return_revision = x.revision)
)
AND NOT EXISTS (SELECT 1 FROM customer_opening_reconciliations WHERE revision = NEW.revision AND customer_id = NEW.party_id)
BEGIN SELECT RAISE(ABORT, 'customer opening requires return reconciliation'); END;

DROP TRIGGER dispatch_allocation_replay_source;
CREATE TRIGGER dispatch_allocation_replay_source BEFORE INSERT ON dispatch_allocation_replay
WHEN NOT EXISTS (SELECT 1 FROM dispatch_edits WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM dispatch_cancellations WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_return_voids WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_refund_corrections WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_opening_reconciliations WHERE revision = NEW.revision AND customer_id = NEW.customer_id)
BEGIN SELECT RAISE(ABORT, 'missing historical allocation correction source'); END;

DROP TRIGGER dispatch_advance_amendment_source;
CREATE TRIGGER dispatch_advance_amendment_source BEFORE INSERT ON dispatch_advance_amendments
WHEN NOT EXISTS (SELECT 1 FROM dispatch_edits WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM dispatch_cancellations WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_opening_reconciliations WHERE revision = NEW.revision)
BEGIN SELECT RAISE(ABORT, 'missing historical advance amendment source'); END;

DROP TRIGGER customer_return_replay_source;
CREATE TRIGGER customer_return_replay_source BEFORE INSERT ON customer_return_replay
WHEN NOT EXISTS (SELECT 1 FROM dispatch_edits WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_receipt_financial_corrections WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_return_voids WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_refund_corrections WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_opening_reconciliations WHERE revision = NEW.revision)
BEGIN SELECT RAISE(ABORT, 'missing historical return correction source'); END;
