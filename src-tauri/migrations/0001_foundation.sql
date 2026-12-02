CREATE TABLE schema_migrations (
    version INTEGER PRIMARY KEY CHECK (version > 0),
    name TEXT NOT NULL,
    applied_at_utc TEXT NOT NULL
) STRICT;

CREATE TABLE data_state (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    revision INTEGER NOT NULL CHECK (revision >= 0)
) STRICT;

INSERT INTO data_state (singleton, revision) VALUES (1, 0);

CREATE TABLE write_requests (
    revision INTEGER PRIMARY KEY CHECK (revision > 0),
    request_id TEXT NOT NULL UNIQUE CHECK (length(request_id) = 36),
    fingerprint BLOB NOT NULL CHECK (length(fingerprint) = 32),
    posted_at_utc TEXT NOT NULL
) STRICT;

CREATE TABLE fiscal_policies (
    version INTEGER PRIMARY KEY CHECK (version > 0),
    start_month INTEGER NOT NULL CHECK (start_month BETWEEN 1 AND 12),
    start_day INTEGER NOT NULL CHECK (start_day BETWEEN 1 AND 32),
    created_revision INTEGER UNIQUE REFERENCES write_requests (revision),
    CHECK ((version = 1) = (created_revision IS NULL))
) STRICT;

INSERT INTO fiscal_policies (version, start_month, start_day) VALUES (1, 4, 1);

-- The displayed namespace survives policy changes and suffix reuse.
CREATE TABLE reference_counters (
    prefix TEXT NOT NULL CHECK (length(prefix) BETWEEN 1 AND 8 AND prefix NOT GLOB '*[^A-Z]*'),
    suffix INTEGER NOT NULL CHECK (suffix BETWEEN 0 AND 99),
    last_number INTEGER NOT NULL CHECK (last_number > 0),
    PRIMARY KEY (prefix, suffix)
) STRICT, WITHOUT ROWID;

CREATE TABLE posted_events (
    sequence INTEGER PRIMARY KEY CHECK (sequence > 0),
    event_id TEXT NOT NULL UNIQUE CHECK (length(event_id) = 36),
    prefix TEXT NOT NULL,
    fiscal_policy_version INTEGER NOT NULL REFERENCES fiscal_policies (version),
    fiscal_year INTEGER NOT NULL CHECK (fiscal_year BETWEEN 1000 AND 9999),
    reference_suffix INTEGER GENERATED ALWAYS AS (fiscal_year % 100) STORED,
    reference_number INTEGER NOT NULL CHECK (reference_number > 0),
    reference TEXT GENERATED ALWAYS AS (
        printf('%s-%02d/%04d', prefix, reference_suffix, reference_number)
    ) STORED UNIQUE,
    initial_business_date TEXT NOT NULL CHECK (
        initial_business_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'
        AND date(initial_business_date) IS initial_business_date
    ),
    created_revision INTEGER NOT NULL UNIQUE REFERENCES write_requests (revision),
    reverses_event_id TEXT UNIQUE REFERENCES posted_events (event_id),
    FOREIGN KEY (prefix, reference_suffix) REFERENCES reference_counters (prefix, suffix),
    CHECK (reverses_event_id IS NULL OR reverses_event_id <> event_id)
) STRICT;

CREATE TABLE audit_log (
    revision INTEGER PRIMARY KEY REFERENCES write_requests (revision),
    action TEXT NOT NULL CHECK (action IN ('post', 'edit', 'void', 'reverse', 'fiscal_policy')),
    event_id TEXT REFERENCES posted_events (event_id),
    business_date TEXT CHECK (
        business_date IS NULL OR (
            business_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'
            AND date(business_date) IS business_date
        )
    ),
    reason TEXT CHECK (length(trim(reason)) BETWEEN 1 AND 500),
    fiscal_policy_version INTEGER REFERENCES fiscal_policies (version),
    CHECK (
        (action = 'fiscal_policy' AND event_id IS NULL AND business_date IS NULL
            AND fiscal_policy_version IS NOT NULL AND reason IS NULL)
        OR
        (action <> 'fiscal_policy' AND event_id IS NOT NULL AND business_date IS NOT NULL
            AND fiscal_policy_version IS NULL AND ((action = 'post') = (reason IS NULL)))
    )
) STRICT;
