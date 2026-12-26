# SPDX-License-Identifier: GPL-3.0-or-later
"""PERF-02/03/05 on synthetic images: throughput and peak memory of the deep scan.

usage: python fixtures/bench.py <monthe binary> [size in MiB, default 1024]
Figures come from the machine that runs them; the images are read from the system cache.
"""
import ctypes, json, os, struct, subprocess, sys, tempfile, time, zlib


def peak_mib(process):
    """Peak resident memory of a finished child, or None when the system cannot tell."""
    if os.name == "nt":
        from ctypes import wintypes

        class Counters(ctypes.Structure):
            _fields_ = [("cb", wintypes.DWORD), ("faults", wintypes.DWORD)] + [
                (name, ctypes.c_size_t)
                for name in ("peak", "set", "a", "b", "c", "d", "e", "f")
            ]

        counters = Counters(cb=ctypes.sizeof(Counters))
        ok = ctypes.windll.psapi.GetProcessMemoryInfo(
            wintypes.HANDLE(int(process._handle)), ctypes.byref(counters), counters.cb
        )
        return counters.peak / 2**20 if ok else None
    import resource

    return resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss / 1024


def run(binary, command, image):
    started = time.perf_counter()
    with tempfile.TemporaryFile() as out:
        process = subprocess.Popen([binary, "--json", command, image], stdout=out)
        process.wait()
        seconds = time.perf_counter() - started
        out.seek(0)
        result = json.load(out)
    if process.returncode:
        raise SystemExit(f"{command} failed: {result}")
    return seconds, peak_mib(process), result


def png():
    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    header = struct.pack(">IIBBBBB", 1, 1, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", b"x" * 64) + chunk(b"IEND", b"")


def write(path, mib, block):
    with open(path, "wb") as file:
        for _ in range(mib):
            file.write(block)


def main():
    binary = os.path.abspath(sys.argv[1])
    size = int(sys.argv[2]) if len(sys.argv) > 2 else 1024
    noise = bytearray(os.urandom(1 << 20))
    noise[4096 : 4096 + len(png())] = png()
    cases = {
        "healthy (one PNG per MiB)": (size, bytes(noise)),
        "many candidates (PNG every 256 bytes)": (64, png().ljust(256, b"\0") * 4096),
        "stray PDF headers": (64, b"%PDF-1.7\n".ljust(1024, b"\0") * 1024),
        "stray JPEG headers": (8, b"\xff\xd8\xff\xe0\x00\x04ab\xff\xda\x00\x02".ljust(4096, b"\0") * 256),
    }
    with tempfile.TemporaryDirectory() as folder:
        for name, (mib, block) in cases.items():
            image = os.path.join(folder, "bench.img")
            write(image, mib, block)
            with open(image, "rb", buffering=0) as file:
                while file.read(1 << 20):
                    pass
            started = time.perf_counter()
            with open(image, "rb", buffering=0) as file:
                while file.read(1 << 20):
                    pass
            raw = time.perf_counter() - started
            seconds, memory, result = run(binary, "scan-image", image)
            print(
                f"{name}: {mib} MiB, {result['total']} candidates, scan {seconds:.2f} s "
                f"({mib / seconds:.0f} MiB/s), raw cached read {mib / raw:.0f} MiB/s, "
                f"peak memory {memory:.0f} MiB"
            )
            os.remove(image)


if __name__ == "__main__":
    main()
