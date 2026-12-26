# L6 · Migration · S17–20

Rédigé le 26 décembre 2026. Essais sous Windows x64.

## Objectifs
Contrôler, copier, comparer, autoriser, restaurer, vérifier (D2 p. 9, UC5).

## Exigences couvertes
MIG-01–05, EFF-01.

## Travaux réalisés
Plan avec tous les problèmes (taille, noms, collisions, place), renommages acceptés, journal de reprise, phrase d’autorisation, restauration vérifiée, écrans et commandes CLI.

## Fichiers créés ou modifiés
crates/storage-manager/ ; crates/cli/src/workflows.rs ; apps/desktop (Migration.tsx, operations.rs).

## Décisions techniques
Le reformatage est fait par l’utilisateur avec l’outil du système ; l’application exige un volume vide. La sauvegarde n’est jamais supprimée.

## Essais exécutés et résultats
storage-manager/tests/migration.rs : 3/3, dont interruption à chaque point de contrôle. cli/tests/workflows.rs réussi.

## Critères d’acceptation et preuves
« Interruption testée à chaque étape » : démontré sur dossiers et images synthétiques. Pas de coupure réelle ni de second disque.

## Points restants
EFF-01 non réalisé. Droits, liens, flux secondaires et dossiers vides non conservés (déclarés au manifeste).

## Blocages
Un seul disque physique : parcours interdisques impossible ici.

## Suite
Essai sur deux supports de laboratoire (J3).
