# L1 · Socle · S3–4 · En cours

Objectif D4 p. 11, J1. Garantir une lecture bornée reproductible, inventorier et diagnostiquer avant toute récupération. Exigences REC-01, STO-11, GEN-03, SAFE-01, UX-04, SEC-01/05 et T02.

- [x] Dépôt Git local, Cargo.toml, Cargo.lock, .github/workflows/quality.yml et six crates sous crates/. Le workflow distant reste inexécuté.
- [x] Porter block, partition, carving, export, CLI et simulation du prototype. sanitize reste une dépendance de test du moteur. Les 19 tests d’origine passent avant et après portage sous Windows x64, Rust 1.101.0 MSVC.
- [x] Ajouter les bornes de Volume, les contrôles de géométrie, la sélection GPT de secours, la commande verify SHA-256 et --json. Supprimer le jugement de santé fondé sur le seul superbloc (D4 p. 10).
- [~] Inventaire de disques et volumes, ouverture en lecture seule par identifiant. Le premier adaptateur utilise les requêtes fixes Get-Disk/Get-Partition et lsblk. Les adaptateurs natifs, empreintes composites et assistants restreints D3 p. 15 restent à finaliser. Aucun processus élevé utilisé.
- [ ] Journal UTC persistant et traduction des erreurs avec actions par code.

## Résultats Windows

cargo fmt --all -- --check, cargo check --workspace, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace et cargo build --release réussis. 24 tests réussis dont 5 nouveaux sous cli/tests/read_only.rs, partition/tests/gpt.rs et recovery-core/tests/bounds.rs. La première exécution révélait un retour anticipé MBR en cas de signature manquante. Le contrôle de géométrie précède désormais cette branche.

devices --json a retourné un disque sans lecture brute. fixtures/generate.py a produit une image de 2 Mio. inspect a trouvé une partition LBA 2048. scan-image a trouvé le PNG de 72 octets à 1048573. verify a retourné 5426b230d5d4b79a91cb7d303d8558500df94fd717a3acd96b942e1d5a24e123, identique à fixtures/manifest.json.

## Sortie

T02 partiel. La preuve Windows sur image ne couvre ni une distribution Linux en exécution ni les supports de laboratoire. WSL sans distribution installée. Garder J1 ouvert, poursuivre les parseurs indépendants L2 sur images.

## Complément du 26 décembre 2026
diagnostic à quatre et six états (diagnose.rs), messages d’erreur avec action, inventaire signalant disque système et lecture seule, journal et réglages.
Résultats d’essais actuels et points ouverts : [état final](../project/FINAL_STATUS.md). Les critères de sortie exigeant Linux ou du matériel restent non démontrés.
## CI du 26 décembre 2026
[Exécution n° 1](https://github.com/momogodi2000/montherecovery/actions/runs/51947185194) sur le commit 5a44f71 : réussie sous Windows et Linux. L’empreinte source inchangée (critère de sortie) passe sous les deux systèmes sur images synthétiques.
