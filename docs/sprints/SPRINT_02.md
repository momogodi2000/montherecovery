# L2 · FAT · S5–7 · En cours

D4 p. 11, D3 p. 14, D2 p. 10. REC-02, REC-04, REC-05 et T01. Objectif de sortie — retrouver à empreinte identique le corpus FAT.

- [x] crates/block-io/src/files.rs assemble des plages bornées en flux logique et refuse une taille incomplète.
- [x] crates/fs-fat/src/lib.rs lit les répertoires FAT32, compare les entrées FAT utilisées et suit les chaînes fragmentées. Une entrée supprimée sans chaîne produit une hypothèse contiguë sur clusters libres. Le premier caractère perdu apparaît sous forme de soulignement.
- [x] crates/fs-exfat/src/lib.rs vérifie la zone de démarrage et son secours, les sommes des ensembles actifs ou supprimés, les noms UTF-16 et le bitmap des fichiers. Voir [spécification Microsoft exFAT](https://learn.microsoft.com/en-us/windows/win32/fileio/exfat-specification).
- [x] crates/recovery-core/src/quick.rs et crates/cli/src/main.rs exposent list, page de 500 fichiers et empreintes des données lisibles.
- [~] Compléter le corpus par des images produites par des outils indépendants, les noms longs supprimés, cas de dossiers et dates, exFAT à plusieurs FAT et validation de structure L3. La limite de chaîne est de 1 million de clusters, celle des répertoires de 16 Mio. La vérification des sommes ne couvre pas toutes les extensions. Un volume non pris en charge peut interrompre le parcours d’un disque mixte.

## Preuves

crates/recovery-core/tests/fat.rs couvre deux fichiers par format. Comparaison des octets et SHA-256 réussie sur les quatre fichiers synthétiques. Une chaîne FAT32 fragmentée traverse deux plages. Les cas de réallocation, divergence, cycle, checksum invalide, secours et bitmap sont testés. Les contenus ne sont jamais écrits sur disque par ces tests.

Sous Windows, 28 tests réussis. Formatage, check, Clippy strict et build release réussis. Linux x86_64 GNU, cargo check --workspace --all-targets --target x86_64-unknown-linux-gnu réussi, aucune exécution native. La première tentative de compilation croisée est intervenue avant la création du fichier de bibliothèque exFAT. Les deux essais suivants ont compilé. Le contrôle complet du corpus reste ouvert. Prochaine étape indépendante en S7 — validation et export L3.

## Contre-essai indépendant

Le générateur fixtures/check_fat.py crée deux images de 64 Mio avec FATtools 1.1.23. Le premier essai a retrouvé 3/3 fichiers FAT32 puis la génération exFAT a échoué sur cp65001. Le générateur fixe désormais la page de code CP850 uniquement pendant le formatage du fichier temporaire. Nouvelle exécution Windows du binaire release réussie sur 6/6 fichiers, dont deux supprimés et deux noms longs sous répertoire. SHA-256 des deux sources inchangé. Étape ajoutée à la CI. La condition L2 est satisfaite sur ce corpus Windows. Les limites précédentes restent applicables.

## Complément du 26 décembre 2026
Essais de mutation FAT32/exFAT à graine fixe ; corpus check_fat rejoué.
Résultats d’essais actuels et points ouverts : [état final](../project/FINAL_STATUS.md). Les critères de sortie exigeant Linux ou du matériel restent non démontrés.
