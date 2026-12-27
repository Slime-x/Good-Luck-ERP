CREATE TABLE historical_dispatch_posts (
    revision INTEGER PRIMARY KEY REFERENCES dispatches (revision),
    request TEXT NOT NULL CHECK (json_valid(request))
) STRICT;

CREATE TRIGGER historical_dispatch_post_no_update BEFORE UPDATE ON historical_dispatch_posts
BEGIN SELECT RAISE(ABORT, 'historical dispatch post review is immutable'); END;
CREATE TRIGGER historical_dispatch_post_no_delete BEFORE DELETE ON historical_dispatch_posts
BEGIN SELECT RAISE(ABORT, 'historical dispatch post review is retained'); END;

DROP TRIGGER dispatch_stock_reconciliation_source;
CREATE TRIGGER dispatch_stock_reconciliation_source BEFORE INSERT ON dispatch_stock_reconciliations
WHEN NOT EXISTS (SELECT 1 FROM dispatch_edits WHERE revision=NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM dispatch_cancellations WHERE revision=NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM historical_dispatch_posts WHERE revision=NEW.revision)
BEGIN SELECT RAISE(ABORT, 'missing approved dispatch stock reconciliation source'); END;

DROP TRIGGER dispatch_allocation_replay_source;
CREATE TRIGGER dispatch_allocation_replay_source BEFORE INSERT ON dispatch_allocation_replay
WHEN NOT EXISTS (SELECT 1 FROM dispatch_edits WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM dispatch_cancellations WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_return_voids WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_refund_corrections WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_opening_reconciliations WHERE revision = NEW.revision AND customer_id = NEW.customer_id)
 AND NOT EXISTS (SELECT 1 FROM customer_receipt_date_corrections AS c JOIN customer_receipts AS r ON r.revision=c.receipt_revision
                 WHERE c.revision=NEW.revision AND r.customer_id=NEW.customer_id)
 AND NOT EXISTS (SELECT 1 FROM historical_dispatch_posts AS h JOIN dispatches AS d USING (revision)
                 WHERE h.revision=NEW.revision AND d.customer_id=NEW.customer_id)
BEGIN SELECT RAISE(ABORT, 'missing historical allocation correction source'); END;

DROP TRIGGER dispatch_advance_amendment_source;
CREATE TRIGGER dispatch_advance_amendment_source BEFORE INSERT ON dispatch_advance_amendments
WHEN NOT EXISTS (SELECT 1 FROM dispatch_edits WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM dispatch_cancellations WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_opening_reconciliations WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_receipt_date_corrections WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM historical_dispatch_posts WHERE revision=NEW.revision)
BEGIN SELECT RAISE(ABORT, 'missing historical advance amendment source'); END;

DROP TRIGGER customer_return_replay_source;
CREATE TRIGGER customer_return_replay_source BEFORE INSERT ON customer_return_replay
WHEN NOT EXISTS (SELECT 1 FROM dispatch_edits WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_receipt_financial_corrections WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_return_voids WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_refund_corrections WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_opening_reconciliations WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_receipt_date_corrections WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM historical_dispatch_posts WHERE revision=NEW.revision)
BEGIN SELECT RAISE(ABORT, 'missing historical return correction source'); END;
