# Architecture cible et réalisée

## Frontières et données
D3 p. 3–6, 15–16 (SAFE-01, REC-01, SEC-02). CLI et Tauri/React/TypeScript en compte standard appellent un service Rust local. Les images utilisent les droits ordinaires. L’assistant de lecture temporaire accepte un identifiant inventorié, une position et une taille bornée. Windows prévoit SetupAPI, DeviceIoControl, volumes et extensions, UAC et canal nommé restreint. Linux prévoit sysfs, udev, mountinfo, couches LVM, polkit et socket privé. L’identité associe modèle, série disponible, taille, secteurs et empreinte de métadonnées. Refuser toute ambiguïté sensible.

BlockSource expose longueur, secteur et lecture à position. Partition vérifie MBR, GPT et secours avant le sondage des volumes. FileSystem expose sondage, liste, métadonnées et extents. recovery-core fusionne les candidats. RecoverySink réserve sur un autre disque, écrit temporairement, contrôle et publie sans écraser. Les rapports relèvent d’evidence. storage-manager inventorie puis compare la sauvegarde avant restauration. sanitize isole la machine d’états de l’assistant d’écriture.

## Algorithmes
D3 p. 13–14 (REC-02–04, IMG-01–03). Après échec des tables, sonder les positions usuelles. FAT32 compare les copies et borne les chaînes 28 bits avec détection de cycle. Toute hypothèse de contiguïté après suppression exige des clusters libres et une validation. exFAT contrôle zones de démarrage, bitmap et ensembles. NTFS contrôle FILE, fixups et listes de zones. EXT4 contrôle fonctions incompatibles, sommes et profondeur. Refuser une fonction inconnue. La recherche multi-motifs recouvre les fenêtres de la longueur maximale moins un octet, vérifie segments JPEG, CRC PNG, références PDF et répertoire ZIP borné. Pour les secteurs difficiles, passer des gros aux petits blocs, limiter les essais et consigner les trous remplis de zéros. Signaler une image incomplète.

## Persistance et protocole
D2 p. 10–11 et D3 p. 9–12 (DAT-01–02, PERF-01–05, UX-04). SQLite privé versionné par user_version, un écrivain et transactions courtes. sources(fingerprint, geometry JSON) alimente jobs(kind, state, source_id, created_at). Suppression en cascade de checkpoints(offset, version), candidates(offset, ext, name, extents JSON, status), events(timestamp, code) et reports(digest). Unicité job/offset/ext, index job/status/id. Aucun contenu récupéré en base.

IPC v1 local typé avec id, cmd et params. Refuser version inconnue et taille excessive. list_devices, probe, start_scan, pause_job, resume_job, cancel_job, list_candidates (curseur, limite 500), export_selection, create_migration_plan, request_erase_plan et confirm_erase_plan. Progression en octets avec compteurs candidats/erreurs, événements bornés et erreurs conservées. Erreurs avec code, message et action pour ACCESS_DENIED, DEVICE_GONE, IDENTITY_CHANGED, OUT_OF_BOUNDS, UNSUPPORTED_FEATURE, DEST_SAME_DISK, NO_SPACE et HASH_MISMATCH.

D3 p. 7–8, 15–18 (SAFE-02–06, VER-01–04). Plan figé, phrase exacte, jeton à usage unique expirant, verrou et nouvelle lecture d’identité. Une coupure laisse un état indéterminé. Seule la relecture intégrale sans différence ni erreur autorise le succès. Aucun assistant d’écriture installé avant J4.

## Réalisation au 26 décembre 2026
| Composant | Rôle |
|---|---|
| block-io, partition | Lecture bornée, inventaire, MBR/GPT, sondage |
| fs-fat, fs-exfat, fs-ntfs, fs-ext, carving | Lecteurs et signatures |
| recovery-core | Diagnostic, export, image, réglages, journal, erreurs |
| evidence | Sessions SQLite (schéma 2), aperçu, rapports |
| storage-manager | Migration reprise par journal |
| sanitize, privileged-helper | Plan, refus, exécution et relecture ; assistant d’écriture séparé |
| cli, apps/desktop | Ligne de commande ; React et commandes Tauri typées |

Écarts avec D3 : pas d’assistant de lecture élevé ; l’assistant d’écriture parle en lignes JSON sur son entrée standard, sans canal nommé, socket, UAC ni polkit ; écriture sur périphérique derrière la fonction de compilation `device-write`, désactivée ; aperçu sans processus décodeur séparé. L’application de bureau ne contient que la planification simulée de l’effacement.
