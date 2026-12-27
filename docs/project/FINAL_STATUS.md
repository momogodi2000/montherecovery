# État final · version 0.4.0 · 27 décembre 2026

Préversion non signée. Rien n’a été validé sur un disque physique par une personne. Voir aussi [QA_REPORT.md](QA_REPORT.md), la [matrice système](../technical/SYSTEM_MATRIX.md) et le tableau d’état du [plan](PLAN_V0.3_V0.4.md).

| Fonction | Statut |
|---|---|
| Analyse rapide et profonde, aperçu, export vérifié, sessions, rapports, migration | TERMINÉ ET VÉRIFIÉ par tests automatiques sur images de test |
| Explorateur à trois panneaux, réglages, français et anglais | TERMINÉ ET VÉRIFIÉ (test d’interface, captures de l’application réelle) |
| Liste des supports, noms, capacité, espace libre, fiche support | IMPLÉMENTÉ, TESTS RESTANTS : vu sur un seul PC Windows, jamais sur un bureau Linux |
| Branchement à chaud | IMPLÉMENTÉ, TESTS RESTANTS : aucun branchement physique essayé |
| Demande d’autorisation (UAC, polkit) et lecture d’un disque | IMPLÉMENTÉ, TESTS RESTANTS : disques virtuels en CI ; fenêtre jamais cliquée dans un test |
| Santé détaillée (SMART, NVMe) | IMPLÉMENTÉ, TESTS RESTANTS : jamais exécuté sur du matériel |
| Formatage d’un support amovible | IMPLÉMENTÉ, TESTS RESTANTS : disques virtuels seulement, **jamais une vraie clé** |
| Partitions perdues | IMPLÉMENTÉ, TESTS RESTANTS : images de test |
| Images avec carte des zones illisibles | IMPLÉMENTÉ, TESTS RESTANTS : erreurs simulées |
| Nouveaux formats et `signatures.toml` | IMPLÉMENTÉ, TESTS RESTANTS : fichiers synthétiques |
| Constats par fichier, export et import de session | IMPLÉMENTÉ, TESTS RESTANTS : boîtes de dialogue non cliquées |
| Restauration d’image | PARTIEL : image vers fichier vérifié ; vers un disque physique non implémenté |
| FLAC, fuzzing `cargo-fuzz` en CI | NON IMPLÉMENTÉ |
| Effacement sûr réel | NON IMPLÉMENTÉ (simulation uniquement, volontairement) |
| Mesures de performance de la 0.4.0 | BLOQUÉ : non remesurées ; les chiffres de PERFORMANCE.md datent de la 0.2.0 |
| Signature des paquets, revue juridique et de sécurité indépendante | BLOQUÉ : certificat et intervenants extérieurs |
| Versions 0.5 et suivantes | NON APPLICABLE à cette livraison |

## Paquets
- Windows : `Monthe-Recovery-0.4.0-windows-x64-setup.exe`, construit par `scripts/build_installer.py`.
- Linux : `.deb` et AppImage, construits par la CI (artefact `monthe-recovery-linux-x64`).
