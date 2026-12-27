#!/usr/bin/env python3
"""Compare the saved workbook, recovery bundle and live restored M12e fixture."""

from collections import Counter
from contextlib import closing
from datetime import datetime, timezone
from decimal import Decimal
from hashlib import sha256
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile
import json
import re
import runpy
import sqlite3
import sys

NS = {"s": "http://schemas.openxmlformats.org/spreadsheetml/2006/main"}
EVIDENCE = runpy.run_path(str(Path(__file__).with_name("check-m11e-reconciliation.py")))["Evidence"]


def connect(path):
    return sqlite3.connect(path.resolve().as_uri() + "?mode=ro", uri=True)


def col_index(reference):
    offset = 0
    for char in re.match(r"[A-Z]+", reference).group():
        offset = 26 * offset + ord(char) - ord("A") + 1
    return offset - 1


def workbook(path):
    tables = {}
    with ZipFile(path) as package:
        assert package.testzip() is None
        strings = [
            "".join(t.text or "" for t in item.iterfind(".//s:t", NS))
            for item in ET.fromstring(package.read("xl/sharedStrings.xml"))
        ]
        workbook_xml = ET.fromstring(package.read("xl/workbook.xml"))
        for number, tab in enumerate(workbook_xml.findall(".//s:sheet", NS), 1):
            sheet = ET.fromstring(package.read(f"xl/worksheets/sheet{number}.xml"))
            name = tab.attrib["name"]
            assert sheet.find(".//s:f", NS) is None, name
            assert sheet.find(".//s:pane", NS).attrib["state"] == "frozen", name
            assert sheet.find("s:autoFilter", NS) is not None, name
            records = []
            for row in sheet.findall("./s:sheetData/s:row", NS):
                values = {}
                for cell in row.findall("s:c", NS):
                    if cell.find("s:v", NS) is None:
                        continue
                    assert cell.attrib["t"] == "s", (name, cell.attrib["r"])
                    values[col_index(cell.attrib["r"])] = strings[int(cell.findtext("s:v", namespaces=NS))]
                width = len(records[0]) if records else max(values) + 1
                records.append(tuple(values.get(i, "") for i in range(width)))
            tables[name] = records
    return tables


def rows(tables, name):
    header, *data = tables[name]
    return [dict(zip(header, record, strict=True)) for record in data]


def sql_text(value):
    return "" if value is None else str(value)


def raw_reconciliation(db, tables, expected_sources=43):
    table_names = [
        row[0] for row in db.execute("SELECT name FROM sqlite_schema WHERE type='table'")
    ]
    sources = []
    total = 0
    assert tables["Long Text"] == [("Sheet", "Excel row", "Column", "Part", "Text")]
    for tab, (header, *data) in tables.items():
        if tab == "Audit":
            sql = "SELECT a.*, w.posted_at_utc FROM audit_log a JOIN write_requests w USING (revision)"
        elif re.match(r"D\d{2} ", tab):
            (table,) = [name for name in table_names if name[:27] == tab[4:]]
            assert table not in {"master_photos", "write_requests", "schema_migrations"}
            sources.append(table)
            sql = f'SELECT * FROM "{table}"'
        else:
            continue
        source = db.execute(sql)
        assert header == tuple(field[0] for field in source.description), tab
        assert Counter(data) == Counter(tuple(map(sql_text, row)) for row in source), tab
        total += len(data)
    assert len(sources) == expected_sources
    assert {
        "articles", "article_colours", "customers", "customer_branches", "customer_article_prices",
        "dispatches", "dispatch_lines", "customer_receipts", "customer_allocations",
        "customer_returns", "customer_refunds", "wage_settlements", "wage_payments",
        "supplier_allocations", "production_stock_movements", "opening_accounts",
    } <= set(sources)
    return total


def paisa(text):
    return int(Decimal(text) * 100)


def readable_reconciliation(db_path, tables, schema):
    source = EVIDENCE(db_path, schema=schema)
    account_totals = source.verify()
    projected = {
        row["Customer"]: (paisa(row["Outstanding (NPR)"]), paisa(row["Advance (NPR)"]))
        for row in rows(tables, "Customer Balances")
    }
    assert projected == account_totals
    assert {
        row["Region"]: paisa(row["Outstanding (NPR)"]) for row in rows(tables, "Regional Balances")
    } == {"East": 15000, "West": 15000, "Others": 0, "NG": 6000}
    (supplier,) = rows(tables, "Supplier Balances")
    assert (paisa(supplier["Payable (NPR)"]), paisa(supplier["Advance (NPR)"])) == (5000, 0)
    (supplier_id,) = source.rows("SELECT id FROM suppliers")[0]
    assert supplier["Supplier ID"] == supplier_id
    supplier_ledger = rows(tables, "Supplier Ledger")
    assert {row["Supplier ID"] for row in supplier_ledger} == {supplier_id}
    assert any(paisa(row["Payable (NPR)"]) == 5000 for row in supplier_ledger)

    overview = dict(tables["Overview"][1:])
    expected = {
        "Net sales (NPR)": "1870.00",
        "Actual customer receipts (NPR)": "1660.00",
        "Cash refunds (NPR)": "60.00",
        "Customer outstanding (NPR)": "360.00",
        "Customer advances (NPR)": "0.00",
        "Supplier payable (NPR)": "50.00",
        "Supplier advances (NPR)": "0.00",
        "Sales-based estimated gross margin (NPR)": "302.50",
        "Known realised estimated gross margin (NPR)": "322.00",
        "Known realised estimate after packing (NPR)": "246.75",
        "Cash with unknown estimate (NPR)": "60.00",
        "Returns with unknown cost (pairs)": "1",
        "Shoe production (pairs)": "40",
        "Upper production (pairs)": "40",
        "Unpaid shoe production (pairs)": "13",
        "Unpaid upper production (pairs)": "18",
        "Shoe department cash (NPR)": "30.00",
        "Upper department cash (NPR)": "40.00",
        "Packing department cash (NPR)": "75.25",
    }
    assert {key: overview[key] for key in expected} == expected
    sales = rows(tables, "Sales History")
    assert (len(sales), sum(paisa(row["Sales (NPR)"]) for row in sales)) == (50, 219000)
    assert sum(paisa(row["Estimated cost (NPR)"]) for row in sales) == 162750
    dispatch_ids = dict(source.rows(
        "SELECT e.event_id,e.reference FROM dispatches d JOIN audit_log a USING(revision) JOIN posted_events e USING(event_id)"
    ))
    assert {row["Event ID"]: row["Reference"] for row in sales} == dispatch_ids
    assert all(row["Effective"] == "true" for row in sales)
    for department in ("Shoe", "Upper"):
        production = rows(tables, department + " Production")
        assert sum(int(row["Pairs"]) for row in production) == 40
    assert {paisa(row["Cash (NPR)"]) for row in rows(tables, "Department Payments")} == {3000, 4000, 7525}
    for article, carton, unpacked, damaged, sellable in [
        ("M11E-901", "3", "5", "4", "65"), ("M11E-902", "0", "0", "0", "-3"), ("M11E-903", "0", "15", "0", "15"),
    ]:
        row = next(row for row in rows(tables, "Finished Stock") if row["Article"] == article)
        assert tuple(row[k] for k in ("Cartons", "Unpacked pairs", "Damaged pairs", "Sellable pairs")) == (
            carton, unpacked, damaged, sellable,
        ), row
    for name, quantity, below, negative in [
        ("Evidence Tape", "4.250000", "true", "false"),
        ("Evidence Film", "-0.500001", "true", "true"),
        ("Boxed big carton", "9.000000", "false", "false"),
    ]:
        row = next(row for row in rows(tables, "Material Stock") if row["Material"] == name)
        assert (row["On hand"], row["Below minimum"], row["Negative"]) == (quantity, below, negative)
    source.db.close()
    print("Workbook report balances, sales, margin, production and stock agree with the source-row oracle.")


def verify_bundle(root):
    manifest = json.loads((root / "manifest.json").read_text())
    assert manifest["backupFormatVersion"] == 2
    assert len(manifest["files"]) == 2 and manifest["files"][0]["name"] == "database.sqlite3"
    for item in manifest["files"]:
        payload = (root / item["name"]).read_bytes()
        assert (len(payload), sha256(payload).hexdigest()) == (item["sizeBytes"], item["sha256"])
    assert json.loads((root / "settings.json").read_text())["theme"] == "light"
    return manifest


def main(directory, drive, schema=12):
    export_version, source_count, sheet_count = {12: (2, 43, 58), 22: (3, 57, 72)}[schema]
    db_path = directory / "erp.sqlite3"
    tables = workbook(directory / "exports/good-luck-footwear.xlsx")
    metadata = dict(tables["Metadata"][1:])
    assert metadata["exportFormatVersion"] == str(export_version)
    assert metadata["schemaVersion"] == str(schema)
    assert len(tables) == sheet_count
    assert metadata["restoreGeneration"] == "2"
    generated = datetime.fromisoformat(metadata["generatedAtUtc"])
    assert generated.tzinfo is not None and generated <= datetime.now(timezone.utc)
    (transfer,) = directory.joinpath("backups").glob(f"erp-v{schema:04d}-*.sqlite3")
    (local,) = [
        path for path in directory.joinpath("recovery").glob("backup-*") if re.fullmatch("backup-[0-9a-f-]{36}", path.name)
    ]
    local_manifest = verify_bundle(local)
    external = drive / local.name
    assert verify_bundle(external) == local_manifest
    assert (local / "database.sqlite3").read_bytes() == (external / "database.sqlite3").read_bytes()
    recovered = [transfer, local / "database.sqlite3", external / "database.sqlite3"]
    with closing(connect(db_path)) as db:
        assert db.execute("PRAGMA journal_mode").fetchone() == ("wal",)
        (revision,) = db.execute("SELECT revision FROM data_state").fetchone()
        assert metadata["dataRevision"] == str(revision) == local_manifest["metadata"]["dataRevision"]
        assert metadata["databaseId"] == local_manifest["metadata"]["origin"]["databaseId"]
        raw_row_count = raw_reconciliation(db, tables, expected_sources=source_count)
        assert raw_row_count > 400
        (digest, photo) = db.execute("SELECT digest,png FROM master_photos").fetchone()
        assert sha256(photo).digest() == digest and photo.startswith(b"\x89PNG\r\n\x1a\n")
        for baseline in recovered:
            with closing(connect(baseline)) as old:
                assert old.execute("PRAGMA journal_mode").fetchone() == ("delete",)
                assert old.execute("PRAGMA integrity_check").fetchone() == ("ok",)
                assert not old.execute("PRAGMA foreign_key_check").fetchall()
                assert old.execute("SELECT revision FROM data_state").fetchone() == (revision,)
                assert old.execute("SELECT digest,png FROM master_photos").fetchone() == (digest, photo)
                assert raw_reconciliation(old, tables, expected_sources=source_count) == raw_row_count, baseline
        print(f"3 standalone images and restored WAL match all {raw_row_count} raw and audit rows at revision {revision}.")
        print("Recovery manifests, embedded photo SHA-256 and saved theme checked.")
    (raw_articles,) = [name for name in tables if name.endswith(" articles")]
    literal = {
        row["article_number"]: row["production_cost_paisa"] for row in rows(tables, raw_articles)
        if row["article_number"].endswith("M12E literal")
    }
    assert literal == {char + "M12E literal": "9007199254740993" for char in "=+-@"}
    (raw_customers,) = [name for name in tables if name.endswith(" customers")]
    assert "000000971" in {row["pan"] for row in rows(tables, raw_customers)}
    for table_prefix, field, expected in [
        ("customer_receipt_metadata_c", "notes", "@M12E corrected note"),
        ("customer_phones", "phone", "0000012345"),
        ("customer_article_prices", "selling_price_paisa", "9500"),
    ]:
        (tab,) = [name for name in tables if name[4:].startswith(table_prefix)]
        assert expected in {row[field] for row in rows(tables, tab)}
    readable_reconciliation(db_path, tables, schema)
    print(f"{len(tables)} literal, filterable, frozen-header sheets checked, including {source_count} named source tables and Audit.")


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3]) if len(sys.argv) > 3 else 12)
