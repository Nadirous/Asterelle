# Chantier Rust et produit

## Comparaison de 20 applications

Huit éditeurs ou démos publics ont permis de manipuler un contrôle produit ou de constater le chargement effectif d’un espace de travail. Les autres lignes précisent ce qui était observable depuis l’aide officielle, le catalogue public ou l’écran de démarrage. Aucun compte externe ni projet privé n’a été utilisé. Steamworks est une référence de distribution supplémentaire.

| App | Observation et niveau de vérification | Application pour Asterelle |
|---|---|---|
| Obsidian | Aide officielle consultée. Le graphe local règle la profondeur à partir d’une note. [Source](https://obsidian.md/help/plugins/graph) | Le panneau Atlas propose maintenant un voisinage à un ou deux liens. |
| Logseq | Démo publique ouverte. Le tutoriel présente les blocs, les cartes mémoire et le graphe. Le graphe n’a pas pu être actionné de façon reproductible dans le Cloud. [Démo](https://demo.logseq.com/) | Rendre le passage d’un cours à la révision aussi direct qu’un lien de note. |
| Joplin | Aide officielle consultée. L’index plein texte et les filtres sont documentés. [Source](https://joplinapp.org/help/apps/search) | Déplacer le filtrage de texte dans un moteur séparé et vérifier les résultats avec accents. |
| Anytype | Documentation officielle consultée. Le modèle associe des objets à des types. [Source](https://doc.anytype.io/anytype-docs/) | Donner à chaque espace un parcours d’entrée explicite à partir de son type de contenu. |
| AppFlowy | Site et aide consultés. Les fonctions sont présentées dans le contexte d’un espace de travail. [Source](https://docs.appflowy.io/docs/) | Garder les tâches, les fichiers et les outils d’un projet réunis. |
| AFFiNE | Espace de démonstration ouvert. Recherche, documents, journaux et collections sont visibles dans le même espace. [Démo](https://app.affine.pro/) | Accéder aux Cours depuis Notes et retrouver le coffre précédent en un clic. |
| Trilium | Présentation publique consultée. Le type de note détermine l’outil d’édition proposé. [Source](https://triliumnotes.org/) | Ouvrir les cartes de la note directement en mode révision. |
| Notion | Catalogue public consulté. Le champ de recherche et les modèles sont visibles. La recherche du catalogue n’a pas abouti pendant l’essai. [Catalogue](https://www.notion.com/templates) | Préparer à terme davantage de modèles avec un premier résultat visible. |
| Anki | Manuel de révision consulté. Le rappel, l’affichage de la réponse et l’évaluation sont des étapes distinctes. [Source](https://docs.ankiweb.net/studying.html) | Les cartes de cours permettent de révéler la réponse et de revoir les cartes oubliées. |
| Excalidraw | Un rectangle a été tracé puis annulé dans une session locale. [Éditeur](https://excalidraw.com/) | Mettre la zone de travail en premier sur petit écran. |
| tldraw | Une forme a été créée dans une session locale, puis la commande d’annulation a été envoyée. [Éditeur](https://www.tldraw.com/) | Garder les commandes liées à la sélection à proximité de la zone interactive. |
| draw.io | L’éditeur public a chargé la palette et l’espace de dessin. Aucun document distant n’a été créé. [Éditeur](https://app.diagrams.net/?splash=0) | Garder canevas et outils immédiatement repérables, dans l’ordre adapté à la taille de l’écran. |
| Twine | La bibliothèque et le formulaire de création d’une histoire ont été ouverts. [Éditeur](https://twinery.org/2/) | Préparer un exemple de niveau jouable comme premier choix en plus du niveau vide. |
| GDevelop | Documentation de l’atelier consultée. L’éditeur web a répondu mais le parcours de démarrage est resté indisponible pendant le test. [Source](https://wiki.gdevelop.io/gdevelop5/) | Rendre explicite le cycle créer, jouer, corriger, exporter. |
| Construct | L’éditeur public est resté sur l’écran de préparation. Le parcours de création n’a pas été vérifié. [Éditeur](https://editor.construct.net/) | Reprendre la comparaison du parcours de création sur une machine où l’éditeur se charge. |
| itch.io | Guide public de création d’une page de jeu consulté. La page et le type de fichier jouable se configurent séparément. [Source](https://itch.io/docs/creators/getting-started) | Distinguer une fiche de sortie, un HTML jouable et un build de distribution. |
| JupyterLite | Lanceur public atteint. Le démarrage d’un notebook n’a pas été vérifié. [Source](https://jupyter.org/try) | Étudier des exercices exécutables pour les cours de programmation sur un jeu de données isolé. |
| TiddlyWiki | Éditeur d’une nouvelle note ouvert dans la session locale. [Démo](https://tiddlywiki.com/) | Faire ressortir l’action principale tout en gardant les sources Markdown faciles à retrouver. |
| Markmap | Éditeur et carte SVG chargés. L’interface montre le lien entre le texte et son graphe. [Éditeur](https://markmap.js.org/editor) | Garder le passage note vers Atlas visible et ajouter un voisinage lisible. |
| StackEdit | Le brouillon Markdown a été modifié dans la session locale. [Éditeur](https://stackedit.io/app) | Préserver le travail local et séparer clairement l’édition de la publication. |

## Livré dans le checkout

- **Recherche de bureau en Rust.** Ctrl+K envoie la recherche libre au moteur Rust via un worker Node. Il reçoit uniquement l’instantané du coffre actif et renvoie des indices et des scores. Le processus vérifie la révision avant et après le calcul. Le texte reste dans l’application. Les filtres, extraits et l’ordre final sont conservés. En cas d’indisponibilité du worker, la recherche JavaScript reste utilisable. L’aperçu web conserve sa politique de scripts et utilise le moteur JavaScript.
- **Cours.** Le catalogue s’ouvre depuis Notes. Le bouton de retour restaure le dossier précédent. Les fiches importées proposent des cartes interactives avec une seconde passe sur les réponses à revoir. Les notes restent la source du contenu.
- **Jeu et Steam.** La sortie Steam propose une checklist individuelle par projet, les guides officiels et un export Markdown. Le dépôt du build, la revue et la publication se font dans Steamworks. L’atelier 2D propose un parcours de cristaux modifiable, place le canevas avant les outils sur mobile et précise le format des exports. [Processus Steamworks](https://partner.steamgames.com/doc/store/releasing) · [Dépôt SteamPipe](https://partner.steamgames.com/doc/sdk/uploading)
- **Coworking.** Sélectionner un personnage affiche son état et sa dernière action près du plan. Le bouton d’activité mène au journal déjà filtré sur cet agent.
- **Atlas.** Depuis une étoile sélectionnée, le voisinage filtre le graphe à un ou deux liens. Tout l’Atlas rétablit la carte complète.

Le build, les 103 tests JavaScript et le test Rust passent dans le Cloud. Sous Electron Linux, la recherche de bureau a sélectionné le moteur Rust sur un coffre temporaire, préservé les résultats accentués et rejeté une ancienne révision. Chromium a couvert la séance de cartes, le retour au coffre, le voisinage Atlas, la checklist Steam, la création du niveau de départ et la sélection d’un agent sur mobile.

## Suite du chantier

| Priorité | Travail envisagé | Vérification avant intégration |
|---|---|---|
| Haute | Tester le paquet Windows avec le worker Rust fourni comme ressource, la mise à jour et l’ancien profil. | Ctrl+K, fermeture, redémarrage, index d’un coffre modifié et absence de régression dans Claude Code. |
| Haute | Mettre à jour uniquement les notes modifiées dans le moteur Rust. | Mesurer le premier résultat, la saisie et la mémoire à 2 000 et 10 000 notes avec un vrai coffre Windows. |
| Moyenne | Guider le joueur de son premier niveau jusqu’au premier export. | Un débutant lance, modifie et exporte l’exemple en un parcours. |
| Moyenne | Étendre les révisions à la planification de rappels et aux QCM des cours. | Retrouver la note source et reprendre une session dans un autre profil. |
| Moyenne | Rendre le suivi Coworking plus visible à l’échelle de plusieurs sessions. | Reprendre une mission et rattacher chaque état à son événement réel. |
| Exploration | Tester Tauri sur le coffre en lecture seule. | Comparer Chromium et WebView2, puis vérifier coffre, corbeille, profils, Roblox, Claude Code et exports avant de changer de plateforme. |
