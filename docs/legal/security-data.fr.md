# Sécurité et traitement des données

> Version 1.0 · 2026-12-26 · À faire relire par un juriste avant toute publication officielle. Aucune relecture juridique n’a eu lieu.

- L’application s’exécute avec un compte standard et refuse de démarrer en administrateur ou root.
- Les sources sont ouvertes en lecture seule. L’export est refusé vers le disque source.
- Seul `monthe-reader` peut être élevé (UAC ou polkit) ; il n’offre que l’inventaire et la lecture.
- Les aperçus sont décodés par un processus restreint. Sous Windows, ce processus peut encore lire les fichiers de l’utilisateur et utiliser le réseau.
- Les journaux et rapports sont des fichiers locaux non signés : une personne ayant accès au compte peut les modifier.
- Un logiciel malveillant déjà actif dans votre session n’est que partiellement couvert.

Détails : `docs/security/THREAT_MODEL.md`. Signaler une faille : voir `SECURITY.md`.
