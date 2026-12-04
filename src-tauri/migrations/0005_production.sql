-- Physical material counts stay nonnegative. A confirmed carton shortage can make
-- the book balance before a physical count negative.
DROP TRIGGER inventory_movement_source;
DROP TRIGGER inventory_movement_no_update;
DROP TRIGGER inventory_movement_no_delete;
DROP INDEX one_inventory_opening;
DROP INDEX inventory_by_target;
ALTER TABLE inventory_movements RENAME TO inventory_movements_v4;

CREATE TABLE inventory_movements (
    revision INTEGER NOT NULL REFERENCES opening_inventory_writes (revision),
    target_id TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('opening', 'openingCorrection', 'count')),
    original_revision INTEGER,
    article_id TEXT,
    pairs_per_carton INTEGER,
    carton_material_id TEXT,
    unit_id TEXT,
    packed_pairs INTEGER NOT NULL CHECK (packed_pairs >= 0),
    unpacked_pairs INTEGER NOT NULL CHECK (unpacked_pairs >= 0),
    damaged_pairs INTEGER NOT NULL CHECK (damaged_pairs >= 0),
    material_millionths INTEGER NOT NULL CHECK (material_millionths >= 0),
    previous_packed_pairs INTEGER NOT NULL CHECK (previous_packed_pairs >= 0),
    previous_unpacked_pairs INTEGER NOT NULL CHECK (previous_unpacked_pairs >= 0),
    previous_damaged_pairs INTEGER NOT NULL CHECK (previous_damaged_pairs >= 0),
    previous_material_millionths INTEGER NOT NULL,
    historical_cost_per_pair_paisa INTEGER CHECK (historical_cost_per_pair_paisa >= 0),
    reason TEXT,
    PRIMARY KEY (revision, target_id),
    FOREIGN KEY (target_id, article_id) REFERENCES article_colours (id, article_id),
    FOREIGN KEY (article_id, pairs_per_carton, carton_material_id)
        REFERENCES articles (id, pairs_per_carton, carton_material_id),
    FOREIGN KEY (target_id, unit_id) REFERENCES materials (id, unit_id),
    FOREIGN KEY (original_revision, target_id) REFERENCES inventory_movements (revision, target_id),
    CHECK ((kind = 'openingCorrection') = (original_revision IS NOT NULL)),
    CHECK (original_revision IS NULL OR original_revision < revision),
    CHECK ((kind = 'count') = (reason IS NOT NULL)),
    CHECK (reason IS NULL OR (length(trim(reason)) BETWEEN 1 AND 500 AND instr(reason, char(0)) = 0)),
    CHECK (kind = 'count' OR (
        previous_packed_pairs = 0 AND previous_unpacked_pairs = 0
        AND previous_damaged_pairs = 0 AND previous_material_millionths = 0
    )),
    CHECK (kind <> 'count' OR historical_cost_per_pair_paisa IS NULL),
    CHECK (previous_material_millionths >= 0
        OR material_millionths <= 9223372036854775807 + previous_material_millionths),
    CHECK (
        (article_id IS NOT NULL AND pairs_per_carton IS NOT NULL AND carton_material_id IS NOT NULL
            AND unit_id IS NULL AND material_millionths = 0 AND previous_material_millionths = 0
            AND packed_pairs % pairs_per_carton = 0 AND previous_packed_pairs % pairs_per_carton = 0
            AND packed_pairs <= 9223372036854775807 - unpacked_pairs - damaged_pairs
            AND previous_packed_pairs <= 9223372036854775807 - previous_unpacked_pairs - previous_damaged_pairs)
        OR
        (article_id IS NULL AND pairs_per_carton IS NULL AND carton_material_id IS NULL AND unit_id IS NOT NULL
            AND packed_pairs = 0 AND unpacked_pairs = 0 AND damaged_pairs = 0
            AND previous_packed_pairs = 0 AND previous_unpacked_pairs = 0 AND previous_damaged_pairs = 0
            AND historical_cost_per_pair_paisa IS NULL)
    )
) STRICT;

INSERT INTO inventory_movements SELECT * FROM inventory_movements_v4;
DROP TABLE inventory_movements_v4;

CREATE UNIQUE INDEX one_inventory_opening ON inventory_movements (target_id) WHERE kind = 'opening';
CREATE INDEX inventory_by_target ON inventory_movements (target_id, revision DESC);

CREATE TRIGGER inventory_movement_source BEFORE INSERT ON inventory_movements
WHEN NOT EXISTS (
    SELECT 1 FROM audit_log AS a JOIN posted_events AS e USING (event_id)
    WHERE a.revision = NEW.revision AND (
        (NEW.kind = 'count' AND e.prefix = 'COUNT' AND a.action = 'post')
        OR (NEW.kind = 'opening' AND e.prefix = 'OPEN' AND a.action = 'post'
            AND EXISTS (SELECT 1 FROM master_entities WHERE id = NEW.target_id AND archived = 0)
            AND (NEW.article_id IS NULL
                OR EXISTS (SELECT 1 FROM master_entities WHERE id = NEW.article_id AND archived = 0)))
        OR (NEW.kind = 'openingCorrection' AND e.prefix = 'OPEN' AND a.action = 'edit' AND EXISTS (
            SELECT 1 FROM inventory_movements AS original JOIN audit_log AS source USING (revision)
            WHERE original.revision = NEW.original_revision AND original.target_id = NEW.target_id
              AND original.kind = 'opening' AND source.event_id = a.event_id
        ))
    )
)
BEGIN SELECT RAISE(ABORT, 'invalid inventory source'); END;

CREATE TRIGGER inventory_movement_no_update BEFORE UPDATE ON inventory_movements
BEGIN SELECT RAISE(ABORT, 'inventory movement history is immutable'); END;
CREATE TRIGGER inventory_movement_no_delete BEFORE DELETE ON inventory_movements
BEGIN SELECT RAISE(ABORT, 'inventory movement history is retained'); END;

CREATE TABLE production_writes (
    revision INTEGER PRIMARY KEY REFERENCES audit_log (revision),
    department TEXT NOT NULL CHECK (department IN ('shoe', 'upper')),
    total_pairs INTEGER NOT NULL CHECK (total_pairs >= 0),
    line_count INTEGER NOT NULL CHECK (line_count >= 0),
    shortage_confirmed INTEGER NOT NULL CHECK (shortage_confirmed IN (0, 1)),
    CHECK (department = 'shoe' OR shortage_confirmed = 0),
    CHECK ((total_pairs = 0) = (line_count = 0))
) STRICT;

CREATE INDEX production_department ON production_writes (department, revision);

CREATE TRIGGER production_write_source BEFORE INSERT ON production_writes
WHEN NOT EXISTS (
    SELECT 1 FROM audit_log AS a JOIN posted_events AS e USING (event_id)
    WHERE a.revision = NEW.revision
        AND e.prefix = CASE NEW.department WHEN 'shoe' THEN 'SHOE' ELSE 'UPPER' END
        AND ((a.action IN ('post', 'edit') AND NEW.total_pairs > 0)
            OR (a.action = 'void' AND NEW.total_pairs = 0))
) OR (NEW.total_pairs > 0 AND EXISTS (
    SELECT 1 FROM production_writes AS p JOIN audit_log AS other USING (revision)
    JOIN audit_log AS incoming ON incoming.revision = NEW.revision
    WHERE p.department = NEW.department AND p.total_pairs > 0
        AND other.business_date = incoming.business_date AND other.event_id <> incoming.event_id
        AND other.revision = (SELECT max(revision) FROM audit_log WHERE event_id = other.event_id)
))
BEGIN SELECT RAISE(ABORT, 'invalid or duplicate daily production'); END;

CREATE TABLE production_lines (
    revision INTEGER NOT NULL REFERENCES production_writes (revision),
    position INTEGER NOT NULL CHECK (position > 0),
    article_id TEXT NOT NULL,
    colour_id TEXT NOT NULL,
    pairs INTEGER NOT NULL CHECK (pairs > 0),
    pairs_per_carton INTEGER NOT NULL,
    carton_material_id TEXT NOT NULL,
    PRIMARY KEY (revision, position),
    FOREIGN KEY (colour_id, article_id) REFERENCES article_colours (id, article_id),
    FOREIGN KEY (article_id, pairs_per_carton, carton_material_id)
        REFERENCES articles (id, pairs_per_carton, carton_material_id)
) STRICT;

CREATE INDEX production_lines_by_colour ON production_lines (colour_id, revision);
CREATE INDEX production_lines_by_article ON production_lines (article_id, revision);

-- A reconciliation can restate a downstream production movement, including to zero.
-- Its write revision identifies the cause. Its production revision identifies the source.
CREATE TABLE production_stock_movements (
    revision INTEGER NOT NULL REFERENCES audit_log (revision),
    production_revision INTEGER NOT NULL REFERENCES production_writes (revision),
    target_id TEXT NOT NULL REFERENCES master_entities (id),
    packed_pairs INTEGER NOT NULL CHECK (packed_pairs >= 0),
    unpacked_pairs INTEGER NOT NULL,
    material_millionths INTEGER NOT NULL CHECK (material_millionths <= 0 AND material_millionths % 1000000 = 0),
    PRIMARY KEY (production_revision, target_id, revision),
    CHECK (revision >= production_revision)
) STRICT;

CREATE INDEX production_stock_by_target ON production_stock_movements (target_id, production_revision, revision);
CREATE INDEX production_stock_by_revision ON production_stock_movements (revision);

CREATE TRIGGER production_stock_source BEFORE INSERT ON production_stock_movements
WHEN NOT EXISTS (
    SELECT 1 FROM production_writes AS p
    JOIN audit_log AS cause ON cause.revision = NEW.revision
    JOIN posted_events AS e ON e.event_id = cause.event_id
    WHERE p.revision = NEW.production_revision AND p.department = 'shoe'
        AND e.prefix IN ('SHOE', 'OPEN', 'COUNT')
        AND EXISTS (
            SELECT 1 FROM production_lines AS l WHERE l.revision = p.revision AND (
                (l.colour_id = NEW.target_id AND NEW.material_millionths = 0
                    AND NEW.packed_pairs % l.pairs_per_carton = 0)
                OR (l.carton_material_id = NEW.target_id AND NEW.packed_pairs = 0 AND NEW.unpacked_pairs = 0)
            )
        )
)
BEGIN SELECT RAISE(ABORT, 'invalid production movement source'); END;

CREATE TRIGGER production_write_no_update BEFORE UPDATE ON production_writes
BEGIN SELECT RAISE(ABORT, 'production history is immutable'); END;
CREATE TRIGGER production_write_no_delete BEFORE DELETE ON production_writes
BEGIN SELECT RAISE(ABORT, 'production history is retained'); END;
CREATE TRIGGER production_line_no_update BEFORE UPDATE ON production_lines
BEGIN SELECT RAISE(ABORT, 'production lines are immutable'); END;
CREATE TRIGGER production_line_no_delete BEFORE DELETE ON production_lines
BEGIN SELECT RAISE(ABORT, 'production lines are retained'); END;
CREATE TRIGGER production_stock_no_update BEFORE UPDATE ON production_stock_movements
BEGIN SELECT RAISE(ABORT, 'production movements are immutable'); END;
CREATE TRIGGER production_stock_no_delete BEFORE DELETE ON production_stock_movements
BEGIN SELECT RAISE(ABORT, 'production movements are retained'); END;
