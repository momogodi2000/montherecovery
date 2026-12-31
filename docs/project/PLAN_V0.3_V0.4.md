# Monthe Recovery : finir la 0.3.0, puis réaliser la 0.4.0
### Plan d'exécution autonome, utilisable par tout agent IA sans connaissance préalable

Rédigé le 26/12/2026. État de départ : branche `main`, commit `65e02cf`.

---

## 0. Contexte

Le propriétaire a fourni un « Master Engineering Prompt » (feuille de route 0.3.0 → 1.0.0) : suite de récupération, diagnostic et maintenance des supports, Windows et Linux, design non générique, vraie communication avec le système, supports clairement identifiés (nom, capacité, espace libre), erreurs de droits expliquées, paquets Windows et Linux dans `dist-release/`. Plaintes d'origine : « je ne sais pas quel support est quel support », « on me dit que je n'ai pas le droit », « le design est trop IA et laid ».

Décisions prises le 26/12/2026 :
- Périmètre : **0.3.0 puis 0.4.0**. Les versions 0.5 à 1.0 restent en feuille de route (§7).
- **Formatage réel activé pour les supports amovibles seulement.** Le propriétaire sait que les données formatées sont perdues et que rien n'est validé sur vrai matériel. **L'effacement réel reste désactivé.**

---

## 1. Manuel de l'agent (à lire en entier avant toute action)

### 1.1 Projet
- Racine : `E:\IT Project\montherecovery` (Windows 11 x64). Dépôt : `github.com/momogodi2000/montherecovery`, branche `main`, **public**.
- Licence GPL-3.0-or-later (guides CC BY 4.0, marque séparée). Auteur : ING. MOMO GODI YVAN ; éditeur : ETS MONTHE NETWORK, Yaoundé. Contact public : `yvangodimomo@gmail.com`, `monthenetwork.com`. **Jamais de téléphone publié.** Ne rien inventer (RCCM, NIU, adresse, boîte `security@`). Ne pas publier l'adresse de compte de session.
- Cahier de référence : six PDF dans `docs/` et `docs/Monthe_core_prototype.zip` (ne jamais les modifier). Exigences suivies dans `docs/project/TRACEABILITY_MATRIX.md`.

### 1.2 Carte du code (signatures utiles)
| Chemin | Rôle et points d'entrée |
|---|---|
| `crates/platform` | **Seul endroit autorisé pour `unsafe`** (avec `// SAFETY:`). `lib.rs` : `Disk`, `PartitionInfo`, `inventory()`, `health(id)`, `Awake`, `standard_account()`, `lower_worker_priority()`. `volumes.rs` : `volume_details(&[Disk]) -> Vec<VolumeDetail{disk,partition,label,fs,size,free,mounts}>`. `windows_inventory.rs` (WMI Storage), `linux_inventory.rs` (sysfs, mountinfo). `windows_channel.rs` / `linux_channel.rs` : `launch_reader()`, `connect_reader()` (tube nommé ou socket Unix, élévation UAC/pkexec, vérification du chemin et du pair). `sandbox.rs` |
| `crates/block-io` | `BlockSource` (`len`, `sector_size`, `read_at`, `check`), `ImageSource`, `inventory::{list, DeviceSource}`, `cache::CachedSource`, `files::free_runs` |
| `crates/partition` | `read_mbr`, `check_gpt`, `volumes(src)`, `probe::{probe, FsKind, advice}` |
| `crates/fs-{fat,exfat,ntfs,ext}` | Lecture des systèmes de fichiers ; chacun a `free(src)` (zones libres) |
| `crates/carving` | `TYPES`, `scan_selected`, `scan_within(src, window, start, types, ranges, emit, checkpoint)`, `carve` ; validateurs dans `containers.rs`, `archive.rs`, `document.rs`, `media.rs` |
| `crates/recovery-core` | `diagnose`, `quick`, `export`, `manifest`, `image::{create, create_with, Report}`, `free::ranges`, `errors::{code, guidance, Guidance}`, `settings::Settings`, `journal` |
| `crates/evidence` | SQLite : `Store::{open, create, restrict, jobs, checked, page_sorted, summary, folders, selected, preview_sample, delete}`, `fingerprint`, rapports |
| `crates/reader` | Assistant élevé en lecture seule : `Command{Inventory, Open, Read, …}`, `Identity`, `Devices`, `Session`, `client` |
| `crates/preview`, `crates/ipc`, `crates/sanitize`, `crates/storage-manager` | Aperçu isolé ; trames bornées (`Envelope`, `Sequence`) ; refus et effacement (`sanitize::engine::refusals`) ; migration |
| `crates/privileged-helper` | Binaire `monthe-eraser`. `lib.rs` : `Backend`, `Opened{writable}`, `Session` (plan → confirmation → jeton → exécution), `writes_format`. `format.rs` : `Format{target,filesystem,label}`, `phrase()`, `check()`, `format_block_device` (Linux). `device.rs` : `Devices`. `image.rs`. Features : `device-format`, `device-write` (désactivées par défaut) |
| `crates/cli` | Binaire `monthe` (paquet `cli`) |
| `apps/desktop/src` | React 19 + TS : `App.tsx`, `Home.tsx`, `Drives.tsx`, `Results.tsx`, `Types.tsx`, `Settings.tsx`, `History.tsx`, `Format.tsx`, `Erase.tsx`, `Migration.tsx`, `Diagnosis.tsx`, `About.tsx`, `Onboarding.tsx`, `api.ts` (`rpc(cmd, params)`), `style.css` |
| `apps/desktop/src-tauri` | **Espace Cargo séparé.** `main.rs` : enum `Command` (une seule commande Tauri `request`, enveloppe `{v,id,cmd,params}`), `list_devices`, `device_name`, `Desktop::{reader, select, unlock, start}` ; `operations.rs`, `preview.rs` |
| `apps/desktop/tests` | `layout.mjs` (interface avec IPC simulée), `capture.mjs` (application réelle, masque les disques), `smoke.mjs` |
| `installer/windows/monthe.iss`, `installer/linux/*.policy` | Inno Setup ; polkit |
| `fixtures/` | `virtual_read.{sh,ps1}`, `virtual_write.sh` (loop), `installer_test.ps1`, `deb_test.sh`, `check_*.py`, `generate.py`, `bench.py`, `measure.py` |
| `scripts/` | `build_installer.py`, `sbom.py [sortie]`, `checksums.py [dossier]`, `build_pdfs.mjs`, `notices.py`, `demo_image.py`, `pick_file.ps1` (**aucun n'a de `--help` : l'argument devient un nom de fichier**) |
| `.github/workflows` | `quality.yml` (rust win+ubuntu, audit, desktop, package-linux), `release.yml` |

### 1.3 Commandes
Shell Git Bash. Toujours `export PATH="$HOME/.cargo/bin:$PATH"` et `< /dev/null` sur cargo.
```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked                      # 100 réussis au départ
cargo test -p privileged-helper --locked --features device-write,device-format
cargo clippy --workspace --exclude evidence --exclude cli --all-targets --target x86_64-unknown-linux-gnu --locked -- -D warnings
cargo fmt|clippy|test --manifest-path apps/desktop/src-tauri/Cargo.toml
cd apps/desktop && npm ci && npm run build && npm test && npx prettier --check src tests
npm run tauri build -- --no-bundle
node tests/capture.mjs src-tauri/target/release/monthe-recovery.exe <image.img> <sortie>
python scripts/demo_image.py ...        # image de démonstration
python scripts/build_installer.py       # dist-release/Monthe-Recovery-X.Y.Z-windows-x64-setup.exe
python scripts/sbom.py && python scripts/checksums.py
```

### 1.4 Limites de cette machine
- Pas de WSL, Docker, pwsh 7, `gh`, poppler, psutil. Un seul disque interne (système) et une clé USB `D:` (format non reconnu, contenu inconnu : **ne jamais y écrire**).
- Le `.deb` ne se construit qu'en CI. Les journaux CI demandent une connexion : une étape CI doit signaler ses échecs par des annotations `::error::`.
- GitHub coupe parfois la connexion : réessayer le push et attendre.
- Personne d'autre que le propriétaire ne peut cliquer une fenêtre UAC.
- `capture.mjs` refuse de tourner si un historique existe ; supprimer seulement ce que l'on a créé (`%LOCALAPPDATA%\MontheRecovery\config.toml`).

### 1.5 Règles de sécurité (priment sur toute tâche)
1. Aucune écriture sur un disque physique par un agent ou un test. Essais destructifs sur images, loop ou VHD **créés par le script lui-même**, gardés par `GITHUB_ACTIONS == true`.
2. Sources ouvertes en lecture seule ; jamais d'export vers le disque source.
3. Toute donnée lue d'un support est hostile : arithmétique vérifiée, bornes, pas d'allocation selon une taille déclarée, pas de récursion non bornée.
4. Pas de réseau, télémétrie, compte. Fonctionne hors ligne.
5. FR **et** EN pour chaque texte ; chaque erreur a code, message, action sûre.
6. Ne jamais déclarer un essai, une capture, une mesure ou une validation qui n'a pas eu lieu.
7. Effacement réel compilé hors des paquets livrés. Formatage réel : uniquement dans les limites du lot A6.
8. Pas de Release publique, pas de force push, pas de copie du projet, pas de suppression hors artefacts périmés (corbeille).

### 1.6 Style d'interface (ne pas régresser)
Charte : bleu nuit `#052651` (rail), bleu `#05488C` (actions), or `#F89E14` (espace utilisé et « vous êtes ici » seulement), rouge `#B42318` (destructif). Montserrat titres, Inter texte, chiffres tabulaires. Variables dans `style.css`, thèmes clair/sombre. Interdits : dégradés, cartes identiques répétées, étiquettes en capitales, métadonnées jointes par « · », animations décoratives. Vérifier à 1180, 820, 580, 390, 320 px sans défilement horizontal, focus visible, nom accessible sur chaque contrôle.

### 1.7 Coordination entre agents
- **Premier geste du premier agent (lot A0)** : copier ce fichier dans `docs/project/PLAN_V0.3_V0.4.md` et créer `AGENTS.md` à la racine qui y renvoie. La copie du dépôt fait foi ensuite.
- Un lot = un agent = un commit (ou quelques-uns) sur `main`. Avant de commencer : `git pull`, lire le tableau d'état (§6), inscrire « en cours + date » et pousser.
- Lots parallélisables seulement s'ils ne touchent pas les mêmes fichiers (voir colonne « Fichiers » du §6). `App.tsx`, `main.rs` (bureau), `style.css`, `api.ts` sont des points de conflit : un seul agent à la fois.
- Fin de lot : commandes §1.3 vertes, documents mis à jour, commit, push, CI vérifiée, case cochée avec le commit et ce qui **n'a pas** été vérifié.
- Messages de commit terminés par la ligne `Co-Authored-By` du modèle utilisé.
- Bloqué : noter la cause et ce qui a été essayé dans §6, passer au lot suivant indépendant. Décision d'architecture majeure ou action irréversible : demander au propriétaire.

---

## 2. Déjà fait (ne pas refaire)
Nouveau design ; liste des supports (modèle, lettres, capacité, espace libre, noms et formats des volumes, barre à l'échelle, santé Windows) ; demande d'autorisation automatique sur refus ; écran Réglages et thème ; résultats par type, vitesse et temps restant ; scan d'espace libre (FAT32, exFAT, NTFS, EXT4) ; RAR 4 et 5 ; filtre par dossier ; keep awake Windows et Linux ; `format_block_device` Linux essayé sur loop en CI ; installateur Windows 0.3.0 ; anciens paquets 0.1.0 et 0.2.0 à la corbeille ; CI #20 verte (`65d57ca`).

Manquant au départ : `.deb` absent de `dist-release/`.

---

## 3. Phase A : finir la 0.3.0

### A0. Passation
Copier le plan dans le dépôt, créer `AGENTS.md`, commit, push.
**Fini quand** : les deux fichiers sont sur `main`.

### A1. Paquet Linux dans `dist-release/`
Artefact CI `monthe-recovery-linux-x64` (`.deb`, AppImage, `SHA256SUMS`, ~90 Mo) de la dernière exécution verte. La connexion GitHub est nécessaire : le propriétaire le télécharge dans `~/Downloads` (ou connecte le navigateur). N'extraire que dans un dossier neuf, vérifier les sommes, copier `.deb` et AppImage à la racine de `dist-release/`, relancer `python scripts/checksums.py`. Refaire à la fin des phases A et B.
**Fini quand** : `dist-release/` contient `.deb`, AppImage, installateur et `SHA256SUMS` exacts.

### A2. Explorateur de résultats à trois panneaux
Fichiers : nouveau `src/explorer/{Explorer,Tree,FileList,Inspector,StatusBar}.tsx` remplaçant `Results.tsx` ; `style.css` ; `crates/evidence` si une requête manque.
- Gauche : arborescence (`list_folders`), types (`summary`), filtres « supprimés » et « trouvés par signature » (ajouter les paramètres à `page_sorted`, liste fixe de clauses SQL, jamais de texte du client dans le SQL).
- Centre : liste virtualisée maison (hauteur de ligne fixe), chargement par pages de 500 au défilement ; colonnes nom, extension, taille, chemin, date, état ; tri ; sélection Ctrl/Maj et clavier ; menu contextuel (aperçu, sélectionner le dossier, exporter).
- Droite : aperçu (`preview`), métadonnées, état et raison.
- Bas : progression, sélection, espace nécessaire, export, rapports.
- Séparateurs déplaçables au clavier aussi, largeurs gardées dans `localStorage`, repli en colonne sous 900 px.
**Fini quand** : `layout.mjs` couvre redimensionnement, sélection multiple et 10 000 lignes simulées (moins de 200 lignes dans le DOM) ; capture réelle vérifiée.

### A3. Fiche support et branchement à chaud
Fichiers : `crates/platform` (`volumes.rs`, inventaires, nouveau `hotplug.rs`), `list_devices` dans `main.rs`, `Drives.tsx`, `api.ts`.
- Ajouter à la sortie (jamais à `Disk`, qui sert d'identité : l'espace libre ne doit pas provoquer `IDENTITY_CHANGED`) : numéro de série, média HDD/SSD/NVMe/SD, table GPT/MBR, espace non alloué, lecture seule.
- Donnée absente = « non disponible » avec la raison.
- Événements : Windows `CM_Register_Notification`, Linux socket netlink udev ; émettre `drives-changed` ; aucune minuterie.
- Support retiré pendant une analyse : état `interrupted`, message `DEVICE_GONE`, aucune perte des résultats.
**Fini quand** : tests des parseurs sur données construites ; `live_volumes` (ignoré) exécuté sur ce PC ; retrait simulé testé avec une source qui échoue.

### A4. Permissions expliquées
Fichiers : `recovery-core/src/errors.rs`, `main.rs` (réponse d'erreur), nouveau `src/ErrorPanel.tsx`.
Réponse : cause, opération, niveau d'accès requis, solution, « Réessayer », détail technique (code natif `raw_os_error`, sans chemin ni nom de fichier). Distinguer : refus UAC/polkit, assistant absent (AppImage ou copie non installée), verrouillé par un autre programme, protégé en écriture, chiffré, support retiré.
**Fini quand** : un test par code ; `layout.mjs` vérifie « Réessayer ».

### A5. Santé du disque (SMART, NVMe) et keep awake visible
Fichiers : `crates/platform` (nouveau `smart.rs`), `crates/reader` (commande `Health`, sans paramètre libre), `main.rs`, `Drives.tsx`, `settings.rs`.
- Linux : ioctl admin NVMe (page de journal 0x02) et SG_IO ATA SMART READ DATA, lecture seule, exécutés par l'assistant élevé. Windows : `MSFT_StorageReliabilityCounter` (élevé) puis `HealthStatus`.
- États : sans anomalie / avertissement / critique / indéterminé / non fourni. Absence de SMART ≠ bonne santé.
- Keep awake : indicateur pendant l'opération, réglage pour le désactiver, appliqué aussi à export, image, migration, formatage.
**Fini quand** : parseurs testés sur tampons construits, y compris tronqués ; la CI loop confirme « non fourni » sans erreur.

### A6. Formatage réel des supports amovibles (**destructif, suivre à la lettre**)
Fichiers : `crates/privileged-helper` (`Cargo.toml`, `main.rs`, `lib.rs`, `device.rs`, `format.rs`), `platform/*_channel.rs`, `main.rs` bureau, `Format.tsx`, `monthe.iss`, `tauri.conf.json`/bundle deb, `quality.yml`.
1. Features : `device-format` apporte l'inventaire (`block-io`) ; l'effacement exige toujours `device-write`. Test : avec `device-format` seul, `Execute` d'un plan d'effacement sur `disk:` reste refusé (`DEVICE_ERASE_DISABLED`).
2. Refus, tous vérifiés dans l'assistant élevé (jamais seulement dans l'UI) : bus autre que USB/SD/MMC ; disque système ou de démarrage ; lecture seule ; swap ou fichier d'échange ; contient l'application ou ses données ; analyse ou export en cours ; identité ambiguë. Un disque dur USB compte comme amovible : l'écrire à l'écran.
3. Identité (modèle, série, taille, bus, lettres) relue **juste avant** l'exécution ; jeton à usage unique, 120 s.
4. Confirmation : écran montrant nom, capacité, lettres, volumes et espace utilisé ; saisie `FORMATER <NOM>` ; seconde confirmation. Volume non reconnu : avertissement « récupérez d'abord vos fichiers ».
5. Windows : `%SystemRoot%\System32\format.com` (chemin résolu par l'API), arguments fixes `X: /FS:{FAT32|exFAT|NTFS} /V:LABEL /Q /Y`, lettre validée `^[A-Z]:$` provenant de l'inventaire. Linux : `format_block_device` existant. Aucun shell, environnement vidé.
6. `launch_writer()` sur le modèle de `launch_reader()` (chemin installé obligatoire, pair vérifié) ; `monthe-eraser` construit avec `--features device-format` seul, ajouté à `monthe.iss` et au `.deb` avec sa règle polkit.
7. Essais CI : loop Linux ; nouveau `fixtures/virtual_format.ps1` créant un VHD. La dérogation « disque virtuel = amovible » n'existe qu'en `#[cfg(test)]`. Tests de refus : disque système, disque fixe, identité changée, jeton rejoué ou expiré, étiquette hostile.
8. Corriger tous les textes « formatage désactivé » : `Format.tsx`, `monthe.iss` (SecurityText), EULA et avertissement (`docs/legal`, FR/EN), README, guides, THREAT_MODEL, HARDWARE_VALIDATION, notes de version.
**Fini quand** : CI verte sur les deux systèmes avec les essais virtuels ; aucune exécution sur un disque physique ; le rapport écrit « non essayé sur une vraie clé ».

### A7. Matrice système et documents 0.3.0
`docs/technical/SYSTEM_MATRIX.md` (module, fonction, niveau fichier/volume/bloc/périphérique, API Windows, API Linux, privilèges, lecture/écriture, risques, protections, tests, limites, statut) ; mettre à jour AUDIT, THREAT_MODEL, QA_REPORT, COMPLETION_REPORT ; créer `CHANGELOG.md` ; notes, guides FR/EN, PDF (`node scripts/build_pdfs.mjs`), captures ; installateur ; `dist-release/` (A1).

---

## 4. Phase B : 0.4.0, récupération avancée

### B1. Partitions perdues (`crates/partition`, `diagnose.rs`, UI)
Balayer aux alignements (1 Mio, puis piste 63, puis secteur en option) les secteurs d'amorçage FAT/exFAT/NTFS, superblocs ext et la GPT de secours ; valider les géométries et les chevauchements ; lister des propositions analysables comme volumes. **Aucune écriture de table.** Tests : images dont la table est effacée ou corrompue.

### B2. Images et secteurs illisibles (`recovery-core/src/image.rs`)
Première passe par grands blocs en sautant les erreurs, puis reprise fine avec essais limités ; carte des zones (bon, lent, illisible, non lu) persistée et reprenable ; vue graphique ; conseil « faire une image d'abord » si santé mauvaise. Tests : source à erreurs injectées.

### B3. Restauration d'image vers fichier
Disque vers image (existant) et image vers fichier RAW vérifié par empreinte. **Clonage ou restauration vers un disque physique : hors accord, noter « non implémenté ».**

### B4. Carving avancé (`crates/carving`)
WebP, TIFF, GZIP, PPTX, MP3, FLAC, MOV, MKV, ELF, PE, un validateur de structure chacun (ne jamais exécuter un fichier). Signatures personnalisées : fichier TOML borné (en-tête, fin, taille maximale), validé à l'import. Fuzz : test d'entrées aléatoires sur chaque validateur + job `cargo-fuzz` court en CI Linux. `check_signatures.py` étendu.

### B5. Indicateur de récupérabilité (`evidence`, `Inspector.tsx`)
Critères observés (métadonnées présentes, blocs réalloués à un autre fichier, fragmentation, erreurs de lecture, TRIM probable sur SSD) affichés en mots ; **aucun pourcentage inventé**. Migration de schéma avec sauvegarde de `sessions.db`.

### B6. Sessions
Export et import (JSON versionné, borné, validé) ; détection d'un support modifié depuis l'analyse ; jamais de reprise sur un autre support.

### B7. Livraison 0.4.0
Version partout (`Cargo.toml`, `package.json` et lock, `src-tauri/Cargo.toml`, `tauri.conf.json`, `sbom.py`, pied de `App.tsx`), `measure.py`/`bench.py` avant-après dans `PERFORMANCE.md` (si l'outil manque, le dire), documents, paquets, rapport final en statuts : TERMINÉ ET VÉRIFIÉ / IMPLÉMENTÉ, TESTS RESTANTS / PARTIEL / NON IMPLÉMENTÉ / BLOQUÉ / NON APPLICABLE.

---

## 5. Vérification
Par lot : §1.3 complet, `capture.mjs` sur l'application réelle pour tout changement d'interface (regarder les images), push, CI verte. Fin de phase : `installer_test.ps1` en CI, `deb_test.sh`, sommes de contrôle relues.

Restera non vérifiable ici et sera écrit comme tel : formatage d'une vraie clé, UAC cliqué, bureau Linux réel, SMART sur matériel varié, supports 4Kn réels, audit de sécurité indépendant, signature des paquets.

---

## 6. Tableau d'état (à tenir à jour)
| Lot | Dépend de | Fichiers chauds | État | Commit | Non vérifié |
|---|---|---|---|---|---|
| A0 | – | docs, AGENTS.md | fait (26/12/2026) | voir `git log AGENTS.md` | – |
| A1 | CI verte, propriétaire | dist-release | bloqué : zip absent de `~/Downloads` (26/12/2026) | | |
| A2 | A0 | explorer/, style, evidence | fait (26/12/2026) : trois panneaux, liste virtualisée, filtre « supprimés » | voir `git log apps/desktop/src/explorer` | filtre « trouvés par signature » (chaque analyse est d'un seul mode), export depuis le menu contextuel, Linux réel |
| A3 | A2 | platform, main.rs, Drives | fait (26/12/2026) : série, média, table, non alloué, détection à chaud, retrait = analyse interrompue et reprenable | voir `git log crates/platform` | branchement/retrait physique réel, Linux réel (netlink compilé seulement) |
| A4 | A3 | errors.rs, main.rs, ErrorPanel | fait (26/12/2026) : cause, opération, accès, solution, réessayer, code système | voir `git log apps/desktop/src/ErrorPanel.tsx` | fenêtre UAC réelle refusée, polkit réel, volume chiffré (aucun code dédié) |
| A5 | A3 | platform, reader, main.rs | fait (26/12/2026) : SMART/NVMe en lecture seule à la demande, réglage anti-veille | voir `git log crates/platform/src/smart.rs` | aucune lecture sur matériel réel (demande une élévation), requête WMI des compteurs, ioctl Linux (compilés seulement) ; pas d'indicateur visuel de veille pendant l'opération ; CI loop non vérifiée pour « non fourni » |
| A6 | A4 | privileged-helper, channel, installer, CI | fait (26/12/2026) : `monthe-formatter`, refus, double confirmation, essai VHD en CI ; résultat CI à vérifier | voir `git log crates/privileged-helper/src/removable.rs` | aucune vraie clé, UAC/polkit réel, Linux de bout en bout (seul `mkfs` sur loop) ; CGU/EULA non revues par un juriste |
| A7 | A2–A6 | docs | fait (26/12/2026) : matrice, CHANGELOG, rapports, captures, PDF ; `.deb` toujours absent (A1) | voir `git log CHANGELOG.md` | AUDIT et THREAT_MODEL seulement complétés, pas réécrits |
| B1 | A7 | partition, diagnose | fait (26/12/2026) : `partition::lost`, recherche à 63 secteurs et chaque Mio, sans écriture | voir `git log crates/partition/src/lost.rs` | secteur par secteur non proposé ; GPT de secours déjà lue avant ; diagnostic limité aux 2 premiers Gio ; aucun essai sur disque réel |
| B2 | A7 | image.rs, UI | fait (27/12/2026) : seconde passe par blocs puis secteurs, résultat persisté, carte lu/lent/illisible | voir `git log crates/recovery-core/src/image.rs` | la carte n’apparaît qu’à la fin ; aucun disque abîmé réel |
| B3 | B2 | recovery-core | couvert par l’image existante (une image prise comme source donne un RAW vérifié par SHA-256) ; clonage vers un disque non implémenté | — | aucun écran « restaurer » distinct |
| B4 | A7 | carving | fait (27/12/2026) : WebP, TIFF, GZIP, PPTX, MP3 (avec ID3), MOV, MKV/WebM, ELF, PE, `signatures.toml`, essai sur entrées aléatoires | voir `git log crates/carving` | FLAC et job cargo-fuzz non faits ; fichiers synthétiques seulement |
| B5 | A2 | evidence, explorer | fait (27/12/2026) : constats (morceaux, place reprise, TRIM), sans pourcentage ni changement de schéma | voir `git log crates/evidence` | erreurs de lecture par fichier non enregistrées |
| B6 | B5 | evidence | fait (27/12/2026) : export et import JSON borné ; l’empreinte du support reste exigée | voir `git log crates/evidence/src/transfer.rs` | boîtes de dialogue non cliquées |
| B7 | tous | versions, docs, dist-release | à faire | | |

## 7. Feuille de route au-delà (ne pas commencer sans accord)
0.5 partitions (création, redimensionnement), diagnostic de surface, capacités falsifiées, benchmarks, analyse d'espace. 0.6 effacement et sanitisation, investigation numérique, vue hexadécimale, sécurité USB, volumes chiffrés (sans contournement). 0.7 sauvegarde et réparation de fichiers. 0.8 CLI étendue, SDK, mode ingénierie et traces système, support bootable. 0.9 audit, fuzz, matériel. 1.0 version stable.


## Maintenance locale — budget disque Rust — 29 décembre 2026

Codex, tâche demandée par le propriétaire, distincte des sprints fonctionnels : profils dev économes en disque et consignes persistantes. Aucun code métier, base, dépendance ou profil release modifié. Vérification : cargo metadata --offline --frozen --no-deps --format-version 1 réussi dans les trois workspaces ; analyse TOML confirmant que seuls debug/incremental du profil dev changent ; SHA-256 des trois Cargo.lock inchangés ; git diff --check réussi dans les deux dépôts. Aucun build complet, test applicatif ni nettoyage lancé ; aucune mesure de gain sur les futures compilations. Les validations fonctionnelles des sprints ne sont pas clôturées par cette maintenance. Travail local, sans publication distante.

## Portail officiel — 31 décembre 2026
En cours : intégration demandée par le propriétaire du portail monthenetwork.com pour les téléchargements, vérifications de mises à jour facultatives et dons traités côté serveur. Cette demande autorise uniquement ces appels réseau ; récupération hors ligne et données locales préservées. Fichiers : interface desktop, commande d’ouverture du portail, CSP, documentation. Aucun test sur disque physique. Validation et limites à compléter.


## 0.5.0 — 31 décembre 2026 : blocages Windows, installateur, mises à jour

Demande du propriétaire. Corrigé : l'assistant de lecture s'arrêtait après 60 s d'inactivité ; une
erreur de secteur fermait le support ; l'export lançait PowerShell plusieurs fois par fichier ;
élévation avec un autre compte administrateur ; formatage sans limite de temps ; liste des supports
vidée par un lecteur sans média. Ajouté : vérification et téléchargement signés des mises à jour,
refus de retour en arrière dans l'installateur. Non vérifié : tout ce qui demande l'élévation ou du
matériel réel (UAC, lecture et formatage d'une vraie clé, secteurs abîmés, installation), Linux
(ni compilé ni exécuté sur ce poste). Travail local, sans commit ni publication.
Ajout du même jour (propriétaire) : écrans de don et d'assistance, envois sur action seulement.
