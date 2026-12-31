# Release notes / Notes de version

## 0.5.0 · pre-release

- Fixes drives seen as removed after a minute, scans stopping at the first bad sector, very slow exports and formatting that could hang.
- New "Help and donate" page: donate or contact support from the application.
- Optional updates from monthenetwork.com: signed, checked, installed only when you confirm.

Not signed, not validated on real hardware. Real erasure and low-level formatting are not available.

## 0.5.0 · préversion

- Corrige les supports déclarés retirés après une minute, les analyses arrêtées au premier secteur illisible, les exports très lents et le formatage qui pouvait rester bloqué.
- Nouvelle page « Aide et don » : donner ou contacter l’assistance depuis l’application.
- Mises à jour facultatives depuis monthenetwork.com : signées, vérifiées, installées seulement après votre accord.

Non signé, non validé sur du matériel réel. Ni effacement réel ni formatage bas niveau.

## 0.4.0 · pre-release

- Finds volumes whose partition table is lost. Images of damaged drives show what was read, read slowly or unreadable.
- More file types recovered by signature, and your own signatures.
- Observed facts per file; save and reopen a session on another computer.
- Explorer with three panes, drive facts and hot-plug detection, explained permission errors, detailed health on demand.
- Real formatting of removable media (USB, SD card), with refusals and double confirmation.

Not signed, not validated on real hardware. Real erasure is disabled; formatting has only been tried on virtual disks.

## 0.4.0 · préversion

- Retrouve les volumes dont la table de partitions est perdue. Les images de disques abîmés montrent ce qui a été lu, lu lentement ou illisible.
- Plus de types de fichiers retrouvés par signature, et vos propres signatures.
- Constats par fichier ; enregistrer une session et la rouvrir sur un autre ordinateur.
- Explorateur à trois panneaux, fiche support et branchement à chaud, erreurs de droits expliquées, santé détaillée à la demande.
- Formatage réel des supports amovibles (USB, carte SD), avec refus et double confirmation.

Non signé, non validé sur matériel réel. L’effacement réel est désactivé ; le formatage n’a été essayé que sur des disques virtuels.

## 0.3.0 (pre-release, not published / préversion, non publiée)

- New interface: navy navigation, light and dark themes, a Settings screen.
- Connected drives with model, letters, capacity, free space, volume names and file systems, read from Windows Storage management and the Linux kernel (sysfs, udev, statvfs).
- A drive the system refuses now asks for permission by itself.
- Results summarised by type, scan speed and time left.

- Nouvelle interface : navigation bleu nuit, thèmes clair et sombre, écran Réglages.
- Supports connectés avec modèle, lettres, capacité, espace libre, noms et formats des volumes, lus auprès de la gestion du stockage de Windows et du noyau Linux (sysfs, udev, statvfs).
- Un support refusé par le système demande désormais l’autorisation de lui-même.
- Résultats résumés par type, vitesse d’analyse et temps restant.

## 0.2.0 (pre-release, not published / préversion, non publiée)

- Windows setup wizard and Linux `.deb` / AppImage.
- Separate read-only assistant for physical drives; restricted preview process.
- First-run guide, About screen with legal documents, diagnostics file.
- Deep-scan type selection; WAV, AVI, SQLite, 7z, RAR 4 and RAR 5 signatures; free-space-only deep scan; folder filter.
- Result filters and sorting, folder structure on export, `SHA256SUMS` and export verification.
- Drive health (Windows), keep awake (Windows), dark theme, shortcuts.
- Lower CPU and memory use; see docs/technical/PERFORMANCE.md.
- Manuals and legal documents in French and English, with PDF editions.

- Explorer with three resizable panes; drive facts and hot-plug detection; explained permission errors; detailed health on demand.
- **Real formatting of removable media** (USB, SD card), with refusals and double confirmation.

Not signed, not validated on real hardware. Real erasure is disabled; formatting has only been tried on virtual disks.

- Assistant d’installation Windows et paquets Linux `.deb` / AppImage.
- Assistant séparé en lecture seule pour les disques ; aperçu dans un processus restreint.
- Guide de premier lancement, écran À propos avec documents juridiques, fichier de diagnostic.
- Choix des types de l’analyse profonde ; signatures WAV, AVI, SQLite, 7z, RAR 4 et 5 ; analyse de l’espace libre seulement ; filtre par dossier.
- Filtres et tri des résultats, arborescence à l’export, `SHA256SUMS` et vérification d’un export.
- État de santé du disque et maintien en éveil (Windows), thème sombre, raccourcis.
- Moins de processeur et de mémoire ; voir docs/technical/PERFORMANCE.md.
- Manuels et documents juridiques en français et en anglais, avec éditions PDF.

- Explorateur à trois panneaux ; fiche support et branchement à chaud ; erreurs de droits expliquées ; santé détaillée à la demande.
- **Formatage réel des supports amovibles** (USB, carte SD), avec refus et double confirmation.

Non signé, non validé sur matériel réel. L’effacement réel est désactivé ; le formatage n’a été essayé que sur des disques virtuels.
