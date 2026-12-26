# SPDX-License-Identifier: GPL-3.0-or-later
"""Fresh FAT32 demo volume with invented files, some deleted, for documentation captures.

usage: PYTHONPATH=tmp/fixture-tools python scripts/demo_image.py <new image file>
"""
import io, sys, zipfile
from unittest.mock import patch

from FATtools.Volume import vopen, vclose
from FATtools.mkfat import fat_mkfs
from PIL import Image, ImageDraw


def picture(colour, kind):
    image = Image.new("RGB", (640, 420), colour)
    draw = ImageDraw.Draw(image)
    draw.ellipse((220, 110, 420, 310), fill=(248, 158, 20))
    draw.text((20, 20), "Demo picture - invented content", fill="white")
    out = io.BytesIO()
    image.save(out, kind)
    return out.getvalue()


def archive():
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("readme.txt", "Invented demo content.\n" * 50)
    return out.getvalue()


files = {
    "Photos": {"holiday-beach.jpg": picture((5, 72, 140), "JPEG"), "workshop.png": picture((5, 38, 81), "PNG")},
    "Documents": {
        "meeting-notes.txt": b"Demo notes.\nNothing here is real.\n" * 40,
        "archive-2025.zip": archive(),
        "quarterly-report.pdf": picture((90, 90, 90), "PDF"),
    },
}
with open(sys.argv[1], "xb") as stream:
    stream.truncate(64 << 20)
disk = vopen(sys.argv[1], "r+b", "disk")
with patch("locale.getpreferredencoding", return_value="cp850"):
    assert fat_mkfs(disk, disk.size, 512, {"fat_bits": 32, "wanted_cluster": 512}) == 0
vclose(disk)
volume = vopen(sys.argv[1], "r+b")
for folder, content in files.items():
    target = volume.mkdir(folder)
    for name, data in content.items():
        handle = target.create(name)
        handle.write(data)
        handle.close()
    if folder == "Photos":
        target.erase("holiday-beach.jpg")
    else:
        target.erase("meeting-notes.txt")
vclose(volume)
print(sys.argv[1])
