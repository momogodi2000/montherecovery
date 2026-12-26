# Guide du développeur

Rust stable, Node.js 24, Python 3, outils C++ MSVC et WebView2 sous Windows. Voir [l’architecture](project/ARCHITECTURE.md) et le [README](../README.md) pour les corpus.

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

Règles : source ouverte en lecture seule ; aucune écriture de support hors de `privileged-helper` ; fonction `device-write` désactivée par défaut et jamais essayée sur un disque réel sans autorisation écrite ; essais destructifs sur images synthétiques neuves ; `unsafe` interdit ; chaque octet lu est hostile (bornes et arithmétique contrôlées) ; aucun succès annoncé sans vérification.
Un nouveau format exige un corpus, des essais de corruption et une ligne dans la matrice de compatibilité. Publication : copier les paquets, le SBOM et les notices dans `dist-release/`, puis `python scripts/checksums.py`.

## Organisation du dépôt
`crates/` moteur et assistants (workspace Cargo), `apps/desktop` React et Tauri (workspace distinct), `fixtures/` images synthétiques et tests, `installer/`, `scripts/`, `docs/`. La carte complète est dans [le plan](project/PLAN_V0.2.md).

## Empaquetage et livraison
`python scripts/build_installer.py` (Windows, Inno Setup 6). Linux : `npm run tauri build -- --bundles deb,appimage`. Notices de licences : `python scripts/notices.py`. La CI construit et teste l’installation des deux paquets ; publier une version exige l’accord du propriétaire.

## Contribuer
Suivez [les règles de contribution](legal/contributing.fr.md). Exécutez tous les contrôles ci-dessus avant de pousser. Les textes visibles existent en français et en anglais. `unsafe` n’est permis que dans `crates/platform`, avec un commentaire `// SAFETY:`.
