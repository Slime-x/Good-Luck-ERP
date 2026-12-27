#!/usr/bin/env python3
"""Check the individual M14a numeric examples against restored synthetic snapshots."""

from contextlib import closing
from pathlib import Path
from runpy import run_path
import sys


CHECK = run_path(str(Path(__file__).with_name("check-m14e-corrections.py")))
CONNECT = CHECK["READ"]["connect"]
CUSTOMER_CASES = {
    # due, advance, cash, refunds, waived, estimated sales margin, realised margin, unknown cash
    "dispatch": ((2750000, 0, 0, 0, 0, 800000, 0, 0), (3720000, 0, 0, 0, 0, 1000000, 0, 0)),
    "allocations": ((2500, 0, 19500, 0, 1000, 10000, 7750, 0), (2500, 2000, 19500, 0, 1000, 8000, 5750, 0)),
    "real-refund": ((2000, 2000, 100000, 5000, 0, 35000, 34200, 0), (2000, 2000, 100000, 5000, 0, 25200, 25200, 0)),
    "mistaken-refund": ((0, 3000, 10000, 7000, 0, 0, 0, 0), (0, 6000, 10000, 4000, 0, 0, 0, 0)),
    "fiscal-date": ((0, 500, 10000, 500, 0, 3600, 3600, 0), (0, 500, 10000, 500, 0, 3600, 3600, 0)),
    "customer-opening": ((3000, 0, 27000, 0, 1000, 4400, 7900, 8000), (1000, 0, 27000, 0, 1000, 4400, 7400, 8000)),
}


def customer_case(path):
    report = CHECK["Evidence"](path, schema=22)
    # The two different customers in the opening fixture have identical names.
    report.customers = {customer: customer for customer in report.customers}
    with closing(report.db):
        edits = CHECK["current_versions"](report.db, "dispatch_edits", "superseded_revision")
        balances, totals = CHECK["customer_totals"](report, edits)
    return tuple(map(sum, zip(*balances.values()))) + tuple(totals[i] for i in (3, 4, 5, 6, 8, 9))


def packed_dispatch(original, effective):
    select = "SELECT sum(total_pairs),sum(total_pairs*selling_price_paisa),sum(total_pairs*estimated_cost_paisa) FROM dispatch_lines"
    assert original.execute(select).fetchone() == (40, 2750000, 1950000)
    assert effective.execute(select + " WHERE revision=(SELECT revision FROM dispatch_edits)").fetchone() == (50, 3720000, 2720000)
    assert effective.execute("""SELECT b.branch_id != a.branch_id,e.initial_business_date != v.business_date,e.reference
        FROM dispatch_edits d JOIN dispatches b ON b.revision=d.superseded_revision
        JOIN dispatches a ON a.revision=d.revision JOIN posted_events e ON e.created_revision=b.revision
        JOIN audit_log v ON v.revision=d.revision AND v.event_id=e.event_id""").fetchone() == (1, 1, "D-83/0001")


def supplier_obligations(db):
    edits = CHECK["current_versions"](db, "historical_supplier_writes", "prior_revision")
    face = sum(amount for rev, amount in db.execute("SELECT revision,amount_paisa FROM supplier_material_writes WHERE kind='purchase'") if rev not in edits)
    cash = sum(amount for rev, amount in db.execute("SELECT revision,amount_paisa FROM supplier_material_writes WHERE kind='payment'") if rev not in edits)
    opening, = db.execute("""SELECT amount_paisa FROM opening_accounts WHERE party_kind='supplier' AND revision = (
        SELECT max(revision) FROM opening_accounts WHERE party_kind='supplier')""").fetchone()
    replacements = dict(db.execute("SELECT event_revision,max(revision) FROM supplier_allocation_versions GROUP BY event_revision"))
    original_allocations = db.execute("SELECT revision,amount_paisa FROM supplier_allocations")
    replayed_allocations = db.execute("SELECT revision,event_revision,amount_paisa FROM supplier_allocation_replay")
    allocated = sum(amount for rev, amount in original_allocations if rev not in replacements and rev not in edits)
    allocated += sum(amount for rev, event, amount in replayed_allocations if replacements[event] == rev and event not in edits)
    assert db.execute("SELECT sum(amount_paisa) FROM supplier_material_writes WHERE kind='advanceApplication'").fetchone() == (1500,)
    return opening + face - allocated, cash - allocated, cash


def material_timeline(db):
    tape, = db.execute("SELECT id FROM materials WHERE name LIKE '%tape%' COLLATE NOCASE").fetchone()
    initial, = db.execute("SELECT material_millionths FROM inventory_movements WHERE target_id=?", (tape,)).fetchone()
    latest = CHECK["current_versions"](db, "historical_supplier_writes", "prior_revision")
    rows = db.execute("""SELECT l.revision,a.business_date,e.sequence,l.quantity_millionths
        FROM material_transaction_lines l JOIN audit_log a USING(revision) JOIN posted_events e USING(event_id)
        WHERE l.material_id=? ORDER BY a.business_date,e.sequence""", (tape,))
    balance = initial
    low = initial
    for rev, _, _, quantity in rows:
        if rev not in latest:
            balance += quantity
            low = min(low, balance)
    return balance, low


def check_settlement(a, b):
    query = "SELECT production_revision,settlement_revision FROM wage_settlement_coverage ORDER BY 1,2"
    before = a.execute(query).fetchall()
    assert len(before) == 2 and b.execute(query).fetchall() == before
    assert a.execute("SELECT sum(amount_paisa) FROM wage_payments").fetchone() == b.execute(
        "SELECT sum(amount_paisa) FROM wage_payments").fetchone() == (12500,)
    first, second = [production for production, _ in before]
    carton = "00000000-0000-4000-8000-000000000002"
    for db, expected in [(a, [(second, -1000000)]), (b, [(second, -1000000), (first, -1000000), (second, 0)])]:
        assert db.execute("""SELECT production_revision,material_millionths FROM production_stock_movements
          WHERE production_revision IN (?,?) AND target_id=? ORDER BY revision,production_revision""", (first, second, carton)).fetchall() == expected


def verify(root):
    for case in (*CUSTOMER_CASES, "supplier-opening-fifo", "supplier-opening-manual", "supplier-material", "settlement"):
        before = root / case / "original.sqlite3"
        after = root / case / "effective.sqlite3"
        with closing(CONNECT(before)) as original, closing(CONNECT(after)) as effective:
            count = CHECK["compare_original_rows"](original, effective)
            for db in (original, effective):
                assert db.execute("PRAGMA integrity_check").fetchall() == [("ok",)]
                assert db.execute("PRAGMA foreign_key_check").fetchall() == []
            if case in CUSTOMER_CASES:
                actual = customer_case(before), customer_case(after)
                assert actual == CUSTOMER_CASES[case], (case, actual)
                if case == "dispatch":
                    packed_dispatch(original, effective)
                if case == "fiscal-date":
                    assert effective.execute("""SELECT e.reference,e.initial_business_date,a.business_date
                      FROM customer_receipt_date_corrections c JOIN posted_events e ON e.created_revision=c.receipt_revision
                      JOIN audit_log a ON a.revision=c.revision AND a.event_id=e.event_id""").fetchone() == (
                          "P-83/0001", "2026-07-19", "2026-07-16")
            elif case == "settlement":
                check_settlement(original, effective)
                actual = "two identical settlement links, 12500 paisa, one carton debit retimed"
            else:
                actual = supplier_obligations(original), supplier_obligations(effective)
                if case == "supplier-material":
                    assert actual == ((500, 0, 9500), (3500, 3000, 9500)), actual
                    assert material_timeline(original) == (1150000, 200000)
                    assert material_timeline(effective) == (1150000, -100000)
                else:
                    assert actual == ((500, 0, 9500), (500, 1000, 9500)), actual
        print(f"{case}: {actual}. Original rows retained in {count} tables.")


if __name__ == "__main__":
    verify(Path(sys.argv[1]))
