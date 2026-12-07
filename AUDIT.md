# Audit d’Asterelle avant la finition graphique

Base locale 0.7.0. Vite produit un module statique. `index.html` impose `script-src 'self'` et les polices sont locales. Le shell est piloté par `src/main.mjs`, les styles transversaux par `style.css`, `atelier.css`, `preferences.css` et `workshop.css`. Les studios ont leurs CSS dédiés. `data-appearance` contrôle jour/nuit et `data-theme` contrôle la palette. Le dossier `captures/avant` conserve les repères visuels du shell et des ateliers de projet aux deux tailles demandées.

## Écrans et vérifications à conserver

| Écran ou système | Fonctions existantes à préserver | Vérification prévue |
| --- | --- | --- |
| Rail et topbar | Accueil, Notes, Atlas, Agenda, Journal, Coworking, Assistant, Espaces, création de projet, capture rapide, recherche, préparation de mission, changement de coffre, ouverture du navigateur de fichiers, inspecteur, Premiers pas, Réglages, Exporter | Vérifier les boutons et leurs états, test du rail compact et de l’historique |
| Accueil | Hero et illustration, création de projet/note, projets récents et autres projets, indicateurs de tâches, Aujourd’hui et raccourci agenda, notes récentes, capture, révisions, coworking, invitation, vie quotidienne et suivi | Parcours d’accueil et captures |
| Notes et coffre | Index par dossiers, notes récentes, liens, mentions, aperçus, édition Markdown et gestion des conflits/brouillons, liaisons, écoute/lecture, références, corbeille, import et export | Tests d’écriture, d’historique, de recherche et de restauration |
| Atlas | `#atlas-view`, `#map`, `#map-labels`, projections Univers et Cerveau, positions par dossier, couleurs, croissance avec G, zoom, rotation par glisser, recentrage, loupe, compteur et FPS. Inspecteur Constellations, filtres, cartes filtrées, voisins en un ou deux liens, sélection et redécouverte | Naviguer chaque projection, sélectionner une note, vérifier la loupe, l’inspecteur, le clavier et la capture PNG |
| Agenda et Journal | Calendrier et tâches, échéances, récurrences, fuseaux, événements et recherche. Journal matin/soir, humeur, séries, suivi et barre des 30 jours | Suites agenda, tâches et journal |
| Coworking et Assistant | Démo, sessions et agents réels, connexion, règles et budget Claude Code, ordres et profils. Assistant local, contexte de coffre, conversations par projet, services et réglages | Modes démo, préparation de mission, outils locaux et suites de simulation |
| Espaces, accès et fenêtres | Visibilité, ordre, profil, navigation clavier et lien d’évitement, F6, raccourcis Ctrl K, Ctrl Alt N et souris latérale, adaptation à la largeur, thèmes Spectrum, Aurora, Gold, Ice, Mono | Raccourcis, essais natifs et de réactivité, contrôle CSP |
| Modales communes | Nouveau projet/note, capture, recherche, choix du coffre et corbeille, personnalisation, aide, premier démarrage et export | Essais des dialogues en gardant la gestion du focus et Échap |
| Écrans de projet | Hub de projet, fichiers, tâches et prévisions, scènes 2D et 3D, ressources et versions de jeux, gameplay, récit, écrans, progression, sortie, essais, guide, Roblox Studio, projets Unity et Unreal, révisions, dessin, mise en page, cahier Business, budget, devoirs, portefeuille, stocks et montage | Suites documentaires, 2D, dessin, études, business, budget, devoirs et tâches. Aucun changement de structure métier |
| Plateforme et données | Coffres locaux et démo, corbeille Windows, sauvegardes, fichiers liés externes, profils, récupération, partage local, état et version. Formats du Markdown, exports natifs et API IPC | Vérifications natives et tests de données existants |

## Rendu Atlas existant

`src/atlas.mjs` construit le chunk `atlas-3d` avec Three. Il emploie trois groupes (`world`, `ambient`, `cameraGroup`), une caméra perspective et des `Points` à `ShaderMaterial` pour le fond, les étoiles et la poussière. Les traits sont en `LineSegments` et les orbites en `LineLoop`. Ce checkout n’emploie pas `InstancedMesh` dans l’Atlas. L’inspecteur est généré par `rightPanel()` et les noms des dossiers sont des éléments DOM projetés dans `#map-labels`. Le picking linéaire et les buffers par frame pendant le morph sont les principales cibles de performance. L’export WebM partage les méthodes historiques du rendu Atlas. Il conserve son moteur et son cadrage.

Le shell, le clavier, les médias et le CSS des différents studios sont inventoriés dans cette base locale. Les images d’inspiration nommées dans le brief n’étaient pas présentes parmi les fichiers accessibles. Les critères décrits servent de référence visuelle.

Le premier enregistrement fourni ensuite montre Dashboard V63. Le vitrage chaud, le filet brillant des cartes et le fondu autour d’un point de lumière sont des références visuelles. Les références relevées concernent le vitrage, la lumière et le rythme de la révélation. Le second enregistrement dépasse la limite de transfert de 32 Mio de cet environnement.
