CREATE TABLE dispatch_edits (
    revision INTEGER PRIMARY KEY REFERENCES dispatches (revision) DEFERRABLE INITIALLY DEFERRED,
    superseded_revision INTEGER NOT NULL UNIQUE REFERENCES dispatches (revision),
    request TEXT NOT NULL CHECK (json_valid(request)),
    CHECK (revision > superseded_revision)
) STRICT;

CREATE TRIGGER dispatch_edit_no_update BEFORE UPDATE ON dispatch_edits
BEGIN SELECT RAISE(ABORT, 'dispatch edit history is immutable'); END;
CREATE TRIGGER dispatch_edit_no_delete BEFORE DELETE ON dispatch_edits
BEGIN SELECT RAISE(ABORT, 'dispatch edit history is retained'); END;

CREATE VIEW dispatch_revision_ends AS
SELECT superseded_revision AS dispatch_revision, revision FROM dispatch_edits
UNION ALL SELECT dispatch_revision, revision FROM dispatch_cancellations;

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
AND NOT (NEW.action = 'edit' AND EXISTS (
    SELECT 1 FROM dispatch_edits AS edit JOIN audit_log AS prior ON prior.revision = edit.superseded_revision
    WHERE edit.revision = NEW.revision AND prior.event_id = NEW.event_id
        AND NOT EXISTS (SELECT 1 FROM dispatch_cancellations WHERE dispatch_revision = prior.revision)
        AND NOT EXISTS (SELECT 1 FROM audit_log AS newer
            WHERE newer.event_id = prior.event_id AND newer.revision > prior.revision)
))
BEGIN SELECT RAISE(ABORT, 'dispatch corrections require reconciliation'); END;

DROP TRIGGER dispatch_source;
CREATE TRIGGER dispatch_source BEFORE INSERT ON dispatches
WHEN NOT EXISTS (
    SELECT 1 FROM audit_log AS a JOIN posted_events AS e USING (event_id)
    WHERE a.revision = NEW.revision AND e.prefix = 'D' AND (
           (a.action = 'post' AND e.created_revision = NEW.revision)
           OR (a.action = 'edit' AND EXISTS (
               SELECT 1 FROM dispatch_edits AS edit JOIN dispatches AS prior
               ON prior.revision = edit.superseded_revision
               WHERE edit.revision = NEW.revision AND prior.customer_id = NEW.customer_id
                   AND prior.advance_override_paisa IS NEW.advance_override_paisa
           ))
        )
        AND EXISTS (SELECT 1 FROM master_entities WHERE id = NEW.customer_id AND archived = 0)
        AND (NEW.branch_id IS NULL OR EXISTS (
            SELECT 1 FROM master_entities WHERE id = NEW.branch_id AND archived = 0
        ))
)
BEGIN SELECT RAISE(ABORT, 'invalid dispatch source'); END;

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
            UNION ALL SELECT 1 FROM dispatch_edits WHERE revision = NEW.revision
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
