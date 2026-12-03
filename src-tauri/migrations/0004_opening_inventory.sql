CREATE UNIQUE INDEX articles_stock_packing ON articles (id, pairs_per_carton, carton_material_id);
CREATE UNIQUE INDEX colours_stock_article ON article_colours (id, article_id);
CREATE UNIQUE INDEX materials_stock_unit ON materials (id, unit_id);

-- The source event and its audit own business dates, references and correction reasons.
CREATE TABLE opening_inventory_writes (
    revision INTEGER PRIMARY KEY REFERENCES audit_log (revision),
    line_count INTEGER NOT NULL CHECK (line_count BETWEEN 1 AND 1000)
) STRICT;

CREATE TABLE opening_accounts (
    revision INTEGER NOT NULL REFERENCES opening_inventory_writes (revision),
    party_id TEXT NOT NULL,
    party_kind TEXT NOT NULL CHECK (party_kind IN ('customer', 'supplier')),
    original_revision INTEGER,
    balance_kind TEXT NOT NULL CHECK (balance_kind IN ('due', 'advance')),
    amount_paisa INTEGER NOT NULL CHECK (amount_paisa >= 0),
    historical_cost_paisa INTEGER CHECK (historical_cost_paisa >= 0),
    collection_location_id TEXT REFERENCES locations (id),
    PRIMARY KEY (revision, party_id),
    FOREIGN KEY (party_id, party_kind) REFERENCES master_entities (id, kind),
    FOREIGN KEY (original_revision, party_id) REFERENCES opening_accounts (revision, party_id),
    CHECK ((party_kind = 'customer') = (collection_location_id IS NOT NULL)),
    CHECK ((party_kind = 'customer' AND balance_kind = 'due') OR historical_cost_paisa IS NULL),
    CHECK (original_revision IS NULL OR original_revision < revision)
) STRICT;

CREATE UNIQUE INDEX one_opening_account ON opening_accounts (party_id) WHERE original_revision IS NULL;
CREATE INDEX opening_account_history ON opening_accounts (party_id, revision DESC);

CREATE TRIGGER opening_account_source BEFORE INSERT ON opening_accounts
WHEN NOT EXISTS (
    SELECT 1 FROM audit_log AS a JOIN posted_events AS e USING (event_id)
    WHERE a.revision = NEW.revision AND e.prefix = 'OPEN'
      AND (
        (NEW.original_revision IS NULL AND a.action = 'post'
          AND EXISTS (SELECT 1 FROM master_entities WHERE id = NEW.party_id AND archived = 0)
          AND (NEW.party_kind = 'supplier'
            OR NEW.collection_location_id IS (SELECT collection_location_id FROM customers WHERE id = NEW.party_id)))
        OR
        (a.action = 'edit' AND EXISTS (
            SELECT 1 FROM opening_accounts AS original JOIN audit_log AS source USING (revision)
            WHERE original.revision = NEW.original_revision AND original.party_id = NEW.party_id
              AND original.original_revision IS NULL AND source.event_id = a.event_id
              AND original.collection_location_id IS NEW.collection_location_id
        ))
      )
)
BEGIN SELECT RAISE(ABORT, 'invalid opening account source'); END;

-- A movement stores the observed count and the balance used for the posted adjustment.
-- Packed amounts are integer pairs in whole physical cartons of the recorded capacity.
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
    previous_material_millionths INTEGER NOT NULL CHECK (previous_material_millionths >= 0),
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

CREATE TRIGGER opening_inventory_write_no_update BEFORE UPDATE ON opening_inventory_writes
BEGIN SELECT RAISE(ABORT, 'opening and inventory writes are immutable'); END;
CREATE TRIGGER opening_inventory_write_no_delete BEFORE DELETE ON opening_inventory_writes
BEGIN SELECT RAISE(ABORT, 'opening and inventory writes are retained'); END;
CREATE TRIGGER opening_account_no_update BEFORE UPDATE ON opening_accounts
BEGIN SELECT RAISE(ABORT, 'opening account history is immutable'); END;
CREATE TRIGGER opening_account_no_delete BEFORE DELETE ON opening_accounts
BEGIN SELECT RAISE(ABORT, 'opening account history is retained'); END;
CREATE TRIGGER inventory_movement_no_update BEFORE UPDATE ON inventory_movements
BEGIN SELECT RAISE(ABORT, 'inventory movement history is immutable'); END;
CREATE TRIGGER inventory_movement_no_delete BEFORE DELETE ON inventory_movements
BEGIN SELECT RAISE(ABORT, 'inventory movement history is retained'); END;
