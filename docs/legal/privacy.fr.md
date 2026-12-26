# Politique de confidentialité

> Version 1.0 · 2026-12-26 · À faire relire par un juriste avant toute publication officielle. Aucune relecture juridique n’a eu lieu.

## Résumé
Monthe Recovery fonctionne hors ligne, sans compte et sans télémétrie. Le code de l’application n’ouvre aucune connexion réseau. L’interface est affichée par un composant système (Microsoft Edge WebView2 sous Windows, WebKitGTK sous Linux) soumis aux règles de son éditeur.

## Données conservées sur l’ordinateur
| Donnée | Contenu | Emplacement Windows | Emplacement Linux | Durée |
|---|---|---|---|---|
| Sessions (`sessions.db`) | noms, tailles, dates, positions et empreintes des fichiers trouvés ; empreinte et géométrie de la source ; exports réalisés | `%LOCALAPPDATA%\MontheRecovery` | `~/.local/share/monthe-recovery` | jusqu’à suppression |
| Copie avant migration (`sessions.v1.bak`) | ancienne base | idem | idem | jusqu’à « Tout supprimer » |
| Réglages (`config.toml`) | langue, ressources, masquage, durée des journaux | idem | `~/.config/monthe-recovery` | jusqu’à suppression |
| Journaux | heure, code d’événement, sujet masqué | `...\MontheRecovery\logs` | `~/.local/state/monthe-recovery/logs` | 30 jours par défaut |
| Licence acceptée | version et date (installateur Windows uniquement) | registre `HKLM\Software\Monthe Recovery` | aucune | jusqu’à désinstallation |

Les noms de fichiers retrouvés peuvent être sensibles. L’historique n’est pas chiffré : la protection repose sur votre compte et sur le chiffrement du disque.

## Ce que vous créez
Fichiers exportés, images disque, rapports (qui contiennent le nom d’opérateur saisi), historique exporté et diagnostic sont écrits à l’endroit que vous choisissez. Le diagnostic ne contient ni nom de fichier ni chemin.

## Vos choix
Supprimer une session ou tout l’historique, masquer les chemins, régler la conservation des journaux. La désinstallation Windows conserve les données sauf demande explicite ; la suppression du paquet Linux les conserve toujours (supprimez les dossiers ci-dessus).

## Responsable
ETS MONTHE NETWORK, Yaoundé, Cameroun · yvangodimomo@gmail.com. L’éditeur ne reçoit aucune de ces données.
