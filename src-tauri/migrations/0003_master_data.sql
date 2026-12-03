-- The common header owns identity and revision state. Typed tables own relationships.
CREATE TABLE master_entities (
    id TEXT PRIMARY KEY CHECK (
        length(id) = 36 AND id = lower(id)
        AND substr(id, 9, 1) = '-' AND substr(id, 14, 1) = '-'
        AND substr(id, 19, 1) = '-' AND substr(id, 24, 1) = '-'
        AND length(replace(id, '-', '')) = 32
        AND replace(id, '-', '') NOT GLOB '*[^0-9a-f]*'
        AND id <> '00000000-0000-0000-0000-000000000000'
    ),
    kind TEXT NOT NULL CHECK (kind IN (
        'unit', 'material', 'article', 'colour', 'location',
        'customer', 'branch', 'phone', 'customerPrice', 'supplier'
    )),
    revision INTEGER CHECK (revision IS NOT NULL OR id IN (
        '00000000-0000-4000-8000-000000000001',
        '00000000-0000-4000-8000-000000000002',
        '00000000-0000-4000-8000-000000000003'
    )),
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    UNIQUE (id, kind),
    FOREIGN KEY (id, revision) REFERENCES audit_log (master_id, revision) DEFERRABLE INITIALLY DEFERRED
) STRICT;

CREATE TABLE master_photos (
    id TEXT PRIMARY KEY CHECK (length(id) = 36),
    digest BLOB NOT NULL UNIQUE CHECK (length(digest) = 32),
    png BLOB NOT NULL CHECK (
        length(png) BETWEEN 1 AND 8388608 AND substr(png, 1, 8) = x'89504e470d0a1a0a'
    )
) STRICT;

CREATE TABLE audit_log_next (
    revision INTEGER PRIMARY KEY REFERENCES write_requests (revision),
    action TEXT NOT NULL CHECK (action IN ('post', 'edit', 'void', 'reverse', 'fiscal_policy', 'master_create', 'master_update', 'master_archive')),
    event_id TEXT REFERENCES posted_events (event_id),
    business_date TEXT CHECK (
        business_date IS NULL OR (
            business_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'
            AND date(business_date) IS business_date
        )
    ),
    reason TEXT CHECK (length(trim(reason)) BETWEEN 1 AND 500),
    fiscal_policy_version INTEGER REFERENCES fiscal_policies (version),
    master_id TEXT REFERENCES master_entities (id),
    master_record TEXT CHECK (master_record IS NULL OR json_valid(master_record)),
    master_previous TEXT CHECK (master_previous IS NULL OR json_type(master_previous) IS 'object'),
    master_photo_id TEXT REFERENCES master_photos (id),
    UNIQUE (master_id, revision),
    CHECK (
        (master_id IS NULL AND master_record IS NULL AND master_previous IS NULL AND master_photo_id IS NULL
            AND action IN ('post', 'edit', 'void', 'reverse', 'fiscal_policy'))
        OR
        (master_id IS NOT NULL AND master_record IS NOT NULL
            AND json_type(master_record) IS 'object'
            AND json_extract(master_record, '$.id') IS master_id
            AND json_extract(master_record, '$.revision') IS CAST(revision AS TEXT)
            AND json_extract(master_record, '$.archived') IS (action = 'master_archive')
            AND (master_previous IS NULL OR json_extract(master_previous, '$.id') IS master_id)
            AND ((action = 'master_create') = (master_previous IS NULL))
            AND master_photo_id IS json_extract(master_record, '$.photoId')
            AND event_id IS NULL AND business_date IS NULL AND fiscal_policy_version IS NULL
            AND reason IS NULL AND action IN ('master_create', 'master_update', 'master_archive'))
    ),
    CHECK (
        master_id IS NOT NULL
        OR
        (action = 'fiscal_policy' AND event_id IS NULL AND business_date IS NULL
            AND fiscal_policy_version IS NOT NULL AND reason IS NULL)
        OR
        (action <> 'fiscal_policy' AND event_id IS NOT NULL AND business_date IS NOT NULL
            AND fiscal_policy_version IS NULL AND ((action = 'post') = (reason IS NULL)))
    )
) STRICT;

INSERT INTO audit_log_next (revision, action, event_id, business_date, reason, fiscal_policy_version)
SELECT revision, action, event_id, business_date, reason, fiscal_policy_version FROM audit_log;
DROP TABLE audit_log;
ALTER TABLE audit_log_next RENAME TO audit_log;

CREATE INDEX audit_log_event_history ON audit_log (event_id, revision DESC);
CREATE INDEX audit_log_master_photo ON audit_log (master_photo_id) WHERE master_photo_id IS NOT NULL;
CREATE TRIGGER audit_log_no_update BEFORE UPDATE ON audit_log
BEGIN SELECT RAISE(ABORT, 'audit history is append-only'); END;
CREATE TRIGGER audit_log_no_delete BEFORE DELETE ON audit_log
BEGIN SELECT RAISE(ABORT, 'audit history is append-only'); END;

CREATE INDEX master_entities_by_kind ON master_entities (kind, archived, id);
CREATE TRIGGER master_identity_update BEFORE UPDATE ON master_entities
WHEN NEW.id <> OLD.id OR NEW.kind <> OLD.kind OR NEW.revision IS NULL
    OR (OLD.revision IS NOT NULL AND NEW.revision <= OLD.revision)
    OR OLD.archived = 1
    OR (NEW.archived = 1 AND NEW.id IN (
        '00000000-0000-4000-8000-000000000001',
        '00000000-0000-4000-8000-000000000002',
        '00000000-0000-4000-8000-000000000003'
    ))
BEGIN SELECT RAISE(ABORT, 'invalid master state transition'); END;
CREATE TRIGGER master_identity_delete BEFORE DELETE ON master_entities
BEGIN SELECT RAISE(ABORT, 'master identities are retained'); END;
CREATE TRIGGER master_photo_update BEFORE UPDATE ON master_photos
BEGIN SELECT RAISE(ABORT, 'photographs are immutable'); END;
CREATE TRIGGER master_photo_delete BEFORE DELETE ON master_photos
BEGIN SELECT RAISE(ABORT, 'photograph history is retained'); END;

CREATE TABLE material_units (
    id TEXT PRIMARY KEY,
    kind TEXT GENERATED ALWAYS AS ('unit') VIRTUAL,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
    name_key TEXT NOT NULL UNIQUE CHECK (length(name_key) > 0),
    FOREIGN KEY (id, kind) REFERENCES master_entities (id, kind)
) STRICT;

CREATE TABLE materials (
    id TEXT PRIMARY KEY,
    kind TEXT GENERATED ALWAYS AS ('material') VIRTUAL,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 160),
    unit_id TEXT NOT NULL REFERENCES material_units (id),
    minimum_stock_millionths INTEGER NOT NULL CHECK (minimum_stock_millionths >= 0),
    carton_mode TEXT UNIQUE CHECK (carton_mode IN ('boxed', 'loose')),
    UNIQUE (id, carton_mode),
    CHECK (
        (carton_mode IS NULL AND id NOT IN (
            '00000000-0000-4000-8000-000000000002', '00000000-0000-4000-8000-000000000003'
        ))
        OR (carton_mode IS 'boxed' AND id = '00000000-0000-4000-8000-000000000002'
            AND unit_id = '00000000-0000-4000-8000-000000000001')
        OR (carton_mode IS 'loose' AND id = '00000000-0000-4000-8000-000000000003'
            AND unit_id = '00000000-0000-4000-8000-000000000001')
    ),
    FOREIGN KEY (id, kind) REFERENCES master_entities (id, kind)
) STRICT;

CREATE TABLE articles (
    id TEXT PRIMARY KEY,
    kind TEXT GENERATED ALWAYS AS ('article') VIRTUAL,
    article_number TEXT NOT NULL CHECK (length(article_number) BETWEEN 1 AND 80),
    number_key TEXT NOT NULL UNIQUE CHECK (length(number_key) > 0),
    size_range TEXT NOT NULL CHECK (length(size_range) BETWEEN 1 AND 80),
    production_cost_paisa INTEGER NOT NULL CHECK (production_cost_paisa >= 0),
    selling_price_paisa INTEGER NOT NULL CHECK (selling_price_paisa >= 0),
    packing_mode TEXT NOT NULL CHECK (packing_mode IN ('boxed', 'loose')),
    pairs_per_carton INTEGER GENERATED ALWAYS AS (CASE packing_mode WHEN 'boxed' THEN 20 ELSE 30 END) STORED,
    carton_material_id TEXT NOT NULL,
    photo_id TEXT REFERENCES master_photos (id),
    FOREIGN KEY (carton_material_id, packing_mode) REFERENCES materials (id, carton_mode),
    FOREIGN KEY (id, kind) REFERENCES master_entities (id, kind)
) STRICT;

CREATE TABLE article_colours (
    id TEXT PRIMARY KEY,
    kind TEXT GENERATED ALWAYS AS ('colour') VIRTUAL,
    article_id TEXT NOT NULL REFERENCES articles (id),
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
    name_key TEXT NOT NULL CHECK (length(name_key) > 0),
    production_cost_paisa INTEGER CHECK (production_cost_paisa >= 0),
    photo_id TEXT REFERENCES master_photos (id),
    UNIQUE (article_id, name_key),
    FOREIGN KEY (id, kind) REFERENCES master_entities (id, kind)
) STRICT;

CREATE TABLE locations (
    id TEXT PRIMARY KEY,
    kind TEXT GENERATED ALWAYS AS ('location') VIRTUAL,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 160),
    name_key TEXT NOT NULL UNIQUE CHECK (length(name_key) > 0),
    region TEXT NOT NULL CHECK (region IN ('east', 'west', 'others', 'notGiven')),
    FOREIGN KEY (id, kind) REFERENCES master_entities (id, kind)
) STRICT;

CREATE TABLE customers (
    id TEXT PRIMARY KEY,
    kind TEXT GENERATED ALWAYS AS ('customer') VIRTUAL,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 160),
    pan TEXT NOT NULL UNIQUE CHECK (length(pan) = 9 AND length(CAST(pan AS BLOB)) = 9 AND pan NOT GLOB '*[^0-9]*'),
    collection_location_id TEXT NOT NULL REFERENCES locations (id),
    FOREIGN KEY (id, kind) REFERENCES master_entities (id, kind)
) STRICT;

CREATE TABLE customer_branches (
    id TEXT PRIMARY KEY,
    kind TEXT GENERATED ALWAYS AS ('branch') VIRTUAL,
    customer_id TEXT NOT NULL REFERENCES customers (id),
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 160),
    location_id TEXT NOT NULL REFERENCES locations (id),
    address TEXT CHECK (length(address) BETWEEN 1 AND 500),
    FOREIGN KEY (id, kind) REFERENCES master_entities (id, kind)
) STRICT;

CREATE TABLE customer_phones (
    id TEXT PRIMARY KEY,
    kind TEXT GENERATED ALWAYS AS ('phone') VIRTUAL,
    customer_id TEXT NOT NULL REFERENCES customers (id),
    phone TEXT NOT NULL CHECK (length(phone) BETWEEN 1 AND 80),
    FOREIGN KEY (id, kind) REFERENCES master_entities (id, kind)
) STRICT;

CREATE TABLE customer_article_prices (
    id TEXT PRIMARY KEY,
    kind TEXT GENERATED ALWAYS AS ('customerPrice') VIRTUAL,
    customer_id TEXT NOT NULL REFERENCES customers (id),
    article_id TEXT NOT NULL REFERENCES articles (id),
    selling_price_paisa INTEGER NOT NULL CHECK (selling_price_paisa >= 0),
    FOREIGN KEY (id, kind) REFERENCES master_entities (id, kind)
) STRICT;

CREATE TABLE suppliers (
    id TEXT PRIMARY KEY,
    kind TEXT GENERATED ALWAYS AS ('supplier') VIRTUAL,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 160),
    supplier_type TEXT NOT NULL CHECK (supplier_type IN ('business', 'individual', 'miscellaneous')),
    pan TEXT CHECK (length(pan) BETWEEN 1 AND 80),
    phone TEXT CHECK (length(phone) BETWEEN 1 AND 80),
    contact_details TEXT CHECK (length(contact_details) BETWEEN 1 AND 500),
    location_id TEXT REFERENCES locations (id),
    FOREIGN KEY (id, kind) REFERENCES master_entities (id, kind)
) STRICT;

CREATE TRIGGER material_units_identity_update BEFORE UPDATE ON material_units
WHEN NEW.id <> OLD.id OR (OLD.id = '00000000-0000-4000-8000-000000000001' AND (NEW.name <> OLD.name OR NEW.name_key <> OLD.name_key))
BEGIN SELECT RAISE(ABORT, 'master identity and fixed relationships are immutable'); END;
CREATE TRIGGER material_units_no_delete BEFORE DELETE ON material_units
BEGIN SELECT RAISE(ABORT, 'archive master records instead'); END;

CREATE TRIGGER materials_identity_update BEFORE UPDATE ON materials
WHEN NEW.id <> OLD.id OR NEW.carton_mode IS NOT OLD.carton_mode OR (OLD.carton_mode IS NOT NULL AND NEW.unit_id <> OLD.unit_id)
BEGIN SELECT RAISE(ABORT, 'master identity and fixed relationships are immutable'); END;
CREATE TRIGGER materials_no_delete BEFORE DELETE ON materials
BEGIN SELECT RAISE(ABORT, 'archive master records instead'); END;

CREATE TRIGGER articles_identity_update BEFORE UPDATE ON articles
WHEN NEW.id <> OLD.id OR NEW.packing_mode <> OLD.packing_mode OR NEW.carton_material_id <> OLD.carton_material_id
BEGIN SELECT RAISE(ABORT, 'master identity and fixed relationships are immutable'); END;
CREATE TRIGGER articles_no_delete BEFORE DELETE ON articles
BEGIN SELECT RAISE(ABORT, 'archive master records instead'); END;

CREATE TRIGGER article_colours_identity_update BEFORE UPDATE ON article_colours
WHEN NEW.id <> OLD.id OR NEW.article_id <> OLD.article_id
BEGIN SELECT RAISE(ABORT, 'master identity and fixed relationships are immutable'); END;
CREATE TRIGGER article_colours_no_delete BEFORE DELETE ON article_colours
BEGIN SELECT RAISE(ABORT, 'archive master records instead'); END;

CREATE TRIGGER locations_identity_update BEFORE UPDATE ON locations
WHEN NEW.id <> OLD.id
BEGIN SELECT RAISE(ABORT, 'master identity and fixed relationships are immutable'); END;
CREATE TRIGGER locations_no_delete BEFORE DELETE ON locations
BEGIN SELECT RAISE(ABORT, 'archive master records instead'); END;

CREATE TRIGGER customers_identity_update BEFORE UPDATE ON customers
WHEN NEW.id <> OLD.id
BEGIN SELECT RAISE(ABORT, 'master identity and fixed relationships are immutable'); END;
CREATE TRIGGER customers_no_delete BEFORE DELETE ON customers
BEGIN SELECT RAISE(ABORT, 'archive master records instead'); END;

CREATE TRIGGER customer_branches_identity_update BEFORE UPDATE ON customer_branches
WHEN NEW.id <> OLD.id OR NEW.customer_id <> OLD.customer_id
BEGIN SELECT RAISE(ABORT, 'master identity and fixed relationships are immutable'); END;
CREATE TRIGGER customer_branches_no_delete BEFORE DELETE ON customer_branches
BEGIN SELECT RAISE(ABORT, 'archive master records instead'); END;

CREATE TRIGGER customer_phones_identity_update BEFORE UPDATE ON customer_phones
WHEN NEW.id <> OLD.id OR NEW.customer_id <> OLD.customer_id
BEGIN SELECT RAISE(ABORT, 'master identity and fixed relationships are immutable'); END;
CREATE TRIGGER customer_phones_no_delete BEFORE DELETE ON customer_phones
BEGIN SELECT RAISE(ABORT, 'archive master records instead'); END;

CREATE TRIGGER customer_article_prices_identity_update BEFORE UPDATE ON customer_article_prices
WHEN NEW.id <> OLD.id OR NEW.customer_id <> OLD.customer_id OR NEW.article_id <> OLD.article_id
BEGIN SELECT RAISE(ABORT, 'master identity and fixed relationships are immutable'); END;
CREATE TRIGGER customer_article_prices_no_delete BEFORE DELETE ON customer_article_prices
BEGIN SELECT RAISE(ABORT, 'archive master records instead'); END;

CREATE TRIGGER suppliers_identity_update BEFORE UPDATE ON suppliers
WHEN NEW.id <> OLD.id
BEGIN SELECT RAISE(ABORT, 'master identity and fixed relationships are immutable'); END;
CREATE TRIGGER suppliers_no_delete BEFORE DELETE ON suppliers
BEGIN SELECT RAISE(ABORT, 'archive master records instead'); END;

CREATE INDEX materials_by_unit ON materials (unit_id);
CREATE INDEX articles_by_carton ON articles (carton_material_id, packing_mode);
CREATE INDEX articles_by_photo ON articles (photo_id) WHERE photo_id IS NOT NULL;
CREATE INDEX colours_by_photo ON article_colours (photo_id) WHERE photo_id IS NOT NULL;
CREATE INDEX customers_by_collection ON customers (collection_location_id);
CREATE INDEX branches_by_customer ON customer_branches (customer_id);
CREATE INDEX branches_by_location ON customer_branches (location_id);
CREATE INDEX phones_by_customer ON customer_phones (customer_id);
CREATE INDEX customer_prices_by_article ON customer_article_prices (article_id);
CREATE INDEX customer_prices_by_pair ON customer_article_prices (customer_id, article_id);
CREATE TRIGGER customer_prices_one_active BEFORE INSERT ON customer_article_prices
WHEN EXISTS (
    SELECT 1 FROM customer_article_prices AS p
    JOIN master_entities AS e ON e.id = p.id
    WHERE p.customer_id = NEW.customer_id AND p.article_id = NEW.article_id AND p.id <> NEW.id AND e.archived = 0
)
BEGIN SELECT RAISE(ABORT, 'active customer article price already exists'); END;
CREATE INDEX suppliers_by_location ON suppliers (location_id);

-- Migration-owned supply identities. These baseline rows consume no application revision.
INSERT INTO master_entities (id, kind) VALUES
    ('00000000-0000-4000-8000-000000000001', 'unit'),
    ('00000000-0000-4000-8000-000000000002', 'material'),
    ('00000000-0000-4000-8000-000000000003', 'material');
INSERT INTO material_units (id, name, name_key)
VALUES ('00000000-0000-4000-8000-000000000001', 'carton', 'carton');
INSERT INTO materials (id, name, unit_id, minimum_stock_millionths, carton_mode) VALUES
    ('00000000-0000-4000-8000-000000000002', 'Boxed big carton', '00000000-0000-4000-8000-000000000001', 0, 'boxed'),
    ('00000000-0000-4000-8000-000000000003', 'Loose big carton', '00000000-0000-4000-8000-000000000001', 0, 'loose');
