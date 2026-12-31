# Politique de confidentialité

> Version 1.1 · 2026-12-31 · À faire relire par un juriste avant toute publication officielle. Aucune relecture juridique n’a eu lieu.

## Résumé
Monthe Recovery fonctionne hors ligne, sans compte et sans télémétrie. La récupération et le diagnostic n’ouvrent aucune connexion réseau. L’application ne contacte https://monthenetwork.com que dans les cas suivants, et le serveur reçoit alors aussi les métadonnées de connexion habituelles, dont l’adresse IP :

- **Recherche de mise à jour**, à la demande ou après activation de la recherche automatique : nom de l’application, version, plateforme et canal. Un paquet de mise à jour téléchargé reste dans le dossier de données de l’application, sous `updates`.
- **Don**, quand vous appuyez sur le bouton : un identifiant aléatoire, le nom de l’application, le montant, le pays, la langue de l’interface et, seulement si vous la saisissez, votre adresse électronique. Vous payez sur une page qui s’ouvre dans votre navigateur ; le paiement est traité par GeniusPay, qui reçoit ce que vous y saisissez selon ses propres règles de confidentialité. Aucune donnée bancaire n’est saisie dans l’application. Le portail conserve la référence du paiement, le montant, la devise, le pays, l’application et l’état. L’identifiant de votre dernier don est gardé sur cet ordinateur pour vérifier son état.
- **Demande d’assistance**, quand vous appuyez sur Envoyer : les fichiers que vous ajoutez vous-même (au plus deux fichiers PNG, JPEG, PDF ou texte, 2 Mo au total, listés avant l’envoi ; seul le nom du fichier est transmis, pas son dossier), la catégorie, votre adresse électronique, votre nom (facultatif), l’objet, le message, la version de l’application, le système (Windows ou Linux), la langue et, seulement si vous cochez la case, les informations techniques qui vous sont montrées avant (version, système, type de processeur, langue et codes d’erreur de la session). L’application n’ajoute d’elle-même aucun fichier, nom de fichier, chemin, identifiant ou numéro de série de support, résultat d’analyse ni contenu récupéré.

Le portail conserve les dons et les demandes le temps de les traiter ; écrivez à l’éditeur pour y accéder ou les faire supprimer. L’interface est affichée par un composant système (Microsoft Edge WebView2 sous Windows, WebKitGTK sous Linux) soumis aux règles de son éditeur.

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
ETS MONTHE NETWORK, Yaoundé, Cameroun · yvangodimomo@gmail.com. L’éditeur ne reçoit aucune des données de ce tableau.
