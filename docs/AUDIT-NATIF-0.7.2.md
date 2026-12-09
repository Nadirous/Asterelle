# Audit de l’application native 0.7.2

Audit du code réellement livré (`resources/app.asar` du ZIP portable vérifié). Les numéros de ligne renvoient à la copie extraite par `npm run natif:prepare` (`natif/.work/app-0.7.2`).

## Pile (A02.01)

| Couche | Constat |
|---|---|
| Runtime | Electron 45.6.1 (Windows x64), `sandbox`, `contextIsolation`, pont `window.asterelle` via `contextBridge` (`desktop/preload.cjs`, 45 lignes, 91 canaux `invoke`) |
| Processus principal | 21 modules ES lisibles + `preload.cjs`, 3 442 lignes au total, `desktop/main.mjs` (801 lignes) comme point d’entrée |
| Rendu | Vite, bundle principal minifié de 1,45 Mo et 20 chunks à la demande (Atlas Three.js, export de mise en page, PDF, OCR Tesseract, scènes de jeu) |
| Dépendances d’exécution | `@anthropic-ai/claude-agent-sdk` 0.3.337, `@anthropic-ai/sdk` 1.17.0, `@modelcontextprotocol/sdk` 1.32.2, `luau-web` 1.5.1, `zod` 4.6.7 (102 paquets au total) |
| Stockage | Coffre Markdown (dossier choisi), `settings.json` dans le profil, sauvegardes chiffrées `*.asterelle-backup`, instantanés de projet, `roblox-studio.json` |
| Empaquetage | electron-builder (NSIS + ZIP), `asarUnpack` : `desktop/blender-import.py` |
| Démo web | Build figé séparé dans `apercu/`, ne partage pas de sources avec l’app au moment de l’audit |

## Constats et suites données

Gravité : P0 perte de données ou faille, P1 fonction existante cassée, P2 approfondissement.

| # | Gravité | Constat | Suite |
|---|---|---|---|
| 1 | P0 | `settings.json` illisible → remis à `{}` puis écrasé à la première modification : clés API chiffrées, choix du coffre et configuration des sauvegardes perdus sans avertissement | Corrigé (correctif 0002), démontré sur la référence (`settings.test.mjs`, E2E 12/14 → 17/17) |
| 2 | P0 | Sauvegarde automatique : une seule note au nom refusé faisait échouer **toutes** les sauvegardes, en silence ; aucune limite au nombre de fichiers | Corrigé (correctif 0003 + rendu 0001) |
| 3 | P0 | Clé de sauvegarde illisible (autre session Windows) → `TypeError` anglais brut | Corrigé : message français indiquant de réactiver la sauvegarde |
| 4 | P0 | Fusibles Electron par défaut : `ELECTRON_RUN_AS_NODE`, `NODE_OPTIONS`, `--inspect` permettent d’exécuter du code avec l’identité d’Asterelle et d’accéder aux secrets déchiffrés | Corrigé dans le RC, preuve avec témoin (`verify-rc.mjs`) |
| 5 | P1 | Test de fumée intégré `--asterelle-smoke` cassé depuis que l’app s’ouvre sur « Mon atelier » | Corrigé (correctif 0001) |
| 6 | P1 | `roblox-studio.json` corrompu : la liaison Studio échouait jusqu’au redémarrage | Corrigé (correctif 0004) |
| 7 | P1 | CSP de production autorisant `http://localhost:3000` et `ws://localhost:3000` (serveur de développement) | Corrigé (rendu 0003), aussi dans la démo web |
| 8 | P1 | Empreinte d’intégrité ASAR de l’exe périmée (archive remplacée après l’estampillage) : activer la validation casserait l’app | Corrigé dans le RC |
| 9 | P1 | Licences manquantes (pdf-lib, pdf.js, Tesseract.js, Liberation, DM Sans, Bricolage Grotesque, fflate) et aucune notice pour les 102 paquets embarqués | Corrigé (site + RC) |
| 10 | P2 | Budget Claude Code présenté sans préciser que c’est une estimation | Corrigé (rendu 0002) |
| 11 | P2 | Dossier « Récupérations » (copies de conflit) sans limite | Ouvert (A-EXT-008) |
| 12 | P2 | Connecteurs Gmail, Drive, Notion par jeton collé, sans OAuth | Ouvert [S][X] (A14.06, A14.07) |
| 13 | Confidentialité | `desktop/smartuniv.json` : notes de cours personnelles et liens Notion dans le binaire public | Signalé, décision du propriétaire (A-EXT-001) |
| 14 | P2 | Exécutable non signé (SmartScreen) | Ouvert [X] |

## Points solides vérifiés

- `validatePath` refuse traversées, noms Windows réservés (`aux`, `con`…), caractères interdits ; `securePath` refuse les liens symboliques sortant du coffre.
- Écriture atomique avec détection de conflit et copie de récupération.
- `settings:read` ne renvoie au rendu que les noms des services configurés, jamais les clés.
- Observateur Claude Code et pont Roblox : écoute locale, jeton obligatoire, origines navigateur refusées.
- Partage d’équipe chiffré, rôle lecteur respecté, messages forgés refusés.
- 114 actions de l’interface cliquées sans erreur (`docs/INVENTAIRE-NATIF.md`).
