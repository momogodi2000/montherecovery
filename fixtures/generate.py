# SPDX-License-Identifier: GPL-3.0-or-later
"""Generate a disposable partitioned image with a known PNG. Never overwrite a file."""
from pathlib import Path
from hashlib import sha256
import json
import struct
import sys
import zlib

def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

def build():
    image = bytearray(4096 * 512)
    image[510:512] = bytes.fromhex("55aa")
    image[450] = 0x83
    struct.pack_into("<II", image, 454, 2048, 2048)
    png = (bytes.fromhex("89504e470d0a1a0a")
           + chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 2, 0, 0, 0))
           + chunk(b"IDAT", zlib.compress(bytes([0, 5, 38, 81]), level=0))
           + chunk(b"IEND", b""))
    offset = (1 << 20) - 3
    image[offset:offset+len(png)] = png
    return image, png, offset

if __name__ == "__main__":
    root = Path(sys.argv[1])
    root.mkdir(parents=True, exist_ok=False)
    raw, picture, pos = build()
    manifest = {"offset": pos}
    for name, data in [("simple.img", raw), ("reference.png", picture)]:
        with (root / name).open("xb") as f:
            f.write(data)
        manifest[name] = {"sha256": sha256(data).hexdigest(), "bytes": len(data)}
    with (root / "manifest.json").open("x", encoding="utf8") as f:
        json.dump(manifest, f, indent=2)
        f.write("\n")
