# Asterelle Rust — avancement

À lire en début de session, avec `rust/PARITE.md` et `rust/BENCH.md`. Branche : `claude/asterelle-rust`.

## État

| Lot | Contenu | État |
|---|---|---|
| 0 | Inventaire de parité `rust/PARITE.md` | fait (`50450d9`) |
| 1 | Démo GPUI : Bureau, Notes, Atlas, Ctrl+K, feuille Mode Duo, thèmes nuit et papier | fait, validé par Nadir (« fini le dev ») |
| 2 | Cœur : coffre sur disque, écriture atomique, conflits, révisions, surveillance, corbeille, sauvegardes chiffrées, profil, agenda, journal, données de la 0.8.3 | fait (`a99ad8b`, `c203014`) |
| 3 | Shell : Agenda, Journal, Espaces, Réglages, formulaires (nouvelle note, renommer, corbeille, rendez-vous, capture rapide, sauvegardes), cases du Bureau | fait : vues, Atlas (4 projections, filtre, repères, voisinage, touches), musique, guide de premier démarrage, raccourci global Ctrl+Alt+N (prouvé sous X11, Windows en CI au Lot 7) |
| 4 | Mémoire, Relier deux idées, Correspondances, Mode Duo Claude Code + Codex | en cours : mémoire, correspondances, bureau des consultations et lanceurs portés avec leurs tests ; feuille « Ma mémoire » ; Duo branché sur le vrai bureau. Assistant (4 fournisseurs, flux, clés, vérification) porté. Coworking porté : missions Claude Code avec chaque outil validé, connexion officielle, demandes par agent. Restent les extras de l’Assistant (projets, connecteurs, voix) |
| 5 | Ateliers | en cours : projets et modèles portés (« Mon atelier », page projet, tâches, consignes découpées, archives). Restent les ateliers par type (Jeu, Roblox, cours, dessin, montage, business) |
| 6–7 | Distribution, parité | à faire |

Demande de Nadir (15 décembre) : finir le développement, puis mettre l’aperçu dans le launcher, en préversion séparée qui laisse la 0.8.3 par défaut.

## Commandes

```sh
cd rust
cargo test --workspace                                   # 261 tests
cargo clippy --workspace --all-targets -- -D warnings
cargo run --release -p asterelle-captures -- captures/apres   # captures + mesures.json
xvfb-run -a cargo run -p asterelle-app --example raccourci_x11   # raccourci global réel
cargo run --release -p asterelle-app --example mesure_memoire     # mémoire sur 10 000 notes
cargo run --release -p asterelle-app --example mesure_projets     # Mon atelier sur 10 000 notes
ASTERELLE_CLIENTS_SIMULES=1 cargo run --release -p asterelle-app  # Duo et Assistant sans appel réel
cargo run --release -p asterelle-app                     # la démo
ASTERELLE_THEME=papier cargo run --release -p asterelle-app
ASTERELLE_MOUVEMENT_REDUIT=1 cargo run --release -p asterelle-app
```

Toolchain épinglée : Rust 1.100.0 (`rust/rust-toolchain.toml`), GPUI 0.3.0. Sous Linux, paquets `libxkbcommon-x11-dev libwayland-dev libvulkan1` (voir la CI).

## Crates

- `asterelle-core` : coffre en mémoire, coffre de démonstration (48 notes), coffre synthétique, dates en français.
- `asterelle-search` : repli des accents, classement, `search_top`.
- `asterelle-ui` : jetons (`theme`), composants, Markdown rendu, éditeur (IME, graphèmes, UTF-16), scène planète portée de `sky.mjs` (tiny-skia, tâche de fond, cache disque), verre dépoli.
- `asterelle-atlas` : modèle de galaxie déterministe, caméra, sélection, textures cuites et quads.
- `asterelle-app` : shell unique (barre, dock, feuilles), Bureau, Notes, Atlas, palette, Mode Duo.
- `asterelle-captures` : outil de captures et de mesures headless, jamais livré.

## Ce que le Lot 1 prouve

| Exigence | Preuve |
|---|---|
| Flou sous le dock et les feuilles | GPUI 0.3.0 n’a pas de flou d’arrière-plan : la scène est une image, on peint sa version floutée sous le verre (D-13). Captures `bureau-*`, `duo-*` |
| Scène hors fil d’interface et en cache | `scene.rs` : calcul sur l’exécuteur de fond, cache dans `Asterelle/scene` ; 164–177 ms hors fil (BENCH) |
| 10 000 étoiles fluides | Atlas 10 000 : 0,5 ms de loin, 1,5 ms de près par image (BENCH), captures `atlas-nuit-1920x1080-10000*` |
| Galaxie fidèle à la 0.8.3 | voiles, poussière, croix de diffraction, orbite et repères (D-18) ; `bake::tests`, `orbit_surrounds_the_families_and_hubs_sit_on_it` ; captures `atlas-*-ensemble` |
| Éditeur : accents, IME, sélection | `asterelle-ui` `editor::tests` (composition marquée puis validée, graphèmes décomposés, Maj+flèches, UTF-16, collage sur une ligne) |
| Échelle Windows 100–200 % | captures `bureau-nuit-1440x900-125/150/200`, mises en page vérifiées |
| Défaut 2, Bureau coupé | 6 mises en page sans défilement de 1024×700 à 1920×1080, et test `bureau_cards_shrink_but_stay_readable` |
| Défaut 3, pied des feuilles | sonde du pied vérifiée aux 3 tailles et dans les 2 thèmes |
| Défaut 5, Duo | Markdown rendu ; « Note « Optique », texte entier » affiché ; rien n’est envoyé sans confirmation ; réponses gardées jusqu’à Garder ou Effacer (`duo::tests`, `duo_results_survive_closing_the_sheet`) |
| Défaut 7, page de note | Modifier, Lier et un menu « Plus » ; lien d’évitement premier arrêt de tabulation (`skip_link_is_the_first_tab_stop_and_reaches_the_note`) |
| Ctrl+K absorbe Ctrl+J | `ctrl_j_opens_the_same_palette_as_ctrl_k` |
| Protections Duo | délai 3 min, arrêt, estimation Éco sur 0,25 $ (`duo::tests`) |

Corrigé en route : GPUI ne lie pas Tab par défaut, donc aucun contrôle n’était atteignable au clavier. Ajout des actions `Suivant` et `Precedent`.

## Ce que les Lots 2 et 3 prouvent

| Exigence | Preuve |
|---|---|
| Coffre 0.8.3 ouvert sans conversion | `disk::tests` (9 tests traduits de `natif/tests/vault.test.mjs`) : BOM et fins de ligne gardés, chemins Windows refusés, conflit sans écrasement |
| Sauvegardes lisibles dans les deux sens | Rust lit le fichier écrit par `encrypted-backups.mjs` ; Node relit la copie scellée par Rust ; `configure_then_run_writes_a_copy_node_can_read` |
| Agenda et journal identiques à la 0.8.3 | ICS octet pour octet identique à `calendarFile` ; bloc journal identique ; `agenda::tests`, `journal::tests` |
| Données de l’Electron reprises | `kv::tests` lit un vrai `Local Storage/leveldb` d’Electron (UTF-16 compris) |
| Écritures depuis l’interface | `ctrl_n_creates_a_note_on_disk_and_opens_it_for_editing`, `rename_moves_the_file_and_trash_keeps_a_copy`, `quick_capture_writes_to_the_inbox`, `journal_answers_go_into_the_daily_note`, `ticking_a_bureau_task_writes_the_checkbox`, `agenda_events_are_stored_in_the_0_8_3_format` |
| Changer de coffre, sauvegardes, restauration, thème gardé | `switching_vault_is_remembered_and_backups_follow_the_0_8_3_settings` (profil temporaire, jamais `%APPDATA%`) |
| Phrase secrète masquée | `secret_fields_hide_the_text_and_refuse_copy` |
| Captures | `agenda-*`, `agenda-formulaire-*`, `journal-*`, `espaces-*`, `reglages-*`, `nouvelle-note-*` aux 3 tailles et dans les 2 thèmes |
| Atlas Réseau identique à la 0.8.3 | disposition par forces comparée à `forceLayout` sous Node : écart ≤ 5·10⁻⁷ à 48 et 2 000 notes (BENCH) ; `force_layout_is_deterministic_separates_groups_and_fits_the_frame` |
| Univers et Cerveau | formules `clusterLocation` et `brainPosition` reprises, même tirage par chemin ; `universe_and_brain_follow_the_0_8_3_formulas` |
| Filtre de carte | syntaxe de la 0.8.3 (mots, "exact", -exclusion, #tag, tag:, dossier:, titre:, liens:>3, OU) ; `query_syntax_like_0_8_3`, `filters_select_the_right_notes`, étiquettes YAML et en ligne `tags::tests` |
| Repères et voisinage | notes pivots, ponts, isolées ; voisins à un et deux liens ; `insights_find_hubs_bridges_and_orphans`, `filter_and_neighbourhood_dim_the_other_stars` |
| Projections et filtre gardés au rechargement | `atlas_projections_filter_and_reload_keep_their_state` (coffre temporaire) |
| Touches de l’Atlas | 1 à 4, T, F, G, C, flèches ; `keyboard_titles_centre_replay_and_arrows` |
| Projection de l’Atlas gardée | clé `atlas-mode` de la 0.8.3 (galaxy, space, brain, network) lue au démarrage et écrite au changement ; `atlas_projection_is_written_with_the_0_8_3_key`, `music_favorites_follow_the_0_8_3_rules_and_storage` |
| Raccourci global de capture | format `CommandOrControl+Alt+N` de la 0.8.3 (`shortcut::tests`), `hotkey::tests`, `global_shortcut_opens_quick_capture_from_anywhere` ; exemple `raccourci_x11` : rien sans enregistrement, reçu en 49 ms après, doublon refusé |
| Guide de premier démarrage | cinq étapes sur le modèle de `update-guide.mjs`, ouvert une fois (`rust:guide`), rouvert par « Premiers pas », flèches, Tab gardé, Entrée active le bouton d’étape ; `first_launch_guide_opens_once_and_works_with_the_keyboard` ; captures `guide-*`, `guide-atlas-*` |
| Musique | liens Spotify, Apple Music, Deezer validés comme `musicLink()` ; favoris `music-favorites` repris et écrits au même format ; doublons refusés ; ouverture chez le service (D-19) ; captures `musique-*` |

## Ce que le Lot 4 prouve (en cours)

| Exigence | Preuve |
|---|---|
| Mémoire et correspondances fidèles à `codex/asterelle-os` | `memory.test.mjs` et `matches.test.mjs` passent 11/11 sur la référence ; leurs traductions passent 11/11 (`asterelle-agents`) |
| Consultations Claude Code et Codex sûres | `agents.test.mjs` traduit (`jobs::tests`, `runners::tests`) : enveloppe validée, sources relues sur disque (`Store::checked`), texte relu comparé à l’octet, délai de 3 min, arrêt, coffre changé = annulé, erreurs sans jeton. Faux exécutables : arguments, entrée standard, dossier vide effacé, processus coupé à l’arrêt |
| Duo de bout en bout sur un vrai dossier | `duo_and_memory_write_through_the_vault_and_refuse_a_changed_source` : relecture gardée dans le fichier, note-pont écrite dans `Mémoire/Passerelles`, source modifiée hors d’Asterelle refusée avant envoi |
| Rien ne part sans confirmation | `the_exact_text_is_shown_before_anything_is_sent_and_answers_stay` ; capture `duo-envoi-*` (texte exact, nombre d’extraits et de caractères) |
| Ma mémoire, Relier deux idées, Correspondances | `memoire::tests` ; captures `memoire-*`, `memoire-relier-*`, `memoire-correspondances-*` |
| Assistant fidèle à `desktop/providers.mjs` | `providers::tests` (9) contre un serveur HTTP local qui joue OpenAI, Anthropic, Gemini et Ollama : forme des requêtes, flux coupé au milieu d’une lettre, erreurs HTTP sans la clé, redirection refusée, arrêt rendu en moins de 2 s, délai de 180 s |
| Conversation reprise de la 0.8.2 | `conversation::tests` : historique, faits, réglages et cas lus et réécrits sous les mêmes clés (`conversation`, `facts`, `models`, `conversation:checks`) ; contexte envoyé mot pour mot ; 400 messages et 2,2 Mo au plus |
| Coworking fidèle à `claude-desk.mjs` et `claude-options.mjs` | `missions::tests` (6) : arguments du SDK, `initialize`, chaque `can_use_tool` attend Refuser / Autoriser une fois, interruption = refus, session gardée, profils Éco/Équilibré, budget 0,05–10 ; faux exécutable qui vérifie l’entrée standard |
| Connexion fidèle à `claude-connection.mjs` | `connection::tests` : `auth status --json`, `--version`, `auth login --claudeai`, seul un lien `https://claude.ai/oauth/authorize` complet accepté, code collé vérifié, annulation, exécutable du coffre refusé ; `real_claude_is_recognized_and_its_status_read` passe sur le vrai CLI 2.1.351 (HOME vide, aucune clé, aucun appel payant) |
| Coworking dans le shell | `coworking::tests` (4) : mission simulée, options gardées sous `claude-options`, demandes par agent sous `claude-inbox` (40 au plus, « Agent demandé · … »), envoi bloqué tant que le compte n’est pas connecté, connexion bloquée pendant une mission, coût au format `Intl` fr ; `coworking_opens_on_the_vault_folder_and_replaces_the_other_sheets` (réponse gardée dans `Boîte de réception`) ; captures `coworking-*` |
| Assistant dans le shell | `assistant::tests` (réponse en flux, clé et modèle vérifiés avant envoi, comparaison de deux fournisseurs, arrêt qui garde la réponse partielle) ; `the_assistant_opens_from_the_palette_and_exports_into_the_vault` ; captures `assistant-*`, `assistant-cles-*` (réponse du serveur simulé, aucun service appelé) |

## Ce que le Lot 5 prouve (en cours)

| Exigence | Preuve |
|---|---|
| Modèles de projet de la 0.8.2 | `asterelle-studios` `projects::tests` (7) : huit modèles (`Nm`) écrits mot pour mot, chemin `Projets/<modèle>/<titre>/<titre>.md`, messages de refus de la 0.8.2, seule la fiche d’un dossier de modèle connu est un projet (`L`), note rangée dans le projet (`Fm`) |
| Tâches comme la 0.8.2 | lecture `mi` (puces, numéros, échéance `@` ou 📅, commentaire `asterelle-task`, blocs de code ignorés), case cochée sur sa ligne, ajout `Im` en tête de fiche (CRLF, en-tête YAML, ligne vide), tri par échéance |
| Découper une consigne | phrases et lignes, « veuillez / il faut / merci de » retirés, 18 étapes de 230 caractères au plus, ajoutées dans l’ordre |
| Archives | marque `<!-- Asterelle projet archivé -->` ajoutée ou retirée seule (`jm`), filtres Tous, Jeux, Études, Création, Organisation, Archives (`Xh`) |
| De bout en bout sur un vrai dossier | `projects_live_in_the_vault_like_the_0_8_2` : création, doublon refusé, tâche datée, étapes, case cochée, archive écrites sur disque ; fiche modifiée ailleurs jamais écrasée (révision) |
| Rapidité | `mesure_projets` : 100 projets parmi 10 000 notes en 4,8 ms (médiane), puis cache tant que le coffre ne change pas (BENCH) |
| Atelier 2D (Jeu) | `asterelle-studios` `levels` : lecture `Ru`, écriture `Bu` (CRLF), niveau vide `Pu` et parcours des cristaux `Fu` identiques octet pour octet au vrai bundle 0.8.2 (`tests/levels.rs`, 5 tests sur `levels-0.8.2.json`) ; peinture qui garde l’orientation des départs et retire les liens de sortie ; essai au clavier (murs, eau, sac, repères, chrono, sortie fermée tant qu’il reste des cristaux) ; `the_2d_workshop_paints_saves_and_plays_levels_on_disk` : parcours écrit puis gagné au clavier, nouveau niveau libre, doublon refusé, mur peint et enregistré avant l’essai ; captures `atelier-2d-*`, `atelier-2d-essai-*`, `nouveau-niveau-*` |
| Cartes de révision (cœur) | `asterelle-studios` `study` : bloc `asterelle-study`, validation `_r` (mêmes messages), création et retouche `xr`, évaluation `Sr`/`Cr`, file `wr`, faces `Tr`, réponses `Er`, retard étalé `Dr` ; `tests/study.rs` (5 tests sur `study-0.8.2.json`, tiré du vrai bundle) |
| Cartes de révision (écran) | bouton « Cartes de révision » des projets de cours ; écran « Révisions » : chapitres, « N cartes à revoir aujourd’hui », Réviser aujourd’hui, S’entraîner, inverser, alterner, Nouvelle carte et Modifier la carte (question-réponse ou texte à trous, indices, exemple, fausses réponses), séance (indice, réponse de référence, À revoir / Retenu / Facile avec les jours, clavier 1-2-3), bilan, Reprendre les erreurs ; évaluation bloquée tant que l’écriture précédente n’est pas finie ; paquet illisible jamais réécrit ; `revision_cards_are_written_reviewed_and_rated_on_disk` ; captures `revisions-*`, `revisions-seance-*` |
| Atelier de dessin | `asterelle-studios` `drawing` : bloc `asterelle-drawing`, toile `fm`, lecture `mm`, écriture `gm`, journal `_m` (rétablir coupé), scène `vm`, libellés `ym`, gestes validés comme `pm` ; `tests/drawing.rs` (2 tests sur `drawing-0.8.2.json`, tiré du vrai bundle) ; bouton « Atelier de dessin » des projets de dessin ; écran : toiles du projet, Nouvelle toile (nom, largeur, hauteur, résolution, mêmes refus), pinceau et gomme à la souris ou au stylet tracés en chemins GPUI, six couleurs de la 0.8.2, trois tailles, calques (ajouter, afficher ou cacher, choisir), Annuler / Rétablir et Ctrl+Z / Ctrl+Y, historique « n / N · geste » ; chaque geste écrit dans la note sans écraser une version plus récente ; toile illisible jamais réécrite ; `the_drawing_workshop_draws_undoes_and_redoes_on_disk` ; captures `dessin-*`, `nouvelle-toile-*` |
| Montage (projets vidéo) | `asterelle-studios` `montage` : carnet `asterelle-montage` (`GD`/`KD`), plans, repères, extraits A/B, titres, sous-titres, temps `RD`/`qD`, chapitres `JD`, coupe `HD`/`UD`, sous-titres `WD`, transcription SRT/VTT `ZD`, coupe depuis les paroles `QD` ; `tests/montage.rs` (4 tests sur `montage-0.8.2.json`, tiré du vrai bundle) ; bouton « Ouvrir le montage » ; écran : Vidéo et repères (Nouveau repère / Modifier le repère, Exporter les chapitres), Liste de plans groupée par lieu avec durée cible totale, Timeline A/B (Ajouter un extrait, Avancer, Reculer, Modifier, durées par version), Sous-titres (car./s, Exporter les sous-titres VTT), « Retirer » dans chaque fiche ; carnet abîmé jamais réécrit ; `the_montage_book_keeps_markers_shots_cuts_and_subtitles_on_disk` ; captures `montage-*`, `montage-extrait-*` |
| Tester mon idée (projets Business) | `asterelle-studios` `business` : cahier `asterelle-business` (`k2`/`A2`) gardé en JSON tel que lu (clés inconnues et ordre conservés), contrôle `O2`, opérations `N2` (hypothèse, élément observé, essai à seuils, mesure, décision), signal `P2`, tri `F2`, montants `L2`, bilan `z2` ; `tests/business.rs` (3 tests sur `business-0.8.2.json`, tiré du vrai bundle) ; bouton « Tester mon idée » ; écran Cahier de tests : Hypothèses (état), Ce qui reste à prouver, Éléments observés, Essais (dernière mesure, signal, seuils, mesures précédentes, « Modifier l’essai » seulement avant la première mesure), Décisions du projet, Préparer le bilan (export `.md`) ; mêmes refus que la 0.8.2 ; cahier abîmé jamais réécrit ; `the_business_book_tests_an_idea_on_disk` ; captures `cahier-*`, `cahier-essai-*` |
| Portefeuille de projets (projets Organisation) | `asterelle-studios` `portfolio` : bloc `asterelle-portfolio` normalisé comme `Qg` (`$g`/`e_`), projet suivi `t_`, dépendance sans boucle `n_`, charge sur six semaines `r_`/`Xg`, modèle de rôles `a_`, fiche « Rôles du projet » `s_` ; `tests/portfolio.rs` (3 tests sur `portfolio-0.8.2.json`, tiré du vrai bundle) ; bouton « Portefeuille de projets » ; écran à quatre vues : Par objectif (projets groupés, état, heures, période), Capacité par semaine (semaine précédente/suivante, six semaines, barre de charge avec repère de capacité, dépassement), Dépendances (prérequis terminé ou non, Retirer le lien), Modèles de rôles (déplier, Utiliser dans un projet, Modifier) ; formulaires avec listes de choix (projet suivi, état, prérequis, projet destinataire) et mêmes refus ; « 5,5 » accepté ; portefeuille illisible jamais réécrit ; `the_portfolio_follows_projects_load_links_and_roles_on_disk` ; captures `portefeuille-*` |
| Atelier Roblox Studio (projets Roblox) | `asterelle-studios` `roblox` : note `Studio Roblox.md` et `Studio Roblox - <id>.md` (bloc `asterelle-roblox` lu, vérifié et écrit comme `roblox-project.mjs`), identifiant ou lien de place, places du projet (`hj`), plugin `asterelle-studio.luau` inchangé et parcours prêt `.rbxmx` octet pour octet ; `game_tests` : modèle complet du carnet `asterelle-game-tests` (groupes, retours, vocabulaire, durées, scénarios avec vérifications Studio et commandes rejouées, suivi des joueurs, thèmes d’avis) ; `bridge` : serveur local `127.0.0.1` (ping/take/result, jeton 32 octets, refus d’`Origin`, 26 000 octets, 24 places, 14 s, résultat rejoué accepté une fois, suivi `roblox-studio.json` du profil), Luau vérifié par `mlua` sans exécution ; `tests/roblox.rs` (3 tests sur `roblox-0.8.2.json`, tiré du vrai code) et `tests/bridge.rs` (3 tests avec un faux plugin HTTP) ; écran « Roblox Studio » : étapes, parcours prêt, plugin, places, module Luau, place locale ou existante, liaison (démarrer, copier le code, déconnecter), versions, scénario rejoué, contrôle de la carte, exports JSON ; note illisible jamais réécrite ; `the_roblox_studio_links_a_place_and_prepares_a_version_on_disk` ; captures `roblox-*` |
| Essais du jeu (projets Jeu et Roblox) | `game_tests` : enregistrement des fiches comme le `submit` de la 0.8.2 (identifiant et date gardés, 400 fiches au plus, code de groupe libre et figé, glossaire sans doublon), filtres des retours, tri des mesures par version ; écran à six onglets (retours filtrés et synthèse des avis, scénarios, suivi des joueurs avec retours de la même version, groupes et versions, durées et guide d’entretien exporté, glossaire) ; fiches en formulaire, vérifications Studio et commandes rejouées en lignes lisibles (`Décor/Porte \| Présent`, `Rejoindre \| Joueur 1 \| 3 \| Décor/Arrivée`) ; lien depuis la page du projet et depuis l’atelier Roblox ; note illisible jamais réécrite ; `tests/game_tests.rs` (4 tests) et `the_game_tests_book_keeps_reports_groups_scenarios_and_measures_on_disk` ; captures `essais-*` |
| Conception et Progression du jeu (Jeu et Roblox) | socle `carnet` (champs typés normalisés comme la 0.8.2, bloc réécrit entier) ; `game_design` (concepts classés selon le temps, les compétences et le matériel disponibles, fiches propres au concept actif, boucle et tutoriel réordonnés, hypothèse conclue seulement avec un résultat observé, lien HTTPS sans port) ; `game_progression` (paliers et écarts, récompense répétée signalée, apparitions simulées avec le même tirage à graine, défis et déverrouillages vérifiés, variantes comparées, améliorations triées par minutes estimées, nombres au format français) ; témoins produits par le code du bundle 0.8.2 (`tests/fixtures/game-*-golden.json`) ; section « Autres outils du projet » sur la page du projet ; tests `game_design.rs`, `game_progression.rs` et deux tests d’app ; captures `conception-*`, `progression-*` |
| Récit du jeu (Jeu et Roblox) | `game_story` : scènes, choix (objet requis, choix préalable, objet obtenu, objectif), personnages, vocabulaire et variantes, indices, chronologie ; vérification des branches (scène sans accès, sans issue, destination introuvable), durée des répliques selon le rythme de lecture, essai du récit, alertes de causalité, export CSV des répliques pour le doublage protégé des formules ; témoin du bundle 0.8.2 ; écran `recit.rs` ; test `game_story.rs` et un test d’app ; captures `recit-*` |
| Ressources du jeu (Jeu et Roblox) | `game_assets` : lecture et écriture du bloc, liens HTTPS, convention de noms, filtres sans accents, groupes par scène, médias du dossier du projet trouvés sur le disque (800 fichiers au plus, dossiers cachés et liens ignorés), crédits Markdown, contrôle des fichiers manquants ; écran `ressources.rs` (recherche, type, scène, « Renseigner » un fichier trouvé, convention, export des crédits) ; témoin du bundle 0.8.2 ; test `game_assets.rs` et un test d’app ; captures `ressources-*` |
| Interfaces du jeu (Jeu et Roblox) | `game_screens` : prototype de départ, contrôles ancrés, rectangles par appareil, pseudo-traduction, traductions, contrôles hors écran, texte coupé, cible sous 44 px, zone difficile à toucher et contrôles trop proches ; témoin du bundle 0.8.2 ; écran `ecrans.rs` (écrans, aperçu PC, téléphone, petit téléphone et tablette, texte français, pseudo-traduit ou traduit, essai des enchaînements, zones tactiles, contrôles à vérifier, fiches de contrôle et tableau des traductions) ; test `game_screens.rs` et un test d’app ; captures `interfaces-*` |
| Guide du jeu (Jeu et Roblox) | `game_guide` : guide de départ, notes du projet reprises sans propriétés ni premier titre, composition des six rubriques, limite de 85 000 caractères, export HTML qui montre le HTML brut comme du texte ; témoin du bundle 0.8.2 ; écran `guide_jeu.rs` (brouillon, aperçu pour les joueurs, « Composer avec les notes » qui garde les rubriques et l’ordre choisi, enregistrement refusé si la note a changé ailleurs, export Markdown et HTML) ; test `game_guide.rs` et un test d’app ; captures `guide-du-jeu-*` |
| Sortie du jeu (Jeu et Roblox) | `game_release` : fiche de présentation, plateformes, mises à jour, plan d’accessibilité (120 fiches au plus), lien HTTPS de la version jouable, fiche de disponibilité, annonce de 2 000 caractères, contraste du titre sur la miniature, ordre des titres, préparation Steam en six étapes ; versions jouables du dossier (`.rbxl`, `.rbxlx`, `.html`, `.zip`) ; témoin du bundle 0.8.2 ; test `game_release.rs` ; écran `sortie.rs` à cinq onglets (fiche et éléments à livrer, contrôle d’accessibilité et des fichiers, variantes de miniature, Steam coché et gardé dans les réglages, plateformes, calendrier et annonce exportée, plan d’accessibilité) ; test d’app `the_release_book_prepares_the_kit_platforms_updates_and_steam` ; captures `sortie-*` |
| Versions du projet (Jeu et Roblox) | `snapshots` : copies par empreinte SHA-256 dans le profil (« Versions de projets »), index `versions.json` vérifié (70 versions, 450 fichiers, 60 Mo par fichier, 140 Mo au total), comparaison avec les fichiers actuels ou une autre version, texte comparé jusqu’à 180 000 octets, vérification des copies, archive « Projet Asterelle.zip » avec manifeste (`core::zip`, relue par `unzip -t`), vérification d’un transfert, restauration choisie refusée si le projet a changé, point « Avant de restaurer » et annulation si une écriture échoue ; 3 tests unitaires ; écran `versions.rs` (liste des points, « Comparer avec » les fichiers actuels ou une autre version, textes côte à côte avec tailles et SHA-256, Vérifier les copies, Exporter le projet en ZIP, Vérifier un transfert, cases à cocher puis confirmation de la restauration, refus si la note choisie a un brouillon non enregistré) ; travail sur le disque hors du fil de l’interface ; test d’app `the_versions_screen_keeps_compares_exports_and_restores_project_files` ; captures `versions-*`, `versions-restaurer-*` |
| Interface | vue « Mon atelier » (dock, Ctrl+7, palette « Mon atelier » et « Nouveau projet »), page projet (Reprendre, Tâches avec « Une tâche à la fois », Terminées, Notes du projet), feuilles Nouveau projet, Ajouter une tâche, Découper une consigne ; captures `atelier-*`, `projet-*`, `nouveau-projet-*` |

## Limites connues

- Hors Windows, le stockage de clés du système manque : les sauvegardes chiffrées s’activent seulement sous Windows (comme `safeStorage` dans la 0.8.3). La restauration marche partout.
- Le Duo appelle Claude Code (profil Éco : Haiku, un tour, sans outils, budget 0,25 USD) et Codex installés par l’utilisateur. Aucun appel réel n’a été fait ici : les tests utilisent de faux exécutables et des clients simulés.
- Coworking : aucune vraie mission n’a été lancée ici (cela coûterait) ; seuls le statut du compte et la version du vrai CLI ont été lus. Les sous-dossiers d’un projet (`claude:subfolders`, `claude:workspace`) attendent les projets du lot 5. « Garder la réponse » écrit directement dans `Boîte de réception` sans le formulaire titre/destination de la 0.8.2. Le budget se choisit parmi 0,25, 1, 3 et 10 USD au lieu d’un champ libre. L’installation par winget n’a pas été exécutée.
- Projets : ateliers par type en cours (Atelier 2D, Cartes de révision, Atelier de dessin, Montage, Tester mon idée, Portefeuille et Roblox Studio faits), ni fichiers joints, export ZIP, corbeille de projet, tableau, budget, partage d’équipe. « Découper une consigne » ajoute les étapes directement, sans l’écran où la 0.8.2 permet de les retoucher une à une.
- Révisions : pas encore Préparer une épreuve, Intervalles, Importer des cartes, cartes à image masquée ou audio, QCM, paires, rappel libre, progrès, examen et retard étalé à l’écran (le calcul `spread` est porté), ni réponse tapée ni confiance ; indices et fausses réponses se séparent par « ; » dans le formulaire (champs d’une ligne).
- Atelier 2D : la logique (interrupteurs, portes, plateformes, saut), les sprites, la caméra, les liens entre niveaux, l’export HTML et le ZIP jouable de la 0.8.2 ne sont pas encore portés ; ces champs restent intacts dans le fichier. Outils Segment, Sélection et Tampon absents (pinceau et gomme seulement).
- Atelier de dessin : brosses Grain, Pixel et Trame, symétrie, pipette, remplissage, formes, sélection, déformation, groupes, modes de fusion, opacité et verrou de calque, références et export PNG de la 0.8.2 pas encore portés (ces gestes restent lus et intacts dans le fichier). La gomme peint la couleur du papier au lieu d’effacer le calque.
- Montage : pas de lecture vidéo (GPUI n’a pas de lecteur) ; la durée de la vidéo se tape à l’export. Restent la copie légère, deux angles, le contrôle son/image, l’aperçu de la coupe, la coupe depuis les paroles à l’écran (le calcul `cut_words` est porté), les titres incrustés, l’export WebM, la file de rendus, l’audio, les photogrammes, la recherche de plans, la préparation du tournage et l’album photo (gardés intacts dans le fichier).
- Tester mon idée : « Développer mon activité » (offres, ventes, prévisions) pas encore porté ; la note liée à un élément se tape en chemin au lieu d’être choisie dans une liste ; le bilan est exporté sans aperçu.
- Portefeuille : la semaine se choisit par semaine précédente/suivante, sans calendrier ; pas de brouillon de portefeuille (la 0.8.2 bloque l’écriture quand la note a un brouillon : ici la note est écrite directement, sans écraser une version plus récente).
- Roblox Studio : pas de capture PNG jointe au résultat d’un scénario ; pas de comparaison détaillée entre passages ; le choix de version de place se fait par boutons, sans liste déroulante.
- Ressources du jeu : la recherche dans le Roblox Creator Store, la création de ressources et l’aperçu des médias (image, son, modèle 3D, Blender) ne sont pas encore portés.
- Interfaces du jeu : la largeur du texte est estimée (0,6 × taille par caractère) au lieu d’être mesurée par la police, comme une approximation du canvas de la 0.8.2.
- Guide du jeu : l’ordre des notes reprises se choisit par position (« En position 2 ») au lieu des flèches Monter et Descendre ; 40 notes au plus sont proposées.
- Sortie du jeu : « Exporter le kit de sortie ZIP » (`release_kit`) produit Présentation.md, Miniature.png (1920 × 1080, mêmes trois mises en page que `GC`), Icône.png (512 × 512), Crédits.md, Note de version.md et la version jouable ; le titre des PNG est en Manrope SemiBold, embarquée, au lieu d’Arial 800 ; les variantes affichées à l’écran sont dessinées par GPUI ; pas d’envoi Discord (réseau et secrets).
- Versions du projet : la comparaison d’un fichier et la vérification d’un transfert s’affichent sous la comparaison au lieu d’une fenêtre ; un texte comparé montre 400 lignes au plus de chaque côté.
- Autres outils du projet : tableau des tâches, agenda, prévisions, budget, équipe et partage, ne sont pas encore portés.
- Progression du jeu : le nombre d’essais se lit en entier (la 0.8.2 accepte une décimale tapée à la main).
- Essais du jeu : les vérifications Studio et les commandes rejouées se saisissent en lignes de texte (une par ligne) au lieu de lignes de formulaire ; les cases des étapes d’un scénario ne sont pas proposées (la 0.8.2 ne les enregistrait pas).
- Dans l’Assistant, restent les conversations par projet, les connecteurs Google et Notion, et la lecture à voix haute.
- Hors Windows, l’Assistant ne peut pas enregistrer de clé (même règle que les sauvegardes) ; Ollama local marche partout. Aucun vrai fournisseur n’a été appelé ici.
- Les i/s de l’Atlas sur vrai GPU restent à mesurer sur une machine réelle : ni le conteneur ni les runners CI n’ont de GPU. Sous Windows, la CI prouve que l’exécutable démarre et tient 8 s (62,5 Mo, 16,1 Mo sur disque).
- Le moteur headless de GPUI ne tourne pas sous Windows : les captures sont faites sous Linux.

## Ordre du Lot 5

Par défaut, faute d’autre consigne : projets et modèles, Jeu, cours, dessin, montage, budget et business, autres.
