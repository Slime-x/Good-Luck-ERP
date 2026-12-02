-- Synthetic persisted data on schema 0001. The Rust test applies the real migration first.
INSERT INTO write_requests VALUES (
    1, 'd8837e36-cf78-47fb-a939-2bf3e447e3d9', zeroblob(32), '2026-07-17T08:00:00+00:00'
);
INSERT INTO reference_counters VALUES ('D', 83, 1);
INSERT INTO posted_events (
    sequence, event_id, prefix, fiscal_policy_version, fiscal_year, reference_number,
    initial_business_date, created_revision
) VALUES (1, 'ec4c3531-4903-4e9e-998a-b296c8989644', 'D', 1, 2083, 1, '2026-07-17', 1);
INSERT INTO audit_log (revision, action, event_id, business_date)
VALUES (1, 'post', 'ec4c3531-4903-4e9e-998a-b296c8989644', '2026-07-17');
UPDATE data_state SET revision = 1;
