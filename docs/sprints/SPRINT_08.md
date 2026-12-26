# L8 · Audit · S29–32

Rédigé le 26 décembre 2026. Essais sous Windows x64.

## Objectifs
Robustesse, performances, dépendances, paquets, documentation (T01–T07).

## Exigences couvertes
PERF-02–03, PERF-05, SEC-01, SEC-04, SEC-06, STO-13–14, T06–T07.

## Travaux réalisés
Mutations à graine fixe et octets aléatoires ; banc bench.py ; correction d’une relecture quadratique des en-têtes PDF ; audit et mise à niveau SQLite ; SBOM CycloneDX (508 composants) ; sommes SHA-256 ; CI étendue ; guides FR/EN.

## Fichiers créés ou modifiés
crates/carving/src/document.rs ; essais robustness.rs, fat.rs, fs-ext et fs-ntfs tests.rs ; fixtures/bench.py ; scripts/ ; .github/workflows/quality.yml ; docs/.

## Décisions techniques
Version maintenue à 0.1.0. Recherche de %%EOF mémorisée et contrôle de la table avant chargement.

## Essais exécutés et résultats
Aucune panique sur les mutations. bench.py (image en cache) : 1 Gio sain à 363 Mio/s, pic 6 Mio ; 262 144 candidats en 4,75 s ; 64 Mio d’en-têtes PDF isolés en 0,61 s (avant correction : plus de 9 min sans finir). cargo audit : RUSTSEC-2026-0459 trouvé puis corrigé, 0 restant ; npm audit : 0. Résultats finaux et paquets : voir FINAL_STATUS.md.

## Critères d’acceptation et preuves
T07 satisfait à la date de l’audit. T01–T03 et T06 **sous Windows seulement** ; D4 p. 12 exige aussi Linux.

## Points restants
Image de 32 Go, matériel, fuzzing guidé, installation sur poste propre, signature.

## Blocages
Pas de clé de signature, de poste propre ni de Linux natif ; CI jamais exécutée à distance.

## Suite
Exécuter la CI, recette D1–D11.
## CI du 26 décembre 2026
[Exécution n° 1](https://github.com/momogodi2000/montherecovery/actions/runs/51947185194) sur le commit 5a44f71 : réussie sous Windows et Linux. T02 et T06 sont démontrés sur les deux systèmes ; T01 (NTFS/EXT4) reste Windows seulement et T03 sans disques réels. Paquets Linux construits ; leur conservation est ajoutée à la CI, pas encore exécutée. Ce complément remplace les mentions antérieures « Windows seulement » et « CI jamais exécutée ».
