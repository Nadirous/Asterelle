Asterelle 0.8.3 ajoute à l’Atlas une projection **Réseau** et un filtre de carte, et corrige plusieurs défauts de la 0.8.2.

**Atlas**
- Nouvelle projection Réseau (touche 4) : les notes liées se rapprochent, la carte reste la même d’une ouverture à l’autre, des flèches montrent le sens des liens au survol et les titres apparaissent quand tu zoomes.
- Filtre de carte (touche /) : `#tag`, `dossier:`, `titre:`, `liens:0`, `liens:>3`, `"expression"`, `-exclure`, `A OU B`, avec l’option « n’afficher que les résultats ».
- Notes sans lien masquables, repères (notes pivots, ponts entre constellations), voisinage jusqu’à 3 liens, dossiers triés dans l’ordre naturel (Dossier 2 avant Dossier 10), extrait de survol sans balises Markdown, projection mémorisée.

**Fiabilité**
- Un `settings.json` illisible est mis de côté dans une copie au lieu d’être perdu.
- Une note au nom refusé ne bloque plus les sauvegardes ; un échec de sauvegarde est signalé ; les 30 dernières copies sont gardées.
- Le test de fumée intégré ouvre l’Atlas et réussit.
- La politique de sécurité du contenu n’autorise plus le serveur de développement local.
- L’exécutable est durci : `ELECTRON_RUN_AS_NODE`, `NODE_OPTIONS` et `--inspect` ne permettent plus d’injecter du code.

**Textes et accessibilité**
- Messages au tutoiement partout, raccourci affiché « Ctrl+Alt+N », budget Claude Code présenté comme une estimation.
- Journal et Agenda plus lisibles ; jours de l’accueil avec un nom accessible correct.

Sur Windows 11 x64, installe **Asterelle Launcher** puis ouvre-le depuis le menu Démarrer. Si le launcher est déjà installé, il propose la 0.8.3 à l’ouverture ou dans les 15 minutes, et l’installe après la fermeture d’Asterelle et la vérification de son empreinte SHA‑256.

Le ZIP d’installation inclut un guide hors ligne. Le ZIP portable se lance après extraction complète. Les empreintes sont dans `SHA256SUMS-0.8.3.txt`.
