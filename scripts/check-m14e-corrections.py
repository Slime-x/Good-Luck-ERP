#!/usr/bin/env python3
"""Reconcile the fresh M14e mixed correction fixture from immutable SQLite rows."""

from collections import Counter, defaultdict
from contextlib import closing
from decimal import Decimal
from pathlib import Path
from runpy import run_path
import json
import sys


READ = run_path(str(Path(__file__).with_name("check-m12e-reconciliation.py")))
Evidence = READ["EVIDENCE"]


def current_versions(db, table, previous_column):
    previous = dict(db.execute(f"SELECT revision, {previous_column} FROM {table}"))
    latest = {}
    for replacement in sorted(previous):
        first = previous[replacement]
        while first in previous:
            first = previous[first]
        latest[first] = replacement
    return latest


def compare_original_rows(original, current):
    tables = [name for (name,) in original.execute("""SELECT name FROM sqlite_schema
        WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name""")]
    for name in set(tables) - {"data_state", "master_entities", "reference_counters"}:
        query = f'SELECT * FROM "{name}"'
        before = Counter(original.execute(query))
        after = Counter(current.execute(query))
        assert not before - after, name
    return len(tables) - 3


def original_rows_survive(original, current):
    tables = compare_original_rows(original, current)
    assert dict(original.execute("SELECT revision,business_date FROM audit_log"))[35] == "2026-07-22"
    assert current.execute("SELECT business_date FROM audit_log WHERE revision=103").fetchone() == ("2026-07-23",)
    pairs = [(102, 39), (103, 35), (106, 38), (107, 32), (108, 87), (109, 88), (110, 92), (111, 42)]
    events = dict(current.execute("SELECT revision,event_id FROM audit_log"))
    assert all(events[edit] == events[first] and events[first] for edit, first in pairs)
    assert original.execute("SELECT * FROM reference_counters ORDER BY 1,2").fetchall() == current.execute(
        "SELECT * FROM reference_counters ORDER BY 1,2").fetchall()
    print(f"Original rows retained across {tables} business and audit tables. Correction UUIDs and fiscal counters match.")


def customer_totals(report, sales_versions):
    # Reuse the independent M11 timeline arithmetic with effective source versions and signed histories.
    db = report.db
    for replacement, first in db.execute(
        "SELECT revision,receipt_revision FROM customer_receipt_date_corrections ORDER BY revision"
    ):
        report.dates[first] = report.dates[replacement]
    report.events()
    opening_versions = {(first, party): version for version, party, first in db.execute(
        "SELECT revision,party_id,original_revision FROM opening_accounts WHERE original_revision IS NOT NULL")}
    for key in list(report.targets):
        if key[0] in sales_versions or key in opening_versions:
            del report.targets[key]
    for key in list(report.sales):
        if key[0] in sales_versions:
            del report.sales[key]
            report.free_losses.pop(key, None)

    for rev, party, refund in db.execute("""SELECT c.refund_revision,r.customer_id,c.cash_paisa
        FROM customer_refund_corrections c JOIN customer_refunds f ON f.revision=c.refund_revision
        JOIN customer_returns r ON r.revision=f.return_revision ORDER BY c.revision"""):
        report.refunds[rev, party] = refund
    for event, party, target, cash, waiver in db.execute("""SELECT event_revision,customer_id,
        coalesce(opening_revision,dispatch_revision),cash_paisa,waiver_paisa FROM dispatch_allocation_replay"""):
        report.allocations.setdefault((event, party), []).append((target, cash, waiver))
    for event, party, target, kind, amount, cost in db.execute("""SELECT h.return_revision,r.customer_id,
        coalesce(h.opening_revision,h.dispatch_revision),h.kind,h.amount_paisa,h.cost_paisa
        FROM customer_return_replay h JOIN customer_returns r ON r.revision=h.return_revision"""):
        if kind == "obligation":
            report.adjustments.setdefault((event, party), []).append((target, amount, cost))
        if kind == "cash":
            report.allocations.setdefault((event, party), []).append((target, amount, 0))
        if kind == "line":
            credit, recovered, unknown = report.returns[event, party]
            report.returns[event, party] = credit + amount, recovered + cost, unknown
    # Neutralized allocation and credit rows still refer to the original version. Remove only net-zero effects.
    for effects in (report.allocations, report.adjustments):
        for key, entries in effects.items():
            combined = defaultdict(lambda: [0, 0])
            for target, amount, follower in entries:
                combined[target][0] += amount
                combined[target][1] += follower
            effects[key] = [(target, *effect) for target, effect in combined.items() if any(effect)]

    balances, _, _ = report.accounts()
    totals = tuple(map(sum, zip(*(row for day in report.rows_by_day.values() for row in day))))
    return balances, totals


def customer_evidence(report, sales_versions):
    balances, totals = customer_totals(report, sales_versions)
    assert balances == {"Evidence Alpha": (22200, 0), "Evidence Beta": (15000, 0),
                        "PRIVATE-OTHER-M11E": (6500, 0)}, balances
    assert totals == (226700, 31500, 6400, 166000, 5000, 5000, 30700, 1, 31400, 6000), totals
    return balances, totals


def supplier_evidence(db, versions):
    latest = {**{rev: rev for (rev,) in db.execute("SELECT revision FROM supplier_material_writes")}, **versions}
    used = set(latest.values())
    events = {rev: (date, sequence, event) for rev, date, sequence, event in db.execute(
        "SELECT revision,business_date,sequence,event_id FROM audit_log JOIN posted_events USING(event_id)")}
    pending = {events[105][2]: 45000}
    available = {}
    named_spend = []
    data = db.execute("SELECT revision,kind,amount_paisa,request FROM supplier_material_writes WHERE supplier_id IS NOT NULL")
    for rev, kind, amount, request in sorted((row for row in data if row[0] in used), key=lambda row: events[row[0]]):
        event = events[rev][2]
        if kind == "purchase":
            pending[event] = amount
        elif kind == "payment":
            assert json.loads(request)["draft"]["change"]["transaction"]["allocation"] == {"mode": "fifo"}
            for owed in pending:
                funded = min(amount, pending[owed])
                pending[owed] -= funded
                amount -= funded
            available[event] = amount
        else:
            assert kind == "advanceApplication"
            instruction = json.loads(request)["draft"]["change"]["transaction"]
            source, target = instruction["paymentId"], instruction["purchaseId"]
            assert min(available[source], pending[target]) >= amount
            available[source] -= amount
            pending[target] -= amount
            named_spend.append((source, target, amount))
    assert named_spend == [(events[89][2], events[90][2], 15000)]
    assert sum(pending.values()) == 5000 and sum(available.values()) == 5000
    assert sum(amount for (amount,) in db.execute(
        "SELECT amount_paisa FROM supplier_material_writes WHERE kind='payment' AND revision IN (89,109)")) == 95000


def stock_evidence(db, sales_versions, supplier_versions):
    physical = defaultdict(Counter)
    material = defaultdict(int)
    for target, packed, loose, damaged, quantity in db.execute(
        "SELECT target_id,packed_pairs,unpacked_pairs,damaged_pairs,material_millionths FROM inventory_movements WHERE kind='opening'"):
        physical[target].update(packed=packed, loose=loose, damaged=damaged)
        material[target] += quantity
    for target, packed, loose, shortage, quantity in db.execute(
        "SELECT target_id,packed_pairs,unpacked_pairs,shortage_pairs,material_millionths FROM production_stock_movements"):
        physical[target].update(packed=packed, loose=loose, shortage=shortage)
        material[target] += quantity
    for target, quantity, rev in db.execute("SELECT material_id,quantity_millionths,revision FROM material_transaction_lines"):
        if rev not in supplier_versions:
            material[target] += quantity
    for target, packed, loose, damaged in db.execute("SELECT colour_id,packed_pairs,unpacked_pairs,damaged_pairs FROM customer_return_lines"):
        physical[target].update(packed=packed, loose=loose, damaged=damaged)
    movements = {(rev, target): (packed, loose, shortage) for rev, target, packed, loose, shortage in db.execute(
        "SELECT revision,colour_id,packed_pairs,unpacked_pairs,shortage_pairs FROM dispatch_stock_movements") if rev not in sales_versions}
    for rev, target, packed, loose, shortage in db.execute("""SELECT dispatch_revision,colour_id,packed_pairs,
        unpacked_pairs,shortage_pairs FROM dispatch_stock_reconciliations ORDER BY revision"""):
        movements[sales_versions.get(rev, rev), target] = packed, loose, shortage
    for (rev, target), (packed, loose, shortage) in movements.items():
        requested, = db.execute("SELECT sum(total_pairs) FROM dispatch_lines WHERE revision=? AND colour_id=?", (rev, target)).fetchone()
        assert -(packed + loose) + shortage == requested, (rev, target)
        physical[target].update(packed=packed, loose=loose, shortage=shortage)
    finished = {target: tuple(physical[target][k] for k in ("packed", "loose", "damaged", "shortage"))
                for (target,) in db.execute("SELECT id FROM article_colours")}
    assert sorted(finished.values()) == [(0, 0, 0, 3), (0, 14, 0, 0), (60, 4, 4, 0)]
    assert sorted(material[target] for (target,) in db.execute("SELECT id FROM materials")) == [-500002, 0, 4875000, 9000000]
    return finished, material


def verify(baseline, directory):
    book = READ["workbook"](directory / "exports/good-luck-footwear.xlsx")
    (transfer,) = (directory / "backups").glob("erp-v0022-r111-*.sqlite3")
    (recovery,) = (directory / "recovery").glob("backup-????????-????-????-????-????????????/database.sqlite3")
    with closing(READ["connect"](baseline)) as old, closing(READ["connect"](transfer)) as current:
        original_rows_survive(old, current)
        baseline_report = Evidence(baseline)
        with closing(baseline_report.db):
            baseline_report.events()
            before, _, _ = baseline_report.accounts()
        assert before == {"Evidence Alpha": (15000, 0), "Evidence Beta": (15000, 0), "PRIVATE-OTHER-M11E": (6000, 0)}
        sales = current_versions(current, "dispatch_edits", "superseded_revision")
        suppliers = current_versions(current, "historical_supplier_writes", "prior_revision")
        assert sales == {39: 102, 32: 107, 42: 111} and suppliers == {87: 108, 88: 109, 92: 110}
        corrected_report = Evidence(transfer, schema=22)
        with closing(corrected_report.db):
            balances, totals = customer_evidence(corrected_report, sales)
        supplier_evidence(current, suppliers)
        finished, materials = stock_evidence(current, sales, suppliers)
        assert old.execute("SELECT * FROM wage_settlement_coverage").fetchall() == current.execute(
            "SELECT * FROM wage_settlement_coverage").fetchall() == [(20, 30), (21, 31)]
        for row in READ["rows"](book, "Customer Balances"):
            assert tuple(READ["paisa"](row[key]) for key in ("Outstanding (NPR)", "Advance (NPR)")) == balances[row["Customer"]]
        metrics = dict(book["Overview"][1:])
        assert [READ["paisa"](metrics[key]) for key in ("Net sales (NPR)", "Sales-based estimated gross margin (NPR)",
                "Known realised estimated gross margin (NPR)", "Cash refunds (NPR)", "Supplier payable (NPR)",
                "Supplier advances (NPR)")] == [totals[0] - totals[1], totals[6], totals[8], totals[4], 5000, 5000]
        for row in READ["rows"](book, "Material Stock"):
            assert Decimal(row["On hand"]) * 1_000_000 == materials[row["Material ID"]]
        for row in READ["rows"](book, "Finished Stock"):
            packed, loose, damaged, shortage = finished[row["Colour ID"]]
            assert tuple(map(int, (row["Cartons"],row["Unpacked pairs"],row["Damaged pairs"],row["Sellable pairs"]))) == (
                packed // 20, loose, damaged, packed + loose - shortage)
    for image in (directory / "erp.sqlite3", transfer, recovery):
        with closing(READ["connect"](image)) as db:
            assert db.execute("PRAGMA integrity_check").fetchall() == [("ok",)]
            assert db.execute("PRAGMA foreign_key_check").fetchall() == []
            assert READ["raw_reconciliation"](db, book, expected_sources=57) == 575
    print(f"Customer due/advance before {before}; after {balances}. Source totals in paisa {totals}.")
    print("Supplier cash 95000, payable 5000, advance 5000. Named advance 15000. Full stock and wage coverage match.")
    print("Workbook, live database, transfer and restored bundle agree on the 575 raw and audit rows.")


if __name__ == "__main__":
    verify(Path(sys.argv[1]), Path(sys.argv[2]))
