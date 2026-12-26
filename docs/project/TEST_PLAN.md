# Stratégie de validation

D4 p. 8–12. À chaque changement, compiler, formater, analyser avec Clippy strict et rejouer les tests. À chaque intégration, utiliser des images synthétiques avec manifestes. Chaque semaine, tester les parseurs sur entrées aléatoires et déformées et auditer les dépendances. Aucun essai destructif en CI.

- D1 p. 13, T01–03. Comparer toutes les empreintes SHA-256 des fichiers contigus et de la source avant/après sur les deux systèmes. Refuser source, alias et partitions du même disque, puis démontrer un export distinct.
- T04–05. Injecter erreur, coupure, couverture partielle et substitution après confirmation. Contrôler l’absence de succès et d’écriture sur le remplaçant. Essais matériels réservés au laboratoire autorisé.
- T06–07. Conserver graines et corpus de régression, isoler les plantages. Auditer dépendances Rust et JS et documenter chaque résolution critique.
- D1 p. 9 et D3 p. 16, PERF-01–05. Chronométrer lecture brute, analyse et export séparément sur image saine de 32 Go. Documenter matériel, cache, débit relatif ≥60 %, mémoire moteur <512 Mio et annulation ≤3 s hors appel bloqué. Injecter manque d’espace et déconnexion, paginer des millions de lignes.
- D1 p. 6, UX-01–03. Tester les trois scénarios au clavier en FR/EN, zoom 125–200 %, contraste AA et observation novice à J3/J4.
- D4 p. 12. RC seulement après indispensables, T01–03 et T06 sur les deux plateformes, revue FR/EN, audit critique, installation propre et effacement validé ou désactivé.

## Déploiement et maintenance

D5 p. 3–10 (SEC-02–06). Depuis une étiquette propre, produire NSIS/MSI et deb/AppImage, SHA256SUMS signé, SBOM et notices. Postes réinitialisables Windows 11 et Linux LTS x64. Consigner version, empreinte, date UTC, testeur et preuve numérotée pour chaque poste. Tous les essais suivants restent à exécuter.

I1 compte standard, I2 image connue, I3 export distinct, I4 refus source, I5 hors ligne, I6 reprise après fermeture, I7 simulation. D1 signature, D2 installation, D3 contrôles I1–7, D4 clé EXT4, D5 exFAT, D6 retrait, D7 confidentialité second compte, D8 réseau, D9 sauvegarde et restauration SQLite, D10 retour arrière obligatoire dès la deuxième publication, D11 désinstallation préservant les exports. Aucun défaut critique ou élevé ouvert.

Mises à jour manuelles avec sauvegarde et contrôle integrity_check. Restaurer ancienne version et base si échec. Tri hebdomadaire, accusé sous sept jours, dépendances mensuelles. Clôture selon D6 p. 10–11 après justificatifs, coûts, responsables et signatures.

## Automatisé
Essais unitaires et d’intégration par caisse ; mutations à graine fixe (FAT, exFAT, NTFS, EXT4) et octets aléatoires derrière chaque signature ; interruption de la migration à chaque point de contrôle ; effacement sur cibles simulées et images ; interface avec IPC simulé (layout.mjs) ; corpus check_fat, check_l4, check_signatures ; mesures bench.py. Non automatisé : fuzzing guidé par couverture, matériel, Linux natif, installation propre, observation novice.
