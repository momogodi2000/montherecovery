# Guide de sécurité et de confidentialité

## Frontières d’autorisation
| Processus | Droits | Peut faire |
|---|---|---|
| `monthe-recovery` (interface et moteur) | compte standard ; refuse de démarrer élevé | lire des images, exporter, rapporter |
| `monthe-reader` | élevé à la demande | lister les disques, en ouvrir un, lire des plages |
| `monthe-preview` | restreint | décoder un échantillon borné |
| `monthe-eraser` | non livré | laboratoire et simulation |

## Communication entre processus
Tube nommé privé (Windows) ou socket (Linux), les deux extrémités vérifiées, messages typés et bornés avec numéro de séquence, délai d’inactivité de 60 s. Détails (en anglais) : [READER.md](READER.md).

## Isolation de l’aperçu
Voir [PREVIEW.md](PREVIEW.md). Sous Windows, le processus peut encore lire les fichiers de l’utilisateur et utiliser le réseau.

## Données et journaux
Voir la [politique de confidentialité](../legal/privacy.fr.md). Les journaux contiennent l’heure, un code d’événement et un sujet masqué. Ce sont des fichiers non signés : utiles au diagnostic, ils ne sont pas des preuves.

## Opérations destructrices
L’effacement réel n’est pas compilé dans les paquets publiés. Le formatage l’est pour les seuls supports amovibles, par un assistant élevé séparé sans aucun code d’effacement, sur décision du propriétaire du 26 décembre 2026, avant validation matérielle. Activer l’effacement exigerait le [protocole de validation matérielle](HARDWARE_VALIDATION.md) et une revue indépendante.

## Limites actuelles
Pas d’audit indépendant ; paquets non signés ; logiciel malveillant du même compte partiellement couvert ; historique non chiffré ; pas de campagne de fuzzing dédiée. Voir le [modèle de menaces](THREAT_MODEL.md). Signalez une faille comme indiqué dans [SECURITY.md](../../SECURITY.md).
