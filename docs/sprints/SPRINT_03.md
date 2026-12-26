# L3 · Signatures, export et image · S7–9

D4 p. 11 impose la neutralisation des archives piégées. D1 p. 7, D2 p. 6–10 et D3 p. 5–6, 13–16 précisent REC-03/05/06, IMG-01–03, SEC-01 et PERF-01.

## Travaux et décisions

- [x] crates/carving/src/lib.rs utilise Aho-Corasick, avec recouvrement de 7 octets et une seule fenêtre responsable de chaque début de signature. La CLI pagine les résultats par 500. Le validateur PNG exige IHDR, IDAT et IEND avec CRC. La lecture JPEG avance par blocs.
- [x] crates/carving/src/document.rs vérifie les renvois des tables xref classiques. Le premier %%EOF termine la recherche. Les flux xref, les mises à jour incrémentales et les marqueurs inclus dans un flux peuvent produire un résultat partiel ou une version antérieure.
- [x] crates/carving/src/archive.rs part du répertoire final ZIP, compare en-têtes locaux, noms et CRC, limite les chemins et refuse les doublons. Aucune extraction. Plafond de 64 Mio par candidat, 4 096 entrées, 128 Mio décompressés et ratio maximal de 200. ZIP64, chiffrement, descripteurs de données et méthodes autres que stockage et Deflate hors prise en charge. Une archive refusée est omise. Aucune inspection récursive.
- [~] crates/recovery-core/src/destination.rs et export.rs résolvent disque et capacité, vérifient à nouveau à l’ouverture, créent un temporaire exclusif, relisent son SHA-256 et publient sans remplacement. Windows utilise les requêtes fixes Get-Volume, Get-Partition et Get-Disk. Linux utilise findmnt et sysfs. Les couches non reconnues sont refusées. Les contrôles par chemin ne garantissent pas encore la résistance à toute substitution concurrente. La sélection CLI repose sur le numéro de résultat recalculé. Les sessions persistantes devront rattacher ce numéro à une identité contrôlée.
- [~] crates/recovery-core/src/image.rs, image/tests.rs et crates/cli/src/main.rs ajoutent la capture par segments de 8 Mio, contrôle de la source et des segments à la reprise, seconde passe par secteur et rapport JSON. Arrêt au-delà de 64 segments en erreur ou de 256 secteurs illisibles. La carte est conservée avec les segments. Prévoir deux fois la taille source plus les métadonnées. Les empreintes d’identité échantillonnées ne remplacent pas un bloqueur matériel.

## Résultats Windows x64

Les 33 tests Rust passent, ainsi que cargo fmt --all -- --check, cargo check --workspace, cargo clippy --workspace --all-targets -- -D warnings et cargo build --release. Contrôle de compilation Linux x86_64 GNU tous targets réussi. Aucune exécution native Linux.

- fixtures/check_signatures.py, ajouté à .github/workflows/quality.yml, retrouve trois originaux SHA-256 sur trois (PDF et deux ZIP), classe le PDF altéré partiel et rejette les huit archives de test (traversée, lecteur, nom réservé, collision, expansion, CRC, troncature, répertoire altéré). Source intacte. Aucun fichier extrait.
- fixtures/check_fat.py retrouve six empreintes sur six après intégration.
- La commande recover en mode deep et la commande image ont refusé la destination de l’image de test avec DEST_SAME_DISK. Aucun fichier ajouté. Le test du flux de copie en répertoire temporaire vérifie la relecture, le refus de collision et le retrait du temporaire après changement d’identité simulé.
- Les tests d’image injectent interruption, remplacement, modification d’un segment et panne d’un secteur. La reprise retrouve le SHA-256 complet. La panne déclenche deux tentatives supplémentaires puis un fichier incomplete.raw avec une plage de 512 octets remplie de zéros.

## Sortie et suite

Critère archives satisfait sur le corpus décrit. T01–03, T05 et T06 restent partiels au niveau produit. Un seul disque inventorié. Export et imagerie entre deux supports physiques, débranchement et essais Linux restent à démontrer. Prochain lot indépendant en S9 — lecteurs NTFS et EXT4, corpus inter-systèmes et limites publiées.

## Complément du 26 décembre 2026
Signatures GIF, MP4, DOCX, XLSX (carving/tests/formats.rs) ; export annulable et image interruptible ; correction de la relecture quadratique PDF.
Résultats d’essais actuels et points ouverts : [état final](../project/FINAL_STATUS.md). Les critères de sortie exigeant Linux ou du matériel restent non démontrés.
