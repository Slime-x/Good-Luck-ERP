#!/usr/bin/env python3
"""Check a synthetic M07e SQLite fixture using integer paisa and exact fractions."""
import sqlite3
import sys
from collections import defaultdict
from fractions import Fraction
from pathlib import Path

# Each case fixes the source faces/costs, the intended receipts, and the closing
# (cash, allocated cash, waiver, outstanding, advance, known margin, unknown cash).
# An explicit allocation identifies its obligation by its position in the source list.
CASES = {
    "A": ([(9500000, 7500000)], [(4750000, "fifo", []), (4750000, "fifo", [])],
          (9500000, 9500000, 0, 0, 0, 2000000, 0)),
    "B": ([(9500000, 7500000)], [(9000000, "settlement", [(0, 9000000, 500000)])],
          (9000000, 9000000, 500000, 0, 0, 1500000, 0)),
    "C": ([(4000000, 3000000), (3000000, 2400000)], [(6000000, "fifo", [])],
          (6000000, 6000000, 0, 1000000, 0, 1400000, 0)),
    "D": ([(25000, 10000), (40000, 30000), (50000, 35000)],
          [(35000, "fifo", []), (20000, "manual", [(2, 20000, 0)])],
          (55000, 55000, 0, 60000, 0, 23500, 0)),
    "E": ([(80000, None)], [(30000, "fifo", []), (50000, "fifo", [])],
          (80000, 80000, 0, 0, 0, 0, 80000)),
    "F": ([(5, 2), (5, 2), (2, 3)], [(n, "fifo", []) for n in (1, 2, 2, 5, 1)],
          (11, 11, 0, 1, 0, 5, 0)),
}


def rounded_margin(face, cost, cash, waiver):
    if cost is None:
        return None
    # Decompose the D03 result into recognised sale margin and unrecovered cost.
    value = Fraction(cash * (face - cost), face) - Fraction(cost * waiver, face)
    magnitude = int(abs(value) + Fraction(1, 2))
    return -magnitude if value < 0 else magnitude


def verify_case(db, customer, name):
    source_spec, payment_spec, closing = CASES[name]
    sources = db.execute(
        """WITH charges AS (
             SELECT revision, amount_paisa AS face, historical_cost_paisa AS cost, 'opening' AS kind
             FROM opening_accounts WHERE party_id = ?
             UNION ALL SELECT revision, revenue_paisa, estimated_cost_paisa, 'dispatch'
             FROM dispatches WHERE customer_id = ?
           )
           SELECT revision, business_date, sequence, face, cost, kind
           FROM charges JOIN audit_log USING (revision) JOIN posted_events USING (event_id)
           ORDER BY business_date, sequence""", (customer, customer),
    ).fetchall()
    receipts = db.execute(
        """SELECT revision, business_date, sequence, cash_paisa, mode
           FROM customer_receipts JOIN audit_log USING (revision)
           JOIN posted_events USING (event_id) WHERE customer_id = ?
           ORDER BY business_date, sequence""", (customer,),
    ).fetchall()
    assert [(row[3], row[4]) for row in sources] == source_spec, name
    assert [(row[3], row[4]) for row in receipts] == [row[:2] for row in payment_spec], name
    actual = defaultdict(list)
    for row in db.execute(
        """SELECT revision, receipt_revision, coalesce(opening_revision, dispatch_revision),
                  cash_paisa, waiver_paisa, realised_margin_paisa
           FROM customer_allocations WHERE customer_id = ? ORDER BY revision, position""",
        (customer,),
    ):
        actual[row[0]].append(tuple(row[1:]))

    due = {}
    credits = {}
    cash_total = 0

    def allocate(source, target, cash, waived):
        face, cost, prior_cash, prior_waiver = due[target]
        before = rounded_margin(face, cost, prior_cash, prior_waiver)
        new_cash, new_waiver = prior_cash + cash, prior_waiver + waived
        assert new_cash + new_waiver <= face
        due[target] = (face, cost, new_cash, new_waiver)
        after = rounded_margin(face, cost, new_cash, new_waiver)
        return (source, target, cash, waived, None if after is None else after - before)

    charges = {row[0]: row for row in sources}
    payments = {row[0]: (row, spec) for row, spec in zip(receipts, payment_spec, strict=True)}
    for revision, _, *_ in sorted(sources + receipts, key=lambda row: row[1:3]):
        expected = []
        if revision in charges:
            _, _, _, face, cost, kind = charges[revision]
            due[revision] = (face, cost, 0, 0)
            if kind == "dispatch":
                left = face
                for source in credits:
                    applied = min(left, credits[source])
                    if applied:
                        expected.append(allocate(source, revision, applied, 0))
                        credits[source] -= applied
                        left -= applied
        else:
            _, (cash, mode, manual) = payments[revision]
            cash_total += cash
            left = cash
            if mode == "fifo":
                for target, (face, _, paid, waived) in due.items():
                    applied = min(left, face - paid - waived)
                    if applied:
                        expected.append(allocate(revision, target, applied, 0))
                        left -= applied
            else:
                for index, paid, waived in manual:
                    expected.append(allocate(revision if paid else None, sources[index][0], paid, waived))
                    left -= paid
            credits[revision] = left
        assert actual.pop(revision, []) == expected, (name, revision, expected)

    assert not actual
    allocated = sum(item[2] for item in due.values())
    waived = sum(item[3] for item in due.values())
    outstanding = sum(item[0] - item[2] - item[3] for item in due.values())
    available = sum(credits.values())
    known = sum(rounded_margin(*item) for item in due.values() if item[1] is not None)
    unknown = sum(item[2] for item in due.values() if item[1] is None)
    assert cash_total == allocated + available
    assert sum(item[0] for item in due.values()) == outstanding + allocated + waived
    assert (cash_total, allocated, waived, outstanding, available, known, unknown) == closing, name
    print(f"{name} {cash_total=} {allocated=} {waived=} {outstanding=} {available=} {known=} {unknown=}")


def main(path):
    with sqlite3.connect(Path(path).resolve().as_uri() + "?mode=ro", uri=True) as db:
        assert db.execute("PRAGMA integrity_check").fetchall() == [("ok",)]
        assert db.execute("PRAGMA foreign_key_check").fetchall() == []
        assert db.execute("PRAGMA user_version").fetchone() in ((8,), (9,), (10,), (11,), (12,), (22,))
        assert db.execute(
            """SELECT count(*) FROM customer_receipt_audit_state s
               LEFT JOIN customer_receipt_audit a USING (revision)
               WHERE s.snapshot IS NOT a.snapshot"""
        ).fetchone() == (0,)
        customers = db.execute(
            "SELECT id, name FROM customers WHERE name LIKE 'Synthetic reconciliation _' ORDER BY name"
        ).fetchall()
        assert [name[-1] for _, name in customers] == list(CASES)
        for customer, name in customers:
            verify_case(db, customer, name[-1])
        references = db.execute(
            "SELECT reference, reference_number FROM posted_events WHERE prefix = 'P' ORDER BY sequence"
        ).fetchall()
        assert len(references) == 13
        assert references == [(f"P-83/{n:04}", n) for n in range(1, 14)]
        print("Fiscal references, audit snapshots and SQLite integrity and foreign keys reconcile.")


if __name__ == "__main__":
    main(sys.argv[1])
