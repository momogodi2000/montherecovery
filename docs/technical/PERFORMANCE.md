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
