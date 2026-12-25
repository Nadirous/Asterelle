# Parité Asterelle Rust

Inventaire de ce que la version Rust doit reprendre, établi au Lot 0 le 15 décembre 2026. Une ligne passe à « fait » seulement quand son test de preuve existe dans le workspace `rust/` et passe en CI.

**Sources lues** : branche `source/refonte-atelier` (0.7.2, `src/`, `desktop/`, `native/search/`), `natif/.work/app-0.8.2` (bundle livré et `desktop/bridge-contract.json`, 102 canaux natifs), correctifs `natif/patches/0.8.2` et `natif/renderer-patches/0.8.2`, branche `codex/asterelle-os` (`natif/os/*`), `docs/MATRICE.md`, `docs/INVENTAIRE-NATIF.md`.

**Priorités** : P0 indispensable à la première version utilisable (coffre, notes, recherche, shell, Atlas), P1 attendu à la parité (agenda, journal, agents, sauvegardes), P2 ateliers courants, P3 ateliers rares ou dépendant d’un logiciel tiers.

**Crates** : `core` (coffre, index, liens, tâches, agenda, profil), `search` (moteur repris de `native/search`), `ui` (jetons, composants, shell), `atlas` (projections et rendu GPU), `agents` (Claude Code, Codex, assistant, MCP), `studios` (ateliers), `app` (binaire), `launcher` (installateur et mises à jour). Le préfixe `asterelle-` est omis dans les tableaux.

**État** : `démo` (présent dans la démo du Lot 1, sans le cœur définitif), `à faire`, `fait`.

## 1. Shell et vues

Un seul shell : barre supérieure, dock, feuilles modales. Chaque vue ci-dessous s’ouvre dans ce shell, sans barre latérale propre.

| Vue | Origine 0.8.3 / OS | Crate | Lot | Priorité | Preuve prévue | État |
|---|---|---|---|---|---|---|
| Bureau (scène planète, cartes, dock) | `natif/os/renderer/desktop.mjs`, `home.mjs`, `sky.mjs` | ui, app | 1, 3 | P0 | captures 1024×700 → 2560×1440 sans défilement ; scène calculée hors fil d’interface (mesure) | démo |
| Accueil « Mon atelier » | `src/main.mjs` (`home`), `productivity.mjs` | ui | 3 | P1 | capture + test des actions (nouvelle note, projet, capture) | fait : `accueil::tests`, `the_workshop_home_keeps_its_layout_and_widgets_like_0_8_2`, captures `atelier-*` |
| Notes : liste, dossiers, note ouverte | `src/main.mjs` (`notes`), `note-reading.mjs`, `note-blocks.mjs`, `note-organizer.mjs` | core, ui | 1, 3 | P0 | test d’éditeur (IME, accents, sélection) + aller-retour octet | démo |
| Atlas : Galaxie | `galaxy-atlas.mjs`, `galaxy-canvas.mjs`, `galaxy-model.mjs`, `galaxy-layers.mjs` | atlas | 1, 3 | P0 | 10 000 étoiles ≥ 60 i/s (iGPU), projection déterministe | démo |
| Atlas : Univers, Cerveau | `atlas.mjs`, `dist/assets/atlas-3d-*.js` | atlas | 3 | P0 | test de projection + capture | fait : `universe_and_brain_follow_the_0_8_3_formulas`, captures `atlas-univers-*`, `atlas-cerveau-*` |
| Atlas : Réseau et filtre de carte (0.8.3) | `natif/renderer-patches/0.8.2/0007*`, `source-patches/0001-atlas-reseau.patch` | atlas, search | 3 | P0 | syntaxe du filtre testée (tag:, path:, -terme) | fait : disposition identique à `forceLayout` à 5·10⁻⁷ près (48 et 2 000 notes), `graph::tests`, captures `atlas-reseau-*` |
| Agenda (mois, semaine, ICS, Google) | `calendar*.mjs`, `desktop/calendar-oauth.mjs` | core, ui | 3 | P1 | tests ICS et récurrences, OAuth simulé | fait : `agenda::tests` (récurrences, fuseaux, ICS aller-retour), `calendar::tests` (OAuth PKCE contre un faux Google), `the_agenda_tools_import_export_time_and_link_like_0_8_2`, captures `agenda-*` |
| Journal | `school-journal.mjs`, `personal-*.mjs` | core, ui | 3 | P1 | test des entrées datées | fait : `journal::tests`, `journal_answers_go_into_the_daily_note`, `the_journal_keeps_morning_evening_drafts_and_streak_like_0_8_2`, captures `journal-*`, `journal-concentration-*` |
| Espaces et projets | `projects.mjs`, `team-space.mjs`, `workshop.mjs` | core, studios | 3, 5 | P1 | test d’intégration projets | fait (projets) : `projects::tests`, `projects_live_in_the_vault_like_the_0_8_2` ; ateliers par type et partage d’équipe à venir |
| Ctrl+K (recherche et commandes) | `search-palette.mjs`, `natif/os/renderer/desktop.mjs` (Ctrl+J) | search, ui | 1, 3 | P0 | premier résultat < 16 ms à 10 000 notes | démo |
| Capture rapide (Ctrl+Alt+N) | `src/main.mjs` `capture`, `desktop/main.mjs` `capture:open` | core, app | 3 | P1 | raccourci global Windows + écriture atomique | fait : raccourci de `settings.json` au format 0.8.3 (`shortcut::tests`), pris au système, fenêtre ramenée et capture ouverte (`global_shortcut_opens_quick_capture_from_anywhere`), preuve X11 réelle (BENCH) ; écriture atomique `quick_capture_writes_to_the_inbox`. Reste : passage sur Windows en CI (Lot 7) |
| Réglages et thèmes | `preferences.mjs`, `preferences.css` | ui, core | 3 | P1 | lecture du profil Electron existant, capture par thème | fait : `personalisation-v1` identique à `b5` (`tests/preferences.rs`), `personalisation_is_kept_applied_and_exported_like_0_8_2`, captures `personnaliser-*` ; rendu partiel listé dans PROGRESS-RUST |
| Musique | `music-dock.mjs`, `music-links.mjs` | app | 3 | P2 | test des liens (`test/music-links.test.mjs`) | fait : validation des liens traduite, favoris repris de la 0.8.3, ouverture chez le service (D-19) ; `music::tests`, `music_favorites_follow_the_0_8_3_rules_and_storage` |
| Guide de premier démarrage | `update-guide.mjs`, action `getting-started` | app | 3 | P1 | parcours clavier complet | fait : cinq étapes, Précédent, Suivant, Passer, bouton d’étape, une fois par édition (`rust:guide`), « Premiers pas » dans la palette, Tab gardé dans le guide ; `first_launch_guide_opens_once_and_works_with_the_keyboard` |
| Assistant | `assistant.mjs`, `assistant-checks.mjs`, `desktop/providers.mjs` | agents | 4 | P1 | serveur SSE simulé | fait : quatre fournisseurs au format de la 0.8.2, flux SSE et lignes Ollama, arrêt, comparaison, contexte choisi, origine, export, cas de vérification, clés protégées, conversation propre à chaque projet sous la clé `project-conversation:[coffre, fiche]` de la 0.8.2 (`providers::tests`, `conversation::tests`, `assistant::tests`) ; connecteurs Google/Notion et lecture à voix haute restent à faire |
| Coworking et missions | `coworking*.mjs`, `cowork-*.mjs`, `natif/os/renderer/missions.mjs` | agents, ui | 4 | P1 | client Claude Code simulé | fait (missions, outils, connexion ; sous-dossiers de projet au lot 5) |
| Mémoire | `natif/os/renderer/memory.mjs` | core, agents | 4 | P1 | `natif/os/test/memory.test.mjs` traduit | fait (7 tests traduits, feuille « Ma mémoire ») |
| Correspondances | `natif/os/renderer/matches.mjs` | search | 4 | P1 | `natif/os/test/matches.test.mjs` traduit + défaut n° 4 | fait (4 tests traduits, onglet Correspondances) |
| Relier deux idées (chemin entre notes) | `natif/os/renderer/relations.mjs` | search, atlas | 4 | P1 | chemin le plus court testé sur graphe généré | fait (10 000 notes enchaînées sans récursion, onglet Relier deux idées) |
| Mode Duo Claude Code + Codex | `natif/os/renderer/panels.mjs`, `natif/os/native/runners.mjs`, `jobs.mjs` | agents, ui | 1, 4 | P1 | `natif/os/test/agents.test.mjs` traduit + défaut n° 5 | fait (bureau et lanceurs réels, clients simulés en test) |

## 2. Actions par vue

Reprises de `docs/INVENTAIRE-NATIF.md` (114 actions cliquées sur la 0.7.2 corrigée) et de la table `actions` de `src/main.mjs` (96 entrées). Les actions d’un même groupe partagent le crate et la preuve.

| Groupe | Actions | Crate | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|
| Création | nouvelle note, nouveau projet, créer un jeu, commencer un dessin, tester une idée, réviser un cours, noter une idée | core, ui | 3 | P0 | test d’intégration : fichier créé, révision 1, chemin valide |
| Notes | enregistrer (Ctrl+S), déplacer, corbeille, restaurer, index, portée, ouvrir le dossier, lier, ouvrir dans l’Atlas, versions, lecture à voix haute, mode lecture | core, ui | 3 | P0 | coffre temporaire : conflit détecté, copie de récupération, corbeille Windows |
| Outils des notes | organiseur, tables de données, garder un article, documents de référence (PDF, OCR) | core, studios | 3, 5 | P2 | extraction PDF (`hayro`) comparée à un texte attendu ; OCR par Windows, vérifié au compilateur seulement |
| Atlas | Galaxie, Univers, Cerveau, Réseau, mode cinéma (C), titres (T), rejouer (G), centrer (F), voisinage 1 ou 2 liens, trouver une étoile, loupe, zoom, recentrer, filtres par espace, une autre note | atlas | 1, 3 | P0 | test d’interaction GPUI (touches, focus) + mesure i/s |
| Agenda | rendez-vous détaillé, emploi du temps, importer ICS, relier Google Agenda, mois précédent et suivant, choix du jour | core, ui | 3 | P1 | tests ICS et dates en fuseau Europe/Paris |
| Projets | ouvrir, reprendre, fichiers, corbeille de projet, partage d’équipe (local, invitation, révocation, rejoindre), activité, focus et étapes | core, studios | 3, 5 | P1 | test d’intégration sur projet temporaire |
| Bureau OS | continuer, terminer une tâche, ouvrir l’Atlas, commandes Ctrl+J, épingler et retirer, retour au bureau | ui | 1, 3 | P0 | test GPUI (focus, raccourcis) + capture |
| Agents | connecter, envoyer, arrêter, interrompre, copier la mission, choisir le dossier, décider (accepter ou refuser), installer, se connecter | agents | 4 | P1 | clients simulés, aucun appel payant |
| Sauvegardes | configurer, sauvegarder, arrêter, restaurer, état, récupération | core | 2 | P0 | tests repris de `natif/tests/backups*.test.mjs` |
| Sortie de jeu | vérifier les fichiers, préparer et envoyer sur Discord, lister et lire les sorties | studios | 5 | P2 | serveur Discord simulé |

## 3. Raccourcis

| Raccourci | Effet 0.8.3 / OS | Version Rust | Lot | Preuve prévue |
|---|---|---|---|---|
| Ctrl+K | recherche et commandes | inchangé, absorbe les commandes du bureau | 1 | test GPUI : la palette s’ouvre et reçoit le focus |
| Ctrl+J | commandes du bureau (OS) | redirigé vers Ctrl+K, ouvert sur la section Commandes | 1 | test GPUI |
| Ctrl+Alt+N | capture rapide (raccourci global) | inchangé, raccourci global Windows (crate `windows`) | 3 | Windows CI |
| Ctrl+S | enregistrer la note | inchangé | 3 | test d’éditeur |
| F6 / Maj+F6 | zone suivante ou précédente | inchangé | 3 | test de focus |
| Échap | fermer la feuille, quitter le mode lecture ou le mode cinéma | inchangé | 1 | test GPUI |
| T, C, G, F, flèches | Atlas : titres, cinéma, rejouer, centrer, étoile voisine | inchangé | 3 | test GPUI |
| Ctrl+Entrée | envoyer au panneau Claude | inchangé, sans envoi pendant une composition IME | 4 | test d’éditeur (IME) |
| Raccourcis personnalisés | 2 modificateurs + lettre, Ctrl+Alt+N et Ctrl+Maj+N réservés (`preferences.mjs`) | règles reprises telles quelles | 3 | test unitaire de `shortcutCode` traduit |

## 4. Réglages

Clé `personalisation-v1` du profil Electron, nettoyée par `cleanPreferences` (`src/preferences.mjs`). Le cœur Rust lit le même JSON et applique les mêmes bornes.

| Réglage | Valeurs | Version Rust | Lot |
|---|---|---|---|
| Échelle par vue | 80–150 % | conservé | 3 |
| Noms, ordre, épingles et page de départ des espaces | `home` ou un espace | conservé | 3 |
| Largeur et côté de la bibliothèque et de l’inspecteur | 180–342 px, 174–320 px, gauche ou droite | remplacé par le shell unique ; valeurs lues et ignorées sans perte | 3 |
| Accent, apparence (jour ou nuit), palette (Spectrum, Mono, Aurora, Gold, Ice, Velours) | | jeux de jetons nuit et papier sur les mêmes composants | 1, 3 |
| Surface, densité, contraste, cibles agrandies, tactile, détail | | conservé | 3 |
| Repères d’état (cercle, losange, carré, triangle) | | conservé | 3 |
| Mouvement (système, réduit, complet) | | conservé, branché sur « réduire les animations » de Windows | 1, 3 |
| Police, interligne 1,25–2,4, largeur 38–100, marge 8–66 | | conservé pour la page de note | 3 |
| Vision des couleurs, sons, horaires silencieux | | conservé | 3 |
| Secrets (clés API) | DPAPI via `safeStorage` | lecture DPAPI (crate `windows`), jamais de texte de note dans les préférences | 2 |

Thèmes à reprendre comme jeux de jetons : Signature, Forest, Ice, Gold, Mono, Obsidian, Midnight, Pearl, Aurora, Velours.

## 5. Services natifs

Les 102 canaux de `desktop/bridge-contract.json` (0.8.2) deviennent des appels du cœur. L’interface n’accède jamais au disque.

| Famille | Canaux | Crate | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|
| Coffre | `vault:read`, `save`, `search`, `choose`, `demo`, `courses`, `import-project`, `return-courses`, `note-support`, `separate`, `move`, `trash`, `folder`, `changed` | core | 2 | P0 | écriture atomique, révisions, BOM et CRLF, chemins réservés, surveillance `notify` |
| Récupération et sauvegardes | `recovery:status`, `backups:*` (5) | core | 2 | P0 | sauvegardes chiffrées relues, restauration sur coffre temporaire |
| Instantanés de projet | `snapshot:*` (8) | studios | 2 | P1 | fait (Rust) : liste, création, comparaison, texte, vérification, archive, restauration avec point de retour, transfert |
| Réglages et secrets | `settings:read`, `settings:secret`, `settings:shortcut` | core | 2 | P0 | lecture du profil existant, DPAPI |
| Agenda Google | `calendar-oauth:*` (4) | core | 3 | P2 | OAuth simulé |
| Projets et moteurs | `project:*`, `engine:open-project`, `assets:*` (6) | studios | 5 | P2 | projet temporaire, Blender simulé |
| Partage d’équipe | `team-share:*` (5) | core | 3 | P2 | fait : `share::tests` (invitation relue, révocation, rejeu, expiration), échange croisé avec `team-sharing.mjs` 0.8.2, `a_project_is_shared_on_the_private_network_like_0_8_2` |
| Voix | `voice:transcribe` | agents | 4 | P3 | à décider (voir section 8) |
| Assistant | `assistant:send`, `cancel`, `chunk`, `test` | agents | 4 | P1 | SSE simulé |
| Claude Code | `claude:*` (19) | agents | 4 | P1 | CLI `claude` simulé, dossier temporaire vide, confirmation · fait sauf `claude:subfolders`/`claude:workspace` (lot 5) |
| Agents | `agents:*` (6) | agents | 4 | P1 | état et arrêt testés |
| Roblox Studio | `studio:*` (11) | studios | 5 | P2 | fait (Rust) : pont local réel testé avec un faux plugin HTTP, plugin Luau inchangé ; carnet « Essais du jeu » (six onglets, fiches enregistrées comme la 0.8.2) ; « Conception du jeu », « Récit du jeu », « Progression du jeu », « Ressources du jeu », « Interfaces du jeu », « Guide du jeu », « Versions du projet » et « Sortie du jeu » avec son kit ZIP (témoins du bundle) ; pour tous les projets : « Tableau des tâches », « Voir dans l’agenda » et « Prévoir le projet » (témoins du bundle) |
| Sorties | `release:*` (5) | studios | 5 | P2 | fiche, plateformes, mises à jour, accessibilité et Steam faits (Rust) ; envoi Discord non porté (réseau et secrets) |
| Fichiers et fenêtre | `file:attachment`, `file:export`, `window:menu`, `window:visibility`, `capture:open`, `connector:read` | core, app | 3 | P1 | test d’intégration |

## 6. Bureau OS (0.9.0-rc.1)

| Élément | Origine | Crate | Lot | Preuve prévue | État |
|---|---|---|---|---|---|
| Scène planète et horizon | `sky.mjs` (Canvas 2D) | ui | 1 | portée en Rust (tiny-skia), calculée en tâche de fond, mise en cache disque | démo |
| Dock en verre | `desktop.css` | ui | 1 | flou pré-calculé de la scène, capture | démo |
| Widgets du bureau | `home.mjs`, `pieces.mjs` | ui | 1, 3 | capture sans défilement de 1024×700 à 2560×1440 | démo |
| Mémoire, Correspondances, Relier deux idées | `memory.mjs`, `matches.mjs`, `relations.mjs` | search, agents | 4 | tests `natif/os/test/*` traduits | fait |
| Missions et Duo | `missions.mjs`, `panels.mjs`, `native/runners.mjs`, `native/jobs.mjs` | agents | 4 | délai 3 min, arrêt, budget Éco 0,25 USD affiché comme estimation | Duo fait (texte exact confirmé, arrêt, délai, réponses gardées sur disque) ; missions Coworking faites (feuille, outils validés un par un, connexion officielle) |

## 7. Ateliers

Ordre proposé pour le Lot 5, à confirmer par Nadir. Chaque atelier n’emploie que les composants de `asterelle-ui`.

| Ordre | Atelier | Modules d’origine | Proposition Rust |
|---|---|---|---|
| 1 | Projets et modèles | `projects.mjs`, `workshop.mjs`, `portfolio*.mjs` | core + ui · fait (Rust) : fiches, tâches, modèles ; `asterelle-studios::portfolio` (portefeuille comparé au vrai bundle, `portfolio-0.8.2.json`) et écran Portefeuille de projets (objectifs, charge, dépendances, modèles de rôles) |
| 2 | Jeu | `level*.mjs`, `game-*.mjs`, `scene-*.mjs`, `roblox-studio.mjs`, `engine-project.mjs`, `engines/*` | studios ; niveaux et scènes en GPUI, `mlua` (Luau) pour l’atelier Roblox |
| 3 | Cours et révisions | `study*.mjs`, `course-cards.mjs`, `homework*.mjs`, `oral-preparation.mjs`, `reading-plan.mjs` | core + ui · cœur des cartes porté dans `asterelle-studios::study` (bloc `asterelle-study`, intervalles, évaluation, file, trous) et comparé au vrai bundle (`study-0.8.2.json`) ; cahier de devoirs porté dans `asterelle-studios::homework` (`homework-0.8.2.json`) avec son écran ; outils de révision (`study_tools`, `study-tools-0.8.2.json`) : QCM, paires, rappel libre, progrès, examen, épreuve, images masquées et audio |
| 4 | Dessin | `drawing*.mjs` | studios ; tracés en chemins GPUI, export PNG (`image`) · fait (Rust) : `asterelle-studios::drawing` (journal de gestes `asterelle-drawing` comparé au vrai bundle, `drawing-0.8.2.json`) et Atelier de dessin (brosses, gomme, lasso, plume, maillage, calques et groupes, fusion, comparaison, couleurs, références, cadrages, tranches, export PNG) ; Mise en page portée (`asterelle-studios::layout`, `layout-0.8.2.json`, export PDF/SVG/ZIP) ; reste la pression du stylet, que GPUI ne transmet pas sous Windows |
| 5 | Montage | `montage*.mjs`, `video.mjs`, `wave.mjs` | studios ; `symphonia`, `cpal`, muxeur WebM · fait (Rust) : `asterelle-studios::montage` (carnet comparé au vrai bundle, `montage-0.8.2.json`) et écran Montage (repères, chapitres, plans, extraits A/B, sous-titres VTT) ; reste lecture et rendu vidéo, audio |
| 6 | Budget et business | `budget*.mjs`, `business*.mjs`, `finance*.mjs`, `forecast*.mjs`, `stock-studio.mjs`, `venture*.mjs` | core + ui · fait (Rust) : `asterelle-studios::business` (cahier de tests comparé au vrai bundle, `business-0.8.2.json`) et écran Cahier de tests (hypothèses, éléments observés, essais à seuils, mesures, décisions, bilan Markdown) ; prévisions (`forecast-0.8.2.json`), budget (`budget-0.8.2.json`) et stocks (`inventory-0.8.2.json`) « Banque et administration » (`finance-0.8.2.json`) et « Développer mon activité » (`venture-0.8.2.json`) faits avec leurs écrans |
| 7 | Autres | `manuscript*.mjs`, `layout*.mjs`, `reference-*.mjs`, `vault-tables*.mjs`, `language-packs.mjs`, `inbox-rules.mjs`, `inventory.mjs` | selon le domaine |

## 8. Sans équivalent Rust évident

| Fonction | Aujourd’hui | Proposition |
|---|---|---|
| Rendu 3D de l’Atlas (Univers, Cerveau) et des scènes de jeu | Three.js | Atlas : projection 3D calculée sur CPU, rendu instancié GPUI ; scènes de jeu : surface `wgpu` intégrée au Lot 5 |
| Flou d’arrière-plan | `backdrop-filter` CSS | GPUI 0.3.0 n’a pas de flou d’arrière-plan ; la scène étant une image pré-calculée, on peint sous le dock et les feuilles la même scène floutée hors fil (démontré au Lot 1) |
| Éditeur Markdown riche | `contenteditable` et CodeMirror-like | éditeur GPUI maison sur `EntityInputHandler` (IME, sélection), coloration par `pulldown-cmark` |
| OCR | tesseract.js | moteur OCR de Windows (`Windows.Media.Ocr`) : hors ligne, aucun modèle à embarquer. Jamais essayé sur un vrai scan |
| PDF | pdf.js | `hayro` 0.10.0 (Rust pur) pour le texte et le rendu des pages |
| Transcription vocale | `speech.mjs` (moteur externe) | à garder externe ; décision au Lot 4 |
| Lecture audio des liens musicaux | lecteurs web intégrés | ouverture dans le navigateur par défaut ; lecture locale `symphonia` + `cpal` |
| Export vidéo du montage | MediaRecorder | muxeur WebM pur Rust ; encodage VP8/VP9 à évaluer (taille et licence) |
| Plugin Roblox, import Blender, site | Luau, Python, HTML | restent tels quels (hors périmètre Rust) |

## 9. Exigences du cahier des charges

Générée par `node rust/outils/parite-exigences.mjs` depuis `docs/MATRICE.md`. La preuve prévue est celle de la famille du chapitre ; elle sera précisée ligne par ligne au début du lot concerné.

### 01 · Mission, pilotage et audit

| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|---|
| A01.01 | Mandat principal | en cours | (pilotage) | 0–7 | P1 | PROGRESS-RUST.md, PARITE.md et BENCH.md tenus à jour à chaque lot |
| A01.02 | Sources de vérité | testé | (pilotage) | 0–7 | P1 | PROGRESS-RUST.md, PARITE.md et BENCH.md tenus à jour à chaque lot |
| A01.03 | Inventaire fonctionnel | testé | (pilotage) | 0–7 | P1 | PROGRESS-RUST.md, PARITE.md et BENCH.md tenus à jour à chaque lot |
| A01.04 | Matrice de maturité | testé | (pilotage) | 0–7 | P1 | PROGRESS-RUST.md, PARITE.md et BENCH.md tenus à jour à chaque lot |
| A01.05 | Préservation du produit | testé | (pilotage) | 0–7 | P1 | PROGRESS-RUST.md, PARITE.md et BENCH.md tenus à jour à chaque lot |
| A01.06 | Stratégie de livraison | testé | (pilotage) | 0–7 | P1 | PROGRESS-RUST.md, PARITE.md et BENCH.md tenus à jour à chaque lot |
| A01.07 | Autonomie contrôlée | testé | (pilotage) | 0–7 | P1 | PROGRESS-RUST.md, PARITE.md et BENCH.md tenus à jour à chaque lot |
| A01.08 | Contrat d’exécution | testé | (pilotage) | 0–7 | P1 | PROGRESS-RUST.md, PARITE.md et BENCH.md tenus à jour à chaque lot |
| A01.09 | Gestion du contexte Claude | testé | (pilotage) | 0–7 | P1 | PROGRESS-RUST.md, PARITE.md et BENCH.md tenus à jour à chaque lot |
| A01.10 | Définition globale de terminé | en cours | (pilotage) | 0–7 | P1 | PROGRESS-RUST.md, PARITE.md et BENCH.md tenus à jour à chaque lot |

### 02 · Architecture et fondations

| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|---|
| A02.01 | Audit de la pile | testé | asterelle-core | 2 | P0 | test d’intégration du cœur sur coffre temporaire (`cargo test -p asterelle-core`) |
| A02.02 | Frontières des modules | à auditer | asterelle-core | 2 | P0 | test d’intégration du cœur sur coffre temporaire (`cargo test -p asterelle-core`) |
| A02.03 | IPC natif | testé | asterelle-core | 2 | P0 | test d’intégration du cœur sur coffre temporaire (`cargo test -p asterelle-core`) |
| A02.04 | Gestion des états | à auditer | asterelle-core | 2 | P0 | test d’intégration du cœur sur coffre temporaire (`cargo test -p asterelle-core`) |
| A02.05 | Modèle de données | à auditer | asterelle-core | 2 | P0 | test d’intégration du cœur sur coffre temporaire (`cargo test -p asterelle-core`) |
| A02.06 | Concurrence | testé | asterelle-core | 2 | P0 | test d’intégration du cœur sur coffre temporaire (`cargo test -p asterelle-core`) |
| A02.07 | Cycle de vie | à auditer | asterelle-core | 2 | P0 | test d’intégration du cœur sur coffre temporaire (`cargo test -p asterelle-core`) |
| A02.08 | Erreurs structurées | testé | asterelle-core | 2 | P0 | test d’intégration du cœur sur coffre temporaire (`cargo test -p asterelle-core`) |
| A02.09 | Configuration et flags | testé | asterelle-core | 2 | P0 | test d’intégration du cœur sur coffre temporaire (`cargo test -p asterelle-core`) |
| A02.10 | Dépendances et build | testé | asterelle-core | 2 | P0 | test d’intégration du cœur sur coffre temporaire (`cargo test -p asterelle-core`) |

### 03 · Expérience utilisateur et design

| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|---|
| A03.01 | Identité Asterelle | à auditer | asterelle-ui | 1, 3, 7 | P0 | capture 1440×900, 1920×1080, 1024×700 nuit et papier + test de mise en page GPUI headless |
| A03.02 | Accueil Mon atelier | testé | asterelle-ui | 1, 3, 7 | P0 | capture 1440×900, 1920×1080, 1024×700 nuit et papier + test de mise en page GPUI headless |
| A03.03 | Navigation | testé | asterelle-ui | 1, 3, 7 | P0 | capture 1440×900, 1920×1080, 1024×700 nuit et papier + test de mise en page GPUI headless |
| A03.04 | Commandes clavier | à auditer | asterelle-ui | 1, 3, 7 | P0 | capture 1440×900, 1920×1080, 1024×700 nuit et papier + test de mise en page GPUI headless |
| A03.05 | États vides | à auditer | asterelle-ui | 1, 3, 7 | P0 | capture 1440×900, 1920×1080, 1024×700 nuit et papier + test de mise en page GPUI headless |
| A03.06 | Chargements et erreurs | testé | asterelle-ui | 1, 3, 7 | P0 | capture 1440×900, 1920×1080, 1024×700 nuit et papier + test de mise en page GPUI headless |
| A03.07 | Accessibilité | testé | asterelle-ui | 1, 3, 7 | P0 | capture 1440×900, 1920×1080, 1024×700 nuit et papier + test de mise en page GPUI headless |
| A03.08 | Fenêtres et haute résolution | en cours | asterelle-ui | 1, 3, 7 | P0 | capture 1440×900, 1920×1080, 1024×700 nuit et papier + test de mise en page GPUI headless |
| A03.09 | Micro-interactions | à auditer | asterelle-ui | 1, 3, 7 | P0 | capture 1440×900, 1920×1080, 1024×700 nuit et papier + test de mise en page GPUI headless |
| A03.10 | Internationalisation | à auditer | asterelle-ui | 1, 3, 7 | P0 | capture 1440×900, 1920×1080, 1024×700 nuit et papier + test de mise en page GPUI headless |

### 04 · Notes et éditeur

| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|---|
| A04.01 | Édition Markdown | testé | asterelle-core + asterelle-ui | 2, 3 | P0 | aller-retour octet pour octet (BOM, CRLF) + test d’éditeur GPUI (IME, sélection) |
| A04.02 | Sauvegarde automatique | testé | asterelle-core + asterelle-ui | 2, 3 | P0 | aller-retour octet pour octet (BOM, CRLF) + test d’éditeur GPUI (IME, sélection) |
| A04.03 | Historique et annulation | à auditer | asterelle-core + asterelle-ui | 2, 3 | P0 | aller-retour octet pour octet (BOM, CRLF) + test d’éditeur GPUI (IME, sélection) |
| A04.04 | Dossiers et arborescence | testé | asterelle-core + asterelle-ui | 2, 3 | P0 | aller-retour octet pour octet (BOM, CRLF) + test d’éditeur GPUI (IME, sélection) |
| A04.05 | Métadonnées | à auditer | asterelle-core + asterelle-ui | 2, 3 | P0 | aller-retour octet pour octet (BOM, CRLF) + test d’éditeur GPUI (IME, sélection) |
| A04.06 | Pièces jointes | à auditer | asterelle-core + asterelle-ui | 2, 3 | P0 | aller-retour octet pour octet (BOM, CRLF) + test d’éditeur GPUI (IME, sélection) |
| A04.07 | Modèles de notes | à auditer | asterelle-core + asterelle-ui | 2, 3 | P0 | aller-retour octet pour octet (BOM, CRLF) + test d’éditeur GPUI (IME, sélection) |
| A04.08 | Capture rapide | testé | asterelle-core + asterelle-ui | 2, 3 | P0 | aller-retour octet pour octet (BOM, CRLF) + test d’éditeur GPUI (IME, sélection) |
| A04.09 | Gestion de corbeille | testé | asterelle-core + asterelle-ui | 2, 3 | P0 | aller-retour octet pour octet (BOM, CRLF) + test d’éditeur GPUI (IME, sélection) |
| A04.10 | Édition avancée | à auditer | asterelle-core + asterelle-ui | 2, 3 | P0 | aller-retour octet pour octet (BOM, CRLF) + test d’éditeur GPUI (IME, sélection) |

### 05 · Recherche, liens et connaissance

| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|---|
| A05.01 | Index texte | à auditer | asterelle-search | 2 | P0 | parité des scores et extraits avec le moteur JS sur corpus généré + budget Ctrl+K < 16 ms |
| A05.02 | Palette de commandes | testé | asterelle-search | 2 | P0 | parité des scores et extraits avec le moteur JS sur corpus généré + budget Ctrl+K < 16 ms |
| A05.03 | Liens wiki | testé | asterelle-search | 2 | P0 | parité des scores et extraits avec le moteur JS sur corpus généré + budget Ctrl+K < 16 ms |
| A05.04 | Backlinks | testé | asterelle-search | 2 | P0 | parité des scores et extraits avec le moteur JS sur corpus généré + budget Ctrl+K < 16 ms |
| A05.05 | Mentions non liées | à auditer | asterelle-search | 2 | P0 | parité des scores et extraits avec le moteur JS sur corpus généré + budget Ctrl+K < 16 ms |
| A05.06 | Filtres combinés | à auditer | asterelle-search | 2 | P0 | parité des scores et extraits avec le moteur JS sur corpus généré + budget Ctrl+K < 16 ms |
| A05.07 | Recherche sémantique optionnelle | bloqué | asterelle-search | 2 | P0 | parité des scores et extraits avec le moteur JS sur corpus généré + budget Ctrl+K < 16 ms |
| A05.08 | Redécouverte | testé | asterelle-search | 2 | P0 | parité des scores et extraits avec le moteur JS sur corpus généré + budget Ctrl+K < 16 ms |
| A05.09 | Fusion et doublons | à auditer | asterelle-search | 2 | P0 | parité des scores et extraits avec le moteur JS sur corpus généré + budget Ctrl+K < 16 ms |
| A05.10 | Traçabilité des connaissances | à auditer | asterelle-search | 2 | P0 | parité des scores et extraits avec le moteur JS sur corpus généré + budget Ctrl+K < 16 ms |

### 06 · Atlas : Galaxie, Univers, Cerveau

| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|---|
| A06.01 | Modèle du graphe | testé | asterelle-atlas | 1, 3 | P0 | test de projection déterministe + mesure i/s à 10 000 étoiles |
| A06.02 | Projection Galaxie | testé | asterelle-atlas | 1, 3 | P0 | test de projection déterministe + mesure i/s à 10 000 étoiles |
| A06.03 | Projection Univers | testé | asterelle-atlas | 1, 3 | P0 | test de projection déterministe + mesure i/s à 10 000 étoiles |
| A06.04 | Projection Cerveau | testé | asterelle-atlas | 1, 3 | P0 | test de projection déterministe + mesure i/s à 10 000 étoiles |
| A06.05 | Caméra et contrôles | testé | asterelle-atlas | 1, 3 | P0 | test de projection déterministe + mesure i/s à 10 000 étoiles |
| A06.06 | Sélection et aperçu | testé | asterelle-atlas | 1, 3 | P0 | test de projection déterministe + mesure i/s à 10 000 étoiles |
| A06.07 | Filtres et focus | testé | asterelle-atlas | 1, 3 | P0 | test de projection déterministe + mesure i/s à 10 000 étoiles |
| A06.08 | Chronologie et croissance | testé | asterelle-atlas | 1, 3 | P0 | test de projection déterministe + mesure i/s à 10 000 étoiles |
| A06.09 | Mode cinéma | testé | asterelle-atlas | 1, 3 | P0 | test de projection déterministe + mesure i/s à 10 000 étoiles |
| A06.10 | Alternative 2D et accessibilité | à auditer | asterelle-atlas | 1, 3 | P0 | test de projection déterministe + mesure i/s à 10 000 étoiles |

### 07 · Rendu, thèmes et export créatif

| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|---|
| A07.01 | Pipeline graphique | à auditer | asterelle-ui + asterelle-studios | 3, 5 | P2 | capture par thème, export comparé à un fichier de référence |
| A07.02 | Niveaux de détail | à auditer | asterelle-ui + asterelle-studios | 3, 5 | P2 | capture par thème, export comparé à un fichier de référence |
| A07.03 | Cadence adaptative | à auditer | asterelle-ui + asterelle-studios | 3, 5 | P2 | capture par thème, export comparé à un fichier de référence |
| A07.04 | Thèmes existants | à auditer | asterelle-ui + asterelle-studios | 3, 5 | P2 | capture par thème, export comparé à un fichier de référence |
| A07.05 | Personnalisation visuelle | à auditer | asterelle-ui + asterelle-studios | 3, 5 | P2 | capture par thème, export comparé à un fichier de référence |
| A07.06 | Enregistrement vidéo | à auditer | asterelle-ui + asterelle-studios | 3, 5 | P2 | capture par thème, export comparé à un fichier de référence |
| A07.07 | Formats d’export | à auditer | asterelle-ui + asterelle-studios | 3, 5 | P2 | capture par thème, export comparé à un fichier de référence |
| A07.08 | Confidentialité des exports | à auditer | asterelle-ui + asterelle-studios | 3, 5 | P2 | capture par thème, export comparé à un fichier de référence |
| A07.09 | Images fixes et partage | à auditer | asterelle-ui + asterelle-studios | 3, 5 | P2 | capture par thème, export comparé à un fichier de référence |
| A07.10 | Robustesse GPU | à auditer | asterelle-ui + asterelle-studios | 3, 5 | P2 | capture par thème, export comparé à un fichier de référence |

### 08 · Journal et bien-être

| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|---|
| A08.01 | Journal quotidien | testé | asterelle-core + asterelle-ui | 3 | P1 | test du cœur sur entrées datées + capture |
| A08.02 | Rituel matin | à auditer | asterelle-core + asterelle-ui | 3 | P1 | test du cœur sur entrées datées + capture |
| A08.03 | Rituel soir | à auditer | asterelle-core + asterelle-ui | 3 | P1 | test du cœur sur entrées datées + capture |
| A08.04 | Suivi de l’humeur | à auditer | asterelle-core + asterelle-ui | 3 | P1 | test du cœur sur entrées datées + capture |
| A08.05 | Séries et habitudes | à auditer | asterelle-core + asterelle-ui | 3 | P1 | test du cœur sur entrées datées + capture |
| A08.06 | Calendrier du journal | à auditer | asterelle-core + asterelle-ui | 3 | P1 | test du cœur sur entrées datées + capture |
| A08.07 | Statistiques privées | à auditer | asterelle-core + asterelle-ui | 3 | P1 | test du cœur sur entrées datées + capture |
| A08.08 | Rappels du journal | à auditer | asterelle-core + asterelle-ui | 3 | P1 | test du cœur sur entrées datées + capture |
| A08.09 | Relecture intelligente | à auditer | asterelle-core + asterelle-ui | 3 | P1 | test du cœur sur entrées datées + capture |
| A08.10 | Export et effacement | à auditer | asterelle-core + asterelle-ui | 3 | P1 | test du cœur sur entrées datées + capture |

### 09 · Agenda, tâches et organisation

| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|---|
| A09.01 | Agenda local | testé | asterelle-core | 2, 3 | P1 | tests ICS, récurrences et tâches sur coffre temporaire |
| A09.02 | Récurrences | à auditer | asterelle-core | 2, 3 | P1 | tests ICS, récurrences et tâches sur coffre temporaire |
| A09.03 | Tâches | à auditer | asterelle-core | 2, 3 | P1 | tests ICS, récurrences et tâches sur coffre temporaire |
| A09.04 | Tableau de projet | à auditer | asterelle-core | 2, 3 | P1 | tests ICS, récurrences et tâches sur coffre temporaire |
| A09.05 | Planning et dépendances | à auditer | asterelle-core | 2, 3 | P1 | tests ICS, récurrences et tâches sur coffre temporaire |
| A09.06 | Rappels de tâches | à auditer | asterelle-core | 2, 3 | P1 | tests ICS, récurrences et tâches sur coffre temporaire |
| A09.07 | Import et export iCalendar | à auditer | asterelle-core | 2, 3 | P1 | tests ICS, récurrences et tâches sur coffre temporaire |
| A09.08 | Synchronisation calendrier | testé | asterelle-core | 2, 3 | P1 | tests ICS, récurrences et tâches sur coffre temporaire |
| A09.09 | Planification intelligente | à auditer | asterelle-core | 2, 3 | P1 | tests ICS, récurrences et tâches sur coffre temporaire |
| A09.10 | Vue quotidienne | testé | asterelle-core | 2, 3 | P1 | tests ICS, récurrences et tâches sur coffre temporaire |

### 10 · Espaces, projets et fichiers

| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|---|
| A10.01 | Espaces de travail | à auditer | asterelle-core + asterelle-studios | 3, 5 | P1 | test d’intégration (corbeille, déplacements, projets) |
| A10.02 | Création de projet | testé | asterelle-core + asterelle-studios | 3, 5 | P1 | test d’intégration (corbeille, déplacements, projets) · fait : modèles et refus de la 0.8.2 (`creation_writes_the_0_8_2_template_word_for_word`, `projects_live_in_the_vault_like_the_0_8_2`) |
| A10.03 | Vue projet | à auditer | asterelle-core + asterelle-studios | 3, 5 | P1 | test d’intégration (corbeille, déplacements, projets) · fait : page projet (Reprendre, Tâches, une à la fois, Terminées, Notes du projet), captures `projet-*` ; mêmes données dans la recherche, la page, la note et le disque, projet déplacé marqué indisponible sans rien recréer (`an_edited_project_shows_the_same_data_everywhere`) ; reste : action « Relier le dossier » |
| A10.04 | Explorateur de fichiers | testé | asterelle-core + asterelle-studios | 3, 5 | P1 | test d’intégration (corbeille, déplacements, projets) · fait : liste, corbeille, ZIP et import (`project_files_go_to_the_trash_and_travel_in_a_zip`), captures `fichiers-projet-*` |
| A10.05 | Templates de projet | testé | asterelle-core + asterelle-studios | 3, 5 | P1 | test d’intégration (corbeille, déplacements, projets) · fait : 8 modèles mot pour mot, choix du modèle (capture `nouveau-projet-*`) ; deux projets du même modèle restent indépendants et le modèle ne change pas (`projects_from_one_template_stay_independent`) |
| A10.06 | Actifs créatifs | à auditer | asterelle-core + asterelle-studios | 3, 5 | P1 | test d’intégration (corbeille, déplacements, projets) |
| A10.07 | Activité et historique | testé | asterelle-core + asterelle-studios | 3, 5 | P1 | test d’intégration (corbeille, déplacements, projets) |
| A10.08 | Archives de projet | testé | asterelle-core + asterelle-studios | 3, 5 | P1 | test d’intégration (corbeille, déplacements, projets) · fait : marque d’archive de la 0.8.2 et filtre Archives (`archiving_only_adds_or_removes_the_mark`) |
| A10.09 | Relations entre projets | à auditer | asterelle-core + asterelle-studios | 3, 5 | P1 | test d’intégration (corbeille, déplacements, projets) |
| A10.10 | Travail collaboratif futur | testé | asterelle-core + asterelle-studios | 3, 5 | P1 | test d’intégration (corbeille, déplacements, projets) |

### 11 · Coworking et Claude Code

| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|---|
| A11.01 | Connexion officielle | à auditer | asterelle-agents | 4 | P1 | client Claude Code simulé : confirmation, délai, arrêt, dossier temporaire vide · fait : `claude auth login --claudeai`, lien `claude.ai/oauth/authorize` seul accepté, code collé vérifié, expiration 4 min, annulation · `status_validation_and_the_official_login_with_a_pasted_code`, `the_account_panel_follows_the_official_login_and_is_locked_during_a_mission` ; vrai CLI 2.1.351 lu sans appel payant (`real_claude_is_recognized_and_its_status_read`, ignoré par défaut) |
| A11.02 | Installation et détection | à auditer | asterelle-agents | 4 | P1 | client Claude Code simulé : confirmation, délai, arrêt, dossier temporaire vide · fait : `ASTERELLE_CLAUDE_BIN`, fichier choisi (`claudeExecutable`, vérifié par `--version`), puis dossiers habituels ; jamais un exécutable du coffre ; winget sous Windows (non exécuté ici) · `a_cancelled_or_unknown_client_and_a_file_inside_the_vault_are_refused` ; reste : version minimale de Claude Code non vérifiée |
| A11.03 | Préparation de mission | à auditer | asterelle-agents | 4 | P1 | client Claude Code simulé : confirmation, délai, arrêt, dossier temporaire vide · partiel : dossier du coffre ou dossier choisi, mode Éco/Équilibré, budget, sous-agents gardés sous `claude-options`, demandes par agent (`claude-inbox`, 40 au plus, relire, retirer) · `a_mission_asks_before_each_tool_and_the_settings_lock_for_the_session`, `the_inbox_keeps_demands_per_agent_like_the_0_8_2` ; sous-dossiers d’un projet (`claude:subfolders`, `claude:workspace`) attendent les projets du lot 5 |
| A11.04 | Processus et sessions | testé | asterelle-agents | 4 | P1 | client Claude Code simulé : confirmation, délai, arrêt, dossier temporaire vide · fait : arguments de `claude-desk.mjs`, `initialize`, session gardée d’un message à l’autre · `the_real_process_gets_the_arguments_initialize_and_answers_on_stdin` |
| A11.05 | Budget Éco | testé | asterelle-agents | 4 | P1 | client Claude Code simulé : confirmation, délai, arrêt, dossier temporaire vide · fait : Éco · Haiku 0,25 USD par défaut, bornes 0,05–10, coût affiché comme estimation · `options_and_arguments_follow_claude_options_mjs` |
| A11.06 | Console et streaming | testé | asterelle-agents | 4 | P1 | client Claude Code simulé : confirmation, délai, arrêt, dossier temporaire vide · fait : texte en flux, lignes d’outils « Read · README.md », « Coût estimé de la session » au format `Intl` fr, états et erreurs de la 0.8.2 · `costs_read_like_intl_number_format_fr`, captures `coworking-*` ; flux coupé, abîmé ou hors ordre (`broken_and_out_of_order_output_never_hides_the_final_error`) |
| A11.07 | Validation des actions | testé | asterelle-agents | 4 | P1 | client Claude Code simulé : confirmation, délai, arrêt, dossier temporaire vide · fait : chaque outil attend Refuser / Autoriser, 12 demandes au plus, interruption = refus · `interrupting_denies_pending_tools_and_closing_clears_everything` |
| A11.08 | Diff et revue de code | à auditer | asterelle-agents | 4 | P1 | client Claude Code simulé : confirmation, délai, arrêt, dossier temporaire vide · absent de la 0.8.2 (aucun écran de diff) : rien à porter, détails JSON de l’outil affichés avant accord |
| A11.09 | Reprise de session | à auditer | asterelle-agents | 4 | P1 | client Claude Code simulé : confirmation, délai, arrêt, dossier temporaire vide · comme la 0.8.2 : `--no-session-persistence`, la session vit tant que la feuille la garde ; « Fermer la session » repart de zéro |
| A11.10 | Rapport de mission | à auditer | asterelle-agents | 4 | P1 | client Claude Code simulé : confirmation, délai, arrêt, dossier temporaire vide · la 0.8.2 garde la dernière réponse dans une note : porté (`Boîte de réception/Réponse Claude Code …`), sans le formulaire titre/destination |

### 12 · Agents et orchestration

| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|---|
| A12.01 | Architecture agent | à auditer | asterelle-agents | 4 | P1 | clients simulés Claude Code et Codex, aucun appel payant |
| A12.02 | Rôles spécialisés | à auditer | asterelle-agents | 4 | P1 | clients simulés Claude Code et Codex, aucun appel payant |
| A12.03 | Plan de tâches | à auditer | asterelle-agents | 4 | P1 | clients simulés Claude Code et Codex, aucun appel payant |
| A12.04 | Parallélisme contrôlé | à auditer | asterelle-agents | 4 | P1 | clients simulés Claude Code et Codex, aucun appel payant |
| A12.05 | Communication entre agents | testé | asterelle-agents | 4 | P1 | clients simulés Claude Code et Codex, aucun appel payant |
| A12.06 | Conflits et fusion | à auditer | asterelle-agents | 4 | P1 | clients simulés Claude Code et Codex, aucun appel payant |
| A12.07 | Garde-fous d’autonomie | testé | asterelle-agents | 4 | P1 | clients simulés Claude Code et Codex, aucun appel payant |
| A12.08 | Observabilité Coworking | testé | asterelle-agents | 4 | P1 | clients simulés Claude Code et Codex, aucun appel payant |
| A12.09 | Sandbox et environnements | à auditer | asterelle-agents | 4 | P1 | clients simulés Claude Code et Codex, aucun appel payant |
| A12.10 | Réexécution et reproductibilité | à auditer | asterelle-agents | 4 | P1 | clients simulés Claude Code et Codex, aucun appel payant |

### 13 · Assistant et modèles IA

| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|---|
| A13.01 | Assistant conversationnel | testé | asterelle-agents | 4 | P1 | serveur SSE simulé (ureq) · fait : `a_question_streams_through_the_simulated_server_and_keeps_its_origin`, captures `assistant-*` |
| A13.02 | Adaptateurs de fournisseurs | testé | asterelle-agents | 4 | P1 | serveur SSE simulé (ureq) · fait : requêtes et flux des 4 fournisseurs (`requests_follow_the_0_8_2_shape_for_each_provider`, `each_provider_reads_its_own_stream…`, `the_preview_server_answers_in_the_format_of_each_provider`) |
| A13.03 | Authentification des modèles | à auditer | asterelle-agents | 4 | P1 | serveur SSE simulé (ureq) · fait : clés protégées par le système (`settings.tokens`), jamais affichées ni dans les erreurs (`http_errors_redirects_and_closed_ports_give_french_messages_without_the_key`, `keys_and_models_are_checked_before_sending…`), onglet Clés ; clé refusée, quota épuisé et panne distingués (`a_refused_key_and_a_spent_quota_have_their_own_message`) |
| A13.04 | Sélecteur de modèles | à auditer | asterelle-agents | 4 | P1 | serveur SSE simulé (ureq) · fait : choix du fournisseur et du modèle gardés sous `models`, « Tester la connexion » liste les modèles (`model_lists_are_read_for_every_provider`) |
| A13.05 | Contexte et pièces jointes | à auditer | asterelle-agents | 4 | P1 | serveur SSE simulé (ureq) · fait : notes, faits, pièces jointes texte, 20 derniers messages, limite 240 000 caractères (`the_context_is_sent_with_the_same_words_and_limits_as_0_8_2`) |
| A13.06 | Réponses avec sources | à auditer | asterelle-agents | 4 | P1 | serveur SSE simulé (ureq) · fait : origine de chaque réponse (modèle, longueur, notes, fichiers, faits) |
| A13.07 | Actions de l’assistant | à auditer | asterelle-agents | 4 | P1 | serveur SSE simulé (ureq) · partiel : export Markdown dans le coffre (`the_assistant_opens_from_the_palette_and_exports_into_the_vault`) ; lecture à voix haute à faire |
| A13.08 | Gestion des prompts | à auditer | asterelle-agents | 4 | P1 | serveur SSE simulé (ureq) · partiel : longueurs de réponse Libre à Détaillée ; faits réutilisables |
| A13.09 | IA locale | à auditer | asterelle-agents | 4 | P1 | serveur SSE simulé (ureq) · fait : Ollama local sans clé sur 127.0.0.1:11434 |
| A13.10 | Évaluation de réponses | bloqué | asterelle-agents | 4 | P1 | serveur SSE simulé (ureq) · fait : cas à trouver / à éviter sans accents ni casse (`answer_checks_ignore_accents_and_case`), onglet Vérifier |

### 14 · Mémoire, voix et connecteurs

| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|---|
| A14.01 | Mémoire facultative | à auditer | asterelle-agents + asterelle-core | 4 | P2 | test du cœur + connecteur MCP simulé (rmcp) |
| A14.02 | Gestion du contexte long | à auditer | asterelle-agents + asterelle-core | 4 | P2 | test du cœur + connecteur MCP simulé (rmcp) |
| A14.03 | Assistant vocal | à auditer | asterelle-agents + asterelle-core | 4 | P2 | test du cœur + connecteur MCP simulé (rmcp) |
| A14.04 | Synthèse vocale | à auditer | asterelle-agents + asterelle-core | 4 | P2 | test du cœur + connecteur MCP simulé (rmcp) |
| A14.05 | Commandes vocales | à auditer | asterelle-agents + asterelle-core | 4 | P2 | test du cœur + connecteur MCP simulé (rmcp) |
| A14.06 | Connecteur courrier | en cours | asterelle-agents + asterelle-core | 4 | P2 | test du cœur + connecteur MCP simulé (rmcp) |
| A14.07 | Documents et fichiers cloud | en cours | asterelle-agents + asterelle-core | 4 | P2 | test du cœur + connecteur MCP simulé (rmcp) |
| A14.08 | Intégrations d’outils | testé | asterelle-agents + asterelle-core | 4 | P2 | test du cœur + connecteur MCP simulé (rmcp) |
| A14.09 | Centre de confidentialité | à auditer | asterelle-agents + asterelle-core | 4 | P2 | test du cœur + connecteur MCP simulé (rmcp) |
| A14.10 | Mode hors ligne | testé | asterelle-agents + asterelle-core | 4 | P2 | test du cœur + connecteur MCP simulé (rmcp) |

### 15 · Atelier jeu : fondations communes

| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|---|
| A15.01 | Projet Jeu | testé | asterelle-studios | 5 | P2 | tests des formats de niveaux et scènes repris de `test/levels*.test.mjs` · fait (Rust) : Atelier 2D, niveaux `asterelle-level` écrits octet pour octet comme la 0.8.2 (`levels-0.8.2.json` tiré du vrai bundle), pinceau par calque, gomme, essai au clavier, parcours des cristaux · `tests/levels.rs`, `the_2d_workshop_paints_saves_and_plays_levels_on_disk`, captures `atelier-2d-*` |
| A15.02 | Game design document | à auditer | asterelle-studios | 5 | P2 | tests des formats de niveaux et scènes repris de `test/levels*.test.mjs` |
| A15.03 | Gestion des scènes | à auditer | asterelle-studios | 5 | P2 | tests des formats de niveaux et scènes repris de `test/levels*.test.mjs` |
| A15.04 | Détection de moteurs | à auditer | asterelle-studios | 5 | P2 | tests des formats de niveaux et scènes repris de `test/levels*.test.mjs` |
| A15.05 | Choix du moteur | à auditer | asterelle-studios | 5 | P2 | tests des formats de niveaux et scènes repris de `test/levels*.test.mjs` |
| A15.06 | Génération de projet | à auditer | asterelle-studios | 5 | P2 | tests des formats de niveaux et scènes repris de `test/levels*.test.mjs` |
| A15.07 | Lancement des outils | à auditer | asterelle-studios | 5 | P2 | tests des formats de niveaux et scènes repris de `test/levels*.test.mjs` |
| A15.08 | Backlog de jeu | à auditer | asterelle-studios | 5 | P2 | tests des formats de niveaux et scènes repris de `test/levels*.test.mjs` |
| A15.09 | Pipeline des assets | à auditer | asterelle-studios | 5 | P2 | tests des formats de niveaux et scènes repris de `test/levels*.test.mjs` |
| A15.10 | Export de projet Jeu | à auditer | asterelle-studios | 5 | P2 | tests des formats de niveaux et scènes repris de `test/levels*.test.mjs` |

### 16 · Roblox Studio

| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|---|
| A16.01 | Modèle Roblox | porté | asterelle-studios | 5 | P2 | `tests/roblox.rs` sur `roblox-0.8.2.json` (note de place, plugin et parcours octet pour octet) |
| A16.02 | Connexion à Studio | porté | asterelle-studios | 5 | P2 | `tests/bridge.rs` (faux plugin HTTP) et `the_roblox_studio_links_a_place_and_prepares_a_version_on_disk` |
| A16.03 | Pont local | porté | asterelle-studios | 5 | P2 | `tests/bridge.rs` : jeton, `Origin`, taille, expiration, résultat unique, suivi illisible |
| A16.04 | Arborescence de place | à auditer | asterelle-studios | 5 | P2 | pont Roblox simulé + `asterelle-studio.luau` inchangé, vérifié par mlua |
| A16.05 | Scripts Luau | porté | asterelle-studios | 5 | P2 | module Luau compilé par `mlua` avant envoi (erreur `Asterelle:2:` testée) |
| A16.06 | Playtest Studio | porté | asterelle-studios | 5 | P2 | scénario rejoué et contrôle de carte via le pont (`tests/bridge.rs`) |
| A16.07 | Émulation mobile | à auditer | asterelle-studios | 5 | P2 | pont Roblox simulé + `asterelle-studio.luau` inchangé, vérifié par mlua |
| A16.08 | Qualité et sécurité Luau | à auditer | asterelle-studios | 5 | P2 | pont Roblox simulé + `asterelle-studio.luau` inchangé, vérifié par mlua |
| A16.09 | Publication et monétisation | à auditer | asterelle-studios | 5 | P2 | pont Roblox simulé + `asterelle-studio.luau` inchangé, vérifié par mlua |
| A16.10 | Diagnostic Roblox | testé | asterelle-studios | 5 | P2 | pont Roblox simulé + `asterelle-studio.luau` inchangé, vérifié par mlua |

### 17 · Unity et Unreal Engine

| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|---|
| A17.01 | Compatibilité Unity | bloqué | asterelle-studios | 5 | P3 | projets Unity et Unreal générés comparés aux gabarits |
| A17.02 | Template Unity | testé | asterelle-studios | 5 | P3 | fait : `engine::export` octet par octet contre `tests/fixtures/engine-0.8.2.json` (`tests/engine.rs`), écriture sans écrasement et lancement testés (`unity_and_unreal_projects_are_zipped_written_and_launched_like_0_8_2`), captures `moteur-*` |
| A17.03 | Outils Unity | bloqué | asterelle-studios | 5 | P3 | projets Unity et Unreal générés comparés aux gabarits |
| A17.04 | Build Unity | bloqué | asterelle-studios | 5 | P3 | projets Unity et Unreal générés comparés aux gabarits |
| A17.05 | Compatibilité Unreal | bloqué | asterelle-studios | 5 | P3 | projets Unity et Unreal générés comparés aux gabarits |
| A17.06 | Template Unreal | testé | asterelle-studios | 5 | P3 | fait : `engine::export` octet par octet contre `tests/fixtures/engine-0.8.2.json` (`tests/engine.rs`), écriture sans écrasement et lancement testés (`unity_and_unreal_projects_are_zipped_written_and_launched_like_0_8_2`), captures `moteur-*` |
| A17.07 | Blueprints et C++ | bloqué | asterelle-studios | 5 | P3 | projets Unity et Unreal générés comparés aux gabarits |
| A17.08 | Packaging Unreal | bloqué | asterelle-studios | 5 | P3 | projets Unity et Unreal générés comparés aux gabarits |
| A17.09 | Comparaison moteur | à auditer | asterelle-studios | 5 | P3 | projets Unity et Unreal générés comparés aux gabarits |
| A17.10 | Tests de transfert | bloqué | asterelle-studios | 5 | P3 | projets Unity et Unreal générés comparés aux gabarits |

### 18 · Musique et productivité multimédia

| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|---|
| A18.01 | Favoris musicaux | testé | asterelle-studios | 5 | P2 | décodage symphonia, export muxé relu |
| A18.02 | Lecteur intégré | testé | asterelle-studios | 5 | P2 | décodage symphonia, export muxé relu |
| A18.03 | Contrôles audio | à auditer | asterelle-studios | 5 | P2 | décodage symphonia, export muxé relu |
| A18.04 | Playlists de concentration | à auditer | asterelle-studios | 5 | P2 | décodage symphonia, export muxé relu |
| A18.05 | Métadonnées musicales | à auditer | asterelle-studios | 5 | P2 | décodage symphonia, export muxé relu |
| A18.06 | Confidentialité musicale | à auditer | asterelle-studios | 5 | P2 | décodage symphonia, export muxé relu |
| A18.07 | Médias locaux | à auditer | asterelle-studios | 5 | P2 | décodage symphonia, export muxé relu |
| A18.08 | Mode concentration | à auditer | asterelle-studios | 5 | P2 | décodage symphonia, export muxé relu |
| A18.09 | Export multimédia | à auditer | asterelle-studios | 5 | P2 | décodage symphonia, export muxé relu |
| A18.10 | Tests des services musique | à auditer | asterelle-studios | 5 | P2 | décodage symphonia, export muxé relu |

### 19 · Windows, données et sécurité

| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|---|
| A19.01 | Coffres Obsidian | testé | asterelle-core + asterelle-launcher | 2, 6 | P0 | tests DPAPI, chemins réservés, écriture atomique, empreintes SHA-256 (Windows CI) |
| A19.02 | Sauvegardes et récupération | testé | asterelle-core + asterelle-launcher | 2, 6 | P0 | tests DPAPI, chemins réservés, écriture atomique, empreintes SHA-256 (Windows CI) |
| A19.03 | Import et migration | testé | asterelle-core + asterelle-launcher | 2, 6 | P0 | tests DPAPI, chemins réservés, écriture atomique, empreintes SHA-256 (Windows CI) · fait (Rust) : reprise du profil 0.8.3 puis de l’aperçu, copie sans modifier la source, retour arrière (`migration.rs`, `store.rs`) |
| A19.04 | Secrets et chiffrement | testé | asterelle-core + asterelle-launcher | 2, 6 | P0 | tests DPAPI, chemins réservés, écriture atomique, empreintes SHA-256 (Windows CI) |
| A19.05 | Sécurité des fichiers | testé | asterelle-core + asterelle-launcher | 2, 6 | P0 | tests DPAPI, chemins réservés, écriture atomique, empreintes SHA-256 (Windows CI) |
| A19.06 | Menaces liées aux IA | testé | asterelle-core + asterelle-launcher | 2, 6 | P0 | tests DPAPI, chemins réservés, écriture atomique, empreintes SHA-256 (Windows CI) |
| A19.07 | Réseau et confidentialité | testé | asterelle-core + asterelle-launcher | 2, 6 | P0 | tests DPAPI, chemins réservés, écriture atomique, empreintes SHA-256 (Windows CI) |
| A19.08 | Installateur Windows | testé en local, essai Windows en CI | asterelle-core + asterelle-launcher | 2, 6 | P0 | tests DPAPI, chemins réservés, écriture atomique, empreintes SHA-256 (Windows CI) · fait (Rust) : `asterelle-launcher`, `tests/lifecycle.rs`, `outils/essai-installateur.ps1` ; exécutables non signés faute de certificat |
| A19.09 | Version portable | testé | asterelle-core + asterelle-launcher | 2, 6 | P0 | tests DPAPI, chemins réservés, écriture atomique, empreintes SHA-256 (Windows CI) |
| A19.10 | Mises à jour et intégrité | testé | asterelle-core + asterelle-launcher | 2, 6 | P0 | tests DPAPI, chemins réservés, écriture atomique, empreintes SHA-256 (Windows CI) |

### 20 · Performance, qualité et publication

| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|---|
| A20.01 | Profils matériel | bloqué | tous | 1–7 | P0 | rust/BENCH.md mesuré sur Linux CI et Windows CI |
| A20.02 | Budgets de performance | à auditer | tous | 1–7 | P0 | rust/BENCH.md mesuré sur Linux CI et Windows CI |
| A20.03 | Mémoire et énergie | en cours | tous | 1–7 | P0 | rust/BENCH.md mesuré sur Linux CI et Windows CI |
| A20.04 | Tests unitaires et contrats | testé | tous | 1–7 | P0 | rust/BENCH.md mesuré sur Linux CI et Windows CI |
| A20.05 | Tests intégration et E2E | testé | tous | 1–7 | P0 | rust/BENCH.md mesuré sur Linux CI et Windows CI |
| A20.06 | Tests de défaillance | testé | tous | 1–7 | P0 | rust/BENCH.md mesuré sur Linux CI et Windows CI |
| A20.07 | Audit visuel et accessibilité | testé | tous | 1–7 | P0 | rust/BENCH.md mesuré sur Linux CI et Windows CI |
| A20.08 | Documentation et support | testé | tous | 1–7 | P0 | rust/BENCH.md mesuré sur Linux CI et Windows CI |
| A20.09 | Release candidate | testé | tous | 1–7 | P0 | rust/BENCH.md mesuré sur Linux CI et Windows CI |
| A20.10 | Recette finale et ordre de mission | bloqué | tous | 1–7 | P0 | rust/BENCH.md mesuré sur Linux CI et Windows CI |

### Extensions (A-EXT)

| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |
|---|---|---|---|---|---|---|
| A-EXT-001 | `desktop/smartuniv.json` (103 Ko) embarque dans le binaire public des notes de cours personnelles et des liens Notion | bloqué | selon le domaine | 2–5 | P2 | reprise du test existant `natif/tests/*` traduit en Rust |
| A-EXT-002 | Fusibles Electron par défaut : `ELECTRON_RUN_AS_NODE`, `NODE_OPTIONS`, `--inspect` actifs | testé | selon le domaine | 2–5 | P2 | reprise du test existant `natif/tests/*` traduit en Rust |
| A-EXT-003 | Empreinte d’intégrité ASAR de l’exe 0.7.2 périmée | testé | selon le domaine | 2–5 | P2 | reprise du test existant `natif/tests/*` traduit en Rust |
| A-EXT-004 | Licences de pdf-lib, pdf.js, Tesseract.js, polices Liberation, etc. absentes | testé | selon le domaine | 2–5 | P2 | reprise du test existant `natif/tests/*` traduit en Rust |
| A-EXT-005 | Lanceur et guide sans CSP | testé | selon le domaine | 2–5 | P2 | reprise du test existant `natif/tests/*` traduit en Rust |
| A-EXT-006 | Guide sans retour vers les téléchargements | testé | selon le domaine | 2–5 | P2 | reprise du test existant `natif/tests/*` traduit en Rust |
| A-EXT-007 | `Asterelle.exe` non signé | bloqué | selon le domaine | 2–5 | P2 | reprise du test existant `natif/tests/*` traduit en Rust |
| A-EXT-008 | Dossier « Récupérations » sans limite de taille | à auditer | selon le domaine | 2–5 | P2 | reprise du test existant `natif/tests/*` traduit en Rust |
| A-EXT-009 | Le test de fumée intégré `--asterelle-smoke` échouait | testé | selon le domaine | 2–5 | P2 | reprise du test existant `natif/tests/*` traduit en Rust |
| A-EXT-010 | Erreurs de sauvegarde affichées en anglais brut (`TypeError`) | testé | selon le domaine | 2–5 | P2 | reprise du test existant `natif/tests/*` traduit en Rust |
| A-EXT-011 | Build non reproductible / non vérifiable | testé | selon le domaine | 2–5 | P2 | reprise du test existant `natif/tests/*` traduit en Rust |
| A-EXT-012 | Anciens bundles hachés de la démo web conservés | non applicable | selon le domaine | 2–5 | P2 | reprise du test existant `natif/tests/*` traduit en Rust |
