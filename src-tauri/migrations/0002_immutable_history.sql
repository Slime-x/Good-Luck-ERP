CREATE INDEX posted_events_business_order ON posted_events (initial_business_date, sequence);
CREATE INDEX audit_log_event_history ON audit_log (event_id, revision DESC);

CREATE TRIGGER audit_log_no_update BEFORE UPDATE ON audit_log
BEGIN SELECT RAISE(ABORT, 'audit history is append-only'); END;
CREATE TRIGGER audit_log_no_delete BEFORE DELETE ON audit_log
BEGIN SELECT RAISE(ABORT, 'audit history is append-only'); END;

CREATE TRIGGER posted_events_no_update BEFORE UPDATE ON posted_events
BEGIN SELECT RAISE(ABORT, 'posted event identity is immutable'); END;
CREATE TRIGGER posted_events_no_delete BEFORE DELETE ON posted_events
BEGIN SELECT RAISE(ABORT, 'posted event identity is immutable'); END;

CREATE TRIGGER write_requests_no_update BEFORE UPDATE ON write_requests
BEGIN SELECT RAISE(ABORT, 'committed request is immutable'); END;
CREATE TRIGGER write_requests_no_delete BEFORE DELETE ON write_requests
BEGIN SELECT RAISE(ABORT, 'committed request is immutable'); END;

CREATE TRIGGER fiscal_policies_no_update BEFORE UPDATE ON fiscal_policies
BEGIN SELECT RAISE(ABORT, 'fiscal policy version is immutable'); END;
CREATE TRIGGER fiscal_policies_no_delete BEFORE DELETE ON fiscal_policies
BEGIN SELECT RAISE(ABORT, 'fiscal policy version is immutable'); END;

CREATE TRIGGER reference_counters_no_rewind BEFORE UPDATE ON reference_counters
WHEN NEW.prefix <> OLD.prefix OR NEW.suffix <> OLD.suffix OR NEW.last_number <= OLD.last_number
BEGIN SELECT RAISE(ABORT, 'reference counters advance only'); END;
CREATE TRIGGER reference_counters_no_delete BEFORE DELETE ON reference_counters
BEGIN SELECT RAISE(ABORT, 'reference counters advance only'); END;
