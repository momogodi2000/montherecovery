# Windows x64 performance measurements

## WP0 · 0.1.0 baseline

Measured on 26 December 2026 on the development PC. The pre-existing release
executables were launched before optimization. Each row is a single observation.

| Metric | Before | Target |
|---|---:|---:|
| Launch through visible heading and settings IPC | 2.030 s | <2 s cold |
| Foreground idle, desktop and WebView2, 60.30 s | 1.270% of one core | <0.5% |
| Largest sampled combined working set during idle | 409.80 MiB | lower |
| Desktop process peak working set | 35.33 MiB | track |
| Six WebView2 process peaks, MiB | 131.37, 23.65, 88.70, 44.92, 23.77, 81.02 | track |
| CLI deep scan, 1 GiB cached, 1,024 candidates | 289.69 MiB/s | ≥363 MiB/s |
| CLI peak working set during same scan | 6.70 MiB | <256 MiB |
| Deep scan signal to observed paused state | 57.31 ms | <3 s |
| Deep scan signal to observed cancelled state | 22.72 ms | <3 s |
| NSIS 0.1.0 installer | 3,719,217 bytes | <12 MiB |

## Reproduction and interpretation

Build both release binaries and install desktop npm dependencies. Install psutil
(7.2.2 used here). With the desktop closed, run from the repository root.

```powershell
python fixtures/measure.py
cargo run --locked --release -p evidence --example latency
python fixtures/bench.py target/release/monthe.exe 1024
```

The WebView2 debugging port is enabled only for this child process. The start
measurement includes launching Node, attaching Playwright and detaching. The
OS cache was uncontrolled, so a true cold boot remains unverified. After a
five-second settling period the probe samples every half second. CPU sums user
and kernel time across observed descendants. Very short-lived children may
escape sampling. Working sets can double count shared pages. Process peaks
occur at different times. Minimized use and desktop memory during a scan
remain unmeasured.

The CLI reads an OS-cached file with a repeated random block containing one
PNG per MiB. The prior 363 MiB/s reference remains the target despite run
variability. This does not establish the 32 GB hardware requirement. The
latency example signals a worker after 100 ms on a generated 4 GiB zero
stream and queries its persisted state. UI delivery and blocked device reads
remain outside this measurement. No Eco setting existed in this build.

## Companion run

The separate bench.py run measured 327 MiB/s on the cached 1 GiB case,
5.44 s for 262,144 candidates, 0.76 s for isolated PDF headers and 0.12 s
for isolated JPEG headers. Peak working set rounded to 7 MiB in each case.

## WP2 implementation notes

* Windows inventory queries MSFT_Disk and MSFT_Partition through the local WMI API. The project plan proposed IOCTL enumeration. The Storage provider preserves the reference boot, system, sector and mount fields without elevating the UI or starting a shell. The comparison test matched the one local disk. Linux reads sysfs, mountinfo and swaps, and treats stacked storage conservatively. USB hotplug and virtual topologies remain unproven.
* The desktop holds separate SQLite read and write connections. WAL with synchronous NORMAL allows concurrent reading. The last transactions can be lost after a power failure. Keep the database, WAL and shared-memory files together. Secure deletion cannot guarantee physical removal of historical sidecars.
* Quick scans use a per-scan four-page cache, each page up to 1 MiB. If a speculative read fails the exact requested range is retried. Deep scans retain sequential access and merge signature matches with one cursor per pattern. Only candidates with matching sizes up to 16 MiB enter the cancellable digest pass. Export verification remains independent.
* Eco is the desktop default. One dedicated scan thread requests lower priority and sleeps for 1.5 ms per deep scan window. Failure to lower priority is journaled. Normal and Fast keep ordinary priority and no artificial delay. Image preview thresholds are 512 KiB, 2 MiB and 4 MiB respectively. Fast allows larger previews, with no guarantee of higher throughput. The CLI benchmark runs without desktop throttling.
* Session changes and returning to the visible window refresh history. While hidden, the UI skips progress rendering. Background workers continue. Export, migration and imaging events use a 250 ms minimum interval. Scans retain a final completion notification.

## WP2 measurements · 26 December 2026

The optimized desktop build began on WP2 and completed while reader development
was underway. Both samples used the same executable, before connecting the reader.
The first launch overlapped the end of desktop test compilation. The repeat
was run with no active builds. Do not treat these as controlled cold-boot results.

| Metric | Baseline | Optimized | Repeat | Assessment |
|---|---:|---:|---:|---|
| Launch and settings IPC, s | 2.030 | 2.374 | 1.166 | variable, cold start unproven |
| Idle CPU, % of one core | 1.270 | 0.492 | 0.800 | exceeds 0.5 on repeat |
| Combined sampled working set, MiB | 409.80 | 400.23 | 402.53 | lower in both runs |
| Desktop peak, MiB | 35.33 | 33.59 | 32.93 | lower in both runs |
| Cached scan, MiB/s | 289.69 | 1341.08 | 1088.67 | above 363 |
| Scanner peak, MiB | 6.70 | 8.77 | 8.77 | below 256 |
| One synthetic pause, ms | 57.31 | 2.16 | — | below 3000 |
| One synthetic cancellation, ms | 22.72 | 8.32 | — | below 3000 |
| NSIS bytes | 3,719,217 | 3,656,368 | — | Inno package still pending |

The companion benchmark measured 1,448 MiB/s for 1 GiB with 1,024 candidates,
5.31 s for 262,144 candidates, 0.54 s for isolated PDF headers and 0.10 s
for isolated JPEG headers. The scan peak increased by about 2 MiB. Source
hashes and rejection counts were unchanged. The desktop timer was removed.
WebView2 processes, startup probe overhead, cache state and host scheduling
remain potential contributors to variance. Profile each process separately
before drawing conclusions. No target was relaxed.
