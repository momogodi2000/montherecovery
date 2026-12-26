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
python ../../scripts/build_installer.py
```

Rules: sources are opened read-only; nothing outside `privileged-helper` writes to a drive; the `device-write` feature is off by default and must never run against a real disk without written authorisation; destructive tests use fresh synthetic images; `unsafe` is confined to `crates/platform`; every byte read is hostile (checked bounds and arithmetic); never report success without verification.
A new format needs a corpus, corruption tests and a line in the compatibility matrix. Release: copy packages, SBOM and notices into `dist-release/`, then run `python scripts/checksums.py`.

## Repository structure
`crates/` engine and helpers (Cargo workspace), `apps/desktop` React and Tauri (separate workspace), `fixtures/` synthetic images and tests, `installer/`, `scripts/`, `docs/`. The full map is in [the plan](project/PLAN_V0.2.md).

## Packaging and release
`python scripts/build_installer.py` (Windows, Inno Setup 6). Linux: `npm run tauri build -- --bundles deb,appimage`. Licence notices: `python scripts/notices.py`. CI builds and install-tests both packages; publishing a release needs the owner's approval.

## Contribution
Follow [the contribution rules](legal/contributing.en.md). Run every check above before pushing. User-facing strings exist in French and English. `unsafe` is allowed only in `crates/platform`, with a `// SAFETY:` comment.
