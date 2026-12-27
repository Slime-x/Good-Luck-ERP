CREATE TABLE historical_supplier_writes (
    revision INTEGER PRIMARY KEY REFERENCES supplier_material_writes (revision),
    prior_revision INTEGER NOT NULL REFERENCES supplier_material_writes (revision),
    request TEXT NOT NULL CHECK (json_valid(request)),
    CHECK (prior_revision < revision)
) STRICT;

CREATE TRIGGER historical_supplier_write_no_update BEFORE UPDATE ON historical_supplier_writes
BEGIN SELECT RAISE(ABORT, 'supplier material reconciliation is immutable'); END;
CREATE TRIGGER historical_supplier_write_no_delete BEFORE DELETE ON historical_supplier_writes
BEGIN SELECT RAISE(ABORT, 'supplier material reconciliation history is retained'); END;

DROP TRIGGER supplier_allocation_version_source;
CREATE TRIGGER supplier_allocation_version_source BEFORE INSERT ON supplier_allocation_versions
WHEN NOT EXISTS (
    SELECT 1 FROM supplier_opening_reconciliations AS r
    JOIN supplier_material_writes AS w ON w.revision = NEW.event_revision AND w.supplier_id = r.supplier_id
    WHERE r.revision = NEW.revision AND r.supplier_id = NEW.supplier_id AND w.kind IN ('payment', 'advanceApplication')
)
AND NOT EXISTS (
    SELECT 1 FROM historical_supplier_writes AS h
    JOIN supplier_material_writes AS source ON source.revision=h.revision
    JOIN supplier_material_writes AS w ON w.revision=NEW.event_revision AND w.supplier_id=source.supplier_id
    WHERE h.revision=NEW.revision AND w.supplier_id=NEW.supplier_id AND w.kind IN ('payment', 'advanceApplication')
)
BEGIN SELECT RAISE(ABORT, 'invalid supplier allocation correction source'); END;
