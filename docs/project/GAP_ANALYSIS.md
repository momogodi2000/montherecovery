# Audit initial du prototype 0.1.0

D4 p. 3–10 et D6 p. 3–6. À réception, docs/ contient six PDF et une archive. Aucun dépôt Git ni application installable. Extraction isolée dans tmp/baseline. Cargo 2021 sans dépendances externes, unsafe interdit. Conserver les 19 tests de recette et les deux commandes inspect et scan-image. Le script Linux image_test.sh nécessite deux fichiers et e2fsprogs. L’image et les originaux cités ne sont pas fournis. Les résultats Linux historiques, dont le débit sur 1 Gio en cache, ne valident pas le présent produit.

| Composant inspecté | Réutilisation et manque constaté |
|---|---|
| block.rs | File::open, bornes et CRC. Géométrie non contrôlée. Aucun inventaire physique. |
| partition.rs | Anomalies MBR et CRC GPT. Division par zéro possible, allocation dépendante du secteur, entrées GPT non exposées, partitions étendues absentes. |
| probe.rs | Marqueurs FAT, NTFS, ext et chiffrement. Le conseil « sain » dépasse la preuve. |
| carve.rs | JPEG et PNG, fenêtres recouvrantes. Assertion sur fenêtre courte, lectures JPEG par octet, PNG sans IHDR accepté, dédoublonnage quadratique, liste non bornée. |
| export.rs | Nettoyage et refus logique. L’appelant fournit les deux identifiants. Aucun fichier copié. |
| erase.rs | Simulation, identité partielle, états publics modifiables. Aucun verrou ou contrôle matériel. |
| bin/monthe.rs | Deux commandes texte à secteur fixe 512. Aucun mode JSON ou service de tâches. |

Absents à réception selon inspection de l’archive et D4 p. 3, 8, 11 : lecture de répertoires, PDF/ZIP, autres formats souhaités GIF/DOCX/XLSX/MP4, imagerie, rapports, migration, IPC, base locale, bureau, assistants et paquets. La matrice décrit le travail cible. Les preuves nouvelles figurent dans les rapports de sprint.

## Audit de reprise — 26 décembre 2026

Base vérifiée avant modification : formatage, Clippy strict et tests Rust réussis ; interface React construite, test de mise en page et test Tauri réussis. Dépôt Git sans aucun commit.

| Écart constaté | Exigences | Lot |
|---|---|---|
| Pas d'état de diagnostic (lisible, incompatible, corrompu, chiffré, défaillant, inconnu), pas de journal, erreurs sans action | GEN-03, STO-11, SEC-03 (D2 p. 6 ; D3 p. 12) | L1 |
| GIF, DOCX, XLSX, MP4 absents | D1 p. 5 « Souhaitable » | L3 |
| Rapports JSON/CSV/PDF, aperçu, doublons, réglages, export d'historique absents | FOR-01/02, STO-12, REC-05, DAT-02 | L5 |
| Aucun module de migration | MIG-01–05, EFF-01 | L6 |
| Effacement limité à une machine d'états | EFF-02, SAFE-02–06, VER-01–04 | L7 |
| Pas de fuzzing, mesure, SBOM, paquet ni manuel | PERF, SEC-04/06, T07 | L8 |

## Incohérences relevées dans les documents

- D3 p. 9–10 : le schéma SQL ne contient ni mode d'analyse, ni taille, ni date des candidats, pourtant exigés par REC-02/05. Le schéma du dépôt l'étend.
- D4 p. 4 annonce rustc 1.100.1 ; le poste utilise 1.101.0. Aucune version minimale fixée.
- T04 et T05 sont bloquants (D1 p. 13) alors que l'effacement est « Souhaitable » (D1 p. 5) : la V1 doit prouver les refus même sans effacement activé.
- D3 p. 16 : l'assistant d'écriture n'est installé qu'après réussite des tests et revue ; L7 ne peut donc pas être clos par le développeur seul (D4 p. 11).
- D5 p. 4 : commande `npm run tauri build` ; aucune clé de signature ni machine propre disponible.
