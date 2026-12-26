# SPDX-License-Identifier: GPL-3.0-or-later
"""Generate a ZIP/PDF corpus with independent Python libraries and check the CLI."""
import hashlib
import io
import json
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

from pypdf import PdfWriter


def archive(name, data, method=zipfile.ZIP_DEFLATED):
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", method) as z:
        z.writestr(name, data)
        z.writestr("notes/readme.txt", b"test")
    return out.getvalue()


def run(root):
    writer = PdfWriter()
    writer.add_blank_page(width=72, height=72)
    pdf = io.BytesIO()
    writer.write(pdf)
    pdf = pdf.getvalue()
    stored = archive("a.bin", b"SAMPLE", zipfile.ZIP_STORED)
    deflated = archive("folder/doc.txt", bytes(range(256)) * 10)
    good = [pdf, stored, deflated]
    bad = [
        archive("../escaped", b"bad"),
        archive("C:/escaped", b"bad"),
        archive("NUL.txt", b"bad"),
        archive("notes/README.TXT", b"bad"),
        archive("bomb.txt", b"a" * 2_000_000),
        stored.replace(b"SAMPLE", b"BROKEN"),
        stored[:-5],
        deflated.replace(b"PK\x01\x02", b"PK\x01\x01"),
    ]
    buf = bytearray((1 << 20) - 2)
    expected = {}
    for obj in good:
        expected[len(buf)] = hashlib.sha256(obj).hexdigest()
        buf.extend(obj)
        buf.extend(bytes(32))
    damaged = len(buf)
    buf.extend(pdf.replace(b"startxref", b"startxBAD"))
    for obj in bad:
        buf.extend(obj)
    path = root / "corpus.img"
    path.write_bytes(buf)
    result = subprocess.check_output([sys.argv[1], "scan-image", str(path), "--json"])
    files = json.loads(result)["candidates"]
    assert len(files) == 4, files
    assert [f["ext"] for f in files] == ["pdf", "zip", "zip", "pdf"], files
    for f in files:
        start = f["offset"]
        if start == damaged:
            assert f["status"] == "Partial"
        else:
            assert f["status"] == "Validated"
            assert hashlib.sha256(buf[start:start+f["bytes"]]).hexdigest() == expected.pop(start)
    assert not expected
    assert path.read_bytes() == buf
    assert list(root.iterdir()) == [path]
    print("3/3 SHA-256 matches, partial PDF identified, 8/8 bad ZIPs rejected")


with tempfile.TemporaryDirectory() as directory:
    run(Path(directory))
