# SPDX-License-Identifier: GPL-3.0-or-later
"""Writes SHA256SUMS for the release artefacts of a folder (SEC-04).

usage: python scripts/checksums.py [folder, default dist-release]
"""
import hashlib, os, sys

folder = sys.argv[1] if len(sys.argv) > 1 else "dist-release"
lines = []
for name in sorted(os.listdir(folder)):
    path = os.path.join(folder, name)
    if name != "SHA256SUMS" and os.path.isfile(path):
        with open(path, "rb") as file:
            lines.append(f"{hashlib.file_digest(file, 'sha256').hexdigest()}  {name}\n")
with open(os.path.join(folder, "SHA256SUMS"), "w", newline="\n") as file:
    file.writelines(lines)
print("".join(lines), end="")
