# Monthe Recovery

Récupération de données, diagnostic et migration de supports, hors ligne. Version 0.1.0, non signée, non validée sur matériel. Ne pas installer sur le support à récupérer.

- Guide : [français](docs/USER_GUIDE.fr.md), [English](docs/USER_GUIDE.en.md)
- Développement : [français](docs/DEVELOPER.fr.md), [English](docs/DEVELOPER.en.md)
- [État final](docs/project/FINAL_STATUS.md), [suivi](docs/project/PROGRESS.md), [matrice](docs/project/TRACEABILITY_MATRIX.md), [jalons](docs/project/ROADMAP.md), [sécurité](SECURITY.md)

## Développement

Rust stable et Python 3. Sous Windows, utiliser les outils C++ MSVC et ajouter le répertoire utilisateur .cargo/bin au PATH du terminal si nécessaire.

```sh
cargo test --workspace --locked
cargo build --release --locked
python fixtures/generate.py tmp/demo
cargo run -p cli -- inspect tmp/demo/simple.img --json
cargo run -p cli -- scan-image tmp/demo/simple.img --json
cargo run -p cli -- verify tmp/demo/simple.img 5426b230d5d4b79a91cb7d303d8558500df94fd717a3acd96b942e1d5a24e123
cargo run -p cli -- devices --json
```

Le générateur exige un dossier neuf. Les images RAW de la CLI utilisent des secteurs de 512 octets. L'inventaire contient des identifiants sensibles, à masquer avant tout partage. Le code de retour vaut 0 après traitement, 1 pour une erreur et 2 pour un usage incorrect. Aucun effacement réel disponible.

## Analyse rapide

Utiliser `monthe list image.img --json` sur un volume FAT32, exFAT, NTFS ou EXT4 compatible. La commande retourne au plus 500 fichiers, leur identifiant, date locale disponible, état, nombre de fragments et SHA-256 des données lisibles. Pour la page suivante, ajouter le dernier identifiant après le chemin. Une empreinte calculée sur un fichier supprimé reste à comparer avec une référence. Les hypothèses de contiguïté restent suspectes. La commande `list` n’écrit rien.

## Corpus FAT indépendant

Installer FATtools==1.1.23 et hexdump==3.3 dans un environnement Python isolé. Après compilation, exécuter `python fixtures/check_fat.py target/release/monthe.exe` sous Windows ou `python fixtures/check_fat.py target/release/monthe` sous Linux. Prévoir 128 Mio temporaires. Le script crée uniquement des images neuves.

## Analyse approfondie, export et imagerie

- `monthe scan-image image.img [après] --json` cherche JPEG, PNG, PDF, ZIP, DOCX, XLSX, GIF et MP4. Les pages contiennent au plus 500 résultats. La validation porte sur la structure. Un résultat partiel ne garantit pas un fichier exploitable.
- `monthe recover image.img quick 1 dossier --json` recalcule la liste et exporte le premier fichier. Utiliser deep pour les signatures. Garder la même source entre liste et export. Une copie vérifiée peut contenir un fichier partiel ou suspect. Ne jamais exécuter un fichier récupéré.
- `monthe image image.img dossier --json` exige un répertoire vide sur un autre disque physique et environ deux fois la capacité source libre. Les segments et cartes restent sur la destination. Après interruption, ajouter --resume avec les mêmes chemins. Vérifier report.json, la couverture et le SHA-256. Le code 3 et incomplete.raw signalent des secteurs illisibles remplis de zéros. Arrêter en cas de bruit mécanique ou d’erreurs répétées. Le logiciel ne remplace pas un bloqueur matériel.
- Pour rejouer le corpus de signatures avec pypdf 6.21.4, lancer `python fixtures/check_signatures.py target/release/monthe.exe`. Sous Linux, omettre .exe. Voir [limites et preuves](docs/sprints/SPRINT_03.md).

## Corpus NTFS et EXT4

Sur Windows, installer le générateur mke2fs et placer les bibliothèques DiscUtils.Core, DiscUtils.Streams et DiscUtils.Ntfs 0.16.13 (netstandard2.0) sous tmp/l4. Les scripts créent des images dans des répertoires temporaires neufs, sans monter de disque. Si nécessaire, indiquer le fichier mke2fs.conf dans MKE2FS_CONFIG.

```powershell
npm install --prefix tmp/l4 --ignore-scripts ext2fs@4.2.5
$env:NODE_PATH="$pwd/tmp/l4/node_modules"
$ext1=node fixtures/make_ext.cjs 1024
$ext4=node fixtures/make_ext.cjs 4096
$ntfs=pwsh fixtures/make_ntfs.ps1 tmp/l4   # PowerShell 7 requis
python fixtures/check_l4.py target/release/monthe.exe $ext1 $ext4 $ntfs
```

Voir [compatibilité](docs/project/COMPATIBILITY.md). Les images générées sont conservées pour les essais de l’interface.

## Application de bureau / Desktop

Avec Node.js 24, Rust stable, les outils C++ MSVC et WebView2, depuis apps/desktop, utiliser les commandes suivantes. Les tests d’interface utilisent Chrome installé localement. Lancer l’application depuis un compte standard.

```sh
npm ci
npm run build
npm test
cargo test --manifest-path src-tauri/Cargo.toml
cargo run --manifest-path src-tauri/Cargo.toml
```

Use a standard account. Choose **Manage storage** and open a RAW image. Read the diagnosis before browsing. Pick another physical disk for export. Reopen the same source to resume a saved scan. Sessions store local metadata, including file names. Erasure is a simulation only.
