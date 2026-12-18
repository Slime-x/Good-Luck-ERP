CREATE TABLE wage_payments (
    revision INTEGER PRIMARY KEY REFERENCES audit_log (revision),
    department TEXT NOT NULL CHECK (department IN ('shoe', 'upper', 'packing')),
    amount_paisa INTEGER NOT NULL CHECK (amount_paisa >= 0),
    payment_type TEXT NOT NULL CHECK (payment_type IN ('ordinary', 'partial', 'advance')),
    notes TEXT CHECK (length(trim(notes)) BETWEEN 1 AND 500 AND instr(notes, char(0)) = 0),
    covered_from TEXT,
    covered_through TEXT,
    request TEXT NOT NULL CHECK (json_valid(request)),
    CHECK ((covered_from IS NULL) = (covered_through IS NULL)),
    CHECK (covered_from IS NULL OR (department = 'packing' AND covered_from <= covered_through))
) STRICT;

CREATE TRIGGER wage_payment_source BEFORE INSERT ON wage_payments
WHEN NOT EXISTS (
    SELECT 1 FROM audit_log AS a JOIN posted_events AS e USING (event_id)
    WHERE a.revision = NEW.revision AND e.prefix = 'WAGE'
      AND ((a.action IN ('post', 'edit') AND NEW.amount_paisa > 0)
           OR (a.action = 'void' AND NEW.amount_paisa = 0))
      AND (a.action = 'post' OR EXISTS (
          SELECT 1 FROM wage_payments AS p
          WHERE p.revision = e.created_revision AND p.department = NEW.department
      ))
)
BEGIN SELECT RAISE(ABORT, 'invalid wage payment source'); END;
CREATE TRIGGER wage_payment_no_update BEFORE UPDATE ON wage_payments
BEGIN SELECT RAISE(ABORT, 'wage payment history is immutable'); END;
CREATE TRIGGER wage_payment_no_delete BEFORE DELETE ON wage_payments
BEGIN SELECT RAISE(ABORT, 'wage payment history is retained'); END;

CREATE VIEW current_wage_payments AS
SELECT p.*, a.event_id, a.action, a.business_date
FROM wage_payments AS p JOIN audit_log AS a USING (revision)
WHERE a.revision = (SELECT max(revision) FROM audit_log WHERE event_id = a.event_id);

CREATE TABLE wage_settlements (
    revision INTEGER PRIMARY KEY REFERENCES audit_log (revision),
    department TEXT NOT NULL CHECK (department IN ('shoe', 'upper')),
    payment_revision INTEGER REFERENCES wage_payments (revision),
    request TEXT NOT NULL CHECK (json_valid(request))
) STRICT;

CREATE TRIGGER wage_settlement_source BEFORE INSERT ON wage_settlements
WHEN NOT EXISTS (
    SELECT 1 FROM audit_log AS a JOIN posted_events AS e USING (event_id)
    WHERE a.revision = NEW.revision AND e.prefix = 'WSET' AND a.action = 'post'
      AND (NEW.payment_revision IS NULL OR EXISTS (
          SELECT 1 FROM current_wage_payments AS p
          WHERE p.revision = NEW.payment_revision AND p.department = NEW.department
            AND p.action <> 'void' AND p.business_date <= a.business_date
            AND p.revision < a.revision
      ))
)
BEGIN SELECT RAISE(ABORT, 'invalid wage settlement source'); END;

CREATE TABLE wage_settlement_coverage (
    production_revision INTEGER PRIMARY KEY REFERENCES production_writes (revision),
    settlement_revision INTEGER NOT NULL REFERENCES wage_settlements (revision),
    CHECK (production_revision < settlement_revision)
) STRICT;

CREATE INDEX wage_coverage_by_settlement ON wage_settlement_coverage (settlement_revision);

CREATE TRIGGER wage_coverage_source BEFORE INSERT ON wage_settlement_coverage
WHEN NOT EXISTS (
    SELECT 1 FROM production_writes AS p JOIN audit_log AS a USING (revision)
    JOIN wage_settlements AS s ON s.revision = NEW.settlement_revision
    JOIN audit_log AS settlement ON settlement.revision = s.revision
    WHERE p.revision = NEW.production_revision AND p.department = s.department AND p.total_pairs > 0
      AND a.business_date <= settlement.business_date
      AND p.revision = (SELECT max(revision) FROM audit_log WHERE event_id = a.event_id)
)
BEGIN SELECT RAISE(ABORT, 'invalid production settlement coverage'); END;

CREATE TRIGGER wage_settlement_no_update BEFORE UPDATE ON wage_settlements
BEGIN SELECT RAISE(ABORT, 'wage settlement history is immutable'); END;
CREATE TRIGGER wage_settlement_no_delete BEFORE DELETE ON wage_settlements
BEGIN SELECT RAISE(ABORT, 'wage settlement history is retained'); END;
CREATE TRIGGER wage_coverage_no_update BEFORE UPDATE ON wage_settlement_coverage
BEGIN SELECT RAISE(ABORT, 'wage coverage history is immutable'); END;
CREATE TRIGGER wage_coverage_no_delete BEFORE DELETE ON wage_settlement_coverage
BEGIN SELECT RAISE(ABORT, 'wage coverage history is retained'); END;
