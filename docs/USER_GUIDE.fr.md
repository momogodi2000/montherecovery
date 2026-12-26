# Monthe Recovery : guide d’utilisation

Version 0.1.0, non signée, non validée sur matériel. Elle convient à des essais sur images et sur des copies de travail.

## Avant tout
- Cessez d’écrire sur le support à récupérer. N’installez rien dessus et ne le formatez pas.
- Exportez toujours vers un **autre disque physique**. L’application refuse le disque source.
- Bruit mécanique ou erreurs répétées : arrêtez et confiez le support à un laboratoire.
- Des données écrasées, ou effacées par TRIM sur un SSD, sont en général perdues.

## Installation
Windows 11 x64 : lancez l’installateur `-windows-x64-setup.exe` (installation sous Program Files). Vérifiez d’abord son empreinte avec le fichier `SHA256SUMS` :

```powershell
Get-FileHash .\nom-du-paquet -Algorithm SHA256
```

Le paquet n’étant pas signé, Windows affiche un avertissement. Utilisez un compte standard : l’application refuse de démarrer en administrateur.
Linux x64 : les paquets `.deb` et AppImage sont construits par la chaîne d’intégration mais n’ont pas encore été installés ni essayés. Vérifiez leur empreinte avec `sha256sum -c SHA256SUMS`.

## Récupérer des fichiers
1. Ouvrez **Récupérer** et choisissez une image RAW ou un support listé.
2. Lisez le diagnostic : lisible, incompatible, corrompu, chiffré, défaillant ou non détecté.
3. Lancez l’analyse rapide (noms et dates conservés), puis au besoin l’analyse approfondie (signatures, noms perdus).
4. Filtrez, ouvrez un aperçu, cochez les fichiers, puis **Exporter** vers un autre disque.
5. Vérifiez vos fichiers. « Copie vérifiée » signifie que la copie correspond à ce qui a été lu, pas que le fichier d’origine est intact.

Une analyse peut être mise en pause et reprise avec la même source. **Annuler l’opération** arrête un export, une image ou une copie.

## Créer une image
Depuis la gestion, choisissez un dossier vide sur un autre disque disposant d’environ deux fois la capacité de la source. `report.json` indique la couverture et le SHA-256. Après une interruption, reprenez dans le même dossier. `incomplete.raw` signale des zones illisibles remplies de zéros.

## Migrer un support
1. **Gérer**, ouvrez la source, choisissez le format visé puis le dossier de sauvegarde sur un autre disque.
2. Corrigez les problèmes listés (fichier trop grand, nom interdit, collision, place) ou acceptez les renommages.
3. **Copier puis comparer**. La source est seulement lue.
4. Saisissez la phrase affichée pour autoriser le reformatage, puis reformatez **vous-même** avec l’outil de votre système.
5. Désignez le volume vide, puis **Restaurer et vérifier**.

La sauvegarde n’est jamais supprimée. Droits, propriétaires, liens, flux secondaires et dossiers vides ne sont pas conservés.

## Effacement
Seule une **simulation** est proposée : aucun octet n’est effacé. Ne vous fiez pas à cette application pour céder un support.

## Rapports, historique, confidentialité
Après une analyse, saisissez le nom de l’opérateur et enregistrez un rapport JSON, CSV ou PDF. Un rapport local n’est pas un certificat. Pour un usage probatoire, utilisez un bloqueur d’écriture matériel.
L’historique contient des noms de fichiers. Vous pouvez l’exporter ou le supprimer. Les réglages permettent de masquer les chemins et de fixer la durée des journaux. Aucune donnée n’est envoyée sur le réseau.

| Données | Windows | Linux |
|---|---|---|
| Sessions | `%LOCALAPPDATA%\MontheRecovery` | `~/.local/share/monthe-recovery` |
| Réglages `config.toml` | même dossier | `~/.config/monthe-recovery` |
| Journaux | sous-dossier `logs` | `~/.local/state/monthe-recovery/logs` |

Sauvegardez `sessions.db` application fermée. La désinstallation ne touche pas vos exports.

## Ligne de commande
`monthe` sans argument affiche la syntaxe. `--json` donne une sortie structurée. Code 0 : traité ; 1 : erreur ; 2 : usage incorrect.

## En cas d’erreur
Chaque message indique une action. `DEST_SAME_DISK` : choisissez un autre disque. `NO_SPACE` : libérez de la place. `IDENTITY_CHANGED` : rouvrez la bonne source. `HASH_MISMATCH` : ne supprimez rien, recommencez la copie.
