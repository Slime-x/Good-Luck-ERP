CREATE TABLE supplier_opening_reconciliations (
    revision INTEGER PRIMARY KEY REFERENCES opening_inventory_writes (revision),
    prior_revision INTEGER NOT NULL,
    supplier_id TEXT NOT NULL REFERENCES suppliers (id),
    request TEXT NOT NULL CHECK (json_valid(request)),
    FOREIGN KEY (prior_revision, supplier_id) REFERENCES opening_accounts (revision, party_id),
    FOREIGN KEY (revision, supplier_id) REFERENCES opening_accounts (revision, party_id) DEFERRABLE INITIALLY DEFERRED,
    CHECK (prior_revision < revision)
) STRICT;

CREATE TABLE supplier_allocation_versions (
    revision INTEGER NOT NULL REFERENCES audit_log (revision),
    event_revision INTEGER NOT NULL,
    supplier_id TEXT NOT NULL REFERENCES suppliers (id),
    PRIMARY KEY (revision, event_revision),
    UNIQUE (revision, event_revision, supplier_id),
    FOREIGN KEY (event_revision, supplier_id) REFERENCES supplier_material_writes (revision, supplier_id),
    CHECK (event_revision <= revision)
) STRICT;

CREATE TABLE supplier_allocation_replay (
    revision INTEGER NOT NULL,
    event_revision INTEGER NOT NULL,
    position INTEGER NOT NULL CHECK (position >= 0),
    supplier_id TEXT NOT NULL,
    payment_revision INTEGER NOT NULL,
    opening_revision INTEGER,
    purchase_revision INTEGER,
    amount_paisa INTEGER NOT NULL CHECK (amount_paisa > 0),
    PRIMARY KEY (revision, event_revision, position),
    FOREIGN KEY (revision, event_revision, supplier_id) REFERENCES supplier_allocation_versions (revision, event_revision, supplier_id),
    FOREIGN KEY (payment_revision, supplier_id) REFERENCES supplier_material_writes (revision, supplier_id),
    FOREIGN KEY (opening_revision, supplier_id) REFERENCES opening_accounts (revision, party_id),
    FOREIGN KEY (purchase_revision, supplier_id) REFERENCES supplier_material_writes (revision, supplier_id),
    CHECK ((opening_revision IS NULL) <> (purchase_revision IS NULL))
) STRICT;

CREATE INDEX supplier_allocation_versions_by_event ON supplier_allocation_versions (event_revision, revision);

CREATE VIEW supplier_allocation_history AS
SELECT 0 AS correction_revision, revision, position, supplier_id, payment_revision, opening_revision, purchase_revision, amount_paisa
FROM supplier_allocations
UNION ALL
SELECT revision, event_revision, position, supplier_id, payment_revision, opening_revision, purchase_revision, amount_paisa
FROM supplier_allocation_replay;

CREATE TRIGGER supplier_allocation_version_source BEFORE INSERT ON supplier_allocation_versions
WHEN NOT EXISTS (
    SELECT 1 FROM supplier_opening_reconciliations AS r
    JOIN supplier_material_writes AS w ON w.revision = NEW.event_revision AND w.supplier_id = r.supplier_id
    WHERE r.revision = NEW.revision AND r.supplier_id = NEW.supplier_id AND w.kind IN ('payment', 'advanceApplication')
)
BEGIN SELECT RAISE(ABORT, 'invalid supplier allocation correction source'); END;

CREATE TRIGGER supplier_opening_reconciliation_no_update BEFORE UPDATE ON supplier_opening_reconciliations
BEGIN SELECT RAISE(ABORT, 'supplier opening reconciliation is immutable'); END;
CREATE TRIGGER supplier_opening_reconciliation_no_delete BEFORE DELETE ON supplier_opening_reconciliations
BEGIN SELECT RAISE(ABORT, 'supplier opening reconciliation history is retained'); END;
CREATE TRIGGER supplier_allocation_version_no_update BEFORE UPDATE ON supplier_allocation_versions
BEGIN SELECT RAISE(ABORT, 'supplier allocation versions are immutable'); END;
CREATE TRIGGER supplier_allocation_version_no_delete BEFORE DELETE ON supplier_allocation_versions
BEGIN SELECT RAISE(ABORT, 'supplier allocation versions are retained'); END;
CREATE TRIGGER supplier_allocation_replay_no_update BEFORE UPDATE ON supplier_allocation_replay
BEGIN SELECT RAISE(ABORT, 'supplier allocation corrections are immutable'); END;
CREATE TRIGGER supplier_allocation_replay_no_delete BEFORE DELETE ON supplier_allocation_replay
BEGIN SELECT RAISE(ABORT, 'supplier allocation corrections are retained'); END;
