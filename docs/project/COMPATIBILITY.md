# Matrice de compatibilité observée

Les résultats ci-dessous couvrent des fichiers images. Les essais Rust, FAT et signatures passent sous Windows et Linux x64 en CI ; le corpus NTFS/EXT4 (check_l4) n’a été exécuté que sous Windows. Les essais sur clé physique et installation propre restent à effectuer. D1 p. 7–8, STO-10 à STO-14. Les empreintes prouvent la concordance avec les témoins du corpus.

| Format | Preuve | Limites |
|---|---|---|
| MBR / GPT | L1 et L4, partitions primaires et secours GPT synthétique | Pas de partitions étendues ni réparation |
| FAT32 / exFAT | L2, 6/6 SHA-256 sur FATtools | Hypothèses de contiguïté suspectes, limites de chaînes et de dossiers, exFAT à une FAT |
| EXT4 | L4, 12/12 SHA-256 avec et sans MBR | Pas de journal à rejouer, de répertoires indexés, de données inline, creuses ou chiffrées. Pas de récupération d’inodes effacés. Les liens symboliques sont ignorés. |
| NTFS | L4, 6/6 SHA-256 avec et sans MBR | Flux principal. Compression, listes d’attributs, flux creux et chiffrés non pris en charge. Les entrées supprimées sont suspectes. |
| JPEG, PNG, PDF, ZIP | L1 et L3, échantillons structurels | Aucune garantie de décodage, archives limitées et PDF à références classiques |
| GIF, MP4, DOCX, XLSX | carving/tests/formats.rs, octets synthétiques | Structure seulement, aucun fichier réel varié |
| LUKS, BitLocker, EXT2/3 | Détection d’en-tête uniquement | Aucun déchiffrement, export ou montage |

Une structure non prise en charge peut interrompre la liste du volume. Voir les rapports individuels pour les versions des outils et la portée des tests.
