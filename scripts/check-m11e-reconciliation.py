#!/usr/bin/env python3
"""Independent source-row reconciliation of the isolated M11e fixture."""

from collections import defaultdict
from decimal import Decimal
from fractions import Fraction
from pathlib import Path
import re
import sqlite3
import struct
import subprocess
import sys

JUL = "2026-07-"
AUG = "2026-08-20"


def near(value):
    sign = -1 if value < 0 else 1
    quotient, remainder = divmod(abs(value.numerator), value.denominator)
    return sign * (quotient + (remainder * 2 >= value.denominator))


class Evidence:
    def __init__(self, path, schema=12):
        self.db = sqlite3.connect(path.resolve().as_uri() + "?mode=ro", uri=True)
        self.db.execute("PRAGMA query_only=ON")
        assert self.rows("PRAGMA integrity_check") == [("ok",)]
        assert self.rows("PRAGMA foreign_key_check") == []
        assert self.rows("PRAGMA user_version") == [(schema,)]
        self.customers = dict(self.rows("SELECT id, name FROM customers"))
        self.dates = dict(self.rows("SELECT revision, business_date FROM audit_log WHERE business_date IS NOT NULL"))
        self.sequence = dict(self.rows("SELECT a.revision, e.sequence FROM audit_log a JOIN posted_events e USING(event_id)"))
        self.rows_by_day = defaultdict(list)
        self.targets = {}
        self.cash = {}
        self.waivers = {}
        self.adjustments = {}
        self.allocations = {}
        self.returns = {}
        self.refunds = {}
        self.free_losses = {}
        self.sales = {}

    def rows(self, sql, *values):
        return self.db.execute(sql, values).fetchall()

    def events(self):
        for revision, party, due, cost in self.rows(
            "SELECT revision, party_id, amount_paisa, historical_cost_paisa "
            "FROM opening_accounts WHERE party_kind='customer'"
        ):
            self.targets[revision, party] = [due, cost, 0, 0]
        for revision, party, value, cost in self.rows(
            "SELECT d.revision, d.customer_id, SUM(l.total_pairs*l.selling_price_paisa), "
            "SUM(l.total_pairs*l.estimated_cost_paisa) "
            "FROM dispatches d JOIN dispatch_lines l USING(revision) GROUP BY d.revision"
        ):
            self.sales[revision, party] = (value, cost)
            if value:
                self.targets[revision, party] = [value, cost, 0, 0]
            else:
                self.free_losses[revision, party] = -cost
        self.cash = {(rev, party): cash for rev, party, cash in self.rows(
            "SELECT revision, customer_id, cash_paisa FROM customer_receipts"
        )}
        self.refunds = {(rev, party): cash for rev, party, cash in self.rows(
            "SELECT f.revision, r.customer_id, f.cash_paisa FROM customer_refunds f "
            "JOIN customer_returns r ON r.revision=f.return_revision"
        )}
        for rev, party, target, cash, waiver in self.rows(
            "SELECT revision, customer_id, coalesce(opening_revision,dispatch_revision), "
            "cash_paisa,waiver_paisa FROM customer_allocations UNION ALL "
            "SELECT revision,customer_id,coalesce(opening_revision,dispatch_revision), "
            "cash_paisa,0 FROM customer_return_cash_effects"
        ):
            self.allocations.setdefault((rev, party), []).append((target, cash, waiver))
        for rev, party, target, credit, recovered in self.rows(
            "SELECT revision, customer_id, coalesce(opening_revision,dispatch_revision), "
            "credit_paisa,cost_reversal_paisa FROM customer_return_obligation_effects"
        ):
            self.adjustments.setdefault((rev, party), []).append((target, credit, recovered))
        self.returns = {
            (rev, party): (credit, cost, unknown)
            for rev, party, credit, cost, unknown in self.rows(
                "SELECT r.revision,r.customer_id,sum(l.credit_paisa), "
                "sum(coalesce(l.cost_per_pair_paisa,0)*(l.packed_pairs+l.unpacked_pairs)), "
                "sum(CASE WHEN l.cost_per_pair_paisa IS NULL THEN l.packed_pairs+l.unpacked_pairs+l.damaged_pairs ELSE 0 END) "
                "FROM customer_returns r JOIN customer_return_lines l USING(revision) GROUP BY r.revision"
            )
        }

    def accounts(self):
        """Replay source face, credits and allocations without reading stored margin deltas."""
        revision_parties = set().union(self.targets, self.cash, self.refunds, self.allocations, self.adjustments, self.sales, self.returns)
        state = defaultdict(lambda: [0, 0])
        obligations = {}
        history = {}
        transitions = {}
        for rev, party in sorted(revision_parties, key=lambda key: (self.dates[key[0]], self.sequence[key[0]], key[1])):
            key = (rev, party)
            prior = tuple(state[party])
            cash = self.cash.get(key, 0)
            refund = self.refunds.get(key, 0)
            revenue, dispatch_cost = self.sales.get(key, (0, 0))
            credit, recovered, unknown_return = self.returns.get(key, (0, 0, 0))
            state[party][1] += cash - refund
            if key in self.targets:
                obligations[key] = self.targets[key].copy()
                state[party][0] += obligations[key][0]
            affected = {line[0] for line in self.allocations.get(key, []) + self.adjustments.get(key, [])}

            def earned(target):
                face, cost, settled_cash, waiver = obligations[target, party]
                if cost is None:
                    return 0, settled_cash, waiver
                if face == 0:
                    return -cost, 0, 0
                return near(Fraction(settled_cash) - Fraction(cost * (settled_cash + waiver), face)), 0, 0

            prev = [earned(target) for target in affected]
            for target, amount, reversal in self.adjustments.get(key, []):
                obligation = obligations[target, party]
                obligation[0] -= amount
                if obligation[1] is not None:
                    obligation[1] -= reversal
                state[party][0] -= amount
            waiver_total = 0
            for target, allocated, waiver in self.allocations.get(key, []):
                obligation = obligations[target, party]
                obligation[2] += allocated
                obligation[3] += waiver
                waiver_total += waiver
                state[party][0] -= allocated + waiver
                state[party][1] -= allocated
            new = [earned(target) for target in affected]
            known, unknown, _ = [sum(n[i] - p[i] for n, p in zip(new, prev)) for i in range(3)]
            known += self.free_losses.get(key, 0)
            if prior[0] > 0 and state[party][0] == 0:
                transitions[party] = (self.dates[rev], prior)
            group = self.rows_by_day[self.dates[rev]]
            group.append((revenue, credit, recovered, cash, refund, waiver_total, revenue-dispatch_cost-credit+recovered, unknown_return, known, unknown))
            history[self.dates[rev]] = {self.customers[id]: tuple(value) for id, value in state.items()}
        return ({self.customers[id]: tuple(value) for id, value in state.items()}, history, {self.customers[id]: value for id, value in transitions.items()})

    def verify(self):
        assert self.rows("SELECT count(DISTINCT b.location_id) FROM customer_branches b JOIN customers c ON c.id=b.customer_id WHERE c.name='Evidence Alpha'") == [(2,)]
        self.events()
        closing, history, transitions = self.accounts()
        assert closing == {"Evidence Alpha": (15000, 0), "Evidence Beta": (15000, 0), "PRIVATE-OTHER-M11E": (6000, 0)}, closing
        assert transitions == {"Evidence Alpha": (JUL+"22", (50000, 0))}, transitions
        def totals(dates):
            rows = (row for date in dates for row in self.rows_by_day[date])
            return tuple(map(sum, zip(*rows)))

        assert totals(self.rows_by_day) == (219000, 32000, 6000, 166000, 6000, 5000, 30250, 1, 32200, 6000)
        assert totals(d for d in self.rows_by_day if JUL+"21" <= d <= JUL+"24") == (110000, 30000, 6000, 65000, 6000, 0, -10000, 0, -2800, 0)
        assert sum(row[0] for row in history[JUL+"20"].values()) == 8000
        assert sum(row[0] for row in history[JUL+"24"].values()) == 29000
        regions = defaultdict(int)
        for name, region in self.rows("SELECT c.name,l.region FROM customers c JOIN locations l ON l.id=c.collection_location_id"):
            regions[region] += closing[name][0]
        assert dict(regions) == {"east":15000,"west":15000,"notGiven":6000}
        packing = self.rows(
            "SELECT a.business_date,p.amount_paisa,p.covered_from,p.covered_through "
            "FROM wage_payments p JOIN audit_log a USING(revision) WHERE p.department='packing'"
        )
        assert packing == [(AUG, 7525, JUL+"18", JUL+"31")]
        fiscal = totals(d for d in self.rows_by_day if JUL+"21" <= d <= AUG)
        fiscal_packing = sum(amount for day, amount, *_ in packing if JUL+"21" <= day <= AUG)
        assert (fiscal[6], fiscal[8] - fiscal_packing) == (-9750, -10325)
        assert self.rows("SELECT department,sum(amount_paisa) FROM wage_payments GROUP BY department ORDER BY department") == [("packing",7525),("shoe",3000),("upper",4000)]
        assert self.rows("SELECT p.department,sum(p.total_pairs),sum(CASE WHEN c.production_revision IS NOT NULL THEN p.total_pairs ELSE 0 END) FROM production_writes p LEFT JOIN wage_settlement_coverage c ON c.production_revision=p.revision GROUP BY p.department ORDER BY p.department") == [("shoe",40,27),("upper",40,22)]
        self.verify_supplier_and_stock()
        print("Financial read-only oracle [gross, credits, costs recovered, cash, refunds, waiver, sales estimate, unknown pairs, realised, unknown cash]:", totals(self.rows_by_day))
        print("Regions in paisa:", dict(sorted(regions.items())), "packing-adjusted known paisa: 24675")
        print("Brought forward/closing due Jul 21–24: 8000/29000 paisa; latest clearance Jul 22; schema",
              self.rows("PRAGMA user_version")[0][0], "revision", self.rows("SELECT revision FROM data_state")[0][0])

        return closing

    def verify_supplier_and_stock(self):
        opening, = self.rows("SELECT amount_paisa FROM opening_accounts WHERE party_kind='supplier'")[0]
        face, cash = 0, 0
        running = []
        for revision, kind, amount in self.rows("SELECT w.revision,w.kind,w.amount_paisa FROM supplier_material_writes w JOIN audit_log a USING(revision) WHERE supplier_id IS NOT NULL ORDER BY a.business_date,w.revision"):
            face += amount if kind == "purchase" else 0
            cash += amount if kind == "payment" else 0
            allocated, = self.rows("SELECT coalesce(sum(amount_paisa),0) FROM supplier_allocations WHERE revision<=?", revision)[0]
            running.append((opening+face-allocated, cash-allocated, cash))
        assert running == [(80000,0,0),(55000,0,25000),(0,15000,95000),(20000,15000,95000),(5000,0,95000)]
        ids = dict(self.rows("SELECT a.article_number,c.id FROM article_colours c JOIN articles a ON a.id=c.article_id"))
        for article, expected in {"M11E-901":(60,5,4,0),"M11E-902":(0,0,0,3),"M11E-903":(0,15,0,0)}.items():
            id = ids[article]
            opening = self.rows("SELECT packed_pairs,unpacked_pairs,damaged_pairs FROM inventory_movements WHERE target_id=?", id)
            prod = self.rows("SELECT packed_pairs,unpacked_pairs,0,shortage_pairs FROM production_stock_movements WHERE target_id=?", id)
            sent = self.rows("SELECT packed_pairs,unpacked_pairs,0,shortage_pairs FROM dispatch_stock_movements WHERE colour_id=?", id)
            intake = self.rows("SELECT packed_pairs,unpacked_pairs,damaged_pairs,0 FROM customer_return_lines WHERE colour_id=?", id)
            parts = [(0,0,0,0)] + [(*values,0) for values in opening] + prod + sent + intake
            assert tuple(map(sum,zip(*parts))) == expected, (article, parts)
        for name, expected, below_minimum, negative in [
            ("Evidence Tape", 4250000, True, False),
            ("Evidence Film", -500001, True, True),
            ("Boxed big carton", 9000000, False, False),
        ]:
            material, minimum = self.rows(
                "SELECT id, minimum_stock_millionths FROM materials WHERE name=?", name
            )[0]
            quantity, = self.rows(
                "SELECT sum(quantity) FROM ("
                "SELECT material_millionths quantity FROM inventory_movements WHERE target_id=? "
                "UNION ALL SELECT quantity_millionths FROM material_transaction_lines WHERE material_id=? "
                "UNION ALL SELECT material_millionths FROM production_stock_movements WHERE target_id=?"
                ")", material, material, material
            )[0]
            assert quantity == expected
            assert (quantity < minimum, quantity < 0) == (below_minimum, negative)
        print("Supplier state and material millionths reconcile; packed/unpacked/damaged/shortage buckets checked.")


def artifacts(folder):
    paths = list(folder.glob("*/report.pdf"))
    images = list(folder.glob("*/page-*.png"))
    assert len(paths) == 2
    expected_groups = []
    for pdf in paths:
        text = subprocess.check_output(["pdftotext","-layout",str(pdf),"-"],text=True)
        info = subprocess.check_output(["pdfinfo",str(pdf)],text=True)
        statement = "Customer account statement" in text
        pages = [page for page in text.split("\f") if page.strip()]
        assert len(pages) > 1
        dimensions = (1684, 1191) if statement else (1191, 1684)
        expected_groups.append((len(pages), dimensions))
        assert ("841.89 x 595.28" if statement else "595.28 x 841.89") in info
        refs = re.findall(r"(?:D|P|RET|REF|OPEN)-\d{2}/\d{4}", text)
        if statement:
            assert len(refs) == len(set(refs)) == 50, refs
            assert "NPR 500.00 due" in text and "NPR 150.00 due" in text
            assert "2083-04-06" in text
            assert re.search(r"D-83/0005\s+Dispatch\s+400.00\s+0.00\s+0.00\s+0.00\s+0.00\s+140.00\s+260.00\s+0.00", text)
            assert re.search(r"REF-83/0001\s+Cash refund\s+0.00\s+0.00\s+0.00\s+60.00", text)
            metadata = info + subprocess.check_output(["pdfinfo", "-meta", str(pdf)], text=True)
            for forbidden in ("INTERNAL-NOTE-M11E", "PRIVATE-OTHER-M11E", "Known realised", "Est. cost", "000000971"):
                assert forbidden not in text and forbidden not in metadata
        else:
            assert "INTERNAL-NOTE-M11E" in text and "Est. cost" in text
            assert sorted(refs) == [f"D-83/{index:04}" for index in range(1, 51)]
            figures = [line.split()[-3:] for line in text.splitlines() if re.search(r"D-83/\d{4}", line)]
            assert tuple(sum(map(Decimal, column)) for column in zip(*figures)) == (
                Decimal("2190.00"), Decimal("1627.50"), Decimal("562.50")
            )
        for index,page in enumerate(pages,1):
            assert "Good Luck Footwear Udhyog" in page and "Reference" in page
            assert f"Page {index} of {len(pages)}" in page
    actual_groups = []
    for directory in {image.parent for image in images}:
        pages = sorted(directory.glob("page-*.png"))
        assert [page.name for page in pages] == [
            f"page-{number:03}.png" for number in range(1, len(pages)+1)
        ]
        dimensions = set()
        for image in pages:
            data = image.read_bytes()
            assert data[:8] == b"\x89PNG\r\n\x1a\n"
            dimensions.add(struct.unpack_from(">II", data, 16))
            offset = 8
            while offset < len(data):
                size, tag = struct.unpack_from(">I4s", data, offset)
                assert tag not in (b"tEXt", b"zTXt", b"iTXt")
                offset += 12 + size
        size, = dimensions
        actual_groups.append((len(pages), size))
    assert sorted(actual_groups) == sorted(expected_groups)
    print("Document oracle checked", len(images), "PDF pages and matching separate PNG pages.")


if __name__ == "__main__":
    Evidence(Path(sys.argv[1]), schema=int(sys.argv[3]) if len(sys.argv) > 3 else 12).verify()
    artifacts(Path(sys.argv[2]))
