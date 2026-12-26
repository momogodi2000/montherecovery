# Guide d’installation Linux

## Prérequis
x86_64, session graphique, WebKitGTK 4.1 et GTK 3 (installés comme dépendances), polkit (`pkexec`) pour lire les disques physiques. Le `.deb` n’est construit et testé à l’installation que sur la machine Ubuntu de la CI ; aucun essai interactif sur un bureau Linux physique n’a été fait.

## Obtenir et vérifier le paquet
L’artefact CI `monthe-recovery-linux-x64` contient le `.deb`, une AppImage et `SHA256SUMS`.

```sh
sha256sum -c SHA256SUMS
```

## Installer
```sh
sudo apt install ./"Monthe Recovery"_*_amd64.deb
```

| Installé | Chemin |
|---|---|
| Application | `/usr/bin/monthe-recovery` |
| Processus d’aperçu | `/usr/bin/monthe-preview` |
| Assistant de lecture | `/usr/lib/monthe-recovery/monthe-reader` |
| Règle polkit | `/usr/share/polkit-1/actions/com.monthenetwork.recovery.policy` |
| Lanceur et icônes | créés par le paquet |

La licence est présentée dans le guide de premier lancement et dans **À propos**.

## Lancement et autorisations
Ouvrez **Monthe Recovery** depuis le menu des applications, avec votre compte habituel. **Déverrouiller le disque physique** ouvre une demande polkit pour le seul assistant de lecture. Les images n’en ont pas besoin.

## AppImage
Rendez-la exécutable et lancez-la. Elle travaille sur des images mais **ne peut pas déverrouiller de disque physique**, l’assistant devant être installé dans un dossier appartenant à root.

## Mettre à jour et retirer
Installez le paquet plus récent de la même façon. Pour retirer : `sudo apt remove <nom du paquet>` (`dpkg -I fichier.deb` l’affiche). Vos données dans `~/.local/share/monthe-recovery`, `~/.config/monthe-recovery` et `~/.local/state/monthe-recovery` sont conservées ; supprimez ces dossiers vous-même si vous le souhaitez.

## Dépannage
| Symptôme | Action |
|---|---|
| Bibliothèque manquante | installez avec `apt`, qui résout les dépendances |
| Pas de demande de déverrouillage | vérifiez qu’un agent polkit tourne dans la session |
| Aperçu indisponible | le noyau doit prendre en charge Landlock |
| Refus de démarrer | ne la lancez pas avec `sudo` |
