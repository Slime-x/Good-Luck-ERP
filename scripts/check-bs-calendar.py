#!/usr/bin/env python3
"""Check anchored calendar data and optionally compare the pinned upstream sources."""

import argparse
import csv
import hashlib
import re
from datetime import date, timedelta
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TABLE = ROOT / "src-tauri/src/calendar/data.rs"
FROZEN_FIRST = 2063
FROZEN_LAST = 2083
FROZEN_DIGEST = "76ef3b59752f7b83a75e6b938aa10645680c733956bd398636ca718ecc4fa932"


def check(condition, message):
    if not condition:
        raise SystemExit(message)


def read_shipped_table():
    pattern = re.compile(
        r"Year::new\(\s*(\d+),\s*\((\d+),\s*(\d+),\s*(\d+)\),\s*\[([0-9,\s]+)\],?\s*\)"
    )
    data = TABLE.read_text()
    rows = [
        (int(bs), date(int(year), int(month), int(day)), tuple(map(int, days.split(","))))
        for bs, year, month, day, days in pattern.findall(data)
    ]
    check(len(rows) == data.count("Year::new("), "A shipped year could not be read.")
    check(rows, "No calendar rows found.")
    return rows


def check_extension(rows):
    for bs, first_day, lengths in rows:
        check(len(lengths) == 12 and all(29 <= n <= 32 for n in lengths),
              f"Invalid month lengths in {bs} BS.")
        check(sum(lengths) in (365, 366), f"Invalid civil year length in {bs} BS.")
    for (bs, first, lengths), (next_bs, next_first, _) in zip(rows, rows[1:]):
        check(next_bs == bs + 1 and next_first == first + timedelta(days=sum(lengths)),
              f"Gap or overlap between {bs} and {next_bs} BS.")

    frozen = [row for row in rows if FROZEN_FIRST <= row[0] <= FROZEN_LAST]
    canonical = "\n".join(
        ",".join(map(str, (bs, first, *lengths))) for bs, first, lengths in frozen
    )
    check(hashlib.sha256(canonical.encode("ascii")).hexdigest() == FROZEN_DIGEST,
          "A previously shipped calendar row changed. Review the affected mappings before release.")
    print(f"{len(rows)} consecutive BS years checked. All {len(frozen)} reviewed rows are unchanged.")
    return frozen


def check_sambat(path, frozen):
    with path.open(newline="") as source:
        upstream = {int(row["bs_year"]): row for row in csv.DictReader(source)}
    for bs, first, lengths in frozen:
        row = upstream[bs]
        check(
            (first, lengths) == (
                date.fromisoformat(row["baisakh1_ad"]),
                tuple(int(row[f"m{month:02}"]) for month in range(1, 13)),
            ) and row["evidence"] in {"consensus", "verified"},
            f"Pinned sambat source differs in {bs} BS.",
        )
    print(f"Pinned sambat source matches {len(frozen)} anchors and {len(frozen)*12} month lengths.")


def check_go_bs(path, frozen):
    upstream = {
        int(year): tuple(map(int, days.split(",")))
        for days, year in re.findall(r"{([0-9, ]+)}, // (\d+)", path.read_text())
    }
    for bs, _, lengths in frozen:
        check(upstream.get(bs) == lengths, f"go-bs v0.7.0 differs in {bs} BS.")
    print(f"go-bs v0.7.0 agrees on all {len(frozen)*12} historical month lengths.")
    print("Future candidate year lengths:", ", ".join(
        f"{year} BS has {sum(upstream[year])} days" for year in (2087, 2096)
    ))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sambat", type=Path, help="Pinned sambat data/calendar.csv")
    parser.add_argument("--go-bs", type=Path, help="go-bs v0.7.0 data.go")
    args = parser.parse_args()
    frozen = check_extension(read_shipped_table())
    if args.sambat:
        check_sambat(args.sambat, frozen)
    if args.go_bs:
        check_go_bs(args.go_bs, frozen)


if __name__ == "__main__":
    main()
