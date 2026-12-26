# Décisions et hypothèses

- D1 p. 13 et D4 p. 11 (REC-01, PERF-03). V3 remplace les anciennes valeurs. Retenir 44 semaines, 60 % à mesurer, inventaire REC-01. GEN-01 porte la séparation. L1–L8 correspondent aux sprints demandés.
- D3 p. 18–19 ADR 01 à 05 (SEC-01–03, DAT-01, UX-01). Rust stable, Tauri/React, SQLite, IPC interne sans HTTP et assistants séparés. Conséquences à vérifier sur WebView2 et WebKitGTK, avec un seul écrivain SQL.
- D3 p. 18–19 ADR 06 à 10 (STO-10, SAFE-01, EFF-02). Lecteur EXT4 intégré, aucune réparation source, simulation avant validation, GPL-3.0-or-later proposée, macOS reporté. CC BY 4.0 proposée pour les guides selon D1 p. 10. Audit de licences avant diffusion.
- D4 p. 10 et D3 p. 17 (STO-11). L’exemple de volume sain exige une preuve plus forte que la reconnaissance du format. Rester prudent au sondage.
- D3 p. 8 et D1 p. 8 (VER-01, SAFE-06). Une relecture échantillonnée peut être rapportée, sans succès intégral. EFF-03/04 et VER-02 restent reportés conformément à D1.
- D1 p. 7, D4 p. 11 (IMG, FOR). L’imagerie dépend des contrôles de destination L3. Les rapports s’appuient sur les sessions L5. Ces affectations complètent le calendrier qui ne les détaillait pas.
- D5 p. 4–6 et D1 p. 14 (SEC-04). Les versions minimales, modèles validés, certificats et date de lancement restent ouverts. Aucune publication externe automatique.
- ADR 08 (SAFE-01, EFF-02). L’écriture réelle reste désactivée à la compilation jusqu’à la revue indépendante. Ni l’interface ni la CLI ne lient l’assistant d’écriture.
- EFF-01 (S) non réalisé. Le formatage est confié à l’outil du système ; l’application vérifie que le volume désigné est vide avant de restaurer.
- D3 p. 9–10. Le schéma documenté n’a pas les champs mode, taille et date nécessaires à la reprise ; ils sont ajoutés, avec migration versionnée (schéma 2 : empreintes et exports).
- rusqlite 0.37 remplacé par 0.41 (RUSTSEC-2026-0459).
- La version reste 0.1.0 : les conditions de 1.0.0-rc.1 (D4 p. 12) ne sont pas réunies.
