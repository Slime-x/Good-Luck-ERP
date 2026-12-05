ALTER TABLE inventory_movements ADD COLUMN previous_shortage_pairs INTEGER NOT NULL DEFAULT 0
    CHECK (previous_shortage_pairs >= 0
        AND (previous_shortage_pairs = 0 OR (kind = 'count' AND article_id IS NOT NULL)));

ALTER TABLE production_stock_movements ADD COLUMN shortage_pairs INTEGER NOT NULL DEFAULT 0
    CHECK (shortage_pairs <= 0 AND (shortage_pairs = 0 OR material_millionths = 0));

CREATE UNIQUE INDEX dispatch_branch_relationship ON customer_branches (id, customer_id);

CREATE TABLE dispatches (
    revision INTEGER PRIMARY KEY REFERENCES audit_log (revision),
    customer_id TEXT NOT NULL REFERENCES customers (id),
    branch_id TEXT,
    line_count INTEGER NOT NULL CHECK (line_count > 0),
    total_pairs INTEGER NOT NULL CHECK (total_pairs > 0),
    revenue_paisa INTEGER NOT NULL CHECK (revenue_paisa >= 0),
    estimated_cost_paisa INTEGER NOT NULL CHECK (estimated_cost_paisa >= 0),
    archived_stock_confirmed INTEGER NOT NULL CHECK (archived_stock_confirmed IN (0, 1)),
    shortage_confirmed INTEGER NOT NULL CHECK (shortage_confirmed IN (0, 1)),
    UNIQUE (revision, customer_id, revenue_paisa),
    FOREIGN KEY (branch_id, customer_id) REFERENCES customer_branches (id, customer_id)
) STRICT;

CREATE INDEX dispatches_by_customer ON dispatches (customer_id, revision);

CREATE TABLE dispatch_lines (
    revision INTEGER NOT NULL REFERENCES dispatches (revision),
    position INTEGER NOT NULL CHECK (position > 0),
    article_id TEXT NOT NULL,
    colour_id TEXT NOT NULL,
    pairs_per_carton INTEGER NOT NULL CHECK (pairs_per_carton IN (20, 30)),
    carton_material_id TEXT NOT NULL,
    cartons INTEGER NOT NULL CHECK (cartons >= 0),
    loose_pairs INTEGER NOT NULL CHECK (loose_pairs >= 0),
    total_pairs INTEGER GENERATED ALWAYS AS (cartons * pairs_per_carton + loose_pairs) STORED,
    selling_price_paisa INTEGER NOT NULL CHECK (selling_price_paisa >= 0),
    estimated_cost_paisa INTEGER NOT NULL CHECK (estimated_cost_paisa >= 0),
    price_source TEXT NOT NULL CHECK (price_source IN ('override', 'customer', 'catalogue')),
    cost_source TEXT NOT NULL CHECK (cost_source IN ('override', 'colour', 'catalogue')),
    archived_variant INTEGER NOT NULL CHECK (archived_variant IN (0, 1)),
    PRIMARY KEY (revision, position),
    FOREIGN KEY (colour_id, article_id) REFERENCES article_colours (id, article_id),
    FOREIGN KEY (article_id, pairs_per_carton, carton_material_id)
        REFERENCES articles (id, pairs_per_carton, carton_material_id),
    CHECK (cartons <= (9223372036854775807 - loose_pairs) / pairs_per_carton),
    CHECK (total_pairs > 0),
    CHECK (selling_price_paisa <= 9223372036854775807 / total_pairs),
    CHECK (estimated_cost_paisa <= 9223372036854775807 / total_pairs)
) STRICT;

CREATE INDEX dispatch_lines_by_colour ON dispatch_lines (colour_id, revision);
CREATE INDEX dispatch_lines_by_article ON dispatch_lines (article_id, revision);

CREATE TABLE dispatch_stock_movements (
    revision INTEGER NOT NULL REFERENCES dispatches (revision),
    colour_id TEXT NOT NULL REFERENCES article_colours (id),
    packed_pairs INTEGER NOT NULL CHECK (packed_pairs <= 0),
    unpacked_pairs INTEGER NOT NULL,
    shortage_pairs INTEGER NOT NULL CHECK (shortage_pairs >= 0),
    PRIMARY KEY (revision, colour_id)
) STRICT;

CREATE INDEX dispatch_stock_by_colour ON dispatch_stock_movements (colour_id, revision);

CREATE TABLE dispatch_obligations (
    dispatch_revision INTEGER PRIMARY KEY,
    customer_id TEXT NOT NULL,
    face_paisa INTEGER NOT NULL CHECK (face_paisa > 0),
    FOREIGN KEY (dispatch_revision, customer_id, face_paisa)
        REFERENCES dispatches (revision, customer_id, revenue_paisa)
) STRICT;

CREATE INDEX dispatch_obligations_by_customer ON dispatch_obligations (customer_id, dispatch_revision);

CREATE TRIGGER dispatch_source BEFORE INSERT ON dispatches
WHEN NOT EXISTS (
    SELECT 1 FROM audit_log AS a JOIN posted_events AS e USING (event_id)
    WHERE a.revision = NEW.revision AND a.action = 'post' AND e.prefix = 'D'
        AND EXISTS (SELECT 1 FROM master_entities WHERE id = NEW.customer_id AND archived = 0)
        AND (NEW.branch_id IS NULL OR EXISTS (
            SELECT 1 FROM master_entities WHERE id = NEW.branch_id AND archived = 0
        ))
)
BEGIN SELECT RAISE(ABORT, 'invalid dispatch source'); END;

CREATE TRIGGER dispatch_posted_event_no_change BEFORE INSERT ON audit_log
WHEN EXISTS (
    SELECT 1 FROM dispatches AS d JOIN audit_log AS a USING (revision)
    WHERE a.event_id = NEW.event_id
       OR a.event_id = (SELECT reverses_event_id FROM posted_events WHERE event_id = NEW.event_id)
)
BEGIN SELECT RAISE(ABORT, 'dispatch corrections require reconciliation'); END;

CREATE TRIGGER dispatch_line_archive BEFORE INSERT ON dispatch_lines
WHEN NEW.archived_variant <> (
    SELECT colour.archived OR article.archived
    FROM master_entities AS colour, master_entities AS article
    WHERE colour.id = NEW.colour_id AND article.id = NEW.article_id
) OR (NEW.archived_variant = 1 AND NOT EXISTS (
    SELECT 1 FROM dispatches WHERE revision = NEW.revision AND archived_stock_confirmed = 1
))
BEGIN SELECT RAISE(ABORT, 'archived stock requires confirmed sell-through'); END;

CREATE TRIGGER dispatch_stock_source BEFORE INSERT ON dispatch_stock_movements
WHEN NOT EXISTS (
    SELECT 1 FROM dispatch_lines AS l JOIN dispatches AS d USING (revision)
    WHERE l.revision = NEW.revision AND l.colour_id = NEW.colour_id
        AND NEW.packed_pairs % l.pairs_per_carton = 0
        AND (NEW.shortage_pairs = 0 OR (l.archived_variant = 0 AND d.shortage_confirmed = 1))
)
BEGIN SELECT RAISE(ABORT, 'invalid dispatch stock movement'); END;

CREATE TRIGGER dispatch_no_update BEFORE UPDATE ON dispatches
BEGIN SELECT RAISE(ABORT, 'dispatch history is immutable'); END;
CREATE TRIGGER dispatch_no_delete BEFORE DELETE ON dispatches
BEGIN SELECT RAISE(ABORT, 'dispatch history is retained'); END;
CREATE TRIGGER dispatch_line_no_update BEFORE UPDATE ON dispatch_lines
BEGIN SELECT RAISE(ABORT, 'dispatch lines are immutable'); END;
CREATE TRIGGER dispatch_line_no_delete BEFORE DELETE ON dispatch_lines
BEGIN SELECT RAISE(ABORT, 'dispatch lines are retained'); END;
CREATE TRIGGER dispatch_stock_no_update BEFORE UPDATE ON dispatch_stock_movements
BEGIN SELECT RAISE(ABORT, 'dispatch movements are immutable'); END;
CREATE TRIGGER dispatch_stock_no_delete BEFORE DELETE ON dispatch_stock_movements
BEGIN SELECT RAISE(ABORT, 'dispatch movements are retained'); END;
CREATE TRIGGER dispatch_obligation_no_update BEFORE UPDATE ON dispatch_obligations
BEGIN SELECT RAISE(ABORT, 'dispatch obligations are immutable'); END;
CREATE TRIGGER dispatch_obligation_no_delete BEFORE DELETE ON dispatch_obligations
BEGIN SELECT RAISE(ABORT, 'dispatch obligations are retained'); END;
