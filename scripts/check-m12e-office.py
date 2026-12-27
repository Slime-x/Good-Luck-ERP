#!/usr/bin/env python3
"""Open, edit and reopen a copy in an isolated LibreOffice Calc process."""

from contextlib import closing
from hashlib import sha256
from pathlib import Path
import sqlite3
import subprocess
import sys
import time
import uuid

import uno
from com.sun.star.beans import PropertyValue
from com.sun.star.connection import NoConnectException

database_dir, work = (Path(arg).resolve() for arg in sys.argv[1:3])
schema = int(sys.argv[3]) if len(sys.argv) > 3 else 12
sheet_count = {12: 58, 22: 72}[schema]
work.mkdir()
source = database_dir / "exports/good-luck-footwear.xlsx"
output = work / "edited-copy.xlsx"
pipe = "glf_m12e_" + uuid.uuid4().hex


def properties(**items):
    return tuple(PropertyValue(key, 0, value, 0) for key, value in items.items())


def sqlite_state():
    uri = (database_dir / "erp.sqlite3").as_uri() + "?mode=ro"
    with closing(sqlite3.connect(uri, uri=True)) as db:
        return sha256("\n".join(db.iterdump()).encode()).hexdigest()


original = source.read_bytes()
before = sqlite_state()
process = subprocess.Popen([
    "libreoffice", f"-env:UserInstallation={(work / 'profile').as_uri()}",
    "--headless", f"--accept=pipe,name={pipe};urp;StarOffice.ServiceManager",
], stdout=subprocess.DEVNULL)
try:
    local = uno.getComponentContext()
    resolver = local.ServiceManager.createInstanceWithContext("com.sun.star.bridge.UnoUrlResolver", local)
    deadline = time.monotonic() + 20
    while True:
        try:
            remote = resolver.resolve(f"uno:pipe,name={pipe};urp;StarOffice.ComponentContext")
            break
        except NoConnectException:
            if process.poll() is not None or time.monotonic() >= deadline:
                raise
            time.sleep(.1)
    desktop = remote.ServiceManager.createInstanceWithContext("com.sun.star.frame.Desktop", remote)

    def open_file(path):
        return desktop.loadComponentFromURL(
            path.as_uri(), "_blank", 0, properties(Hidden=True, UpdateDocMode=0),
        )

    doc = open_file(source)
    assert doc.getSheets().getCount() == sheet_count
    art = next(name for name in doc.Sheets.ElementNames if name.endswith(" articles"))
    article_column = doc.Sheets.getByName(art).getCellRangeByName("C2:C12")
    assert "=M12E literal" in {row[0] for row in article_column.getDataArray()}
    pane = doc.Sheets.getByName("Customer Balances")
    cell = next(
        pane.getCellByPosition(4, index) for index in range(1, 4)
        if pane.getCellByPosition(1, index).String == "Evidence Alpha"
    )
    assert cell.String == "150.00"
    row = cell.getCellAddress().Row
    cell.setString("987654.32")
    doc.storeAsURL(output.as_uri(), properties(FilterName="Calc MS Excel 2007 XML"))
    doc.close(True)

    copy = open_file(output)
    assert copy.Sheets.getByName("Customer Balances").getCellByPosition(4, row).String == "987654.32"
    copy.close(True)
    assert source.read_bytes() == original
    assert sqlite_state() == before
    assert output.read_bytes() != original
    print(f"LibreOffice opened {sheet_count} sheets and saved/reopened an edited XLSX. Original workbook and logical SQLite contents stayed identical.")
finally:
    process.terminate()
    try:
        process.wait(timeout=5)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait()
