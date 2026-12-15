# Asterelle Rust — avancement

À lire en début de session, avec `rust/PARITE.md` et `rust/BENCH.md`. Branche : `claude/asterelle-rust`.

## État

| Lot | Contenu | État |
|---|---|---|
| 0 | Inventaire de parité `rust/PARITE.md` | fait (`50450d9`) |
| 1 | Démo GPUI : Bureau, Notes, Atlas, Ctrl+K, feuille Mode Duo, thèmes nuit et papier | fait, **en attente de validation par Nadir** |
| 2 | Cœur : coffre, écriture atomique, conflits, index | à faire, après validation |
| 3–7 | Shell complet, agents, ateliers, distribution, parité | à faire |

## Commandes

```sh
cd rust
cargo test --workspace                                   # 41 tests
cargo clippy --workspace --all-targets -- -D warnings
cargo run --release -p asterelle-captures -- captures/apres   # captures + mesures.json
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

## Limites connues

- Aucune écriture disque : la démo modifie les notes en mémoire seulement.
- Les réponses du Mode Duo sont des exemples marqués « Exemple » ; aucun appel réel.
- Ouverture d’une note de 4 Mo : 54,8 ms pour un budget de 50 ms. Virtualisation au Lot 2.
- Les i/s de l’Atlas sur vrai GPU restent à mesurer sur une machine réelle : ni le conteneur ni les runners CI n’ont de GPU. Sous Windows, la CI prouve que l’exécutable démarre et tient 8 s (62,5 Mo, 16,1 Mo sur disque).
- Le moteur headless de GPUI ne tourne pas sous Windows : les captures sont faites sous Linux.

## Questions pour Nadir

1. La direction visuelle et l’interaction de la démo te conviennent-elles pour lancer le Lot 2 ?
2. Ordre des ateliers du Lot 5 : projets et modèles, Jeu, cours, dessin, montage, budget et business, autres. À confirmer ou à changer.
