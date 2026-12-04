#!/usr/bin/env python3
"""Check local Markdown links in the ERP handbook."""
import re
from collections import Counter
from pathlib import Path
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
HANDBOOK = sorted((ROOT / "docs").glob("*.md")) + sorted(ROOT.glob("*.md"))
LINK = re.compile(r"\]\(([^()\s]+)\)")
HEADING = re.compile(r"^#{1,6}\s+([^\n]+)", re.MULTILINE)


def anchors(path):
    counts = Counter()
    found = set()
    for heading in HEADING.findall(path.read_text(encoding="utf-8")):
        slug = re.sub(r"\s", "-", re.sub(r"[^\w\s-]", "", heading.lower()))
        occurrence = counts[slug]
        found.add(f"{slug}-{occurrence}" if occurrence else slug)
        counts[slug] += 1
    return found


def check_links():
    checked = 0
    failures = []
    for document in HANDBOOK:
        for destination in LINK.findall(document.read_text(encoding="utf-8")):
            link = urlsplit(destination)
            if link.scheme or link.netloc:
                continue
            target = document.parent / unquote(link.path) if link.path else document
            if not target.exists() or (
                link.fragment
                and target.suffix == ".md"
                and unquote(link.fragment) not in anchors(target)
            ):
                failures.append(f"{document.relative_to(ROOT)}: {destination}")
            checked += 1
    if failures:
        raise SystemExit("\n".join(failures))
    print(f"{checked} local links and anchors verified across {len(HANDBOOK)} documents.")


if __name__ == "__main__":
    check_links()
