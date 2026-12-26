# Suivi Monthe Recovery

Mise à jour du 26 décembre 2026. Phase 4, sprints 1 à 8 développés dans la limite de ce que le poste permet. Version 0.1.0 : **pas de version candidate**, les conditions de D4 p. 12 ne sont pas réunies. Détail : [FINAL_STATUS.md](FINAL_STATUS.md), matrice : [TRACEABILITY_MATRIX.md](TRACEABILITY_MATRIX.md).

| Lot | État | Réalisé | Manque pour la sortie |
|---|---|---|---|
| L1 Socle | [x] | Lecture seule, inventaire, diagnostic, CLI | Concerne les images synthétiques (Windows et Linux en CI) |
| L2 FAT | [x] | FAT32/exFAT, 6/6 SHA-256 | Concerne les images synthétiques |
| L3 Signatures, export | [x] | Archives piégées 8/8 rejetées | Export entre deux disques réels |
| L4 NTFS, EXT4 | [~] | 18/18 SHA-256 | Export d’une clé EXT4 physique |
| L5 Interface | [~] | Bureau bilingue, sessions, rapports | Scénario 2 par un novice |
| L6 Migration | [~] | Interruption testée à chaque étape | Supports réels ; EFF-01 |
| L7 Effacement | [!] | Simulation et images | Revue indépendante, matériel |
| L8 Audit | [~] | Mutations, mesures, audit, SBOM, paquets | T01 NTFS/EXT4 sous Linux, 32 Go, poste propre, signature |

En cours : aucun. Prochaine tâche : exécuter la CI avec conservation des paquets Linux après envoi du dépôt, puis recette D1–D11 sur poste propre.
Commandes et environnement : [DEVELOPER.fr.md](../DEVELOPER.fr.md). Originaux préservés sous docs/.
