"""Create deliberately damaged and literal-text copies of the synthetic native fixture."""
import argparse
import re
import shutil
import sqlite3
from pathlib import Path
from xml.sax.saxutils import escape
from zipfile import ZipFile, ZIP_DEFLATED


CANARY = '<img src="m13e-markup-canary"><script>/* viewer canary */</script>'


def rewrite(source, destination, change):
    with ZipFile(source) as original, ZipFile(destination, "w", ZIP_DEFLATED) as copy:
        for name in original.namelist():
            value = change(name, original.read(name))
            if value is not None:
                copy.writestr(name, value)


def main(fixture, output):
    output.mkdir(parents=True, exist_ok=True)
    workbook = fixture / "exports/good-luck-footwear.xlsx"
    (snapshot,) = (fixture / "backups").glob("erp-v0012-r101-*.sqlite3")
    with sqlite3.connect(snapshot.resolve().as_uri() + "?mode=ro", uri=True) as db:
        assert db.execute("SELECT revision FROM data_state").fetchone() == (101,)
        assert db.execute("SELECT count(*) FROM articles WHERE article_number='=M12E literal'").fetchone() == (1,)
        assert db.execute("SELECT count(*) FROM customers WHERE name='Evidence Alpha'").fetchone() == (1,)

    def strings(original, replacement):
        return lambda name, data: data.replace(original, replacement, 1) if name == "xl/sharedStrings.xml" else data

    rewrite(workbook, output / "literal-markup.xlsx",
            strings(b"<t>=M12E literal</t>", f"<t>{escape(CANARY)}</t>".encode()))
    rewrite(workbook, output / "old-workbook.xlsx", strings(b"<t>2</t>", b"<t>99</t>"))
    rewrite(workbook, output / "missing-sheet.xlsx",
            lambda name, data: None if name == "xl/worksheets/sheet8.xml" else data)
    rewrite(workbook, output / "missing-id.xlsx",
            lambda name, data: re.sub(rb'<c r="A2"[^>]*>.*?</c>', b'', data, count=1)
            if name == "xl/worksheets/sheet9.xml" else data)
    rewrite(workbook, output / "formula-cell.xlsx",
            lambda name, data: data.replace(b"<v>", b"<f>1+1</f><v>", 1)
            if name == "xl/worksheets/sheet2.xml" else data)
    rewrite(workbook, output / "malformed-id.xlsx",
            strings(b"<t>000000971</t>", b"<t>not-a-PAN</t>"))
    rewrite(workbook, output / "document-type.xlsx",
            lambda name, data: data.replace(b"<sst ", b"<!DOCTYPE sst><sst ", 1)
            if name == "xl/sharedStrings.xml" else data)
    raw = snapshot.read_bytes()
    (output / "truncated.sqlite3").write_bytes(raw[:-1])
    (output / "truncated.xlsx").write_bytes(workbook.read_bytes()[:100])
    unsupported = bytearray(raw)
    unsupported[60:64] = (99).to_bytes(4, "big")
    (output / "unsupported.sqlite3").write_bytes(unsupported)
    altered = output / "literal-markup.sqlite3"
    shutil.copyfile(snapshot, altered)
    with sqlite3.connect(altered) as db:
        changed = db.execute(
            "UPDATE articles SET article_number=?,number_key=? WHERE article_number='=M12E literal'",
            (CANARY, CANARY.lower()),
        ).rowcount
        assert changed == 1
    with (output / "oversized.xlsx").open("wb") as file:
        file.truncate(49 * 1024 * 1024)
    with ZipFile(output / "expands-over-limit.xlsx", "w", ZIP_DEFLATED) as archive:
        with archive.open("xl/sharedStrings.xml", "w") as entry:
            chunk = bytes(1024 * 1024)
            for _ in range(97):
                entry.write(chunk)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixture", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    main(args.fixture, args.output)
