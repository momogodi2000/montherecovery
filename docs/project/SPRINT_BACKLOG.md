# Travaux par lot
Les identifiants renvoient aux critères de TRACEABILITY_MATRIX.md. Les validations finales exigent les rapports de tests.

## L1 · Socle · S3–4
- [~] GEN-03 — Distinguer support incompatible, corrompu, chiffré et non détecté
- [~] REC-01 — Inventorier les supports : modèle, capacité, bus, identifiant, partitions, montage, secteurs
- [~] STO-11 — Diagnostiquer un volume RAW
- [~] SAFE-01 — Séparer écrans, processus et droits
- [~] UX-04 — Ligne de commande
- [~] PERF-01 — Lecture
- [~] SEC-01 — Données hostiles
- [~] SEC-05 — Code

Condition de sortie — Empreinte source identique sur Windows et Linux.

## L2 · FAT · S5–7
- [~] REC-02 — Analyse rapide à partir des métadonnées restantes
- [~] REC-04 — Reconstruire les fichiers

Condition de sortie — Octets FAT32 et exFAT identiques aux références SHA-256.

## L3 · Signatures et export · S7–9
- [~] REC-03 — Analyse profonde par signatures
- [~] REC-06 — Exporter en sécurité
- [~] IMG-01 — Créer une image RAW sur un autre support
- [~] IMG-02 — Contrôler l’image par SHA-256
- [~] IMG-03 — Gérer les secteurs défectueux

Condition de sortie — Archives piégées neutralisées.

## L4 · NTFS et EXT4 · S9–12
- [~] STO-10 — Lire une clé EXT4 sous Windows sans pilote

Condition de sortie — Export de clé EXT4 sous Windows.

## L5 · Interface · S13–16
- [~] GEN-01 — Séparer récupération, gestion et effacement en trois espaces indépendants
- [~] GEN-02 — Fonctionner sans connexion et sans compte
- [~] REC-05 — Présenter les résultats
- [ ] FOR-01 — Tracer le dossier
- [ ] FOR-02 — Rappeler les exigences probatoires
- [~] STO-12 — Parcourir les fichiers
- [~] UX-01 — Assistant guidé
- [~] UX-02 — Accessibilité
- [~] UX-03 — Deux langues
- [~] DAT-01 — Garder les sessions en local
- [~] DAT-02 — Effacer l’historique sur demande
- [~] PERF-04 — Réactivité
- [ ] SEC-02 — Privilèges
- [~] SEC-03 — Confidentialité

Condition de sortie — Scénario 2 réussi par un novice.

## L6 · Migration · S17–20
- [ ] MIG-01 — Contrôler avant de copier
- [ ] MIG-02 — Copier puis comparer
- [ ] MIG-03 — Autoriser le reformatage seulement après vérification
- [ ] MIG-04 — Conserver la sauvegarde
- [ ] MIG-05 — Tracer les transformations
- [ ] EFF-01 — Formatage logique FAT32, exFAT, NTFS ou EXT4

Condition de sortie — Interruption testée à chaque étape.

## L7 · Effacement · S21–28
- [ ] EFF-02 — Écrasement intégral des blocs accessibles
- [-] hors V1 EFF-03 — Effacement natif du contrôleur
- [-] hors V1 EFF-04 — Effacement cryptographique
- [ ] SAFE-02 — Refuser les cibles dangereuses
- [~] SAFE-03 — Confirmer l’identité du support
- [ ] SAFE-04 — Aucun effacement automatique, distant ou en lot
- [ ] SAFE-05 — Expliquer les effets d’une interruption
- [~] SAFE-06 — Dire la vérité sur le résultat
- [ ] VER-01 — Relire après écrasement
- [-] hors V1 VER-02 — Vérifier une méthode native
- [ ] VER-03 — Limiter la portée du contrôle
- [ ] VER-04 — Qualifier le résultat

Condition de sortie — Revue indépendante réussie.

## L8 · Audit · S29–32
- [~] STO-13 — Respecter la matrice de compatibilité
- [~] STO-14 — Documenter les cas inter-systèmes
- [ ] PERF-02 — Mémoire
- [ ] PERF-03 — Débit
- [ ] PERF-05 — Robustesse
- [ ] SEC-04 — Publication
- [ ] SEC-06 — Vulnérabilités
- [~] T01 — 100 % des fichiers contigus du corpus simple sont récupérés à empreinte identique
- [~] T02 — L’empreinte de l’image source est inchangée après analyse
- [~] T03 — 100 % des exports vers le disque source sont bloqués
- [~] T04 — Une erreur injectée pendant l’effacement n’aboutit jamais à un succès
- [~] T05 — Une déconnexion ou une substitution de disque ne provoque aucune écriture sur le nouveau support
- [~] T06 — Aucun plantage sur le corpus de recette, y compris sur des données aléatoires
- [ ] T07 — 01

Condition de sortie — T01 à T07 réussis.
