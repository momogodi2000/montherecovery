# Monthe Recovery : manuel utilisateur

Non signé, non validé sur matériel réel. Essayez-le d’abord sur des images et des copies de travail. Licence de ce guide : CC BY 4.0.

## Avant tout
- N’écrivez plus sur le support à récupérer. N’y installez rien et ne le formatez pas.
- Exportez toujours vers un **autre disque physique**. L’application refuse le disque source.
- Bruit mécanique ou erreurs répétées : arrêtez et confiez le disque à un laboratoire.
- Les données écrasées, ou effacées par TRIM sur un SSD, sont généralement perdues.

## Démarrage en cinq étapes
1. Arrêtez d’utiliser le support qui a perdu des fichiers.
2. Ouvrez **Monthe Recovery**, puis **Récupérer**.
3. Choisissez le support (ou une image) et lisez le diagnostic.
4. Lancez l’**analyse rapide** ; si les fichiers manquent, l’**analyse profonde**.
5. Cochez les fichiers et exportez-les vers un **autre** disque.

## Installation et premier lancement
Voir le guide [Windows](installation/windows.fr.md) ou [Linux](installation/linux.fr.md). Au premier lancement, un guide en dix étapes présente les précautions, les autorisations, les limites et quelques réglages. Il ne touche à aucun support. Il n’apparaît qu’une fois ; le manuel et les documents juridiques restent dans **À propos**.

## L’interface
- À gauche : **Accueil**, **Récupérer**, **Gérer un support**, **Effacer** (simulation), **Sessions**, **Réglages**, **À propos**. Alt+1 à Alt+7 les ouvrent.
- En haut : français ou anglais. Les couleurs suivent le thème clair ou sombre du système.

Sous Windows, lancez `Monthe-Recovery-0.5.0-windows-x64-setup.exe`. Sous Debian ou Ubuntu, installez le paquet avec `sudo apt install "./Monthe Recovery_0.5.0_amd64.deb"`. L’AppImage se lance sans installation après `chmod +x`, mais elle ne peut ni lire un disque physique ni formater : il faut le paquet installé.

## Choisir une source
- **Ouvrir une image RAW** : un fichier image secteur par secteur. Aucune autorisation particulière.
- **Supports connectés** (accueil) : chaque support avec son modèle, ses lettres ou points de montage, sa capacité, l’espace libre, le nom et le format des volumes, et une barre à l’échelle de ses partitions (l’or est l’espace utilisé ; les hachures signifient que le système ne sait pas). La liste est lue au démarrage, avec **Actualiser**, et quand vous revenez sur la fenêtre. **Retrouver des fichiers** ou **Examiner** ouvre le support ; si le système refuse, la demande d’autorisation apparaît d’elle-même. Un disque signalé en mauvais état doit d’abord être copié en image.
- **Autorisation** : lire un disque physique demande une autorisation système pour un petit assistant en lecture seule. Fonctionne uniquement avec l’application installée.

Lisez le diagnostic : lisible, incompatible, corrompu, chiffré, défaillant ou non détecté.

- **Fiche support** (**Détails du support**) : numéro de série, type (HDD, SSD, NVMe), table de partitions, espace non alloué. Une information que le système ne donne pas est signalée comme telle. La santé détaillée se lit à la demande, avec une autorisation.
- Brancher ou retirer un support actualise la liste. Si le support d’une analyse est retiré, les résultats déjà trouvés sont conservés et l’analyse se reprend.
- **Table de partitions perdue** : l’application cherche alors les volumes FAT32, exFAT, NTFS et EXT4 aux emplacements habituels et les lit sans rien écrire.

## Analyser
- **Analyse rapide** : lit le système de fichiers (FAT32, exFAT, NTFS, EXT4) ; noms et dates conservés.
- **Analyse profonde** : cherche des signatures : PNG, JPEG, PDF, ZIP/DOCX/XLSX, GIF, MP4/MOV, WAV/AVI/WebP, SQLite, 7z, RAR 4 et 5, PPTX, GZIP, TIFF, MP3 (avec étiquette ID3), MKV/WebM, programmes ELF et EXE/DLL. Les noms sont perdus et les fichiers de plus de 64 Mio sont coupés. Ne cochez que les types utiles pour aller plus vite.
- **Espace libre seulement** (dans les types de l’analyse profonde) ignore les fichiers encore présents, sur FAT32, exFAT, NTFS et EXT4. Un volume dont la carte d’allocation est illisible est analysé en entier.
- Une analyse peut être mise en pause, annulée et reprise avec la même source. Trois modes de ressources dans les réglages : **Éco** (défaut, priorité réduite), **Normal** et **Rapide** (aperçus plus grands).

### Vos propres signatures
Créez `signatures.toml` à côté du fichier de réglages (`%LOCALAPPDATA%\MontheRecovery` sous Windows), puis redémarrez l’application. 32 signatures au plus, en-tête de 4 à 16 octets ; un fichier contenant une erreur est ignoré en entier.

```
[[signature]]
ext = "abc"
header = "41 42 43 44"
footer = "5a 5a"
max_size = 1048576
```

## Choisir et prévisualiser
Recherchez par nom ; filtrez par état, type et, après une analyse rapide, dossier ; triez par nom, taille ou date ; **Tout sélectionner** prend jusqu’à 500 résultats. L’espace nécessaire est affiché. **Aperçu** montre du texte, de l’hexadécimal ou une vignette ; rien n’est exécuté.

L’explorateur a trois panneaux redimensionnables (à la souris ou au clavier) : dossiers et types à gauche, liste des fichiers au centre, aperçu et détails à droite. Ctrl ou Maj sélectionne plusieurs fichiers ; le filtre **supprimés** n’affiche que les fichiers effacés. La ligne **Constaté** indique des faits (fichier en plusieurs morceaux, place reprise par un autre fichier, TRIM possible sur SSD) : ce n’est pas une probabilité de réussite.

| État | Signification |
|---|---|
| Validé | la structure est complète |
| Partiel | une partie du fichier manque |
| Suspect | l’espace a pu être réutilisé |
| Non vérifiable | le contenu ne peut pas être contrôlé |

## Exporter
1. Cochez les fichiers, gardez ou non **Conserver l’arborescence**, puis **Choisir la destination** sur un autre disque.
2. Chaque copie est relue et comparée. Rien n’est jamais remplacé.
3. Un fichier `SHA256SUMS` est écrit à côté. Plus tard, **Sessions → Vérifier un export** les contrôle à nouveau.

« Copie vérifiée » signifie que la copie correspond à ce qui a été lu, pas que le fichier d’origine est intact.

## Images disque
**Gérer un support** : choisissez un dossier vide sur un autre disque avec environ deux fois la capacité source libre. `report.json` donne la couverture et le SHA-256. Après interruption, reprenez dans le même dossier. `incomplete.raw` signale des zones illisibles remplies de zéros. À la fin, une **carte de lecture** montre les zones lues normalement, lentement ou illisibles. Sur un disque en mauvais état, faites d’abord l’image, puis travaillez sur celle-ci : ouvrez-la avec **Ouvrir une image RAW**.

## Migrer un support
1. **Gérer un support**, ouvrez la source, choisissez le format cible puis un dossier de sauvegarde sur un autre disque.
2. Corrigez les problèmes listés (fichier trop grand, nom interdit, collision, place) ou acceptez les renommages.
3. **Copier puis comparer**. La source n’est que lue.
4. Saisissez la phrase affichée, puis reformatez **vous-même** avec l’outil de votre système.
5. Sélectionnez le volume vide, puis **Restaurer et vérifier**.

La sauvegarde n’est jamais supprimée. Droits, propriétaires, liens, flux alternatifs et dossiers vides ne sont pas conservés.

## Formater un support amovible
Dans **Gérer un support**, choisissez la clé USB, le disque USB ou la carte SD, le système de fichiers et un nom de volume, recopiez la phrase affichée, confirmez une seconde fois puis acceptez la fenêtre d’autorisation du système. **Tous les fichiers du support sont perdus.** Récupérez d’abord ce qui compte. Sont refusés : les disques internes, le disque système, les supports protégés en écriture et, sous Windows, les supports à plusieurs volumes ou sans lettre ; sous Linux, le volume doit d’abord être démonté. Cette fonction n’a pas encore été validée sur du matériel réel. Formater n’est pas effacer de façon sûre.

## Effacement
Seules des **simulations** sont proposées : aucun octet n’est modifié. Ne comptez pas sur cette application avant de céder un disque.

## Sessions, rapports et historique
Rouvrez une session et sélectionnez la même source pour continuer. Dans **Sessions**, vous pouvez enregistrer une session dans un fichier et l’importer sur un autre ordinateur ; elle ne se reprend qu’avec le même support, et le fichier contient les noms des fichiers trouvés. Après une analyse, saisissez le nom de l’opérateur et enregistrez un rapport JSON, CSV ou PDF. Un rapport local n’est pas un certificat. L’historique contient des noms de fichiers ; vous pouvez l’exporter ou le supprimer. Voir la [politique de confidentialité](legal/privacy.fr.md).

## Dépannage et questions
| Problème ou code | Que faire |
|---|---|
| L’application ne démarre pas | utilisez un compte standard, pas administrateur ni root ; une seule instance à la fois |
| `ACCESS_DENIED` | déverrouillez le disque ou utilisez une image |
| `READER_UNAVAILABLE` | utilisez l’application installée et acceptez la demande du système |
| `DEST_SAME_DISK` | choisissez un autre disque physique |
| `NO_SPACE` | libérez de la place ou réduisez la sélection |
| `IDENTITY_CHANGED` | rouvrez la bonne source |
| `HASH_MISMATCH` | ne supprimez rien et recopiez |
| `UNSUPPORTED_FEATURE` | essayez l’analyse profonde |

**Peut-il tout récupérer ?** Non. **Envoie-t-il mes données ?** Non. **Peut-il effacer mon disque de façon sûre ?** Pas dans cette version. **Où sont mes fichiers ?** Dans le dossier choisi à l’export.

## Réglages
Langue, thème, mode de ressources, maintien de l’ordinateur éveillé pendant les longues opérations, masquage des chemins dans les rapports.

## Limites de cette version
Pas d’effacement sûr réel, pas de clonage ni de restauration vers un disque physique, pas de RAID, macOS ni téléphones, pas de récupération FLAC. Rien n’a été validé sur du matériel réel et les paquets ne sont pas signés.

## Ligne de commande
`monthe --help` affiche la syntaxe. `--json` donne une sortie structurée. Code de retour 0 : terminé ; 1 : erreur ; 2 : usage incorrect.

## Aide et don

La page « Aide et don » n’envoie un don ou une demande d’assistance que lorsque vous appuyez sur le bouton. Le paiement se fait dans votre navigateur ; « Vérifier l’état du don » demande au portail ce qui s’est réellement passé. Les informations techniques ne sont jointes que si vous cochez la case, et vous les lisez avant. Vous pouvez ajouter jusqu’à deux fichiers (PNG, JPEG, PDF ou texte, 2 Mo au total) ; n’ajoutez jamais de fichiers récupérés ou personnels.

Contact : yvangodimomo@gmail.com · monthenetwork.com
