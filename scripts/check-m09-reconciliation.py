#!/usr/bin/env python3
"""Independent reconciliation of the synthetic M09e desktop and snapshot fixture."""
import argparse
from fractions import Fraction
from pathlib import Path
import sqlite3


def check(db, stage):
    assert db.execute("PRAGMA integrity_check").fetchall() == [("ok",)]
    assert db.execute("PRAGMA foreign_key_check").fetchall() == []
    assert db.execute("PRAGMA user_version").fetchone() in ((11,), (12,), (22,))

    # Inputs specified by the protocol and this fixture, expressed in paisa.
    made = [200, 300, 250]
    price, manufacturing_cost, receipt = 95_000, 75_000, 47_500_000
    sold = sum(made)
    face = sold * price
    cost = sold * manufacturing_cost
    gross = face - cost
    realised = Fraction(receipt, face) * gross
    assert (face, cost, gross, realised) == (71_250_000, 56_250_000, 15_000_000, 10_000_000)

    # Check the stored original sale and receipt independently of the wage projection.
    assert db.execute(
        """SELECT total_pairs, revenue_paisa, estimated_cost_paisa FROM dispatches"""
    ).fetchall() == [(sold, face, cost)]
    assert db.execute("SELECT cash_paisa FROM customer_receipts").fetchall() == [(receipt,)]
    assert db.execute(
        "SELECT cash_paisa, waiver_paisa, realised_margin_paisa FROM customer_allocations"
    ).fetchall() == [(receipt, 0, realised)]

    original = [(200, "shoe"), (300, "shoe"), (250, "shoe"), (400, "upper")]
    initial_rows = db.execute(
        """SELECT p.total_pairs, p.department FROM production_writes p
           JOIN audit_log a USING (revision) WHERE a.action = 'post' ORDER BY revision"""
    ).fetchall()
    assert initial_rows == original, initial_rows

    # Group stored payment versions by stable event and independently pick the last audit.
    versions = db.execute(
        """SELECT e.event_id, e.reference, a.action, a.business_date, p.department,
                  p.amount_paisa, p.payment_type, p.covered_from, p.covered_through
           FROM wage_payments p JOIN audit_log a USING (revision)
           JOIN posted_events e USING (event_id) ORDER BY p.revision"""
    ).fetchall()
    effective = {}
    for event, reference, action, date, dept, amount, kind, covered_from, covered_through in versions:
        assert event not in effective or effective[event][0] == reference
        effective[event] = (reference, action, date, dept, amount, kind, covered_from, covered_through)
    expected_cash = [("2026-07-22", "shoe", 2_000_000, "partial")]
    if stage == "final":
        expected_cash.extend([
            ("2026-07-22", "shoe", 4_000_000, "ordinary"),
            ("2026-07-22", "upper", 3_000_000, "advance"),
            ("2026-07-22", "packing", 1_000_001, "ordinary"),
            ("2026-07-23", "packing", 499_999, "ordinary"),
            ("2026-08-01", "packing", 70_003, "ordinary"),
        ])
    active = [(date, dept, amount, kind) for _, action, date, dept, amount, kind, _, _ in effective.values()
              if action != "void"]
    assert sorted(active) == sorted(expected_cash), active
    assert len({row[0] for row in effective.values()}) == len(active)
    if stage == "final":
        august = [row for row in effective.values() if row[2] == "2026-08-01"]
        assert len(august) == 1 and august[0][6:] == ("2026-07-17", "2026-07-31")

    coverage = db.execute(
        """SELECT p.department, p.total_pairs, a.revision, a.event_id, ws.department,
                  sa.business_date, linked.department
           FROM wage_settlement_coverage c JOIN production_writes p ON p.revision = c.production_revision
           JOIN audit_log a ON a.revision = p.revision
           JOIN wage_settlements ws ON ws.revision = c.settlement_revision
           JOIN audit_log sa ON sa.revision = ws.revision
           LEFT JOIN wage_payments linked ON linked.revision = ws.payment_revision
           ORDER BY p.revision"""
    ).fetchall()
    expected_links = [] if stage == "partial" else [
        ("shoe", 200, "shoe", "2026-07-23", "shoe"),
        ("shoe", 300, "shoe", "2026-07-23", "shoe"),
        ("upper", 400, "upper", "2026-07-23", "upper"),
    ]
    assert [(dept, qty, settle_dept, date, link) for dept, qty, _, _, settle_dept, date, link in coverage] == expected_links
    assert db.execute("SELECT count(*) FROM wage_settlements").fetchone() == (
        0 if stage == "partial" else 2,
    )

    production = {}
    for event, revision, dept, pairs in db.execute(
        """SELECT a.event_id, p.revision, p.department, p.total_pairs FROM production_writes p
           JOIN audit_log a USING (revision) ORDER BY p.revision"""
    ):
        production[event] = (revision, dept, pairs)
    covered = {revision for _, _, revision, *_ in coverage}
    expected = (750, 0, 750, 3, 400, 0, 400, 1) if stage == "partial" else (770, 300, 470, 2, 400, 400, 0, 0)
    observed = []
    for dept in ("shoe", "upper"):
        rows = [(revision in covered, qty) for revision, department, qty in production.values()
                if department == dept and qty]
        observed.extend((
            sum(qty for _, qty in rows),
            sum(qty for paid, qty in rows if paid),
            sum(qty for paid, qty in rows if not paid),
            sum(not paid for paid, _ in rows),
        ))
    assert tuple(observed) == expected, observed

    # Reconcile physical effects from original inventory, current production movements,
    # and dispatch deductions. Upper production and wage writes have no movement.
    opening = db.execute(
        "SELECT packed_pairs+unpacked_pairs, damaged_pairs FROM inventory_movements WHERE article_id IS NOT NULL"
    ).fetchone()
    assert opening == (100, 7)
    effects = db.execute(
        """SELECT m.packed_pairs + m.unpacked_pairs, m.material_millionths, p.department
           FROM production_stock_movements m
           JOIN production_writes p ON p.revision = m.production_revision
           WHERE m.revision = (SELECT max(x.revision) FROM production_stock_movements x
                WHERE x.production_revision = m.production_revision AND x.target_id = m.target_id)"""
    ).fetchall()
    assert {dept for _, _, dept in effects} == {"shoe"}
    current = db.execute(
        """SELECT sum(m.packed_pairs + m.unpacked_pairs), sum(m.material_millionths)
           FROM production_stock_movements m
           JOIN audit_log a ON a.revision = m.production_revision
           WHERE a.revision = (SELECT max(x.revision) FROM audit_log x WHERE x.event_id = a.event_id)
             AND m.revision = (SELECT max(x.revision) FROM production_stock_movements x
                WHERE x.production_revision = m.production_revision AND x.target_id = m.target_id)"""
    ).fetchone()
    assert current == ((750, -37_000_000) if stage == "partial" else (770, -38_000_000)), current
    deducted = db.execute("SELECT packed_pairs + unpacked_pairs FROM dispatch_stock_movements").fetchone()[0]
    assert deducted == -750
    assert opening[0] + current[0] + deducted == (100 if stage == "partial" else 120)
    for table in ("production_stock_movements", "dispatch_stock_movements", "inventory_movements"):
        assert db.execute(
            f"""SELECT count(*) FROM {table} m JOIN audit_log a USING (revision)
                JOIN posted_events e USING (event_id) WHERE e.prefix IN ('WAGE', 'WSET')"""
        ).fetchone() == (0,)

    july_packing = sum(amount for date, dept, amount, _ in active if date.startswith("2026-07") and dept == "packing")
    august_packing = sum(amount for date, dept, amount, _ in active if date.startswith("2026-08") and dept == "packing")
    assert realised - july_packing == (10_000_000 if stage == "partial" else 8_500_000)
    assert -august_packing == (0 if stage == "partial" else -70_003)
    print(f"{stage}: pairs {observed}, July packing {july_packing}, "
          f"sales margin {gross}, realised {realised}, adjusted July {realised - july_packing}, "
          f"adjusted August {-august_packing} (paisa)")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("database", type=Path)
    parser.add_argument("stage", choices=["partial", "final"])
    args = parser.parse_args()
    with sqlite3.connect(args.database.resolve().as_uri() + "?mode=ro", uri=True) as connection:
        check(connection, args.stage)
