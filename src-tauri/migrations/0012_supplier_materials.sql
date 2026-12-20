CREATE TABLE supplier_material_writes (
    revision INTEGER PRIMARY KEY REFERENCES audit_log (revision),
    kind TEXT NOT NULL CHECK (kind IN ('purchase', 'payment', 'advanceApplication', 'consumption')),
    supplier_id TEXT REFERENCES suppliers (id),
    amount_paisa INTEGER CHECK (amount_paisa >= 0),
    pricing TEXT CHECK (pricing IN ('individual', 'totalOnly')),
    method TEXT CHECK (length(trim(method)) BETWEEN 1 AND 80 AND instr(method, char(0)) = 0),
    notes TEXT CHECK (length(trim(notes)) BETWEEN 1 AND 500 AND instr(notes, char(0)) = 0),
    request TEXT NOT NULL CHECK (json_valid(request)),
    UNIQUE (revision, supplier_id),
    CHECK ((kind = 'consumption') = (supplier_id IS NULL)),
    CHECK (amount_paisa IS NULL OR kind IN ('purchase', 'payment', 'advanceApplication')),
    CHECK (pricing IS NULL OR kind = 'purchase'),
    CHECK (method IS NULL OR kind = 'payment')
) STRICT;

CREATE INDEX supplier_material_by_supplier ON supplier_material_writes (supplier_id, revision);

CREATE TRIGGER supplier_material_source BEFORE INSERT ON supplier_material_writes
WHEN NOT EXISTS (
    SELECT 1 FROM audit_log AS a JOIN posted_events AS e USING (event_id)
    WHERE a.revision = NEW.revision AND e.prefix = CASE NEW.kind
        WHEN 'purchase' THEN 'MPUR' WHEN 'payment' THEN 'SPAY'
        WHEN 'advanceApplication' THEN 'SADV' WHEN 'consumption' THEN 'MUSE' END
      AND (
        (a.action = 'void' AND NEW.amount_paisa IS NULL AND NEW.pricing IS NULL
          AND NEW.method IS NULL AND NEW.notes IS NULL)
        OR (a.action IN ('post', 'edit') AND (
          (NEW.kind = 'purchase' AND NEW.amount_paisa IS NOT NULL AND NEW.pricing IS NOT NULL)
          OR (NEW.kind = 'payment' AND NEW.amount_paisa IS NOT NULL AND NEW.amount_paisa > 0 AND NEW.method IS NOT NULL)
          OR (NEW.kind = 'advanceApplication' AND NEW.amount_paisa IS NOT NULL AND NEW.amount_paisa > 0)
          OR NEW.kind = 'consumption'
        ))
      )
      AND (a.action = 'post' OR EXISTS (
          SELECT 1 FROM supplier_material_writes AS original
          WHERE original.revision = e.created_revision AND original.kind = NEW.kind
            AND original.supplier_id IS NEW.supplier_id
      ))
)
BEGIN SELECT RAISE(ABORT, 'invalid supplier or material source'); END;

CREATE TABLE material_transaction_lines (
    revision INTEGER NOT NULL REFERENCES supplier_material_writes (revision),
    position INTEGER NOT NULL CHECK (position BETWEEN 0 AND 999),
    material_id TEXT NOT NULL,
    unit_id TEXT NOT NULL,
    quantity_millionths INTEGER NOT NULL CHECK (quantity_millionths <> 0 AND quantity_millionths > -9223372036854775808),
    unit_price_paisa INTEGER CHECK (unit_price_paisa >= 0),
    line_amount_paisa INTEGER CHECK (line_amount_paisa >= 0),
    PRIMARY KEY (revision, position),
    UNIQUE (revision, material_id),
    FOREIGN KEY (material_id, unit_id) REFERENCES materials (id, unit_id),
    CHECK ((unit_price_paisa IS NULL) = (line_amount_paisa IS NULL))
) STRICT;

CREATE INDEX material_transactions_by_item ON material_transaction_lines (material_id, revision);

CREATE TRIGGER material_transaction_line_source BEFORE INSERT ON material_transaction_lines
WHEN NOT EXISTS (
    SELECT 1 FROM supplier_material_writes AS w JOIN audit_log AS a USING (revision)
    WHERE w.revision = NEW.revision AND a.action IN ('post', 'edit') AND (
      (w.kind = 'purchase' AND NEW.quantity_millionths > 0
        AND (w.pricing = 'individual') = (NEW.unit_price_paisa IS NOT NULL))
      OR (w.kind = 'consumption' AND NEW.quantity_millionths < 0 AND NEW.unit_price_paisa IS NULL)
    )
)
BEGIN SELECT RAISE(ABORT, 'invalid material transaction line'); END;

CREATE TABLE supplier_allocations (
    revision INTEGER NOT NULL,
    position INTEGER NOT NULL CHECK (position >= 0),
    supplier_id TEXT NOT NULL,
    payment_revision INTEGER NOT NULL,
    opening_revision INTEGER,
    purchase_revision INTEGER,
    amount_paisa INTEGER NOT NULL CHECK (amount_paisa > 0),
    PRIMARY KEY (revision, position),
    FOREIGN KEY (revision, supplier_id) REFERENCES supplier_material_writes (revision, supplier_id),
    FOREIGN KEY (payment_revision, supplier_id) REFERENCES supplier_material_writes (revision, supplier_id),
    FOREIGN KEY (opening_revision, supplier_id) REFERENCES opening_accounts (revision, party_id),
    FOREIGN KEY (purchase_revision, supplier_id) REFERENCES supplier_material_writes (revision, supplier_id),
    CHECK ((opening_revision IS NULL) <> (purchase_revision IS NULL)),
    CHECK (payment_revision <= revision),
    CHECK (opening_revision < revision AND purchase_revision IS NULL
        OR purchase_revision < revision AND opening_revision IS NULL)
) STRICT;

CREATE INDEX supplier_allocations_by_payment ON supplier_allocations (payment_revision, revision);
CREATE INDEX supplier_allocations_by_purchase ON supplier_allocations (purchase_revision, revision);

CREATE TRIGGER supplier_allocation_source BEFORE INSERT ON supplier_allocations
WHEN NOT EXISTS (
    SELECT 1 FROM supplier_material_writes AS w JOIN audit_log AS a USING (revision)
    JOIN supplier_material_writes AS cash ON cash.revision = NEW.payment_revision
    WHERE w.revision = NEW.revision AND a.action IN ('post', 'edit') AND cash.kind = 'payment'
      AND ((w.kind = 'payment' AND cash.revision = w.revision)
        OR (w.kind = 'advanceApplication' AND cash.revision < w.revision AND NEW.purchase_revision IS NOT NULL))
      AND (NEW.purchase_revision IS NULL OR EXISTS (
        SELECT 1 FROM supplier_material_writes WHERE revision = NEW.purchase_revision AND kind = 'purchase'
      ))
)
BEGIN SELECT RAISE(ABORT, 'invalid supplier allocation source'); END;

CREATE TRIGGER supplier_material_no_update BEFORE UPDATE ON supplier_material_writes
BEGIN SELECT RAISE(ABORT, 'supplier and material history is immutable'); END;
CREATE TRIGGER supplier_material_no_delete BEFORE DELETE ON supplier_material_writes
BEGIN SELECT RAISE(ABORT, 'supplier and material history is retained'); END;
CREATE TRIGGER material_transaction_line_no_update BEFORE UPDATE ON material_transaction_lines
BEGIN SELECT RAISE(ABORT, 'material line history is immutable'); END;
CREATE TRIGGER material_transaction_line_no_delete BEFORE DELETE ON material_transaction_lines
BEGIN SELECT RAISE(ABORT, 'material line history is retained'); END;
CREATE TRIGGER supplier_allocation_no_update BEFORE UPDATE ON supplier_allocations
BEGIN SELECT RAISE(ABORT, 'supplier allocation history is immutable'); END;
CREATE TRIGGER supplier_allocation_no_delete BEFORE DELETE ON supplier_allocations
BEGIN SELECT RAISE(ABORT, 'supplier allocation history is retained'); END;
