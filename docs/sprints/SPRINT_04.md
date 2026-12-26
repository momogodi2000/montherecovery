# L4 · NTFS et EXT4 · S9–12

D1 p. 7, D2 p. 10, D3 p. 13–15 et D4 p. 11. Objectif STO-10, STO-12, REC-02/04, T01–02, T06. Lire sans pilote et permettre l’export sous Windows.

- [x] crates/fs-ext/src/lib.rs lit superbloc, descripteurs, inodes, répertoires, extents et pointeurs directs/indirects. Vérifier les CRC32C metadata_csum, la profondeur et les limites. Voir la [description des sommes du noyau Linux](https://www.kernel.org/doc/html/latest/filesystems/ext4/checksums.html).
- [x] crates/fs-ntfs/src/lib.rs suit les zones de la MFT, valide les enregistrements FILE et les fixups, suit les références parentes et mappe le flux DATA principal. Les données résidentes traversant une fin de secteur utilisent les octets originaux de la table de correction. Voir la [documentation MFT Microsoft](https://learn.microsoft.com/en-us/windows/win32/devnotes/master-file-table).
- [x] crates/recovery-core/src/quick.rs raccorde les lecteurs à list et recover. Les positions de partition sont reconverties en positions absolues. crates/block-io/src/files.rs formate les dates UTC.
- [~] Couverture Windows sur fichiers images, pas de clé USB physique exportée. Aucune écriture sur le disque analysé autorisée par le moteur.

## Recette Windows MSVC

Les 40 tests passent, dont sept nouveaux sous crates/fs-ext/src/tests.rs et crates/fs-ntfs/src/tests.rs. Formatage, check, Clippy strict, release et contrôle de compilation x86_64-unknown-linux-gnu réussis. Aucun essai Linux natif.

fixtures/make_ext.cjs crée une image avec mke2fs 1.47.2 et la peuple avec ext2fs 4.2.5 (Node). Le remplissage direct par -d du binaire Android échouait. Les répertoires sont en extents et les fichiers en pointeurs compatibles historiques. Les deux modes sont lus. fixtures/make_ntfs.ps1 utilise DiscUtils 0.16.13 avec marqueur de fin de secteur 55 AA fourni au formateur. Sans celui-ci le diagnostic reste inconnu.

fixtures/check_l4.py vérifie le binaire release sur EXT4 1 et 4 Kio et NTFS, chaque image seule puis encapsulée en MBR au LBA 2048. Pour chaque variante, fichier vide, texte de 15 octets et fichier imbriqué de 79 997 octets avec accents. 18/18 empreintes concordantes, décalages MBR exacts, images inchangées. 10/10 mutations rejetées, dont sommes incorrectes de superbloc, descripteur, inode, répertoire, fixup et exposant de taille MFT.

## Limites et suite

Se reporter à la matrice de compatibilité. Un disque physique seulement inventorié. J2 reste ouvert pour l’export interdisques et les cas non couverts. Travaux indépendants L5 — assistant bilingue, sessions SQLite et reprise.

## Complément du 26 décembre 2026
Essais de mutation NTFS et EXT4 ; diagnostic des volumes intégré à l’interface.
Résultats d’essais actuels et points ouverts : [état final](../project/FINAL_STATUS.md). Les critères de sortie exigeant Linux ou du matériel restent non démontrés.
