# L7 · Effacement · S21–28

Rédigé le 26 décembre 2026. Essais sous Windows x64.

## Objectifs
Plan, refus, confirmation, écriture, relecture, qualification, désactivé par défaut (D3 p. 7–8, ADR 08).

## Exigences couvertes
EFF-02, SAFE-01–06, VER-01, VER-03–04, T04–T05.

## Travaux réalisés
Machine d’états et moteur ; assistant séparé `monthe-eraser` (jeton à usage unique de 120 s, messages bornés, simulation par défaut, images avec --allow-image-writes) ; adaptateur de périphérique derrière `device-write`.

## Fichiers créés ou modifiés
crates/sanitize/ ; crates/privileged-helper/.

## Décisions techniques
Interface et CLI ne lient pas l’assistant. Réglage de simulation forcé à vrai par l’application.

## Essais exécutés et résultats
sanitize/tests/engine.rs 5/5 ; privileged-helper/tests/protocol.rs 4/4 (images jetables) ; essais recette.rs d’effacement réussis ; Clippy avec `device-write` sous Windows et contrôle croisé Linux sans erreur.

## Critères d’acceptation et preuves
D4 p. 11, « revue indépendante réussie » : **non fait**. L7 reste ouvert.

## Points restants
Adaptateur de périphérique **jamais exécuté**. Transport canal nommé/socket, UAC et polkit non réalisés.

## Blocages
Relecteur indépendant et matériel de laboratoire jetable requis.

## Suite
Revue, puis essais matériels autorisés par écrit. Garder la fonction désactivée d’ici là.
