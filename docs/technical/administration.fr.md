# Guide administrateur et dépannage

## Déploiement
Windows : installateur par machine, `/VERYSILENT /ACCEPTEULA=1 /LOG=fichier` en mode sans surveillance ; programme dans `C:\Program Files\Monthe Recovery`. Linux : `apt install ./paquet.deb`. Aucun service, pilote, tâche planifiée ni accès réseau n’est ajouté.

## Configuration
`config.toml` (emplacement : voir la politique de confidentialité) : `langue` (`fr`/`en`), `resource_mode` (`eco`/`normal`/`fast`), `masquer_chemins`, `conserver_journaux_jours` (0–3650), `memoire_max_mio` (128–4096), `onboarding_version`. Une clé inconnue invalide le fichier et les valeurs sûres s’appliquent. L’effacement réel ne peut pas être activé par ce fichier.

## Diagnostic
**À propos → Diagnostic** affiche versions, réglages, nombre de sessions et derniers codes d’événement, et permet de les enregistrer. Aucun nom de fichier ni chemin. Journaux : `monthe-AAAA-MM-JJ.log`.

## Problèmes courants
| Problème | Vérifier |
|---|---|
| Ne démarre pas | compte standard ; pas d’autre instance ; WebView2 / WebKitGTK présent |
| Impossible de déverrouiller un disque | copie installée ; demande UAC ou polkit acceptée ; droits du dossier inchangés |
| Erreur de base après mise à jour | fermez l’application ; `sessions.v1.bak` contient l’ancienne base |
| Échec de mise à jour | fermez l’application et lancez l’installateur avec `/LOG` |

Ne « réparez » jamais un disque source abîmé avec les outils système avant la récupération.

## Assistance
Envoyez la version, les étapes, le code d’erreur et le diagnostic enregistré à yvangodimomo@gmail.com. N’envoyez ni fichiers récupérés ni images disque. Aucun délai n’est garanti, hormis l’objectif de 7 jours pour les signalements de sécurité.
