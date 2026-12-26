# Guide d’installation Windows

## Prérequis
Windows 10 version 1809 ou ultérieure, 64 bits (x64) ; composant Microsoft Edge WebView2 (présent sur les Windows récents) ; validation administrateur pour la seule installation. Testé sur Windows 11 et sur Windows Server en intégration continue ; pas essayé sur Windows 10.

## Obtenir et vérifier le paquet
Le paquet est `Monthe-Recovery-<version>-windows-x64-setup.exe`, produit par la CI du dépôt (artefact `monthe-recovery-windows-x64`) ou par `python scripts/build_installer.py`. Comparez son empreinte avec `SHA256SUMS` :

```powershell
Get-FileHash .\Monthe-Recovery-0.2.0-windows-x64-setup.exe -Algorithm SHA256
```

Il n’est **pas signé** : SmartScreen signale un éditeur inconnu. Ne continuez que si l’empreinte correspond.

## L’assistant
1. Langue (français ou anglais) et accueil.
2. Licence (GPL) : choisissez « J’accepte » pour continuer ; rien n’est présélectionné.
3. Texte de confidentialité.
4. Avis de sécurité.
5. Type d’installation : standard, ou personnalisée (application, guides, outil en ligne de commande).
6. Tâche supplémentaire : raccourci sur le Bureau (décoché par défaut).
7. Récapitulatif puis progression.
8. Fin : lancer, ouvrir le guide, voir les notes de version (rien n’est coché).

Il n’y a **pas de choix de dossier** : le programme va dans `C:\Program Files\Monthe Recovery`, car l’assistant de lecture élevé ne fait confiance qu’à ce dossier protégé. L’absence de WebView2 ou un Windows trop ancien arrête l’assistant avec un message.

L’installation silencieuse exige l’acceptation de la licence : `/VERYSILENT /ACCEPTEULA=1`.

Ces captures viennent d’une construction sans élévation du même script, arrêtée avant l’installation.


![Accueil](../images/installer/fr/01-welcome.png)

![Licence](../images/installer/fr/02-licence.png)

![Confidentialité](../images/installer/fr/03-privacy.png)

![Avis de sécurité](../images/installer/fr/04-security.png)

![Composants](../images/installer/fr/05-components.png)

![Tâches](../images/installer/fr/06-tasks.png)

![Récapitulatif](../images/installer/fr/07-summary.png)

## Premier lancement et autorisations
Lancez-le depuis le menu Démarrer, sans « Exécuter en tant qu’administrateur ». Seul **Déverrouiller le disque physique** provoque une demande UAC.

## Mise à jour
Lancez l’installateur plus récent. Historique et réglages sont conservés. Une installation 0.1.0 « pour mon compte » est une copie distincte : désinstallez-la dans les Paramètres Windows.

## Désinstallation
Paramètres Windows → Applications, ou l’entrée du menu Démarrer. La suppression de l’historique, des réglages et des journaux est demandée ; la réponse par défaut est **Non**. Les fichiers exportés et récupérés ne sont jamais touchés.

## Dépannage
| Symptôme | Action |
|---|---|
| « WebView2 est absent » | installez WebView2 Runtime depuis Microsoft |
| L’application se ferme aussitôt | ne la lancez pas en administrateur |
| `READER_UNAVAILABLE` | utilisez la copie installée et acceptez la demande UAC ; un compte administrateur différent du vôtre peut être refusé |
| Journal d’installation | lancez l’installateur avec `/LOG=install.log` |
