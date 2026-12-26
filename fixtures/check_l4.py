# SPDX-License-Identifier: GPL-3.0-or-later
"""Check untouched images, MBR volume offsets, and malformed copies through the release CLI."""
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

EXPECTED = {"empty.txt": b"", "short.txt": b"Monthe Recovery",
            "folder/été long.bin": bytes(i % 251 for i in range(79997))}


def run(path):
    return subprocess.run([sys.argv[1], "list", str(path), "--json"], capture_output=True)


def verify(path):
    digest = hashlib.sha256(path.read_bytes()).digest()
    result = run(path)
    assert result.returncode == 0, result.stderr
    data = json.loads(result.stdout)
    files = {file["path"]: file for file in data["files"]}
    for name, content in EXPECTED.items():
        item = files[name]
        assert item["size"] == len(content) and not item["deleted"] and item["modified"], item
        assert item["sha256"] == hashlib.sha256(content).hexdigest(), item
    assert digest == hashlib.sha256(path.read_bytes()).digest()
    return files["short.txt"]["offset"]


def check(image, directory):
    offset = verify(image)
    raw = bytearray(image.read_bytes())
    ntfs = raw[3:11] == b'NTFS    '
    partition = directory / "partition.img"
    mbr = bytearray(1 << 20)
    mbr[510:512] = b'\x55\xaa'
    mbr[450] = 7 if ntfs else 0x83
    struct.pack_into('<II', mbr, 454, 2048, len(raw) // 512)
    with partition.open("wb") as stream:
        stream.write(mbr)
        stream.write(raw)
    assert verify(partition) == offset + len(mbr)
    if ntfs:
        cluster = int.from_bytes(raw[11:13], 'little') * raw[13]
        mft = int.from_bytes(raw[48:56], 'little') * cluster
        mutations = [(mft + 510, 'MFT fixup mismatch'), (64, 'MFT record exponent')]
    else:
        block = 1024 << struct.unpack_from("<I", raw, 1024+24)[0]
        desc = max(block, 2048)
        inode = struct.unpack_from("<I", raw, desc+8)[0]*block+256
        root = struct.unpack_from("<I", raw, inode+60)[0]*block
        mutations = [(1024+120, 'EXT4 superblock checksum'), (desc+8, 'EXT4 descriptor checksum'),
                     (inode+40, 'EXT4 inode checksum'), (root+24, 'EXT4 directory checksum')]
    for pos, reason in mutations:
        previous = raw[pos]
        raw[pos] = 128 if pos == 64 else previous ^ 1
        damaged = directory / "damaged.img"
        damaged.write_bytes(raw)
        raw[pos] = previous
        response = run(damaged)
        assert response.returncode == 1, response
        assert json.loads(response.stderr)["error"]["code"] == reason, response.stderr
    print("NTFS" if ntfs else f"EXT4 {block}", "6/6 SHA-256, MBR offsets, unchanged images,",
          len(mutations), "corruptions refused")


if __name__ == "__main__":
    if len(sys.argv) < 3:
        raise SystemExit("usage: check_l4.py CLI IMAGE [IMAGE ...]")
    with tempfile.TemporaryDirectory(prefix="monthe-check-") as directory:
        for path in sys.argv[2:]:
            check(Path(path), Path(directory))
