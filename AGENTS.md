# Agents IA : par où commencer / AI agents: start here

Lisez en entier [docs/project/PLAN_V0.3_V0.4.md](docs/project/PLAN_V0.3_V0.4.md)
avant toute action : manuel (§1), règles de sécurité (§1.5), coordination (§1.7)
et tableau d'état (§6). Cette copie du dépôt fait foi.

Read that plan first. It is written in French; its rules are mandatory.

- Never write to a physical disk. Destructive tests only on images, loop devices
  or virtual disks that the test itself creates.
- Never claim a test, capture or validation that did not happen.
- Claim a work package in the status table and push before starting it.


## Budget disque Rust / Rust disk budget

Lire [RUST-ESPACE-DISQUE.md](RUST-ESPACE-DISQUE.md) avant les builds importants. Conserver les profils dev économes en disque ; surveiller les sorties cumulées (alerte 8 Gio, réévaluation 15 Gio). Aucun nettoyage automatique ni suppression de données.

Read that policy before large builds. Keep the disk-saving dev profiles, measure aggregate build outputs, and obtain scoped authorization before cleanup.
