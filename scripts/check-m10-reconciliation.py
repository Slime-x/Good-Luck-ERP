#!/usr/bin/env python3
"""Reconcile the M10e synthetic fixture directly from SQLite source rows."""
import argparse
from collections import defaultdict
from decimal import Decimal, ROUND_HALF_UP
from fractions import Fraction
from pathlib import Path
import sqlite3


BOXED = "00000000-0000-4000-8000-000000000002"
LOOSE = "00000000-0000-4000-8000-000000000003"
MAIN = "Review Components"
MISC = "Review Miscellaneous"
TAPE = "Review Tape"
PAPER = "Review Paper"


def supplier_totals(db):
    profiles = db.execute(
        "SELECT name, supplier_type, pan, phone, location_id FROM suppliers ORDER BY name"
    ).fetchall()
    assert profiles == [
        (MAIN, "business", None, None, None),
        ("Review Individual", "individual", None, None, None),
        (MISC, "miscellaneous", None, None, None),
    ], profiles

    opening_faces = {
        (name, rev): amount for name, rev, amount in db.execute(
            """SELECT s.name, o.revision, o.amount_paisa FROM opening_accounts o
               JOIN suppliers s ON s.id = o.party_id WHERE o.balance_kind = 'due'"""
        )
    }
    assert sorted(opening_faces.values()) == [200, 5_000_000]
    open_by_name = {name: rev for name, rev in opening_faces}
    assert open_by_name[MAIN] == open_by_name[MISC], opening_faces
    due = dict(opening_faces)
    remaining = {}
    cash = defaultdict(int)

    rows = db.execute(
        """SELECT a.revision, a.business_date, w.kind, s.name, w.amount_paisa,
                  w.pricing, a.action, e.created_revision
           FROM supplier_material_writes w JOIN audit_log a USING (revision)
           JOIN posted_events e USING (event_id) JOIN suppliers s ON s.id = w.supplier_id
           ORDER BY a.business_date, e.sequence"""
    ).fetchall()
    expected = [
        ("2026-07-21", "purchase", MAIN, 3_000_000, "totalOnly", (8_000_000, 0, 0)),
        ("2026-07-22", "payment", MAIN, 2_500_000, None, (5_500_000, 0, 2_500_000)),
        ("2026-07-23", "payment", MAIN, 7_000_000, None, (0, 1_500_000, 9_500_000)),
        ("2026-07-24", "purchase", MAIN, 2_000_000, "totalOnly", (2_000_000, 1_500_000, 9_500_000)),
        ("2026-07-24", "advanceApplication", MAIN, 1_500_000, None, (500_000, 0, 9_500_000)),
        ("2026-07-25", "purchase", MISC, 176, "individual", (376, 0, 0)),
        ("2026-07-25", "payment", MISC, 100, None, (276, 0, 100)),
    ]
    assert len(rows) == len(expected), rows
    first_buy, _, overpayment, second_buy, _, misc_buy, _ = [row[0] for row in rows]
    allocations = [
        [],
        [(rows[1][0], open_by_name[MAIN], None, 2_500_000)],
        [(overpayment, open_by_name[MAIN], None, 2_500_000), (overpayment, None, first_buy, 3_000_000)],
        [],
        [(overpayment, None, second_buy, 1_500_000)],
        [],
        [(rows[6][0], None, misc_buy, 100)],
    ]

    for row, evidence, want_allocations in zip(rows, expected, allocations, strict=True):
        rev, date, kind, name, amount, pricing, action, original = row
        assert (date, kind, name, amount, pricing, action, original) == (*evidence[:5], "post", rev), row
        if kind == "purchase":
            due[name, rev] = amount
        elif kind == "payment":
            cash[name] += amount
            remaining[name, rev] = amount
        stored = db.execute(
            """SELECT payment_revision, opening_revision, purchase_revision, amount_paisa
               FROM supplier_allocations WHERE revision = ? ORDER BY position""", (rev,)
        ).fetchall()
        assert stored == want_allocations, (rev, stored)
        for source, opening, purchase, allocation in stored:
            remaining[name, source] -= allocation
            due[name, opening if opening is not None else purchase] -= allocation
            assert remaining[name, source] >= 0
            assert due[name, opening if opening is not None else purchase] >= 0
        recorded = (
            sum(value for (party, _), value in due.items() if party == name),
            sum(value for (party, _), value in remaining.items() if party == name),
            cash[name],
        )
        assert recorded == evidence[5], (rev, recorded)
        print(f"{date} {name} {kind}: due/advance/actual cash (paisa) {recorded}")

    priced = db.execute(
        """SELECT m.name, l.quantity_millionths, l.unit_price_paisa, l.line_amount_paisa, l.unit_id = m.unit_id
           FROM material_transaction_lines l JOIN materials m ON m.id = l.material_id
           WHERE l.revision = ? ORDER BY l.position""", (misc_buy,)
    ).fetchall()
    assert priced == [(TAPE, 1_005_000, 100, 101, 1), (PAPER, 300_001, 250, 75, 1)], priced
    calculated = sum(
        (Decimal(qty) * price / 1_000_000).quantize(Decimal("1"), rounding=ROUND_HALF_UP)
        for _, qty, price, _, _ in priced
    )
    assert calculated == 176 == sum(row[3] for row in priced)
    for rev, quantities in [(first_buy, [100_500_000, 1_250_000]), (second_buy, [10_250_000, 125_000])]:
        assert db.execute(
            """SELECT quantity_millionths, unit_price_paisa, line_amount_paisa
               FROM material_transaction_lines WHERE revision = ? ORDER BY position""", (rev,)
        ).fetchall() == [(qty, None, None) for qty in quantities]


def inventory_and_margin(db, stage):
    ids = dict(db.execute("SELECT name, id FROM materials").fetchall())
    tape, paper = ids[TAPE], ids[PAPER]
    observations = db.execute(
        """SELECT m.target_id, m.kind, m.material_millionths, m.previous_material_millionths,
                  a.business_date, e.sequence
           FROM inventory_movements m JOIN audit_log a USING (revision)
           JOIN posted_events e USING (event_id) WHERE m.unit_id IS NOT NULL
           ORDER BY a.business_date, e.sequence, m.target_id"""
    ).fetchall()
    expected_openings = {tape: 5_250_000, paper: 100_000, BOXED: 20_000_000, LOOSE: 12_000_000}
    assert {key: qty for key, kind, qty, _, _, _ in observations if kind == 'opening'} == expected_openings
    counts = [(key, qty, previous, date) for key, kind, qty, previous, date, _ in observations if kind == 'count']
    assert counts == ([(tape, 77_125_000, -1, "2026-07-28")] if stage == "final" else []), counts

    carton_moves = db.execute(
        """SELECT p.target_id, a.business_date, e.sequence, p.material_millionths
           FROM production_stock_movements p JOIN audit_log a ON a.revision = p.production_revision
           JOIN posted_events e USING (event_id)
           WHERE p.material_millionths <> 0 ORDER BY p.target_id"""
    ).fetchall()
    assert [(key, delta) for key, _, _, delta in carton_moves] == [(BOXED, -2_000_000), (LOOSE, -2_000_000)]
    produced = db.execute(
        "SELECT pairs, pairs_per_carton, carton_material_id FROM production_lines ORDER BY position"
    ).fetchall()
    assert produced == [(45, 20, BOXED), (65, 30, LOOSE)], produced
    assert {key: -(pairs // capacity) * 1_000_000 for pairs, capacity, key in produced} == {
        key: delta for key, _, _, delta in carton_moves
    }

    manual = db.execute(
        """SELECT l.material_id, l.quantity_millionths, a.business_date, a.action,
                  json_extract(w.request, '$.confirmShortage'), e.initial_business_date,
                  a.revision = e.created_revision
           FROM material_transaction_lines l JOIN supplier_material_writes w USING (revision)
           JOIN audit_log a USING (revision) JOIN posted_events e USING (event_id)
           WHERE w.kind = 'consumption' ORDER BY a.business_date, e.sequence, l.position"""
    ).fetchall()
    expected_manual = [
        (tape, -42_005_000, "2026-07-26"),
        (paper, -300_000, "2026-07-26"),
    ]
    if stage == "final":
        expected_manual.append((tape, -75_000_001, "2026-07-27"))
    assert manual == [
        (key, qty, day, "post", int(day == "2026-07-27"), day, 1)
        for key, qty, day in expected_manual
    ], manual

    movements = db.execute(
        """SELECT l.material_id, a.business_date, e.sequence, l.quantity_millionths
           FROM material_transaction_lines l JOIN audit_log a USING (revision)
           JOIN posted_events e USING (event_id)"""
    ).fetchall()
    timeline = [(day, seq, key, kind, qty, old) for key, kind, qty, old, day, seq in observations]
    timeline.extend((day, seq, key, "delta", qty, None) for key, day, seq, qty in movements + carton_moves)
    balances = defaultdict(int)
    shortage = None
    for day, _, key, kind, quantity, preceding in sorted(timeline):
        if kind == "delta":
            balances[key] += quantity
            if day == "2026-07-27":
                shortage = balances[key]
        else:
            assert balances[key] == preceding, (key, kind, balances[key], preceding)
            balances[key] = quantity
    assert balances == {tape: 77_125_000 if stage == "final" else 75_000_000, paper: 1_475_001,
                        BOXED: 18_000_000, LOOSE: 10_000_000}, balances
    assert shortage == (-1 if stage == "final" else None)

    physical = db.execute(
        """SELECT l.pairs_per_carton, p.packed_pairs, p.unpacked_pairs,
                  d.packed_pairs, d.unpacked_pairs, d.shortage_pairs
           FROM production_lines l
           JOIN production_stock_movements p
             ON p.production_revision = l.revision AND p.target_id = l.colour_id
           JOIN dispatch_stock_movements d ON d.colour_id = l.colour_id
           ORDER BY l.pairs_per_carton"""
    ).fetchall()
    assert physical == [(20, 40, 5, -40, 0, 0), (30, 60, 5, -30, 0, 0)], physical
    remaining = [(capacity, packed + sold, unpacked + loose) for capacity, packed, unpacked, sold, loose, _ in physical]
    assert remaining == [(20, 0, 5), (30, 30, 5)]
    assert db.execute(
        """SELECT pairs_per_carton, total_pairs, selling_price_paisa, estimated_cost_paisa
           FROM dispatch_lines ORDER BY position"""
    ).fetchall() == [(20, 40, 15_000, 9_000), (30, 30, 20_000, 12_000)]

    pairs = [2 * 20, 1 * 30]
    revenue = sum(qty * price for qty, price in zip(pairs, [15_000, 20_000], strict=True))
    cost = sum(qty * cost for qty, cost in zip(pairs, [9_000, 12_000], strict=True))
    assert db.execute(
        "SELECT total_pairs, revenue_paisa, estimated_cost_paisa FROM dispatches"
    ).fetchall() == [(sum(pairs), revenue, cost)]
    assert db.execute("SELECT cash_paisa FROM customer_receipts").fetchall() == [(450_000,)]
    realised = Fraction(450_000, revenue) * (revenue - cost)
    assert db.execute("SELECT cash_paisa, waiver_paisa, realised_margin_paisa FROM customer_allocations").fetchall() == [
        (450_000, 0, realised)
    ]
    assert db.execute("SELECT amount_paisa FROM wage_payments WHERE department='packing'").fetchall() == [(30_000,)]
    assert (revenue - cost, realised, realised - 30_000) == (480_000, 180_000, 150_000)
    print(f"{stage}: tape {balances[tape]}, paper {balances[paper]}, cartons {balances[BOXED]}/{balances[LOOSE]} millionths, shortage {shortage}")
    print(f"{stage}: sales estimate {revenue - cost}, realised estimate {realised}, less packing {realised - 30_000} paisa")


def native_source_rows(db):
    tables = (
        "supplier_material_writes", "material_transaction_lines", "supplier_allocations",
        "inventory_movements", "production_stock_movements", "customer_allocations",
    )
    revision = db.execute("SELECT revision FROM data_state").fetchone()[0]
    rows = {table: sorted(db.execute(f"SELECT * FROM {table}").fetchall(), key=repr) for table in tables}
    return revision, rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("database", type=Path)
    parser.add_argument("stage", choices=["seed", "final"])
    parser.add_argument("--same-records-as", type=Path, help="Compare source rows with a second SQLite image")
    args = parser.parse_args()
    with sqlite3.connect(args.database.resolve().as_uri() + "?mode=ro", uri=True) as db:
        assert db.execute("PRAGMA user_version").fetchone() in ((12,), (22,))
        assert db.execute("PRAGMA integrity_check").fetchall() == [("ok",)]
        assert db.execute("PRAGMA foreign_key_check").fetchall() == []
        assert db.execute(
            """SELECT revision = (SELECT count(*) FROM audit_log)
               AND revision = (SELECT count(*) FROM write_requests) FROM data_state"""
        ).fetchall() == [(1,)]
        supplier_totals(db)
        inventory_and_margin(db, args.stage)
        if args.same_records_as:
            with sqlite3.connect(args.same_records_as.resolve().as_uri() + "?mode=ro", uri=True) as other:
                revision, rows = native_source_rows(db)
                assert (revision, rows) == native_source_rows(other)
                counts = {table: len(records) for table, records in rows.items()}
                print(f"Source rows match at revision {revision}: {counts}")



if __name__ == "__main__":
    main()
