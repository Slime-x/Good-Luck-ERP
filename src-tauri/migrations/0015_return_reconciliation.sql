CREATE TABLE customer_return_replay (
    revision INTEGER NOT NULL REFERENCES audit_log (revision),
    position INTEGER NOT NULL CHECK (position > 0),
    return_revision INTEGER NOT NULL REFERENCES customer_returns (revision),
    kind TEXT NOT NULL CHECK (kind IN ('obligation', 'cash', 'advance', 'line')),
    opening_revision INTEGER,
    dispatch_revision INTEGER REFERENCES dispatches (revision),
    receipt_revision INTEGER REFERENCES customer_receipts (revision),
    line_position INTEGER,
    amount_paisa INTEGER NOT NULL,
    cost_paisa INTEGER NOT NULL,
    realised_margin_paisa INTEGER,
    PRIMARY KEY (revision, position),
    FOREIGN KEY (return_revision, line_position) REFERENCES customer_return_lines (revision, position),
    CHECK (return_revision < revision),
    CHECK (
        (kind IN ('obligation', 'cash') AND ((opening_revision IS NULL) <> (dispatch_revision IS NULL))
            AND (receipt_revision IS NOT NULL) = (kind = 'cash') AND line_position IS NULL)
        OR (kind IN ('advance', 'line') AND opening_revision IS NULL AND dispatch_revision IS NULL
            AND (receipt_revision IS NOT NULL) = (kind = 'advance')
            AND (line_position IS NOT NULL) = (kind = 'line'))
    )
) STRICT;

CREATE INDEX customer_return_replay_by_return ON customer_return_replay (return_revision, kind, revision);
CREATE INDEX customer_return_replay_by_receipt ON customer_return_replay (receipt_revision, revision);

DROP TRIGGER dispatch_allocation_replay_source;
CREATE TRIGGER dispatch_allocation_replay_source BEFORE INSERT ON dispatch_allocation_replay
WHEN NOT EXISTS (SELECT 1 FROM dispatch_edits WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM dispatch_cancellations WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_return_voids WHERE revision = NEW.revision)
BEGIN SELECT RAISE(ABORT, 'missing historical allocation correction source'); END;

CREATE TRIGGER customer_return_replay_source BEFORE INSERT ON customer_return_replay
WHEN NOT EXISTS (SELECT 1 FROM dispatch_edits WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_receipt_financial_corrections WHERE revision = NEW.revision)
 AND NOT EXISTS (SELECT 1 FROM customer_return_voids WHERE revision = NEW.revision)
BEGIN SELECT RAISE(ABORT, 'missing historical return correction source'); END;

CREATE TRIGGER customer_return_replay_no_update BEFORE UPDATE ON customer_return_replay
BEGIN SELECT RAISE(ABORT, 'return reconciliation history is immutable'); END;
CREATE TRIGGER customer_return_replay_no_delete BEFORE DELETE ON customer_return_replay
BEGIN SELECT RAISE(ABORT, 'return reconciliation history is retained'); END;

DROP VIEW effective_return_obligation_effects;
CREATE VIEW effective_return_obligation_effects AS
SELECT revision, customer_id, opening_revision, dispatch_revision, credit_paisa, cost_reversal_paisa
FROM customer_return_obligation_effects
UNION ALL
SELECT v.revision, x.customer_id, x.opening_revision, x.dispatch_revision, -x.credit_paisa, -x.cost_reversal_paisa
FROM customer_return_obligation_effects AS x JOIN customer_return_voids AS v ON v.return_revision = x.revision
UNION ALL
SELECT x.revision, r.customer_id, x.opening_revision, x.dispatch_revision, x.amount_paisa, x.cost_paisa
FROM customer_return_replay AS x JOIN customer_returns AS r ON r.revision = x.return_revision
WHERE x.kind = 'obligation'
UNION ALL
SELECT v.revision, r.customer_id, x.opening_revision, x.dispatch_revision, -x.amount_paisa, -x.cost_paisa
FROM customer_return_replay AS x JOIN customer_returns AS r ON r.revision = x.return_revision
JOIN customer_return_voids AS v ON v.return_revision = x.return_revision
WHERE x.kind = 'obligation';

DROP VIEW effective_customer_allocations;
CREATE VIEW effective_customer_allocations AS
SELECT revision, position, customer_id, receipt_revision, opening_revision, dispatch_revision,
    cash_paisa, waiver_paisa, realised_margin_paisa FROM customer_allocations
UNION ALL
SELECT revision, position, customer_id, receipt_revision, opening_revision, dispatch_revision,
    cash_paisa, waiver_paisa, realised_margin_paisa FROM customer_allocation_changes
UNION ALL
SELECT revision, position, customer_id, receipt_revision, opening_revision, dispatch_revision,
    cash_paisa, 0, NULL FROM customer_return_cash_effects
UNION ALL
SELECT v.revision, x.position, x.customer_id, x.receipt_revision, x.opening_revision, x.dispatch_revision,
    -x.cash_paisa, 0, NULL
FROM customer_return_cash_effects AS x JOIN customer_return_voids AS v ON v.return_revision = x.revision
UNION ALL
SELECT x.revision, x.position, r.customer_id, x.receipt_revision, x.opening_revision, x.dispatch_revision,
    x.amount_paisa, 0, NULL
FROM customer_return_replay AS x JOIN customer_returns AS r ON r.revision = x.return_revision
WHERE x.kind = 'cash'
UNION ALL
SELECT v.revision, x.position, r.customer_id, x.receipt_revision, x.opening_revision, x.dispatch_revision,
    -x.amount_paisa, 0, NULL
FROM customer_return_replay AS x JOIN customer_returns AS r ON r.revision = x.return_revision
JOIN customer_return_voids AS v ON v.return_revision = x.return_revision
WHERE x.kind = 'cash';

CREATE VIEW effective_return_lines AS
SELECT l.revision, l.position, l.dispatch_position, l.colour_id, l.packed_pairs, l.unpacked_pairs,
    l.damaged_pairs, l.credit_paisa + coalesce(sum(x.amount_paisa), 0) AS credit_paisa,
    l.cost_per_pair_paisa + coalesce(sum(x.cost_paisa), 0) AS cost_per_pair_paisa
FROM customer_return_lines AS l LEFT JOIN customer_return_replay AS x
  ON x.return_revision = l.revision AND x.line_position = l.position AND x.kind = 'line'
GROUP BY l.revision, l.position;
