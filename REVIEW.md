# Revue graphique d’Asterelle

Les séries `captures/avant` et `captures/apres` couvrent Accueil, Notes, Atlas, Agenda, Journal, Coworking, Assistant, Espaces, Recherche, Capture, Réglages, Premiers pas, Export et le dialogue Nouveau projet à 1440 × 900 et 1024 × 700. `captures/etapes/rail` conserve aussi le repère intermédiaire du shell à ces deux tailles. Les sous-dossiers `projets` ajoutent 28 surfaces ou dialogues, dont les ateliers 2D et 3D, Roblox, les moteurs, les outils de jeu, les révisions, le dessin, la mise en page, les devoirs, le montage et les outils d’organisation. Les images avant de cette extension ont été régénérées depuis le commit de base, avec le même coffre de test que les images après.

## Comparaison visuelle

| Étape | Identité | Gain | Hiérarchie | Typo | Lumière | Mouvement | Lisibilité | Finition | Observation |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Tokens | 10 | 9 | 9 | 9 | 9 | 9 | 9 | 9 | Couleurs de base préservées, Fraunces réservée à « atelier », contraste des boutons conservé. |
| Rail et topbar | 10 | 9 | 9 | 9 | 9 | 9 | 9 | 9 | Repères de navigation inchangés, cadre en retrait et sélection lavande mieux détachée. |
| Accueil | 10 | 9 | 9 | 9 | 9 | 9 | 9 | 9 | Illustration conservée, widget de semaine et données locales. La salutation et le hero sont distincts. |
| Autres vues | 10 | 9 | 9 | 9 | 9 | 9 | 9 | 9 | Les surfaces détachent les listes et les dialogues de leur arrière-plan. Les commandes gardent leurs emplacements. |
| Atlas Galaxie | 9 | 9 | 9 | 9 | 9 | 7 | 9 | 8 | Les amas et l’anneau gagnent en présence. L’animation est saccadée sur le rendu logiciel observé. |
| Post-traitement | 9 | 9 | 9 | 9 | 9 | 7 | 9 | 8 | Le texte est rendu séparément du bloom. Le mode de qualité le plus bas réduit les traitements en rendu logiciel. |
| Chorégraphie | 9 | 9 | 9 | 9 | 9 | 6 | 9 | 8 | Les durées sont programmées. Plusieurs images intermédiaires manquent sur le rendu logiciel. |
| Performance | 9 | 9 | 9 | 9 | 9 | 6 | 9 | 8 | Les budgets d’images par seconde ne sont pas validés. |
| Finitions et Velours | 10 | 9 | 9 | 9 | 9 | 9 | 9 | 9 | Le premier enregistrement Dashboard V63 a guidé le halo de démarrage et le contraste d’une carte dans Velours. Le défaut d’Asterelle reste Spectrum. |

Le deuxième enregistrement n’a pas été transféré, car il dépasse la limite de 32 Mio. Le rapprochement visuel avec les références Atlas nommées dans le brief reste ouvert.

## Mesure et vérification

Le banc `scripts/atlas-check.mjs` construit deux coffres de 2 000 et 10 000 notes dans cinq dossiers, avec deux liens sortants par note. Il lit le débit affiché et le temps de préparation CPU des images après l’échauffement, à 1440 × 900. Le temps CPU exclut le travail du pilote. Le Cloud ne dispose pas de périphérique graphique matériel dans `/dev/dri`.

La fenêtre de validation cible les parcours usuels d’AUDIT.md. Les tests de données existants, les essais d’interface et les contrôles en navigateur sont des résultats indépendants. Les intégrations qui nécessitent un service local tiers restent limitées aux essais disponibles dans cet environnement.

| Coffre | FPS observés en rendu logiciel | Préparation CPU par image | Palier |
| --- | ---: | ---: | ---: |
| 2 000 notes | 4 à 6 | 0,72 à 2,66 ms | 3 |
| 10 000 notes | 2 | 0,70 à 1,10 ms | 3 |

Le relevé logiciel reste en dessous des 60 et 40 FPS demandés. Le relevé CPU couvre le temps de préparation. Le débit affiché tient compte de l’ensemble du rendu. La validation sur iGPU reste ouverte.

- 97 tests unitaires réussis. Build de production réussi.
- Parcours Atlas réussi dans Chromium. Projections, loupe, recherche centrée, clavier, filtres, chronologie, cinéma, Assistant, Coworking et repli Canvas 2D. Le test vérifie la perte du contexte WebGL et la déconnexion du canvas à chacune des 20 sorties. Aucun message d’erreur JavaScript, console ou CSP relevé sur ce parcours. Aucune mesure de mémoire matérielle n’a été effectuée.
- Les 84 paires de captures ont été vérifiées pour leurs dimensions. Les six captures intermédiaires se trouvent dans `captures/etapes/rail`.
- Sur les paires de tokens vérifiées, le contraste est compris entre 5,97:1 (bouton Velours) et 14,81:1 (texte clair sur le fond). Le contrôle porte sur les paires de tokens listées.
- L’export WebM de l’Atlas a produit un fichier EBML de 18 images en 320 × 180 pendant le morph Univers/Cerveau.
- La planche comparative a fait ressortir un Agenda et un Journal trop désaturés. Les fonds bleu et vert ont été rétablis, puis les quatre captures ont été reprises.
- La suite web principale a réussi ses 20 parcours sans erreur JavaScript ou console de niveau erreur. La suite Electron a réussi ses 12 parcours, dont le guide, les boutons latéraux, l’IPC du coffre et l’écriture dans les notes existantes.
- Les deux captures dans `captures/demarrage` montrent le halo d’ouverture. Le test vérifie l’effacement quand l’application est prête, aux deux tailles demandées.

## Retouches 0.7.1

Les captures d’Accueil et d’Atlas dans `captures/0.7.1/` reprennent les tailles 1440 × 900 et 1024 × 700. Comparées à `captures/apres/`, elles montrent davantage de couleur derrière les cartes, un bord plus lumineux et des constellations qui restent lisibles sur le nouveau fond. Le calque 2D reprend les mêmes repères et les mêmes couleurs que la scène WebGL.

Le parcours Atlas a réussi avec WebGL logiciel puis en Canvas 2D. Il couvre les trois projections, la recherche, la loupe, les raccourcis, la chronologie, les filtres, le cinéma, les relais Assistant et Claude Code et les 20 sorties successives. Electron sous Linux a confirmé la présence de la barre intégrée, l’absence du menu permanent, la capture rapide au clavier et l’ouverture du menu de fenêtre. La suite de 97 tests et le build de production ont réussi. L’affichage des commandes sur Windows reste à vérifier sur cette plateforme.

Sur le Cloud, le rendu logiciel reste lent pour les grands coffres. Avec SwiftShader et la compilation de l’installateur en parallèle, les relevés sont de 0 à 2 i/s à 2 000 notes et de 0 à 1 i/s à 10 000 notes. Le palier 3 s’applique dès le chargement à partir de 1 000 notes en WebGL logiciel. Les cibles sur iGPU restent à mesurer sur une machine équipée.

## Correctif Atlas Galaxie

L’enregistrement AstroCortex a guidé le contraste entre les fonds sombres et les cœurs d’amas, ainsi que l’ampleur de la projection Cerveau. Les couleurs des dossiers, le rail et les repères d’Asterelle restent visibles dans les projections. L’aperçu enregistré depuis la démo montre l’introduction, les trois projections et le mode cinéma.

Canvas 2D prend le relais quand Chromium expose un moteur WebGL logiciel. Les positions des étoiles, leurs liens, la sélection et la chronologie utilisent le même modèle qu’en WebGL. Un changement de projection repart de la position courante des étoiles. En cas de perte du contexte, le repli conserve aussi la caméra, le curseur temporel et le focus clavier.

Le parcours Chromium couvre les projections, la recherche centrée, la loupe, le filtre orbital, le clavier, la chronologie, le cinéma, l’Assistant, le Coworking et les 20 sorties successives. Un essai ciblé à 1024 × 700 vérifie le repli automatique sous SwiftShader et la reprise après une perte de contexte dans le chemin WebGL activé pour le test.

| Coffre | FPS Canvas 2D à 1440 × 900 | Préparation par image |
| --- | ---: | ---: |
| 2 000 notes | 59 à 60 | 0,72 à 1,16 ms |
| 10 000 notes | 53 à 60 | 4,16 à 5,51 ms |

Ces relevés utilisent Chromium sans accélération graphique et un coffre synthétique, avec les essais exécutés en série. Un relevé avec Chromium WebGL actif en parallèle descendait jusqu’à 15 i/s pour 10 000 notes. Le débit du rendu WebGL sur iGPU et sous Windows reste à mesurer.
