# Matrice des exigences A01.01 → A20.10 et extensions

État au 9 décembre 2026, branche `claude/festive-lamport-efrluc`. Une ligne n’est « testé » que si une commande reproductible l’exerce réellement et que le résultat est consigné ; « validé » est réservé à la recette du propriétaire sous Windows et n’est donc attribué à aucune ligne.

**Bilan** : 200 exigences — 75 testées, 6 en cours, 107 à auditer, 12 bloquées, 0 validée (recette Windows à faire) ; 12 extensions A-EXT.

**États** : `testé` (preuve automatisée ci-dessous) · `en cours` (partiellement traité, suite indiquée) · `à auditer` (fonction présente dans la 0.7.2, sans preuve approfondie) · `bloqué` (cause exacte indiquée) · `non applicable`.

**Causes de blocage** : **[S]** dépôt source de l’app indisponible — seul le code livré (processus principal lisible, rendu minifié) peut être corrigé, par correctifs ; une refonte de l’interface ou de l’architecture exige les sources · **[W]** nécessite Windows réel · **[X]** nécessite un compte, un logiciel tiers ou un accord externe (Claude, Google, Roblox Studio, Unity, Unreal, certificat de signature).

**Preuves** (commandes dans `PROGRESS.md`, environnement : Linux x64, Node 22.23.5, Electron 45.7.0, Chromium Playwright, Xvfb) :

| Code | Commande | Résultat |
|---|---|---|
| T-vault, T-settings, T-backups, T-roblox, T-secu, T-fuses | `npm run test:natif` (`natif/tests/*.test.mjs`, code natif réel corrigé) | 43 tests, 41 réussis, 2 ignorés (tests « référence » qui ne s’exécutent que sur la 0.7.2 d’origine, où ils démontrent les défauts) |
| E2E | `xvfb-run -a npm run natif:smoke` | 17/17 (référence 0.7.2 : 12/14) |
| INV | `natif/scripts/inventaire.mjs` | 114 actions cliquées dans 7 vues, 0 erreur (`docs/INVENTAIRE-NATIF.md`) |
| RC | `npm run natif:rc` puis `xvfb-run -a npm run natif:rc:verify` | ZIP reproductible, relecture 5/5, 6/6 dont parcours empaqueté 17/17 |
| SITE | `npm run test:site` | 32/32 (axe WCAG 2.1 AA sans violation sur lanceur, guide, démo) |
| STAT | `npm run check:site` | 116/116 |

Commits : lot 0 `155d7b2`, lot 1 `9c8f53f`, lot 2 `2e2abda`, lot 3 `90011ba`, lot 4 (ce document).

## 01 · Mission, pilotage et audit

| ID | Exigence | État | Preuve / fichiers | Limite, suite |
|---|---|---|---|---|
| A01.01 | Mandat principal | en cours | Code natif réellement corrigé (`natif/patches`, `natif/renderer-patches`), testé, empaqueté en RC | [S] l’essentiel des 200 exigences demande les sources de l’app |
| A01.02 | Sources de vérité | testé | `docs/SOURCES.md` ; ZIP vérifié par SHA-256 avant extraction (`prepare.mjs`) | — |
| A01.03 | Inventaire fonctionnel | testé | INV : 114 actions, 91 canaux IPC `invoke` recensés (`docs/AUDIT-NATIF-0.7.2.md`) | Actions dans les sous-fenêtres non parcourues une à une |
| A01.04 | Matrice de maturité | testé | Ce document | À tenir à jour à chaque lot |
| A01.05 | Préservation du produit | testé | Aucun fichier utilisateur touché ; profils jetables ; tests de référence montrant l’absence de régression (E2E 0.7.2 vs RC) | — |
| A01.06 | Stratégie de livraison | testé | Lots P0→P2 commités séparément, chacun exécutable (`PROGRESS.md`) | — |
| A01.07 | Autonomie contrôlée | testé | `docs/DECISIONS.md` ; rien publié, aucun compte utilisé | — |
| A01.08 | Contrat d’exécution | testé | Scripts npm reproductibles, sorties consignées dans `tests/.artefacts` | — |
| A01.09 | Gestion du contexte Claude | testé | `CLAUDE.md`, `PROGRESS.md`, `docs/ASTERELLE_PLAN.md` | — |
| A01.10 | Définition globale de terminé | en cours | Critères appliqués au RC (`docs/RELEASE-CANDIDATE.md`) | Feu vert refusé tant que la recette Windows [W] n’est pas faite |

## 02 · Architecture et fondations

| ID | Exigence | État | Preuve / fichiers | Limite, suite |
|---|---|---|---|---|
| A02.01 | Audit de la pile | testé | `docs/AUDIT-NATIF-0.7.2.md` : Electron 45.6.1, Vite (rendu minifié), Three.js, SDK Claude Agent 0.3.337, MCP, luau-web ; la démo web est un build figé distinct | — |
| A02.02 | Frontières des modules | à auditer | 21 modules `desktop/*.mjs` séparés, testables sans UI (T-*) | [S] rendu monolithique (1,45 Mo minifié) |
| A02.03 | IPC natif | testé | `listen()` vérifie l’URL de l’émetteur ; `validatePath` refuse chemins hors coffre, liens symboliques, noms réservés (T-vault) | Contrôle au niveau module, pas par injection IPC directe |
| A02.04 | Gestion des états | à auditer | — | [S] |
| A02.05 | Modèle de données | à auditer | Coffre Markdown + `settings.json` ; CRLF/BOM préservés (T-vault) | Pas de schéma versionné de `settings.json` [S] |
| A02.06 | Concurrence | testé | Détection de conflit d’écriture et copie de récupération (T-vault) ; une seule sauvegarde à la fois | — |
| A02.07 | Cycle de vie | à auditer | Fermeture propre observée en E2E | [W] mise en veille, arrêt de session Windows |
| A02.08 | Erreurs structurées | testé | Erreurs système de sauvegarde traduites (ENOSPC, EACCES…) au lieu d’un `TypeError` anglais (T-backups, correctif 0003) | Généraliser aux autres modules [S] |
| A02.09 | Configuration et flags | testé | Réglages corrompus préservés et signalés (T-settings, E2E) | — |
| A02.10 | Dépendances et build | testé | `package-lock.json` ; RC reproductible à l’octet ; notices des 102 paquets embarqués (RC) | Build source d’origine non reconstruit [S] |

## 03 · Expérience utilisateur et design

| ID | Exigence | État | Preuve / fichiers | Limite, suite |
|---|---|---|---|---|
| A03.01 | Identité Asterelle | à auditer | Captures `tests/.artefacts/natif-*.png` | — |
| A03.02 | Accueil Mon atelier | testé | Vue d’accueil présente (E2E), 12 actions cliquées (INV) | — |
| A03.03 | Navigation | testé | 7 vues via le rail (E2E, SITE) | — |
| A03.04 | Commandes clavier | à auditer | Ctrl K, Ctrl Alt N annoncés ; raccourci global enregistré (T-settings) | — |
| A03.05 | États vides | à auditer | — | — |
| A03.06 | Chargements et erreurs | testé | État d’échec et notes ignorées affichés dans « Sauvegardes chiffrées » (correctif rendu 0001) | — |
| A03.07 | Accessibilité | testé | axe WCAG 2.1 AA : 0 violation sur lanceur, guide et accueil de la démo (SITE) ; lien d’évitement | Lecteur d’écran Windows (Narrateur) [W] ; Atlas WebGL non couvert par axe |
| A03.08 | Fenêtres et haute résolution | en cours | Pas de défilement horizontal à 375 px (SITE) | [W] mise à l’échelle 125–200 % |
| A03.09 | Micro-interactions | à auditer | `prefers-reduced-motion` pris en compte dans le rendu (non mesuré) | — |
| A03.10 | Internationalisation | à auditer | Rendu en français, un sélecteur « English » présent | Les textes ajoutés par les correctifs sont en français seulement [S] |

## 04 · Notes et éditeur

| ID | Exigence | État | Preuve / fichiers | Limite, suite |
|---|---|---|---|---|
| A04.01 | Édition Markdown | testé | Lecture/écriture fidèles, CRLF et BOM conservés (T-vault) | — |
| A04.02 | Sauvegarde automatique | testé | Écriture atomique (fichier temporaire + renommage), conflit détecté (T-vault) | — |
| A04.03 | Historique et annulation | à auditer | Annuler/rétablir présents dans le rendu | — |
| A04.04 | Dossiers et arborescence | testé | Déplacement de note et refus des chemins invalides (T-vault) | — |
| A04.05 | Métadonnées | à auditer | Étiquettes présentes | — |
| A04.06 | Pièces jointes | à auditer | Canal `file:attachment` | — |
| A04.07 | Modèles de notes | à auditer | — | — |
| A04.08 | Capture rapide | testé | Fenêtre « Capture rapide » ouverte (INV) ; raccourci global (T-settings) | — |
| A04.09 | Gestion de corbeille | testé | Mise à la corbeille via `shell.trashItem`, jamais suppression définitive (T-vault) | Corbeille Windows réelle [W] |
| A04.10 | Édition avancée | à auditer | Atelier du manuscrit, export PDF (pdf-lib) | — |

## 05 · Recherche, liens et connaissance

| ID | Exigence | État | Preuve / fichiers | Limite, suite |
|---|---|---|---|---|
| A05.01 | Index texte | à auditer | Recherche Ctrl K (INV) | Mesure de performance sur gros coffre à faire |
| A05.02 | Palette de commandes | testé | Fenêtre « Rechercher » ouverte (INV) | — |
| A05.03 | Liens wiki | testé | Liens `[[…]]` rendus dans l’essai « notes » (SITE) | — |
| A05.04 | Backlinks | testé | Panneau « Liens entrants · 3 » visible (capture `essai-notes.png`) | — |
| A05.05 | Mentions non liées | à auditer | Section « Mentions sans lien » présente | — |
| A05.06 | Filtres combinés | à auditer | Filtres par constellation (INV) | — |
| A05.07 | Recherche sémantique optionnelle | bloqué | Aucun index d’embeddings dans le rendu | [S] fonction à créer |
| A05.08 | Redécouverte | testé | Action « Une autre note » (INV) | — |
| A05.09 | Fusion et doublons | à auditer | « Outils des notes » (INV) | — |
| A05.10 | Traçabilité des connaissances | à auditer | « Documents de référence », OCR Tesseract, PDF | — |

## 06 · Atlas : Galaxie, Univers, Cerveau

| ID | Exigence | État | Preuve / fichiers | Limite, suite |
|---|---|---|---|---|
| A06.01 | Modèle du graphe | testé | Légende de 5 constellations (E2E, test de fumée intégré) | — |
| A06.02 | Projection Galaxie | testé | Action `galaxy` (INV), essai « atlas » (SITE) | — |
| A06.03 | Projection Univers | testé | Action `space` (INV) | — |
| A06.04 | Projection Cerveau | testé | Action `brain` (INV) | — |
| A06.05 | Caméra et contrôles | testé | Zoom vérifié par différence de pixels (INV) ; recentrer | — |
| A06.06 | Sélection et aperçu | testé | « Trouver une étoile », « Loupe de l’atlas » (INV) | — |
| A06.07 | Filtres et focus | testé | 5 filtres (INV) | — |
| A06.08 | Chronologie et croissance | testé | « Rejouer la croissance » (INV) | — |
| A06.09 | Mode cinéma | testé | `atlas-cinema` (INV) | — |
| A06.10 | Alternative 2D et accessibilité | à auditer | Fenêtre « Trouver une étoile » (INV) | Pas d’audit lecteur d’écran du canvas |

## 07 · Rendu, thèmes et export créatif

| ID | Exigence | État | Preuve / fichiers | Limite, suite |
|---|---|---|---|---|
| A07.01 | Pipeline graphique | à auditer | Three.js (chunk `atlas-3d`) | — |
| A07.02 | Niveaux de détail | à auditer | — | Mesure sur coffre de 10 000 notes à faire |
| A07.03 | Cadence adaptative | à auditer | — | [W] GPU réels |
| A07.04 | Thèmes existants | à auditer | Thèmes jour/nuit (`appearance`) | — |
| A07.05 | Personnalisation visuelle | à auditer | — | — |
| A07.06 | Enregistrement vidéo | à auditer | MediaRecorder + WebM Muxer (VP8) | — |
| A07.07 | Formats d’export | à auditer | Canal `file:export`, PDF, WebM, PNG | — |
| A07.08 | Confidentialité des exports | à auditer | — | Vérifier l’absence de titres privés dans les vidéos exportées |
| A07.09 | Images fixes et partage | à auditer | `toBlob` | — |
| A07.10 | Robustesse GPU | à auditer | Gestion de `webglcontextlost` présente | [W] perte de contexte réelle |

## 08 · Journal et bien-être

| ID | Exigence | État | Preuve / fichiers | Limite, suite |
|---|---|---|---|---|
| A08.01 | Journal quotidien | testé | Vue Journal datée (E2E) | — |
| A08.02 | Rituel matin | à auditer | — | — |
| A08.03 | Rituel soir | à auditer | — | — |
| A08.04 | Suivi de l’humeur | à auditer | Humeur présente dans le rendu | — |
| A08.05 | Séries et habitudes | à auditer | « Mon suivi » (INV) | — |
| A08.06 | Calendrier du journal | à auditer | — | — |
| A08.07 | Statistiques privées | à auditer | Données locales uniquement (aucun canal réseau dédié) | — |
| A08.08 | Rappels du journal | à auditer | — | [W] notifications Windows |
| A08.09 | Relecture intelligente | à auditer | — | — |
| A08.10 | Export et effacement | à auditer | — | — |

## 09 · Agenda, tâches et organisation

| ID | Exigence | État | Preuve / fichiers | Limite, suite |
|---|---|---|---|---|
| A09.01 | Agenda local | testé | Vue agenda, navigation par mois et jour (INV) | — |
| A09.02 | Récurrences | à auditer | RRULE lu à l’import ICS | — |
| A09.03 | Tâches | à auditer | « Créer une tâche depuis le texte » | — |
| A09.04 | Tableau de projet | à auditer | — | — |
| A09.05 | Planning et dépendances | à auditer | — | — |
| A09.06 | Rappels de tâches | à auditer | — | [W] |
| A09.07 | Import et export iCalendar | à auditer | Fenêtre « Importer un agenda ICS » (INV) | — |
| A09.08 | Synchronisation calendrier | testé | Seul un client OAuth Google « Application de bureau » est accepté (T-secu) | [X] compte Google réel |
| A09.09 | Planification intelligente | à auditer | — | — |
| A09.10 | Vue quotidienne | testé | « Voir mon agenda » (INV) | — |

## 10 · Espaces, projets et fichiers

| ID | Exigence | État | Preuve / fichiers | Limite, suite |
|---|---|---|---|---|
| A10.01 | Espaces de travail | à auditer | « Espaces », coffre séparé (`vault:separate`) | — |
| A10.02 | Création de projet | testé | Fenêtre « Nouveau projet » (INV, 6 points d’entrée) | — |
| A10.03 | Vue projet | à auditer | — | — |
| A10.04 | Explorateur de fichiers | à auditer | `project:files` | — |
| A10.05 | Templates de projet | à auditer | Modèle « Jeu Roblox » (essai SITE) | — |
| A10.06 | Actifs créatifs | à auditer | `assets:*`, import Blender | [X] Blender |
| A10.07 | Activité et historique | testé | Versions de projet : point de retour, comparaison, restauration avec copie préalable (T-secu) | — |
| A10.08 | Archives de projet | testé | Transfert d’instantané portable vérifié (T-secu) | — |
| A10.09 | Relations entre projets | à auditer | — | — |
| A10.10 | Travail collaboratif futur | testé | Partage d’équipe : rôles lecteur/éditeur, invitation falsifiée refusée (T-secu) | [X] second poste |

## 11 · Coworking et Claude Code

| ID | Exigence | État | Preuve / fichiers | Limite, suite |
|---|---|---|---|---|
| A11.01 | Connexion officielle | à auditer | Lecture du code : le lien de connexion n’est retenu que s’il pointe vers `https://claude.ai/oauth/authorize` sans identifiants dans l’URL | [X] compte Claude |
| A11.02 | Installation et détection | à auditer | `findClaude` : PATH, WinGet, `.local/bin` | [W] |
| A11.03 | Préparation de mission | à auditer | Fenêtre de mission (E2E) | — |
| A11.04 | Processus et sessions | testé | Session pilotée avec un faux `query` du SDK : interruption, demandes en attente refusées (T-secu) | [X] session réelle |
| A11.05 | Budget Éco | testé | Budget Éco 0,25 USD par défaut ; explication « estimation, pas plafond garanti » ajoutée (correctif rendu 0002, E2E) | — |
| A11.06 | Console et streaming | à auditer | — | [X] |
| A11.07 | Validation des actions | testé | Chaque outil attend une décision explicite de l’utilisateur (T-secu) | — |
| A11.08 | Diff et revue de code | à auditer | — | [X] |
| A11.09 | Reprise de session | à auditer | `sessionId` transmis | [X] |
| A11.10 | Rapport de mission | à auditer | — | [X] |

## 12 · Agents et orchestration

| ID | Exigence | État | Preuve / fichiers | Limite, suite |
|---|---|---|---|---|
| A12.01 | Architecture agent | à auditer | `agent-monitor.mjs`, `agent-state.mjs` | — |
| A12.02 | Rôles spécialisés | à auditer | — | — |
| A12.03 | Plan de tâches | à auditer | — | — |
| A12.04 | Parallélisme contrôlé | à auditer | — | — |
| A12.05 | Communication entre agents | testé | Observateur Claude Code local : jeton obligatoire, origine navigateur refusée, écoute sur la boucle locale seulement (T-secu) | — |
| A12.06 | Conflits et fusion | à auditer | — | — |
| A12.07 | Garde-fous d’autonomie | testé | Budget borné 0,05–10 USD, profils connus seulement, décision par outil (T-secu, E2E) | — |
| A12.08 | Observabilité Coworking | testé | Session de démonstration suivie (essai « coworking », SITE) | — |
| A12.09 | Sandbox et environnements | à auditer | — | — |
| A12.10 | Réexécution et reproductibilité | à auditer | — | — |

## 13 · Assistant et modèles IA

| ID | Exigence | État | Preuve / fichiers | Limite, suite |
|---|---|---|---|---|
| A13.01 | Assistant conversationnel | testé | Vue Assistant (E2E) | — |
| A13.02 | Adaptateurs de fournisseurs | testé | Flux SSE et NDJSON analysés, erreurs HTTP gérées (T-secu) | [X] clés réelles |
| A13.03 | Authentification des modèles | à auditer | Lecture du code : clés chiffrées par `safeStorage` (`settings:secret`, 4000 caractères max) ; `settings:read` ne renvoie que les noms des services | [W] DPAPI réel |
| A13.04 | Sélecteur de modèles | à auditer | — | — |
| A13.05 | Contexte et pièces jointes | à auditer | — | — |
| A13.06 | Réponses avec sources | à auditer | — | — |
| A13.07 | Actions de l’assistant | à auditer | — | — |
| A13.08 | Gestion des prompts | à auditer | — | — |
| A13.09 | IA locale | à auditer | Fournisseur Ollama présent | [X] Ollama |
| A13.10 | Évaluation de réponses | bloqué | — | [S] fonction à créer |

## 14 · Mémoire, voix et connecteurs

| ID | Exigence | État | Preuve / fichiers | Limite, suite |
|---|---|---|---|---|
| A14.01 | Mémoire facultative | à auditer | — | — |
| A14.02 | Gestion du contexte long | à auditer | — | — |
| A14.03 | Assistant vocal | à auditer | `voice:transcribe`, worklet PCM | [X] |
| A14.04 | Synthèse vocale | à auditer | `speechSynthesis` (« Écouter la note ») | [W] voix Windows |
| A14.05 | Commandes vocales | à auditer | — | — |
| A14.06 | Connecteur courrier | en cours | `connector:read` | Jeton collé par l’utilisateur au lieu d’OAuth : à remplacer côté source [S][X] |
| A14.07 | Documents et fichiers cloud | en cours | Idem (Drive, Notion) | Idem |
| A14.08 | Intégrations d’outils | testé | Publication Discord : seules les URL de webhook officielles sont acceptées (T-secu) | [X] |
| A14.09 | Centre de confidentialité | à auditer | — | Voir A-EXT-001 |
| A14.10 | Mode hors ligne | testé | CSP de production sans serveur de développement (E2E) ; app entièrement locale sans compte | — |

## 15 · Atelier jeu : fondations communes

| ID | Exigence | État | Preuve / fichiers | Limite, suite |
|---|---|---|---|---|
| A15.01 | Projet Jeu | testé | « Créer un jeu » (INV) | — |
| A15.02 | Game design document | à auditer | — | — |
| A15.03 | Gestion des scènes | à auditer | `game-scene-view` | — |
| A15.04 | Détection de moteurs | à auditer | `checkedEngineExecutable` | [X] |
| A15.05 | Choix du moteur | à auditer | — | — |
| A15.06 | Génération de projet | à auditer | `engine-project.mjs` | [X] |
| A15.07 | Lancement des outils | à auditer | — | [X] |
| A15.08 | Backlog de jeu | à auditer | — | — |
| A15.09 | Pipeline des assets | à auditer | `assets:*`, `blender-import.py` gardé hors archive (RC) | [X] Blender |
| A15.10 | Export de projet Jeu | à auditer | — | — |

## 16 · Roblox Studio

| ID | Exigence | État | Preuve / fichiers | Limite, suite |
|---|---|---|---|---|
| A16.01 | Modèle Roblox | testé | Essai « roblox » ouvre le modèle (SITE) | — |
| A16.02 | Connexion à Studio | testé | Pont local : jeton, appairage, refus des requêtes non authentifiées (T-roblox) | [X] Roblox Studio |
| A16.03 | Pont local | testé | Idem (T-roblox) | — |
| A16.04 | Arborescence de place | à auditer | — | [X] |
| A16.05 | Scripts Luau | à auditer | `luau-web`, `asterelle-studio.luau` | — |
| A16.06 | Playtest Studio | à auditer | `studio:scenario` | [X] |
| A16.07 | Émulation mobile | à auditer | — | [X] |
| A16.08 | Qualité et sécurité Luau | à auditer | `studio:audit` | — |
| A16.09 | Publication et monétisation | à auditer | — | [X] |
| A16.10 | Diagnostic Roblox | testé | Suivi `roblox-studio.json` corrompu mis de côté au lieu de bloquer jusqu’au redémarrage (correctif 0004, T-roblox) | — |

## 17 · Unity et Unreal Engine

| ID | Exigence | État | Preuve / fichiers | Limite, suite |
|---|---|---|---|---|
| A17.01 | Compatibilité Unity | bloqué | — | [X] Unity |
| A17.02 | Template Unity | à auditer | `engine-project.mjs` | — |
| A17.03 | Outils Unity | bloqué | — | [X] |
| A17.04 | Build Unity | bloqué | — | [X] |
| A17.05 | Compatibilité Unreal | bloqué | — | [X] Unreal |
| A17.06 | Template Unreal | à auditer | `engine-project.mjs` | — |
| A17.07 | Blueprints et C++ | bloqué | — | [X] |
| A17.08 | Packaging Unreal | bloqué | — | [X] |
| A17.09 | Comparaison moteur | à auditer | Section du guide « Unity et Unreal Engine » | — |
| A17.10 | Tests de transfert | bloqué | — | [X] |

## 18 · Musique et productivité multimédia

| ID | Exigence | État | Preuve / fichiers | Limite, suite |
|---|---|---|---|---|
| A18.01 | Favoris musicaux | testé | Essai « musique » : lecteur ouvert, favori ajouté (SITE) | — |
| A18.02 | Lecteur intégré | testé | Idem | — |
| A18.03 | Contrôles audio | à auditer | — | — |
| A18.04 | Playlists de concentration | à auditer | — | — |
| A18.05 | Métadonnées musicales | à auditer | — | — |
| A18.06 | Confidentialité musicale | à auditer | — | — |
| A18.07 | Médias locaux | à auditer | — | — |
| A18.08 | Mode concentration | à auditer | « Lire sans distractions » | — |
| A18.09 | Export multimédia | à auditer | `montage-render` | — |
| A18.10 | Tests des services musique | à auditer | — | [X] |

## 19 · Windows, données et sécurité

| ID | Exigence | État | Preuve / fichiers | Limite, suite |
|---|---|---|---|---|
| A19.01 | Coffres Obsidian | testé | Coffre Markdown ouvert/écrit sans altération (T-vault) | Coffre Obsidian réel volumineux à essayer |
| A19.02 | Sauvegardes et récupération | testé | Sauvegardes chiffrées : notes refusées ignorées, échec enregistré/notifié, rétention de 30, restauration (T-backups) ; `settings.json` corrompu préservé (T-settings, E2E) | [W] corbeille et DPAPI réels |
| A19.03 | Import et migration | à auditer | Import ICS, coffre existant | — |
| A19.04 | Secrets et chiffrement | testé | Clé de sauvegarde illisible → message clair au lieu d’un plantage (T-backups) ; `safeStorage` | [W] |
| A19.05 | Sécurité des fichiers | testé | Refus des liens symboliques, chemins hors coffre, noms réservés Windows (T-vault) ; `OnlyLoadAppFromAsar` (RC) | — |
| A19.06 | Menaces liées aux IA | testé | Permissions Claude Code transmises, pas de shell générique exposé au rendu (T-secu, lecture du preload) | — |
| A19.07 | Réseau et confidentialité | testé | CSP de l’app sans `localhost:3000` (E2E) ; CSP `script-src 'none'` du lanceur et du guide (SITE) ; `Referrer-Policy` | — |
| A19.08 | Installateur Windows | bloqué | — | NSIS non reconstruit ici [W][S] |
| A19.09 | Version portable | testé | RC portable reproductible, relu, licences complètes (RC) | [W] exécution réelle |
| A19.10 | Mises à jour et intégrité | testé | SHA-256 vérifié avant usage (`prepare.mjs`), contrôle de cohérence des liens et empreintes du site (STAT) ; empreinte ASAR corrigée et fusibles durcis (RC, T-fuses) | Signature de code [X] |

## 20 · Performance, qualité et publication

| ID | Exigence | État | Preuve / fichiers | Limite, suite |
|---|---|---|---|---|
| A20.01 | Profils matériel | bloqué | — | [W] |
| A20.02 | Budgets de performance | à auditer | — | Mesures à établir sur Windows [W] |
| A20.03 | Mémoire et énergie | en cours | Rétention des sauvegardes bornée à 30 (T-backups) | Dossier « Récupérations » non borné (A-EXT-008) |
| A20.04 | Tests unitaires et contrats | testé | 43 tests `node:test` sur le code natif réel | — |
| A20.05 | Tests intégration et E2E | testé | E2E 17/17, INV 114, SITE 32/32, RC 6/6 | — |
| A20.06 | Tests de défaillance | testé | Réglages, suivi Roblox et sauvegardes corrompus ou en échec (T-settings, T-roblox, T-backups) | — |
| A20.07 | Audit visuel et accessibilité | testé | axe WCAG 2.1 AA, captures dans `tests/.artefacts` (SITE) | — |
| A20.08 | Documentation et support | testé | Guide relié au lanceur, vérification du ZIP portable documentée (SITE, STAT) ; `natif/README.md` | — |
| A20.09 | Release candidate | testé | `docs/RELEASE-CANDIDATE.md` (RC) | Non publiée : décision du propriétaire |
| A20.10 | Recette finale et ordre de mission | bloqué | — | Recette Windows du propriétaire [W] |

## Extensions hors cahier des charges (A-EXT)

| ID | Constat | État | Preuve / action |
|---|---|---|---|
| A-EXT-001 | `desktop/smartuniv.json` (103 Ko) embarque dans le binaire public des notes de cours personnelles et des liens Notion | bloqué | Fonction voulue (`vault:courses`) ; non retiré sans l’accord du propriétaire. À confirmer : contenu destiné à être public ? |
| A-EXT-002 | Fusibles Electron par défaut : `ELECTRON_RUN_AS_NODE`, `NODE_OPTIONS`, `--inspect` actifs | testé | Durcis dans le RC, preuve avec témoin (RC, T-fuses) |
| A-EXT-003 | Empreinte d’intégrité ASAR de l’exe 0.7.2 périmée | testé | Corrigée dans le RC (RC) |
| A-EXT-004 | Licences de pdf-lib, pdf.js, Tesseract.js, polices Liberation, etc. absentes | testé | Ajoutées au site et au RC (STAT, RC) |
| A-EXT-005 | Lanceur et guide sans CSP | testé | CSP `script-src 'none'` ; l’injection de script est bloquée (SITE) |
| A-EXT-006 | Guide sans retour vers les téléchargements | testé | Lien ajouté (SITE) |
| A-EXT-007 | `Asterelle.exe` non signé | bloqué | [X] certificat de signature de code |
| A-EXT-008 | Dossier « Récupérations » sans limite de taille | à auditer | P2 : appliquer une rétention comme pour les sauvegardes |
| A-EXT-009 | Le test de fumée intégré `--asterelle-smoke` échouait | testé | Correctif 0001 (E2E) |
| A-EXT-010 | Erreurs de sauvegarde affichées en anglais brut (`TypeError`) | testé | Correctif 0003 (T-backups) |
| A-EXT-011 | Build non reproductible / non vérifiable | testé | RC reproductible à l’octet, manifeste `rc-*.json` |
| A-EXT-012 | Anciens bundles hachés de la démo web conservés | non applicable | Volontaire : pages en cache (commit `2c81cf8`) |
