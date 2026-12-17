# Mesures Asterelle Rust

Chaque lot ajoute ses mesures ici. Une valeur sans méthode ne compte pas.

## Méthode

- **Headless** : `cargo run --release -p asterelle-captures -- rust/captures/apres` (Linux). L’outil ouvre le vrai `Shell` dans le moteur de rendu headless de GPUI 0.3.0 (rendu GPU logiciel, échelle 2), sur le coffre de démonstration avec une horloge fixe, puis écrit `mesures.json`. Il s’arrête en échec si une mise en page dépasse la fenêtre ou si le pied de la feuille sort de l’écran.
- **Application réelle** : binaire release lancé sous `xvfb-run` (Vulkan logiciel lavapipe, 1440×900), mémoire résidente lue dans `/proc/<pid>/status` après 8 s.
- **Windows** : le job `windows-2025` de `.github/workflows/asterelle-rust.yml` compile l’exécutable, le lance 8 s et écrit `WorkingSet64` et la taille dans `mesures-windows.txt` (artefact `Asterelle-rust-demo-windows`).
- Machine de mesure : conteneur cloud sans GPU. Les temps de rendu GPU réels seront plus courts ; les temps CPU (scène, recherche, mise en page) sont représentatifs.

## Lot 1 — démo GPUI (15 décembre 2026)

| Mesure | Budget | Résultat | État |
|---|---|---|---|
| Premier dessin (création de la fenêtre comprise) | < 300 ms à chaud | médiane 284 ms sur 6 ouvertures (172–330 ms) | tenu, à reprendre sur Windows |
| Changement de vue | ≤ 8 ms | médiane 0,89 ms, max 1,51 ms (12 changements) | tenu |
| Ctrl+K à 10 000 notes | < 16 ms | médiane 1,27 ms, max 1,45 ms (requête « liens ») | tenu |
| Ouverture d’une note de 4 Mo | < 50 ms | 54,8 ms | **dépassé** : la page de note met en forme tout le texte. Virtualisation des blocs au Lot 2 |
| Atlas 10 000 étoiles, vue d’ensemble | ≥ 120 i/s (8,3 ms) | image entière 0,51 ms, peinture de la galaxie 0,27 ms (avec 60 000 grains cuits) | tenu (CPU) |
| Atlas 10 000 étoiles, de près | ≥ 120 i/s (8,3 ms) | image entière 1,45 ms, peinture 1,12 ms | tenu (CPU) ; i/s réels à mesurer sur GPU dédié et intégré |
| Scène planète 1800×1125 | hors fil d’interface | 164 ms en tâche de fond, puis cache disque | tenu |
| Scène planète 1944×1215 | hors fil d’interface | 177 ms en tâche de fond | tenu |
| Mémoire au repos | < 250 MB | Windows : 62,5 Mo (`WorkingSet64` après 8 s, runner windows-2025 sans GPU). Linux : 204 Mo (Vulkan logiciel lavapipe) | tenu |
| Taille | installateur < 40 Mo | `asterelle.exe` 16,1 Mo (polices et icônes comprises). Linux : 43 Mo, 34 Mo sans symboles | tenu pour l’exécutable ; installateur au Lot 6 |

## Lots 2 et 3 — coffre sur disque et vues (15 décembre 2026)

Même méthode, avec Agenda, Journal et Espaces ajoutés aux changements de vue.

| Mesure | Budget | Résultat | État |
|---|---|---|---|
| Premier dessin | < 300 ms à chaud | médiane 281 ms sur 6 ouvertures (161–361 ms) | tenu, à reprendre sur Windows |
| Changement de vue (6 vues) | ≤ 8 ms | médiane 0,67 ms, max 1,25 ms | tenu |
| Ctrl+K à 10 000 notes | < 16 ms | médiane 1,23 ms, max 1,53 ms | tenu |
| Ouverture d’une note de 4 Mo | < 50 ms | 47,4 ms | tenu (de justesse) |
| Atlas 10 000, vue d’ensemble / de près | 8,3 ms | 0,52 ms / 1,48 ms par image | tenu (CPU) |
| Index et catalogue d’un coffre rechargé | hors fil d’interface | construits sur l’exécuteur de fond ; modèle de galaxie 10 000 : ~5 ms au moment de l’appliquer | tenu |

### Atlas : Réseau, Univers, Cerveau (Lot 3)

| Mesure | Résultat |
|---|---|
| Disposition Réseau, 48 notes | 2,4 ms (Rust) contre 30 ms (Node, `forceLayout` de la 0.8.3) ; écart maximal 4,6·10⁻⁷ unité |
| Disposition Réseau, 2 000 notes | 166 ms contre 258 ms ; écart maximal 4,6·10⁻⁷ unité |
| Disposition Réseau, 10 000 notes | 0,81 s, sur l’exécuteur de fond : l’interface ne l’attend pas |
| Image entière, Réseau à 10 000 notes | 5,1 ms (peinture de la carte 3,2 ms) : tient 8,3 ms (CPU) |

Parité vérifiée avec `cargo run --release -p asterelle-atlas --example reseau_parite [synthetique]`, dont la sortie est relue par `forceLayout` et `fitLayout` de `src/atlas-graph.mjs` (commit `5de85ae`) sous Node.

### Mises en page

- Bureau sans défilement à 1024×700, 1440×900 et 1920×1080, en thème nuit et papier : 6 sur 6.
- Bureau à 1440×900 aux échelles 1,25, 1,5 et 2 : 3 sur 3.
- Feuille Mode Duo : pied entièrement visible aux 3 tailles et dans les 2 thèmes : 6 sur 6.

### Niveaux de détail de l’Atlas

Voiles, 60 000 grains de poussière et ciel lointain sont cuits dans une texture de 3072×1920 (D-18). Au-delà de 600 notes, les étoiles des notes sont cuites dans une seconde texture. Quand 2 000 étoiles ou moins sont visibles, elles sont peintes une à une en sprites nets. Les liens sont tous tracés jusqu’à 4 000 ; au-delà, seuls ceux de l’étoile choisie. Avant ce découpage, la peinture de 10 000 étoiles prenait 41 ms.

### Raccourci global de capture

`xvfb-run -a cargo run -p asterelle-app --example raccourci_x11` (serveur X virtuel, frappe envoyée par un autre client X via XTest) :

| Mesure | Résultat |
|---|---|
| Ctrl+Alt+N sans enregistrement (témoin) | rien reçu |
| Ctrl+Alt+N après enregistrement | reçu en 49 ms |
| Même raccourci pris une seconde fois | refusé (« déjà utilisé ») |

Sous Windows, la même crate passe par `RegisterHotKey` ; ce chemin n’a pas pu tourner ici (pas de Windows dans ce conteneur) et sera vérifié par la CI Windows du Lot 7.


## Mémoire sur 10 000 notes (Lot 4)

`cargo run --release -p asterelle-app --example mesure_memoire` (coffre synthétique de 10 000 notes, 19 750 liens, conteneur Linux sans GPU) :

| Mesure | Résultat |
|---|---|
| Construction de la mémoire (fil d’affichage, à l’ouverture de la feuille) | 36 ms |
| Préparation du texte de recherche (fil séparé) | 64 ms |
| Recherche « lumière » après préparation | 4,7 ms (3,8 ms ensuite) |
| Recherche sans préparation (avant correctif) | 66–73 ms |
| Chemin le plus court entre deux notes | 0,01 ms |
| Correspondances d’une note (fil séparé, interruptible) | 298 ms |

La recherche du choix de note tient sous 16 ms. La construction (36 ms) dépasse une image : elle passera en arrière-plan si elle gêne sur de vrais coffres.

## Mon atelier sur 10 000 notes (Lot 5, 17 décembre 2026)

`cargo run --release -p asterelle-app --example mesure_projets` (8 000 notes synthétiques + 100 projets de 20 notes, 4 000 cases, conteneur Linux sans GPU) :

| Mesure | Budget | Résultat | État |
|---|---|---|---|
| Liste des projets, tâches et progression (`projects::collect`) | ≤ 8 ms au changement de vue | 8,4 ms au premier essai ; médiane 4,8 ms, max 6,6 ms après filtrage des chemins hors `Projets/` et des lignes sans case | tenu |
| Redessin de « Mon atelier » sans changement du coffre | ≤ 8 ms | liste gardée en cache tant que le coffre est le même (`Arc::ptr_eq`) : aucun recalcul | tenu |
| Premier dessin (captures, 6 ouvertures) | < 300 ms à chaud | médiane 299 ms (330 ms au commit précédent, même code de démarrage) : mesure bruitée dans le conteneur | à reprendre sur Windows |
| Changement de vue (6 vues) | ≤ 8 ms | médiane 0,78 ms, max 1,44 ms | tenu |
