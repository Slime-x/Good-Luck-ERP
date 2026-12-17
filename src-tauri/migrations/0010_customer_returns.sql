CREATE TABLE customer_returns (
    revision INTEGER PRIMARY KEY REFERENCES audit_log (revision),
    customer_id TEXT NOT NULL REFERENCES customers (id),
    dispatch_revision INTEGER REFERENCES dispatches (revision),
    request TEXT NOT NULL CHECK (json_valid(request)),
    UNIQUE (revision, customer_id)
) STRICT;

CREATE INDEX customer_returns_by_customer ON customer_returns (customer_id, revision);
CREATE INDEX customer_returns_by_dispatch ON customer_returns (dispatch_revision, revision);

CREATE TABLE customer_return_voids (
    revision INTEGER PRIMARY KEY REFERENCES audit_log (revision) DEFERRABLE INITIALLY DEFERRED,
    return_revision INTEGER NOT NULL UNIQUE REFERENCES customer_returns (revision),
    request TEXT NOT NULL CHECK (json_valid(request)),
    CHECK (revision > return_revision)
) STRICT;

CREATE TRIGGER customer_return_void_no_update BEFORE UPDATE ON customer_return_voids
BEGIN SELECT RAISE(ABORT, 'customer return void history is immutable'); END;
CREATE TRIGGER customer_return_void_no_delete BEFORE DELETE ON customer_return_voids
BEGIN SELECT RAISE(ABORT, 'customer return void history is retained'); END;

CREATE TABLE customer_return_lines (
    revision INTEGER NOT NULL REFERENCES customer_returns (revision),
    position INTEGER NOT NULL CHECK (position > 0),
    dispatch_position INTEGER CHECK (dispatch_position > 0),
    colour_id TEXT NOT NULL REFERENCES article_colours (id),
    packed_pairs INTEGER NOT NULL CHECK (packed_pairs >= 0),
    unpacked_pairs INTEGER NOT NULL CHECK (unpacked_pairs >= 0),
    damaged_pairs INTEGER NOT NULL CHECK (damaged_pairs >= 0),
    credit_paisa INTEGER NOT NULL CHECK (credit_paisa >= 0),
    cost_per_pair_paisa INTEGER CHECK (cost_per_pair_paisa >= 0),
    PRIMARY KEY (revision, position),
    UNIQUE (revision, dispatch_position),
    CHECK (packed_pairs + unpacked_pairs + damaged_pairs > 0)
) STRICT;

CREATE INDEX customer_return_lines_by_colour ON customer_return_lines (colour_id, revision);

CREATE TABLE customer_return_obligation_effects (
    revision INTEGER NOT NULL,
    position INTEGER NOT NULL CHECK (position > 0),
    customer_id TEXT NOT NULL,
    opening_revision INTEGER,
    dispatch_revision INTEGER REFERENCES dispatches (revision),
    credit_paisa INTEGER NOT NULL CHECK (credit_paisa >= 0),
    cost_reversal_paisa INTEGER NOT NULL CHECK (cost_reversal_paisa >= 0),
    realised_margin_paisa INTEGER,
    PRIMARY KEY (revision, position),
    UNIQUE (revision, opening_revision),
    UNIQUE (revision, dispatch_revision),
    FOREIGN KEY (revision, customer_id) REFERENCES customer_returns (revision, customer_id),
    FOREIGN KEY (opening_revision, customer_id) REFERENCES opening_accounts (revision, party_id),
    CHECK ((opening_revision IS NULL) <> (dispatch_revision IS NULL))
) STRICT;

CREATE INDEX customer_return_effects_by_opening ON customer_return_obligation_effects (opening_revision, revision);
CREATE INDEX customer_return_effects_by_dispatch ON customer_return_obligation_effects (dispatch_revision, revision);

CREATE VIEW effective_return_obligation_effects AS
SELECT revision, customer_id, opening_revision, dispatch_revision, credit_paisa, cost_reversal_paisa
FROM customer_return_obligation_effects
UNION ALL
SELECT v.revision, x.customer_id, x.opening_revision, x.dispatch_revision, -x.credit_paisa, -x.cost_reversal_paisa
FROM customer_return_obligation_effects AS x JOIN customer_return_voids AS v ON v.return_revision = x.revision;

CREATE TABLE customer_return_cash_effects (
    revision INTEGER NOT NULL,
    position INTEGER NOT NULL CHECK (position > 0),
    customer_id TEXT NOT NULL,
    receipt_revision INTEGER NOT NULL,
    opening_revision INTEGER,
    dispatch_revision INTEGER REFERENCES dispatches (revision),
    cash_paisa INTEGER NOT NULL CHECK (cash_paisa <> 0),
    PRIMARY KEY (revision, position),
    FOREIGN KEY (revision, customer_id) REFERENCES customer_returns (revision, customer_id),
    FOREIGN KEY (receipt_revision, customer_id) REFERENCES customer_receipts (revision, customer_id),
    FOREIGN KEY (opening_revision, customer_id) REFERENCES opening_accounts (revision, party_id),
    CHECK ((opening_revision IS NULL) <> (dispatch_revision IS NULL))
) STRICT;

CREATE INDEX customer_return_cash_by_receipt ON customer_return_cash_effects (receipt_revision, revision);
CREATE INDEX customer_return_cash_by_dispatch ON customer_return_cash_effects (dispatch_revision, revision);
CREATE INDEX customer_return_cash_by_opening ON customer_return_cash_effects (opening_revision, revision);

CREATE TABLE customer_return_advances (
    revision INTEGER NOT NULL REFERENCES customer_returns (revision),
    receipt_revision INTEGER NOT NULL REFERENCES customer_receipts (revision),
    cash_paisa INTEGER NOT NULL CHECK (cash_paisa > 0),
    PRIMARY KEY (revision, receipt_revision)
) STRICT;

CREATE INDEX customer_return_advances_by_receipt ON customer_return_advances (receipt_revision, revision);

CREATE TABLE customer_refunds (
    revision INTEGER PRIMARY KEY REFERENCES audit_log (revision),
    return_revision INTEGER NOT NULL REFERENCES customer_returns (revision),
    cash_paisa INTEGER NOT NULL CHECK (cash_paisa > 0),
    request TEXT NOT NULL CHECK (json_valid(request))
) STRICT;

CREATE TABLE customer_refund_sources (
    revision INTEGER NOT NULL REFERENCES customer_refunds (revision),
    receipt_revision INTEGER NOT NULL REFERENCES customer_receipts (revision),
    cash_paisa INTEGER NOT NULL CHECK (cash_paisa > 0),
    PRIMARY KEY (revision, receipt_revision)
) STRICT;

CREATE INDEX customer_refund_sources_by_receipt ON customer_refund_sources (receipt_revision, revision);

CREATE TABLE dispatch_cancellations (
    revision INTEGER PRIMARY KEY REFERENCES audit_log (revision) DEFERRABLE INITIALLY DEFERRED,
    dispatch_revision INTEGER NOT NULL UNIQUE REFERENCES dispatches (revision),
    request TEXT NOT NULL CHECK (json_valid(request)),
    CHECK (revision > dispatch_revision)
) STRICT;

CREATE TRIGGER dispatch_cancellation_no_update BEFORE UPDATE ON dispatch_cancellations
BEGIN SELECT RAISE(ABORT, 'dispatch cancellation history is immutable'); END;
CREATE TRIGGER dispatch_cancellation_no_delete BEFORE DELETE ON dispatch_cancellations
BEGIN SELECT RAISE(ABORT, 'dispatch cancellation history is retained'); END;

DROP TRIGGER dispatch_posted_event_no_change;
CREATE TRIGGER dispatch_posted_event_no_change BEFORE INSERT ON audit_log
WHEN EXISTS (
    SELECT 1 FROM dispatches AS d JOIN audit_log AS a USING (revision)
    WHERE a.event_id = NEW.event_id
       OR a.event_id = (SELECT reverses_event_id FROM posted_events WHERE event_id = NEW.event_id)
)
AND NOT EXISTS (
    SELECT 1 FROM dispatch_cancellations AS c JOIN audit_log AS original
         ON original.revision = c.dispatch_revision
    WHERE c.revision = NEW.revision AND original.business_date = NEW.business_date
        AND (NEW.action = 'void' AND original.event_id = NEW.event_id
          OR NEW.action = 'reverse' AND original.event_id = (
                SELECT reverses_event_id FROM posted_events WHERE event_id = NEW.event_id
             ))
)
BEGIN SELECT RAISE(ABORT, 'dispatch corrections require reconciliation'); END;

CREATE VIEW effective_customer_allocations AS
SELECT revision, position, customer_id, receipt_revision, opening_revision, dispatch_revision,
    cash_paisa, waiver_paisa, realised_margin_paisa
FROM customer_allocations
UNION ALL
SELECT x.revision, x.position, x.customer_id, x.receipt_revision, x.opening_revision,
    x.dispatch_revision, x.cash_paisa, 0, NULL
FROM customer_return_cash_effects AS x;

CREATE VIEW customer_return_stock AS
SELECT revision, colour_id, sum(packed_pairs) AS packed_pairs,
       sum(unpacked_pairs) AS unpacked_pairs, sum(damaged_pairs) AS damaged_pairs
FROM customer_return_lines GROUP BY revision, colour_id;

CREATE TRIGGER customer_return_source BEFORE INSERT ON customer_returns
WHEN NOT EXISTS (
    SELECT 1 FROM audit_log AS a JOIN posted_events AS e USING (event_id)
    WHERE a.revision = NEW.revision AND a.action = 'post' AND e.prefix = 'RET'
)
BEGIN SELECT RAISE(ABORT, 'invalid customer return source'); END;

CREATE TRIGGER customer_refund_source BEFORE INSERT ON customer_refunds
WHEN NOT EXISTS (
    SELECT 1 FROM audit_log AS a JOIN posted_events AS e USING (event_id)
    WHERE a.revision = NEW.revision AND a.action = 'post' AND e.prefix = 'REF'
)
BEGIN SELECT RAISE(ABORT, 'invalid customer refund source'); END;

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
BEGIN SELECT RAISE(ABORT, 'return and refund corrections require reconciliation'); END;

CREATE TRIGGER customer_opening_with_returns BEFORE INSERT ON opening_accounts
WHEN EXISTS (
    SELECT 1 FROM customer_return_obligation_effects AS x
    WHERE x.opening_revision IS NOT NULL AND x.customer_id = NEW.party_id
        AND NOT EXISTS (SELECT 1 FROM customer_return_voids AS v WHERE v.return_revision = x.revision)
)
BEGIN SELECT RAISE(ABORT, 'customer opening requires return reconciliation'); END;

DROP TRIGGER customer_allocation_limits;
CREATE TRIGGER customer_allocation_limits BEFORE INSERT ON customer_allocations
WHEN NEW.cash_paisa > (
    SELECT coalesce(
        (SELECT c.cash_paisa FROM customer_receipt_financial_corrections AS c
          WHERE c.receipt_revision = r.revision ORDER BY c.revision DESC LIMIT 1), r.cash_paisa)
    FROM customer_receipts AS r WHERE r.revision = NEW.receipt_revision
) - (
    SELECT coalesce(sum(cash_paisa), 0) FROM effective_customer_allocations
    WHERE receipt_revision = NEW.receipt_revision
) - (
    SELECT coalesce(sum(cash_paisa), 0) FROM customer_refund_sources
    WHERE receipt_revision = NEW.receipt_revision
)
OR NEW.cash_paisa > coalesce(
    (SELECT face_paisa FROM dispatch_obligations WHERE dispatch_revision = NEW.dispatch_revision),
    (SELECT amount_paisa FROM opening_accounts WHERE revision = NEW.opening_revision AND party_id = NEW.customer_id)
) - NEW.waiver_paisa - (
    SELECT coalesce(sum(cash_paisa + waiver_paisa), 0) FROM effective_customer_allocations
    WHERE dispatch_revision = NEW.dispatch_revision
       OR (opening_revision = NEW.opening_revision AND customer_id = NEW.customer_id)
) - (
    SELECT coalesce(sum(credit_paisa), 0) FROM customer_return_obligation_effects AS x
    WHERE (dispatch_revision = NEW.dispatch_revision
       OR (opening_revision = NEW.opening_revision AND customer_id = NEW.customer_id))
       AND NOT EXISTS (SELECT 1 FROM customer_return_voids AS v WHERE v.return_revision = x.revision)
)
BEGIN SELECT RAISE(ABORT, 'customer allocation exceeds its source or obligation'); END;

DROP TRIGGER production_stock_source;
CREATE TRIGGER production_stock_source BEFORE INSERT ON production_stock_movements
WHEN NOT EXISTS (
    SELECT 1 FROM production_writes AS p
    JOIN audit_log AS cause ON cause.revision = NEW.revision
    JOIN posted_events AS e ON e.event_id = cause.event_id
    WHERE p.revision = NEW.production_revision AND p.department = 'shoe'
        AND (e.prefix IN ('SHOE', 'OPEN', 'COUNT') OR EXISTS (
            SELECT 1 FROM customer_returns WHERE revision = NEW.revision
        ) OR EXISTS (
            SELECT 1 FROM dispatch_cancellations WHERE revision = NEW.revision
        ) OR EXISTS (
            SELECT 1 FROM customer_return_voids WHERE revision = NEW.revision
        ))
        AND EXISTS (
            SELECT 1 FROM production_lines AS l WHERE l.revision = p.revision AND (
                (l.colour_id = NEW.target_id AND NEW.material_millionths = 0
                     AND NEW.packed_pairs % l.pairs_per_carton = 0)
                OR (l.carton_material_id = NEW.target_id AND NEW.packed_pairs = 0 AND NEW.unpacked_pairs = 0)
            )
        )
)
BEGIN SELECT RAISE(ABORT, 'invalid production movement source'); END;

CREATE TRIGGER customer_returns_no_update BEFORE UPDATE ON customer_returns
BEGIN SELECT RAISE(ABORT, 'customer return and refund history is immutable'); END;

CREATE TRIGGER customer_returns_no_delete BEFORE DELETE ON customer_returns
BEGIN SELECT RAISE(ABORT, 'customer return and refund history is immutable'); END;

CREATE TRIGGER customer_return_lines_no_update BEFORE UPDATE ON customer_return_lines
BEGIN SELECT RAISE(ABORT, 'customer return and refund history is immutable'); END;

CREATE TRIGGER customer_return_lines_no_delete BEFORE DELETE ON customer_return_lines
BEGIN SELECT RAISE(ABORT, 'customer return and refund history is immutable'); END;

CREATE TRIGGER customer_return_obligation_effects_no_update BEFORE UPDATE ON customer_return_obligation_effects
BEGIN SELECT RAISE(ABORT, 'customer return and refund history is immutable'); END;

CREATE TRIGGER customer_return_obligation_effects_no_delete BEFORE DELETE ON customer_return_obligation_effects
BEGIN SELECT RAISE(ABORT, 'customer return and refund history is immutable'); END;

CREATE TRIGGER customer_return_cash_effects_no_update BEFORE UPDATE ON customer_return_cash_effects
BEGIN SELECT RAISE(ABORT, 'customer return and refund history is immutable'); END;

CREATE TRIGGER customer_return_cash_effects_no_delete BEFORE DELETE ON customer_return_cash_effects
BEGIN SELECT RAISE(ABORT, 'customer return and refund history is immutable'); END;

CREATE TRIGGER customer_return_advances_no_update BEFORE UPDATE ON customer_return_advances
BEGIN SELECT RAISE(ABORT, 'customer return and refund history is immutable'); END;

CREATE TRIGGER customer_return_advances_no_delete BEFORE DELETE ON customer_return_advances
BEGIN SELECT RAISE(ABORT, 'customer return and refund history is immutable'); END;

CREATE TRIGGER customer_refunds_no_update BEFORE UPDATE ON customer_refunds
BEGIN SELECT RAISE(ABORT, 'customer return and refund history is immutable'); END;

CREATE TRIGGER customer_refunds_no_delete BEFORE DELETE ON customer_refunds
BEGIN SELECT RAISE(ABORT, 'customer return and refund history is immutable'); END;

CREATE TRIGGER customer_refund_sources_no_update BEFORE UPDATE ON customer_refund_sources
BEGIN SELECT RAISE(ABORT, 'customer return and refund history is immutable'); END;

CREATE TRIGGER customer_refund_sources_no_delete BEFORE DELETE ON customer_refund_sources
BEGIN SELECT RAISE(ABORT, 'customer return and refund history is immutable'); END;

CREATE TABLE customer_receipt_financial_corrections (
    revision INTEGER PRIMARY KEY REFERENCES audit_log (revision),
    receipt_revision INTEGER NOT NULL REFERENCES customer_receipts (revision),
    cash_paisa INTEGER NOT NULL CHECK (cash_paisa >= 0),
    is_void INTEGER NOT NULL CHECK (is_void IN (0, 1)),
    request TEXT NOT NULL CHECK (json_valid(request)),
    CHECK (receipt_revision < revision AND (is_void = 0 OR cash_paisa = 0))
) STRICT;

CREATE INDEX receipt_financial_corrections_by_receipt ON customer_receipt_financial_corrections (receipt_revision, revision);

CREATE TABLE customer_allocation_replay (
    revision INTEGER NOT NULL REFERENCES customer_receipt_financial_corrections (revision),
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
    CHECK (event_revision < revision)
) STRICT;

CREATE INDEX customer_allocation_replay_by_event ON customer_allocation_replay (event_revision, revision);
CREATE INDEX customer_allocation_replay_by_receipt ON customer_allocation_replay (receipt_revision, revision);

CREATE TRIGGER receipt_financial_correction_source BEFORE INSERT ON customer_receipt_financial_corrections
WHEN NOT EXISTS (
    SELECT 1 FROM audit_log AS a JOIN posted_events AS e USING (event_id)
    WHERE a.revision = NEW.revision AND a.action = 'post' AND e.prefix = 'COR'
)
BEGIN SELECT RAISE(ABORT, 'invalid financial correction source'); END;

CREATE TRIGGER receipt_financial_correction_event_guard BEFORE INSERT ON audit_log
WHEN EXISTS (
    SELECT 1 FROM posted_events AS e WHERE e.prefix = 'COR'
       AND (e.event_id = NEW.event_id AND e.created_revision <> NEW.revision
            OR e.event_id = (SELECT reverses_event_id FROM posted_events WHERE event_id = NEW.event_id))
)
BEGIN SELECT RAISE(ABORT, 'financial correction history is retained'); END;

CREATE TRIGGER receipt_financial_correction_no_update BEFORE UPDATE ON customer_receipt_financial_corrections
BEGIN SELECT RAISE(ABORT, 'receipt financial corrections are immutable'); END;
CREATE TRIGGER receipt_financial_correction_no_delete BEFORE DELETE ON customer_receipt_financial_corrections
BEGIN SELECT RAISE(ABORT, 'receipt financial corrections are retained'); END;
CREATE TRIGGER customer_allocation_replay_no_update BEFORE UPDATE ON customer_allocation_replay
BEGIN SELECT RAISE(ABORT, 'allocation replay history is immutable'); END;
CREATE TRIGGER customer_allocation_replay_no_delete BEFORE DELETE ON customer_allocation_replay
BEGIN SELECT RAISE(ABORT, 'allocation replay history is retained'); END;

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
FROM customer_allocation_replay;
