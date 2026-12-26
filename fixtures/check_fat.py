# SPDX-License-Identifier: GPL-3.0-or-later
"""Independent FATtools 1.1.23 integration corpus. Only fresh private images."""
import hashlib
import json
import subprocess
import sys
import tempfile
from unittest.mock import patch
from pathlib import Path
from FATtools.Volume import vopen, vclose
from FATtools.mkfat import fat_mkfs, exfat_mkfs


def digest(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def test_image(root, kind):
    path = root / (kind + '.img')
    with path.open('xb') as stream:
        stream.truncate(64 << 20)
    disk = vopen(str(path), 'r+b', 'disk')
    try:
        fmt = fat_mkfs if kind == 'fat32' else exfat_mkfs
        params = {'fat_bits': 32, 'wanted_cluster': 512 if kind == 'fat32' else 4096}
        # Use a deterministic single-byte code page for FATtools' UpCase table.
        with patch('locale.getpreferredencoding', return_value='cp850'):
            status = fmt(disk, disk.size, 512, params)
        if status != 0:
            raise ValueError('format failed')
    finally:
        vclose(disk)
    volume = vopen(str(path), 'r+b')
    expected = {}
    try:
        nested = volume.mkdir('folder')
        for index, (folder, name) in enumerate([(volume, 'first.txt'), (nested, 'long filename test.bin'), (volume, 'LOST.BIN')]):
            data = bytes((i + index) % 251 for i in range(12345 + index))
            handle = folder.create(name)
            handle.write(data)
            handle.close()
            expected[hashlib.sha256(data).hexdigest()] = index == 2
        volume.erase('LOST.BIN')
    finally:
        vclose(volume)
    before = digest(path)
    result = subprocess.run([sys.argv[1], 'list', str(path), '--json'], capture_output=True)
    if result.returncode:
        raise RuntimeError(result.stderr.decode())
    files = json.loads(result.stdout)['files']
    assert before == digest(path)
    assert len(files) == 3 and {f.get('sha256'):f['deleted'] for f in files} == expected, files
    assert any(f['path'].lower() == 'folder/long filename test.bin' for f in files), files
    print(kind, '3/3 SHA-256, source unchanged', flush=True)


with tempfile.TemporaryDirectory(prefix='monthe-fixtures-') as tmp:
    for kind in ['fat32', 'exfat']:
        test_image(Path(tmp), kind)
