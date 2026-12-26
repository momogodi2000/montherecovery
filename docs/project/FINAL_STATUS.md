# État final au 26 décembre 2026

Monthe Recovery 0.1.0. **Application construite et essayée, mais pas une version candidate** : D4 p. 12 exige encore une installation des paquets sur poste propre, la relecture des guides et des essais T01 complets sous Linux.

## Essais exécutés (Windows 11 x64, rustc 1.101.0, Node 24)
| Contrôle | Résultat |
|---|---|
| cargo fmt, check, clippy -D warnings (avec et sans device-write) | réussi |
| cargo test --workspace | 77 réussis, 0 échec |
| cargo build --release | réussi |
| Bureau : fmt, clippy, test | réussi, 1/1 |
| Interface : build, layout.mjs (IPC simulé), prettier | réussi |
| Application construite : tests/smoke.mjs (IPC réel : réglages, historique, supports, erreur typée, événements) | réussi |
| check_fat.py | FAT32 3/3, exFAT 3/3, sources inchangées |
| check_signatures.py | 3/3, PDF partiel identifié, 8/8 ZIP piégés rejetés |
| check_l4.py | EXT4 12/12, NTFS 6/6, 10 corruptions refusées |
| cargo audit, npm audit | 0 après correction de RUSTSEC-2026-0459 |
| Contrôle croisé Linux (cargo check, sans evidence ni cli, qui exigent un compilateur C Linux) | réussi |
| CI « Quality » n° 1, commit 5a44f71 ([exécution](https://github.com/momogodi2000/montherecovery/actions/runs/51947185194)) | réussie : rust (Ubuntu et Windows), audit, desktop, package-linux (deb, AppImage construits, non conservés) |

L’image NTFS de check_l4 provient d’une génération précédente : make_ntfs.ps1 exige PowerShell 7, absent de ce poste.

La CI exécute les tests Rust sur les deux systèmes, ainsi que check_fat et check_signatures ; elle n’exécute pas check_l4. Seul le résultat des tâches a été consulté, pas les journaux.

## Mesures (bench.py, images en cache, pas la référence PERF-03)
1 Gio sain : 363 Mio/s. 262 144 candidats : 4,75 s. 64 Mio d’en-têtes PDF isolés : 0,61 s. Pic mémoire de la CLI : 6 Mio.

## Livrables
Dans dist-release/ (hors dépôt) : installateurs NSIS et MSI **non signés**, monthe.exe, LICENSE, SBOM CycloneDX (508 composants), SHA256SUMS. Les installateurs n’ont pas été installés.

## Non réalisé
- EFF-01 : formatage logique par l’application.
- Assistant de lecture élevé ; transport canal nommé/socket, UAC et polkit de l’assistant d’écriture ; processus d’aperçu séparé.

## À obtenir hors de ce poste
| Besoin | Débloque |
|---|---|
| Poste Linux propre | Installation des paquets deb et AppImage, T01 NTFS/EXT4, inventaire réel |
| Second disque, clé EXT4, supports de laboratoire | Export et image interdisques, J2, J3, essais d’effacement |
| Relecteur indépendant | Sortie L7 ; activation éventuelle de l’écriture réelle |
| Testeur novice | Scénario 2 (sortie L5) |
| Machine Windows propre | D1–D11, I1–I7 |
| Clé de signature, adresse de contact sécurité | SEC-04, SEC-06 |
| Image de 32 Go et débit de référence | PERF-03 |
| Porteur : budget, date, signatures ; juriste pour les mentions probatoires | Clôture D6 p. 10–11 |
