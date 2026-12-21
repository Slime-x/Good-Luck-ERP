#!/usr/bin/env python3
"""Verify actual output from the isolated --m11d-ipc or --m11-workspace fixture."""

import re
import struct
import subprocess
import sys
from pathlib import Path


def command(*args):
    return subprocess.check_output(args, text=True)


def verify(root):
    pdfs = sorted(root.glob("*/report.pdf"))
    pngs = sorted(root.glob("*/page-*.png"))
    assert len(pdfs) == 2 and len(pngs) == 5, (pdfs, pngs)
    expected_refs = {f"D-83/{number:04d}" for number in range(1, 53)}
    seen_types = set()
    for pdf in pdfs:
        info = command("pdfinfo", str(pdf))
        extracted = command("pdftotext", "-layout", str(pdf), "-")
        statement = "Customer account statement" in extracted
        seen_types.add(statement)
        pages = 3 if statement else 2
        assert re.search(rf"^Pages:\s+{pages}$", info, re.M)
        assert ("841.89 x 595.28" if statement else "595.28 x 841.89") in info
        assert set(re.findall(r"D-83/\d{4}", extracted)) == expected_refs
        assert len(re.findall(r"D-83/\d{4}", extracted)) == len(expected_refs)
        assert extracted.count("Good Luck Footwear Udhyog") == pages
        assert extracted.count("Reference") == pages
        for page in range(1, pages + 1):
            assert f"Page {page} of {pages}" in extracted
        if statement:
            assert "Synthetic Statement Customer" in extracted
            assert "Closing: NPR 5204.48 due" in extracted
            for secret in ["Other Customer Sentinel", "Internal Notes Sentinel", "77.77", "Production cost"]:
                assert secret not in extracted and secret not in info
        else:
            assert "Internal Notes Sentinel" in extracted and "77.77" in extracted
    assert seen_types == {True, False}

    dimensions = []
    for png in pngs:
        data = png.read_bytes()
        assert data.startswith(b"\x89PNG\r\n\x1a\n")
        dimensions.append(struct.unpack_from(">II", data, 16))
        offset = 8
        while offset < len(data):
            size, tag = struct.unpack_from(">I4s", data, offset)
            assert tag not in [b"tEXt", b"zTXt", b"iTXt"], (png, tag)
            offset += 12 + size
    assert dimensions.count((1191, 1684)) == 2
    assert dimensions.count((1684, 1191)) == 3
    print("Two A4 PDFs and five PNG pages passed; 52 distinct references per PDF and customer-safe text verified.")


if __name__ == "__main__":
    verify(Path(sys.argv[1]))
