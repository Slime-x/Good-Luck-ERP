"""Independently inspect the isolated M12 workbook fixture used by the native runner."""

from decimal import Decimal
from pathlib import Path
import sqlite3
import sys
from xml.etree import ElementTree as ET
from zipfile import ZipFile

workbook, database = map(Path, sys.argv[1:3])
with sqlite3.connect(database.resolve().as_uri() + '?mode=ro', uri=True) as db:
    (schema,) = db.execute('PRAGMA user_version').fetchone()
    (revision,) = db.execute('SELECT revision FROM data_state').fetchone()
    customer, due = db.execute('SELECT party_id, amount_paisa FROM opening_accounts').fetchone()
    (pan,) = db.execute('SELECT pan FROM customers WHERE id = ?', (customer,)).fetchone()

ns = {'m': 'http://schemas.openxmlformats.org/spreadsheetml/2006/main'}
with ZipFile(workbook) as xlsx:
    assert xlsx.testzip() is None
    strings = [
        ''.join(item.itertext())
        for item in ET.fromstring(xlsx.read('xl/sharedStrings.xml'))
    ]
    worksheets = {}
    for number, sheet in enumerate(
        ET.fromstring(xlsx.read('xl/workbook.xml')).findall('.//m:sheet', ns), 1
    ):
        xml = ET.fromstring(xlsx.read(f'xl/worksheets/sheet{number}.xml'))
        assert xml.find('.//m:f', ns) is None, sheet.attrib['name']
        worksheets[sheet.attrib['name']] = {
            cell.attrib['r']: strings[int(cell.findtext('m:v', namespaces=ns))]
            for cell in xml.findall('.//m:c', ns)
            if cell.attrib.get('t') == 's'
        }

format_version, sheet_count = {12: ('2', 58), 22: ('3', 72)}[schema]
assert worksheets['Metadata']['B2'] == format_version
assert worksheets['Metadata']['B3'] == str(schema)
assert worksheets['Metadata']['B4'] == str(revision)
assert len(worksheets) == sheet_count
if len(sys.argv) == 4:
    metadata = worksheets['Metadata']
    generation = next(metadata['B' + cell[1:]] for cell, label in metadata.items()
                      if cell.startswith('A') and label == 'restoreGeneration')
    assert generation == sys.argv[3]
raw_customers = next(rows for name, rows in worksheets.items() if name.endswith(' customers'))
assert customer in raw_customers.values()
assert pan in raw_customers.values() and pan.startswith('0')
balance = worksheets['Customer Balances']
assert balance['A2'] == customer and balance['B2'] == '=Synthetic recovery customer'
assert Decimal(balance['E2']) * 100 == due
assert {'Customer Ledger', 'Supplier Ledger', 'Sales History', 'Department Payments',
        'Shoe Production', 'Upper Production', 'Audit', 'Long Text'} <= worksheets.keys()
print(f'{len(worksheets)} worksheets checked at revision {revision}, with the exact PAN, literal name and reconciled due.')
