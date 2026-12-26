# SPDX-License-Identifier: GPL-3.0-or-later
"""Windows release baseline. Requires psutil, desktop npm dependencies and built binaries.
Run from repo root with no other instance open. Only a fresh synthetic image is scanned.
"""
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import time

import psutil
import bench

desktop = Path("apps/desktop")
app = desktop / "src-tauri/target/release/monthe-recovery.exe"


def snapshot(parent):
    result = {}
    for p in [parent, *parent.children(recursive=True)]:
        try:
            with p.oneshot():
                mem = p.memory_info()
                cpu = p.cpu_times()
                result[p.pid] = (p.name(), cpu.user + cpu.system, mem.rss, mem.peak_wset)
        except psutil.NoSuchProcess:
            continue
    return result


def idle():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = str(sock.getsockname()[1])
    env = dict(os.environ, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=" + port)
    start = time.perf_counter()
    with subprocess.Popen([app], env=env) as proc:
        try:
            parent = psutil.Process(proc.pid)
            probe = subprocess.run(["node", desktop / "tests/ready.mjs", port],
                                   capture_output=True, timeout=40)
            if probe.returncode or proc.poll() is not None:
                raise RuntimeError(probe.stderr.decode(errors="replace"))
            ready = time.perf_counter() - start
            time.sleep(5)
            initial = snapshot(parent)
            last = dict(initial)
            begin = time.perf_counter()
            peak = 0
            while True:
                current = snapshot(parent)
                last.update(current)
                peak = max(peak, sum(row[2] for row in current.values()))
                elapsed = time.perf_counter() - begin
                if elapsed >= 60:
                    break
                time.sleep(0.5)
            if proc.poll() is not None:
                raise RuntimeError("Desktop closed during idle measurement")
            cpu = sum(row[1] - (initial[pid][1] if pid in initial else 0)
                      for pid, row in last.items())
            return dict(usable_s=ready, idle_s=elapsed, cpu_one_core_pct=100 * cpu / elapsed,
                        sampled_tree_peak_mib=peak / 2**20,
                        process_peaks_mib=[(row[0], row[3] / 2**20) for row in last.values()])
        finally:
            if proc.poll() is None:
                proc.terminate()


if __name__ == "__main__":
    data = idle()
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "bench.img"
        block = bytearray(os.urandom(1 << 20))
        block[4096:4096 + len(bench.png())] = bench.png()
        bench.write(path, 1024, block)
        with path.open("rb") as file:
            while file.read(1 << 20):
                pass
        seconds, memory, result = bench.run("target/release/monthe.exe", "scan-image", path)
        data.update(scan_mib_s=1024 / seconds, engine_peak_mib=memory, candidates=result["total"])
    print(json.dumps(data, indent=2))
