# Developer guide

Stable Rust, Node.js 24, Python 3, MSVC C++ tools and WebView2 on Windows. See the [architecture](project/ARCHITECTURE.md) and the [README](../README.md) for the test corpora.

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
python fixtures/bench.py target\release\monthe.exe
python scripts\sbom.py
```

```powershell
cd apps\desktop
npm ci
npm run build
npm test
cargo test --manifest-path src-tauri\Cargo.toml --locked
npm run tauri build -- --bundles nsis,msi
```

Rules: sources are opened read-only; nothing outside `privileged-helper` writes to a drive; the `device-write` feature is off by default and must never run against a real disk without written authorisation; destructive tests use fresh synthetic images; `unsafe` is forbidden; every byte read is hostile (checked bounds and arithmetic); never report success without verification.
A new format needs a corpus, corruption tests and a line in the compatibility matrix. Release: copy packages, SBOM and notices into `dist-release/`, then run `python scripts/checksums.py`.
