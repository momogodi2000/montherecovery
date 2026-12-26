# Risques et réponses

| Risque | Réponse et signal d’arrêt | Référence |
|---|---|---|
| Modification source ou substitution | Lecture seule, identité composite et comparaison physique répétée. Retirer la version le jour même si incident. | D1 p. 12, D5 p. 9, T02–05 |
| Structures hostiles, cycles, épuisement | Vérifier les bornes avant allocation, plafonner archives et profondeur, isoler l’aperçu hors réseau, ne jamais exécuter les fichiers. | D2 p. 12, SEC-01 |
| Fuite par session | Droits privés, chemins masqués, journaux UTC sans contenu, suppression sur demande. | D5 p. 6–7, DAT-02 |
| Défaillance physique ou TRIM | Arrêt conseillé en cas de bruit. Image et carte avant récupération. Aucune garantie sur réserves. | D2 p. 3, 9, IMG-03 |
| Faux positif | Motiver la confiance, contrôler la structure et corriger en priorité une validation erronée. | D5 p. 9, REC-05 |
| Paquet compromis | Signature, SBOM, empreintes et vérification sur second poste. Clé hors dépôt, révocation documentée. | D5 p. 4–7, SEC-04 |
| Matériel ou revue manquants | Documenter non testé, maintenir les opérations non validées désactivées. | D6 p. 10, J4 |
| Écriture réelle jamais essayée | Fonction désactivée ; laboratoire et revue avant toute activation. | J4, D3 ADR 08 |
| Portabilité Linux non prouvée | Exécuter la CI et la recette sur poste Linux avant toute annonce. | D4 p. 12 |
| Signatures très denses lentes (262 144 candidats en 5 s) | Résultats paginés, annulation ; surveiller sur supports réels. | PERF-05 |
