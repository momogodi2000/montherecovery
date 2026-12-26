# Guide de récupération avancée

## Ordre de travail
1. Cessez d’utiliser le support. 2. Si le disque est faible, **imagez-le d’abord** et travaillez sur l’image. 3. Analyse rapide. 4. Analyse profonde avec les seuls types utiles. 5. Exportez vers un autre disque. 6. Vérifiez.

## Supports
Une image donne des résultats reproductibles et ménage un disque défaillant. Un bloqueur d’écriture matériel est recommandé pour une démarche probatoire. L’identité (modèle, série, taille, secteurs) et une empreinte par échantillons sont revérifiées avant une reprise ; un échantillon ne prouve pas que les autres secteurs sont inchangés.

## Systèmes de fichiers
| Système | Analyse rapide | Limites |
|---|---|---|
| FAT32, exFAT | noms, dates, entrées supprimées | les fichiers supprimés sont supposés contigus : résultats suspects |
| NTFS | enregistrements MFT, données résidentes ou non | fichiers compressés ou chiffrés non décodés |
| EXT4 | inodes et répertoires de l’arbre actif | les entrées supprimées perdent généralement leurs extents |

Les tables MBR et GPT sont lues. RAID, LVM, volumes chiffrés et systèmes macOS ne sont pas pris en charge.

## Recherche par signatures
Les signatures sont contrôlées avec la structure du fichier (CRC, marqueurs, tailles de boîtes, sommes d’en-tête). La recherche suppose un fichier contigu : un fichier fragmenté sort partiel ou faux. Limite : 64 Mio par fichier. Par défaut tout le disque est parcouru : les fichiers existants apparaissent aussi ; choisissez **Espace libre seulement** pour ignorer l’espace alloué (FAT32, exFAT, NTFS, EXT4).

## Intégrité
L’export relit chaque copie, compare le SHA-256 puis écrit `SHA256SUMS`. L’imagerie consigne couverture et empreinte dans `report.json`. L’empreinte d’une source abîmée ne prouve que ce qui a été lu ; comparez avec une référence si vous en avez une.
