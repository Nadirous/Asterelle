# Décisions (A01.07)

Chaque décision indique les alternatives, le compromis et le retour arrière.

## D-01 — Corriger le code livré faute de dépôt source

- **Contexte** : le dépôt source de l’application n’est pas accessible ; seul le dépôt de distribution l’est.
- **Choix** : télécharger la 0.7.2 publiée, vérifier son empreinte, extraire `app.asar`, corriger par correctifs versionnés et tester ce code réel.
- **Alternatives rejetées** : (a) se limiter à un rapport — contraire au mandat ; (b) « dé-minifier » le rendu pour en faire un nouveau code source — interdit par A02.01 et source de divergence avec le vrai dépôt.
- **Retour arrière** : supprimer un fichier de `natif/patches` ou `natif/renderer-patches` puis relancer `npm run natif:prepare`.

## D-02 — Deux formats de correctifs

- Processus principal (lisible) : diff unifié `git apply -p1`, directement reportable dans le dépôt source.
- Rendu minifié : remplacement exact `{file, find, replace}` refusé s’il ne trouve pas une occurrence unique, pour ne jamais corrompre silencieusement le bundle. Limité à des changements courts ; le changement équivalent devra être refait dans le composant source.

## D-03 — Tests contre la référence et la version corrigée

Les mêmes tests tournent sur la 0.7.2 d’origine (`npm run test:natif:base`) et sur la version corrigée. Les tests marqués « référence » démontrent le défaut sur la 0.7.2 ; les tests propres aux correctifs sont ignorés sur la référence. Ainsi un correctif ne peut pas être déclaré utile sans preuve du défaut.

## D-04 — `settings.json` corrompu

- **Avant** : remis à `{}` puis réécrit : clés API chiffrées, coffre, sauvegardes perdus sans avertissement.
- **Choix** : copie `settings.corrompu-<date>.json` (jamais d’écrasement), avertissement, et **aucune écriture** si la copie échoue.
- **Compromis** : l’app démarre avec des réglages par défaut plutôt que de refuser de démarrer.

## D-05 — Sauvegardes chiffrées

- Une note au nom refusé ne bloque plus toute la sauvegarde : elle est ignorée et listée.
- Les échecs sont enregistrés et notifiés **une fois par série** (pas de rafale de notifications).
- Rétention de 30 sauvegardes ; les plus anciennes vont à la **corbeille** (récupérables), jamais supprimées. Seuls les fichiers dont l’en-tête correspond au sel de la configuration sont concernés : aucun fichier étranger n’est touché.

## D-06 — Version candidate locale

- Numéro `0.7.3-rc.1`, ZIP portable uniquement, dans `natif/.work/out`. **Aucune publication** (release, tag, lien) : action externe irréversible réservée au propriétaire.
- Build reproductible (date fixe des entrées ZIP, ou `SOURCE_DATE_EPOCH`).

## D-07 — Licences et dépendances transitives

- Ajout au site et au RC des textes de licence absents (pdf-lib, pdf.js, Tesseract.js, Liberation, Fraunces…), pris dans les paquets npm publiés aux versions déclarées par l’app.
- Pour les 102 paquets du processus principal embarqués dans `app.asar`, le RC génère `Licences/Notices-dependances-app.txt` automatiquement.
- **Reste ouvert** : les dépendances transitives incluses dans les bundles du rendu (par exemple dans fontkit) ne peuvent être recensées de façon fiable qu’à partir du lockfile du dépôt source, au moment du build [S].

## D-08 — Fusibles Electron

- Désactivés : `RunAsNode`, `EnableNodeOptionsEnvironmentVariable`, `EnableNodeCliInspectArguments`. Activé : `OnlyLoadAppFromAsar`. L’app n’utilise aucun de ces mécanismes (vérifié dans le code), et la preuve est faite sur un binaire aux mêmes fusibles.
- **Laissé désactivé** : `EnableEmbeddedAsarIntegrityValidation` (inexistant sous Linux, donc non testable ici ; une erreur empêcherait tout démarrage) — variante `--integrite` pour un essai sous Windows ; `EnableCookieEncryption` (migration irréversible des cookies, bénéfice faible pour une app sans session web).
- **Retour arrière** : reconstruire sans le paramètre concerné dans `build-rc.mjs`.

## D-09 — CSP des pages statiques

`script-src 'none'` sur le lanceur et le guide, qui n’exécutent aucun script. Les tests d’accessibilité injectent axe-core avec `bypassCSP` **dans le contexte de test uniquement** ; le blocage effectif de l’injection a d’abord été constaté.

## D-10 — Notes de cours embarquées (`smartuniv.json`)

Le binaire public contient des notes de cours personnelles et des liens Notion servant au coffre « cours » intégré. Le retirer casserait une fonction voulue ; c’est une décision de confidentialité du propriétaire, signalée (A-EXT-001) et non appliquée.

## D-11 — Électron Linux pour les tests

Electron 45.7.0 Linux sert à exécuter l’app (45.6.1 Windows dans la livraison). Différences connues non couvertes : DPAPI (`safeStorage`), corbeille Windows, notifications, chemins `%APPDATA%`. Elles restent à valider sous Windows avant publication.

## D-12 — Version Rust : GPUI 0.3.0 et chaîne épinglée

- Interface en GPUI 0.3.0 (crates.io), qui exige Rust 1.100.0 : `rust/rust-toolchain.toml` l’épingle. Iced reste la solution de repli, à n’utiliser qu’avec l’accord de Nadir.
- Les dépendances `test-support` de GPUI ne vont que dans les `dev-dependencies` et dans l’outil `asterelle-captures`, qui n’est jamais livré. L’exécutable se construit avec `-p asterelle-app` seul.

## D-13 — Verre dépoli sans flou d’arrière-plan

GPUI 0.3.0 n’a ni flou d’arrière-plan ni shader personnalisé. La scène du Bureau est une image calculée d’avance. Une copie floutée est calculée en même temps, hors du fil d’interface, et peinte exactement sous le dock, les cartes, le champ de demande et les feuilles. Le résultat est un vrai verre sur la scène, pour le coût d’une image. Ailleurs (Notes, Atlas), rien n’est derrière : ces surfaces sont pleines.

## D-14 — Scène et cache

La scène est demandée à chaque dessin, quelle que soit la vue, et calculée sur l’exécuteur d’arrière-plan. Un dégradé de la même famille la remplace pendant le calcul. Le cache est un fichier PNG par taille, écrit de façon atomique (fichier temporaire puis renommage) dans le dossier de cache de l’utilisateur. C’est le seul fichier que touche la couche d’interface, et jamais depuis le fil d’interface.

## D-15 — Atlas : texture et quads

- Projection plane, sans rotation automatique.
- La nébuleuse et la poussière d’étoiles sont toujours cuites dans une texture, calculée hors fil et étirée par le GPU selon la caméra.
- Jusqu’à 600 notes, chaque étoile de note est un quad GPUI (halo et cœur). Au-delà, toutes les étoiles sont aussi dans la texture, et redeviennent des quads quand au plus 2 000 sont visibles (zoom).
- Les liens ne sont tous tracés que sous 4 000 liens ; au-delà, seuls ceux de l’étoile choisie le sont.
- Le dock reste plein au-dessus de l’Atlas.

## D-16 — Démo du Lot 1

- Prénom affiché : « Nadir », profil de démonstration.
- Le dock montre les vues de la démo (Bureau, Notes, Atlas), Duo et Chercher. Agenda, Journal, Coworking, Assistant et Espaces arrivent au Lot 3, pour ne pas montrer de vues vides.
- Les réponses du Mode Duo sont des exemples écrits d’avance, marqués « Exemple ». Rien n’est envoyé à un service.
- La démo n’écrit jamais dans un coffre : « Modifier » et « Garder » changent la note en mémoire seulement.
- Mouvement réduit : variable `ASTERELLE_MOUVEMENT_REDUIT`, en attendant la lecture du réglage système au Lot 3.
- Échap ne ferme qu’une palette ou une feuille (contextes clavier « Palette » et « Feuille »). Dans l’Atlas, Échap désélectionne.

## D-17 — Mesures sans écran

Les captures et les mesures de Linux passent par le moteur réel de GPUI (wgpu) avec Vulkan logiciel (lavapipe), sans fenêtre (`asterelle-captures`). Les temps mesurés sont ceux du fil d’interface : mise en page, peinture et préparation de la scène GPU. Le moteur sans écran de GPUI n’existe pas sous Windows. La CI Windows construit donc l’exécutable, le lance, et relève la mémoire au repos et la taille.

## D-18 — Galaxie fidèle à la 0.8.3

Nadir a trouvé la première galaxie Rust « vraiment moche » : un voile brun, des points isolés, des liens qui traversaient l’écran. Le rendu reprend maintenant `src/galaxy-layers.mjs` de la 0.8.3 :

- Couleurs Spectrum de `atlas.mjs` (vert, bleu, violet, ambre, rose, ciel), plus deux teintes pour huit familles.
- Voiles de nébuleuse au même bruit fractal que le shader, un voile violet d’ensemble puis un par constellation, additionnés en lumière linéaire puis convertis en sRGB, comme WebGL.
- 60 000 grains de poussière et 1 140 étoiles lointaines, cuits sur l’exécuteur d’arrière-plan dans une texture qui déborde la galaxie (pas de bord visible de près).
- Étoiles des notes en sprites : halo, noyau et croix de diffraction.
- Orbite pointillée et repères de familles avec leur nombre de notes ; avec cinq familles, les angles de la 0.8.3, sinon chaque repère se place face à sa constellation.
- Liens droits dans une constellation, en arc entre deux, d’autant plus discrets qu’ils sont longs.
- Une grande famille s’ouvre en disque plutôt qu’en deux croissants.
- La galaxie reste un ciel de nuit en thème papier, comme la scène du Bureau et comme la 0.8.3 ; seuls les panneaux suivent le thème.
- Choisir une étoile approche la caméra (zoom 1,6) sans perdre les constellations voisines.

## D-19 — Musique sans lecteur intégré dans l’aperçu Rust

La 0.8.3 jouait les favoris dans un lecteur web (iframe Spotify, Apple Music ou Deezer). L’aperçu Rust n’embarque aucune vue web, donc pas ce lecteur :

- Les favoris restent sous la même clé (`music-favorites`, liste `{url, title}`) : ceux de la 0.8.3 sont repris tels quels, les illisibles ou d’une source inconnue sont ignorés comme avant.
- Les liens passent par la même validation que `musicLink()` (HTTPS officiel, sans port ni identifiants, paramètres de partage retirés).
- « Écouter » ouvre l’adresse officielle dans l’application ou le navigateur du service. Rien n’est lu dans Asterelle.
- Le panneau s’ouvre depuis la barre du haut ou la palette (« Musique »), Échap le ferme.

## D-20 — Lanceur Rust, installateur et canaux

- Un seul exécutable sert de lanceur et d’installateur : lancé depuis n’importe où, il propose « Installer », puis se copie à côté des versions.
- Les versions vivent côte à côte dans `%LOCALAPPDATA%\Programs\Asterelle Rust Aperçu\Versions`. La version active est un numéro dans `lanceur.json` ; la précédente est gardée. Aucun droit d’administrateur.
- L’aperçu est publié en préversion `vX.Y.Z-rust.N`. `releases/latest` ignore les préversions : le lanceur actuel et ses utilisateurs ne voient rien changer.
- L’adresse du fichier est reconstruite à partir du numéro, celle du catalogue n’est pas suivie. Sans empreinte SHA-256, rien n’est installé.
- `--ouvrir` ouvre d’abord, met à jour ensuite : la nouvelle version sert à l’ouverture suivante.
- Une nouvelle version qui s’arrête en erreur dans les 5 premières secondes de son premier démarrage est écartée et la précédente reprend.
- Trois profils séparés : « Asterelle » (0.8.3), « Asterelle Rust Aperçu », « Asterelle Rust » (version finale). Chaque passage copie, sans modifier la source.

## D-21 — Préférences rendues par les jetons du thème

- Une palette ne change que la teinte, la saturation et l’accent. Les écarts de clarté restent ceux de Signature : le contraste est vérifié une fois pour toutes, dans les deux matières.
- « Forest » de nuit reçoit sa teinte verte et un accent vert doux. Dans la 0.8.2 elle était identique à Signature.
- GPUI n’a ni filtre de couleur ni zoom par vue. La perception des couleurs transforme donc les jetons (mêmes matrices que la 0.8.2) et la taille n’agit que sur le texte des notes.
- Un brouillon de note suit le format de la 0.8.2 : passer d’une version à l’autre garde le texte. En cas de conflit, rien n’est écrasé et une copie part dans « Recupérations ».

## D-22 — Voix, langues et son dans l’aperçu Rust

- La lecture à voix haute utilise les voix installées dans Windows (`SpeechSynthesizer`), sans service en ligne. Un trait `Speaker` la remplace dans les tests.
- Chaque libellé de l’interface passe par `tr(…)`. Le contenu du coffre n’est jamais traduit. Un fichier de langue garde le format de la 0.8.2.
- Le son du montage est décodé par `symphonia` (MPL-2.0, utilisé sans modification) ; le mixage et les exports WAV sont calculés dans l’app.
- Le profil Cargo `captures` évite l’édition de liens globale : les captures se construisent bien plus vite, la version livrée garde `lto`.
