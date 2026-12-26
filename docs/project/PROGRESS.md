# Suivi Monthe Recovery

Phase 4, L4 en validation, L5 en cours. Aucune validation finale produit revendiquée. 52 exigences V1, 3 reportées et 7 critères bloquants à vérifier intégralement. Voir TRACEABILITY_MATRIX.md.

- [x] Analyse, planification, registre des décisions et matrice.
- [~] L1. Les 19 tests du prototype puis les 24 tests du socle passent sous Windows. J1 en attente sur Linux natif et matériel. Voir ../sprints/SPRINT_01.md.
- [~] L2. 28 tests Windows et six fichiers FATtools récupérés à empreinte identique, deux sources intactes. Voir ../sprints/SPRINT_02.md pour les limites.
- [~] L3. 33 tests Windows, contrôle de compilation Linux, CI configurée. Trois originaux PDF/ZIP identiques, huit archives rejetées et un PDF endommagé partiel. Export et image refusés sur le disque source. Vérification entre supports réels ouverte. Voir ../sprints/SPRINT_03.md.
- [~] L4. 40 tests Windows, 18 empreintes concordantes et 10 copies corrompues refusées. Voir ../sprints/SPRINT_04.md et COMPATIBILITY.md. Export physique ouvert.
- [~] L5. SQLite et contrôles de reprise réussis sur deux tests. Interface React et Tauri sous apps/desktop.
- [ ] L6 à L8 selon SPRINT_BACKLOG.md. Le dossier logo/ contient la charte, les polices et les ressources à préserver pour L5.
- [!] WSL sans distribution, un seul disque inventorié. Recette matérielle, observation novice et revue indépendante sans preuve.
- [-] EFF-03, EFF-04 et VER-02 reportés par D1 p. 8.

Rust stable installé sous le profil utilisateur. Ajouter $HOME/.cargo/bin au PATH du processus PowerShell. Pour FATtools définir PYTHONPATH sur tmp/fixture-tools ou utiliser les versions du README. Les originaux restent sous docs/, les copies de travail sous tmp/.
