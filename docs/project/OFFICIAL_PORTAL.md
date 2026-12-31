# Portail officiel / Official portal

À la demande du propriétaire, les nouveaux builds proposent les téléchargements officiels,
les dons GeniusPay dans le navigateur et une vérification facultative des mises à jour sur
https://monthenetwork.com. La récupération et le diagnostic restent hors ligne. Aucun
fichier, nom de support, résultat d'analyse ou diagnostic n'est envoyé. Le serveur reçoit
seulement application, version, plateforme et canal (et les métadonnées réseau habituelles).

Les vérifications automatiques sont désactivées par défaut ; une fois activées, elles ont
lieu au démarrage puis toutes les six heures, seulement en ligne. Une vérification manuelle
reste possible. Une panne du portail ne bloque rien.

Depuis 0.5.0, le moteur natif (`apps/desktop/src-tauri/src/update.rs`) fait les appels :

- le téléchargement n'est proposé que si le manifeste porte une signature Ed25519 valide
  pour la clé publique fixée à la compilation (`MONTHE_UPDATE_PUBKEY`, 32 octets en base64) ;
  sans clé ou sans signature, l'application annonce la version et renvoie vers le portail ;
- application, plateforme, canal et version sont lus dans le manifeste signé ; une version
  égale ou plus ancienne est ignorée ;
- le fichier est pris par morceaux (reprise après coupure), puis sa taille et son SHA-256
  sont vérifiés, à nouveau juste avant l'ouverture ;
- rien ne s'installe seul : l'utilisateur confirme, puis l'installateur ordinaire s'ouvre.

GeniusPay est appelé uniquement par le serveur EtsmontheNetwork. L'application n'encaisse
rien, ne conserve aucune clé et n'interprète pas un retour de navigateur comme un paiement.
Documentation serveur : dépôt EtsmontheNetwork, `docs/OFFICIAL_PORTAL.md`.

Les installateurs 0.4.0 précèdent cette intégration ; elle arrive avec la 0.5.0. Avant
d'annoncer les mises à jour : générer la clé (dépôt du portail, `scripts/sign-releases.mjs`),
définir la variable de dépôt `MONTHE_UPDATE_PUBKEY`, construire, enregistrer et signer les
paquets au catalogue.

English: since 0.5.0 update checks run in the native engine. In-app download is offered only
for a manifest signed by the key pinned at build time; size and SHA-256 are verified, partial
downloads resume, downgrades are ignored and installation always needs confirmation. Automatic
checks are opt-in. Recovery remains offline and no drive or recovery data is uploaded.
