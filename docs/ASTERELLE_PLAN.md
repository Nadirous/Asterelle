# Plan Asterelle (A01.06, A01.09)

Ordre : P0 intégrité et sécurité → P1 stabilité des fonctions existantes → P2 approfondissement → P3 extensions. Chaque lot reste exécutable et se termine par un commit poussé.

## Lots réalisés

| Lot | Priorité | Contenu | Commit |
|---|---|---|---|
| 0 | — | Copie du cahier des charges, harnais natif (téléchargement vérifié, extraction, correctifs, tests), base de référence | `155d7b2` |
| 1 | P0/P1 | Réglages corrompus préservés, sauvegardes fiables, suivi Roblox, test de fumée, inventaire des 114 actions | `155d7b2`, `9c8f53f` |
| 2 | P1 | Site : CSP, licences, guide relié, contrôles statiques et tests navigateur avec axe | `2e2abda` |
| 3 | P0/P1 | Version candidate 0.7.3-rc.1 reproductible, fusibles durcis, empreinte ASAR, vérification empaquetée | `90011ba` |
| 4 | — | Matrice des 200 exigences, audit, décisions, sources, journal | ce lot |

## Suite proposée

### Nécessite le dépôt source [S]

1. Reporter `natif/patches/*.patch` (`git apply -p1`) et refaire les 3 changements de rendu dans les composants sources.
2. Intégrer `fuses.mjs` (ou `@electron/fuses`) au build electron-builder, et activer la validation d’intégrité ASAR après essai sous Windows.
3. Générer les notices de licence du rendu depuis le lockfile (D-07).
4. Remplacer les jetons collés des connecteurs Gmail/Drive/Notion par OAuth (A14.06, A14.07).
5. Borner le dossier « Récupérations » (A-EXT-008).
6. Traduire les textes ajoutés (A03.10).

### Nécessite Windows [W]

1. Lancer le ZIP `0.7.3-rc.1` : ouverture d’un vrai coffre, sauvegarde chiffrée et restauration (DPAPI), corbeille, notifications, mise à l’échelle 125–200 %, Narrateur.
2. Essayer la variante `build-rc.mjs --integrite`.
3. Établir les budgets de performance sur matériel réel (A20.01–A20.03).

### Nécessite un accès externe [X]

Compte Claude (sessions réelles A11), Google Agenda, Roblox Studio, Unity, Unreal, Blender, certificat de signature de code.

### Réalisable ensuite dans ce dépôt

Approfondir les lignes « à auditer » de `docs/MATRICE.md` vue par vue avec des scénarios Playwright sur l’app native (journal, agenda, tâches, projets), en commençant par celles qui touchent aux données (A04.03, A08.10, A09.07, A10.08).
