# Plan de finition Asterelle

On conserve les couleurs et les repères d’Asterelle, ses formats de données, ses commandes et ses identifiants. Le chantier graphique est nommé 0.5.0 dans le changelog demandé. Le checkout et l’application restent en 0.7.0.

| Étape | Ce qui est déjà réussi | Intervention |
| --- | --- | --- |
| Tokens | Palette jour/nuit, accents par thème, Bricolage Grotesque, DM Sans, JetBrains Mono | Ajouter verres, reliefs violets, durées et Fraunces italique locale. Couleurs accessibles et repli opaque |
| Rail et topbar | Étoile, rail sombre, sélection lavande, raccourcis familiers | Détacher le rail de 12 px, développer le reflet, animer le marqueur de page. Garder les boutons de la topbar et son empreinte |
| Accueil | Sphère, héros violet, projets en pastels, carte verte et raccourcis | Salutation et date, Fraunces sur « atelier », trois chiffres à côté de la sphère, semaine et prochain rendez-vous, séries calculées et mouvement léger |
| Autres vues | Notes, agenda, journal, coworking, assistant, et outils organisés autour de leurs usages | Harmoniser surfaces, listes, statuts et modales sans déplacer les commandes ni modifier les formulaires |
| Atlas Galaxie | Trois repères distinctifs, constellations colorées, orbites et panneau de légende | Ajouter Galaxie par défaut et garder les deux projections. Surface immersive, statistiques, recherche, assistant, aperçu de note, hubs, filtres et chronologie |
| Post-traitement | Fond nocturne et points associés aux dossiers | Composer le bloom via un masque d’éclat, puis ajouter vignette et grain discrets dans un passage couleur, étiquettes DOM au-dessus |
| Chorégraphie | Rotation, zoom, croissance | Introduction de 2,4 s, interpolation des projections, travelling, mode cinéma et traces des actions |
| Performance | Rendu pointé et ressources séparées du shell | Limiter les calculs, indexer le picking, adapter poussière/bloom/arcs, installer le repli Canvas et mesurer les deux tailles de coffre |
| Finitions | Export et aide locale, états de thème | Introduire Velours, rendre visibles démarrage et préférences, corriger la régression si un comparatif échoue, tester l’interface et actualiser la démo |

Les comparatifs utilisent le même coffre, la même langue et les mêmes tailles. Les notes de REVIEW.md distinguent observation et contrôle non réalisable dans cet environnement.

Après visionnage de Dashboard V63, renforcer le reflet du démarrage dans le violet nuit et réserver la finition sable/bordeaux à Velours. Dans ce thème, une seule carte d’activité plus sombre donne un point de lecture à la rangée de statistiques. Les sources et la position des widgets restent les mêmes.
