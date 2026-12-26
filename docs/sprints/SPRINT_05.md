# L5 · Interface · S13–16

Rédigé le 26 décembre 2026. Essais sous Windows x64.

## Objectifs
Assistant bilingue, diagnostic, analyse, résultats, export, sessions, rapports, reprise (D3 p. 16–18).

## Exigences couvertes
GEN-01–03, REC-05, STO-12, UX-01–03, DAT-01–02, FOR-01–02, PERF-04, SEC-02–03.

## Travaux réalisés
Écrans récupérer, gérer, effacer, historique. Diagnostic détaillé, aperçu, filtres, doublons comptés, progression et annulation, rapports JSON/CSV/PDF, export et suppression de l’historique, réglages, messages d’erreur avec action.

## Fichiers créés ou modifiés
apps/desktop/src/{App,Diagnosis,Erase,Migration}.tsx, api.ts, i18n.ts, style.css ; src-tauri/src/{main,operations}.rs, capabilities/ ; crates/evidence ; recovery-core/src/{diagnose,errors,journal,settings}.rs.

## Décisions techniques
IPC versionné typé ; dossiers choisis par dialogue natif seulement ; aucune commande d’écriture de support.

## Essais exécutés et résultats
`npm run build` réussi. `npm test` (IPC simulé) : 5 largeurs, 580 et 320 px sur le diagnostic, activation clavier, noms accessibles, conseil EXT4, langues, simulation. `cargo clippy` et `cargo test` de src-tauri : 1/1. Essais evidence réussis.

## Critères d’acceptation et preuves
D4 p. 11, « un novice réussit le scénario 2 » : **non démontré**, aucun testeur. L’application réelle n’a pas été parcourue à la souris : les dialogues natifs ne sont pas automatisés.

## Points restants
Aperçu sans processus décodeur séparé. Doublons non regroupés. Contraste et lecteur d’écran non mesurés.

## Blocages
Observation d’un novice ; poste Linux.

## Suite
Recette I1–I7 sur le paquet installé.
