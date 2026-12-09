# Revue d’Asterelle et essai Rust

9 décembre 2026

## Architecture actuelle

Asterelle est principalement en **JavaScript**, avec des modules `.mjs`. HTML et CSS composent l’interface. Vite construit la version web, Three.js rend l’Atlas et les scènes 3D, et Electron fournit la version Windows avec Chromium et Node.js. Le coffre utilise des fichiers Markdown et la fenêtre échange avec le processus natif par l’intermédiaire du preload. Claude Code passe par le SDK TypeScript et son client local. [Dépendances](../package.json) · [Bridge natif](../desktop/preload.cjs)

## Ce que les autres apps font bien

| Référence | Ce qu’Asterelle peut en reprendre |
| --- | --- |
| Obsidian | Le graphe local permet de régler la profondeur autour d’une note. L’Atlas a déjà des filtres et sait centrer une étoile. Un voisinage limité à un ou deux liens rendrait les grandes constellations plus faciles à explorer. [Graphe Obsidian](https://obsidian.md/help/plugins/graph) |
| Obsidian | Le panneau distingue les liens entrants des mentions en texte libre. Asterelle dispose des deux détections. Leur présentation près du texte mérite un essai avec de nouveaux utilisateurs. [Liens entrants](https://help.obsidian.md/backlinks) · [Détection dans Asterelle](../src/model.mjs) |
| Joplin | L’index plein texte est maintenu au fil des changements. Joplin documente aussi un autre mode pour les langues dont la segmentation pose problème. Un index de recherche Asterelle doit préserver la recherche par fragment, les accents et l’expression exacte. [Recherche Joplin](https://joplinapp.org/help/apps/search) |

## Les constats de la revue

Les agents ont travaillé dans la conversation. Inès a testé la prise en main au clavier et sur mobile. Noé a mesuré les coûts de recherche et de lecture du coffre. Maya a testé le redémarrage, la démo et la distribution.

| Priorité | Problème observé | Suite |
| --- | --- | --- |
| Haute | Une rafale de six rafraîchissements pouvait lancer cinq lectures simultanées et réappliquer un ancien instantané. | Les lectures sont désormais séquentielles, avec une seule relecture pour les demandes arrivées pendant une passe. Le scénario contrôlé passe à deux lectures et garde la dernière révision. |
| Haute | La recherche renormalisait l’intégralité du texte à chaque frappe. | Le cache réutilise le texte normalisé des notes inchangées. Il est plafonné par volume et par nombre d’entrées. Les requêtes exactes et libres gardent des caches distincts. |
| Haute | Tab atteignait les commandes de l’Atlas à opacité zéro en mode cinéma. | Les commandes masquées sont inertes et le focus revient à l’entrée du mode cinéma en quittant. |
| Moyenne | La démo s’arrêtait en quittant le Coworking et les personnages pouvaient rester figés au retour. | La démo reprend les étapes qu’il restait à jouer. |
| Moyenne | La récupération pouvait recouvrir un menu ouvert depuis le guide. | La récupération s’ouvre en priorité. Le guide reste disponible depuis l’aide et au prochain lancement. |
| Moyenne | À largeur mobile, une carte annonçait 11 notes et en affichait huit sans accès depuis la carte aux trois autres. | Le bouton « Voir les 11 notes » ouvre le dossier complet dans le coffre et place le focus sur le dossier. |
| Avant la prochaine sortie | Le ZIP public et le checkout récent affichent tous deux 0.7.2, alors que le ZIP public contient l’ancien bureau. L’installateur saute les fichiers d’une édition déjà marquée comme installée. | Publier la prochaine version sous un numéro distinct et vérifier la mise à jour par-dessus la 0.7.2 avec un profil Windows existant. [Installateur](../scripts/make-installer.mjs) · [Launcher public](https://nadirous.github.io/Asterelle/) |

## Essai Rust et conditions de migration

Le prototype Rust prend des notes et des recherches en JSON, les normalise, puis renvoie les correspondances et les scores de recherche libre. Le benchmark utilise uniquement des notes générées et compare les scores au JavaScript. Le tri final, les filtres, les extraits et l’IPC relèvent toujours de la version actuelle. [Prototype et benchmark](../experiments/recherche-rust/)

Pour relancer l’essai depuis la racine du dépôt, avec Node et Rust installés.

```bash
cargo test --locked --manifest-path experiments/recherche-rust/Cargo.toml
cargo build --locked --release --manifest-path experiments/recherche-rust/Cargo.toml
git show c1b1903:src/model.mjs > /tmp/asterelle-modele-precedent.mjs
node experiments/recherche-rust/bench.mjs experiments/recherche-rust/target/release/asterelle-search-probe /tmp/asterelle-modele-precedent.mjs
```

| Taille du coffre synthétique | Recherche JS complète avant → après | Filtrage à chaud JS → Rust sur données déjà normalisées | Préparation de l’index JS → Rust |
| --- | ---: | ---: | ---: |
| 2 000 notes | 81,96 → 10,23 ms | 2,88 → 0,29 ms | 224 → 141 ms |
| 10 000 notes | 429,69 → 49,71 ms | 13,84 → 2,15 ms | 700 → 666 ms |

Mesures sur une exécution Linux, avec Node 24 et Rust 1.100.1 compilé en release. Les valeurs à chaud sont les médianes de neuf requêtes jouées quatre fois après un premier passage. La recherche complète inclut tri et extraits, avant affichage. Les chiffres Rust excluent le transfert des données. Les scores du prototype sont identiques au JavaScript sur le corpus généré. Les 101 tests Node, le test Rust et les vérifications ciblées Chromium et Electron passent.

Tauri 2 permet de garder l’interface web et d’utiliser Rust pour les fonctions natives avec WebView2 sous Windows. La taille du paquet, le temps de démarrage et le coût mémoire sont à comparer sur une même machine. Le rendu de l’Atlas dépend aussi du GPU et du moteur web. [Architecture Tauri](https://v2.tauri.app/concept/architecture) · [WebView2](https://v2.tauri.app/reference/webview-versions/)

1. Mesurer la recherche et la lecture du coffre à froid et à chaud sur 2 000 et 10 000 notes. Pour un moteur en Rust, inclure le transfert, les mises à jour d’une seule note, la mémoire et le temps avant le premier résultat.
2. Isoler la recherche et l’indexation du thread d’interface si la première frappe reste lente. Essayer un index incrémental et vérifier la parité des accents, fragments, liens ambigus, tags, ordre et extraits.
3. Essayer le graphe local quand le travail d’indexation est mesuré. Comparer les interactions de navigation et le rendu Three.js sur WebView2 et Electron avec le même iGPU Windows.
4. Prototyper le coffre en lecture seule sous Tauri avant les écritures. Tester les modifications externes, conflits, BOM et CRLF, corbeille et récupération sur un profil existant.
5. Migrer ensuite les services natifs seulement si la comparaison le justifie. Vérifier les secrets, les sauvegardes, Claude Code, Roblox, les raccourcis et les exports multimédia. Les fichiers Markdown restent la référence.
