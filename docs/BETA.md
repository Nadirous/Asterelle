# Bêta commune d’Asterelle

## Vérification de la 0.7.2

Les essais Electron sous Linux couvrent le guide de mise à jour, les boutons latéraux, l’autosauvegarde, la reprise d’une note après redémarrage et l’actualisation après une écriture externe. Un ancien profil de test a rouvert le même coffre et conservé les octets de ses notes. Quand ce dossier a ensuite été retiré du profil de test, l’accueil a signalé le repli vers la démonstration.

Le parcours Roblox relie le plugin Luau exporté à l’application par HTTP. Il exécute un scénario avec marche, saut et attente, vérifie les refus et lit le rapport, la console et la capture. L’émulation tactile et le comportement des deux joueurs dans Roblox Studio restent à vérifier sur Windows.

Pour valider la livraison Windows, installe la bêta précédente dans un profil de test, crée une note et un projet Roblox, puis ferme Asterelle. Lance l’installateur 0.7.2 et ouvre Asterelle depuis le menu Démarrer. Vérifie la version dans la barre d’état, le même dossier de notes, un nouveau lien dans l’Atlas et la récupération d’un brouillon. Relie une place de test pour contrôler la préparation du module et le résultat du scénario dans Roblox Studio.

Le 5 décembre 2026, les 1 025 idées du classeur `Asterelle-Propositions-a-valider.xlsx` ont été validées. Le [catalogue](catalogue-valide.csv) reprend leurs identifiants et leurs critères pour l’implémentation et les essais. Les lignes `VS` reprennent les propositions établies à partir de la documentation officielle de VibeStarter. Les sources et les liens vers les idées associées figurent dans le catalogue.

La bêta Windows x64 à remettre aux testeurs doit réunir l’ensemble du périmètre et s’accompagner d’un ZIP d’installation et d’un ZIP portable. La 0.3.0 reste disponible pendant le développement. Les essais doivent vérifier l’ouverture d’un ancien coffre, les parcours principaux au clavier, la sauvegarde, le coworking, les formats exportés et les intégrations sur les environnements compatibles.

Les deux séries comptent chacune 100 repères distincts vérifiés parmi les 1 025 du classeur. Chaque repère compté a un résultat conforme au classeur et un parcours d’essai réussi.

## Démarrage des 300 ajouts

La version en préparation est la 0.7.0. Le guide en cinq étapes s’affiche au premier démarrage sur le profil du bureau et se rouvre dans **Premiers pas → Revoir le guide pas à pas**. Il a été essayé dans Electron avec des notes préexistantes, puis après redémarrage. Les exports Unity et Unreal ont été inspectés en 2D et 3D. La création du dossier et les arguments d’ouverture ont été vérifiés avec des exécutables simulés. La compilation et le mode jeu restent à vérifier dans Unity et Unreal Engine.

La version 0.4.2 du launcher a été vérifiée avant le démarrage de cette série. Elle contient les premiers pas simplifiés et la corbeille des projets et des fichiers. La [sélection de 300 idées](300-ajouts.csv) est issue des deux classeurs approuvés et exclut les repères des séries précédentes. Aucun skill de montage Claude Code de l’utilisateur n’était accessible pendant cette vérification.

| Repère | État | Parcours |
| --- | --- | --- |
| VS-10 | Vérifié avec services Studio simulés | Exporter le plugin depuis Electron, exécuter son code Luau et échanger avec le serveur local d’Asterelle. Marcher avec deux joueurs, sauter avec le joueur choisi, attendre, puis relire les commandes, la console et la capture PNG jointe. Vérifier les refus hors mode jeu, sans tactile ou avec trop peu de joueurs. L’émulation tactile et la physique restent à essayer dans Roblox Studio. |
| AST-0034 | Vérifié en aperçu | Écrire une aide pour une mécanique de jeu 2D et vérifier son affichage à la première rencontre, dans l’éditeur et dans le jeu exporté. |
| AST-0252 | Vérifié en aperçu | Ajouter un plan et sa durée cible, vérifier le total puis retrouver le plan après rechargement. |
| AST-0266 | Vérifié en aperçu | Ouvrir une vidéo locale, enregistrer deux repères, atteindre le passage choisi et retrouver les repères après rechargement. |
| AST-0270 | Vérifié en aperçu | Exporter les repères et vérifier les noms, l’ordre et les horodatages des chapitres dans le fichier WebVTT. |
| VS-14 | Vérifié en local | Consulter un GLB depuis les ressources du projet dans Electron, lire les dimensions et le nombre de triangles, exporter le modèle et charger la sélection dans Blender 4.3. |
| VS-17 | Vérifié en local | Ouvrir la fiche du GLB animé dans Electron, choisir la demi-vitesse, déclencher au clavier le mouvement de la rampe et tourner la caméra avec les flèches. |
| VS-13 | Vérifié en local | Créer deux variantes d’icône, d’illustration, de modèle 3D, de musique ou de bruitage. Examiner les PNG et le modèle, écouter la musique, puis vérifier les exports et les cinq fichiers rangés dans le projet. |
| VS-15, AST-0071, AST-0072, AST-0075 | Vérifié en local | Découper un GLB en maillages, fixer une articulation et sa limite à 70°, comparer les poses au ralenti, charger le GLB animé dans Blender et réimporter les poses dans Asterelle. |
| AST-0019, AST-0021, AST-0022, AST-0023, AST-0026, AST-0029, AST-0037 | Vérifié en aperçu | Tracer une zone, enregistrer une variable et des règles, ouvrir une porte avec un interrupteur, ranger une clé dans le sac et débloquer le cristal. Rejouer les commandes et vérifier les commandes contextuelles au clavier et à la manette dans le HTML exporté. |
| AST-0010, AST-0017 | Vérifié en aperçu | Régler un cadre de cinq par quatre cases et une zone neutre de trois cases, déplacer la mascotte et retrouver le cadre dans le jeu HTML. |
| AST-0011, AST-0012 | Vérifié en aperçu | Voir la grille d’une feuille PNG, nommer les trois images, créer les animations de marche et d’attente, observer l’aperçu à douze images par seconde et charger le personnage dans le jeu exporté. |
| AST-0015, AST-0016, AST-0024 | Vérifié en aperçu | Modifier la courbe, sauter par-dessus un obstacle, vérifier la relance anticipée en test ciblé et traverser l’eau sur une plateforme avec des arrêts réglables, dans l’éditeur et le jeu HTML. |
| AST-0013, AST-0018, AST-0020 | Vérifié en aperçu | Lier les poses à l’attente, la marche, le saut et l’interaction. Conditionner la pose de saut à une variable, créer un gardien teinté qui réutilise la marche à 150 % et vérifier sa patrouille et son message de proximité. |
| AST-0036, AST-0038, AST-0039 | Vérifié en aperçu | Importer une police WOFF2, vérifier sa taille de 21 px et son espacement de 2 px. Afficher des étincelles colorées et observer le volet de 1 300 ms à l’arrivée dans le niveau relié. |
| AST-0047 | Vérifié en aperçu | Rejouer les mêmes commandes avec deux barèmes et comparer les résultats de 30 et 150 points, à temps et parcours identiques. |
| AST-0049 | Vérifié en aperçu | Exporter et décompresser le dossier Windows. Vérifier le guide, le script de lancement et le jeu HTML autonome. L’ouverture du script par double-clic dans Windows reste à essayer. |
| AST-0264 | Vérifié en aperçu | Importer une transcription WebVTT, cocher une phrase à retirer, vérifier les deux intervalles conservés dans la version B et la vidéo complète dans la version A. |
| AST-0292 | Vérifié en aperçu | Mettre les versions A et B en file, déplacer B en tête et décompresser les deux WebM qui ont été rendus dans cet ordre. |
| AST-0294 | Vérifié en aperçu | Analyser une vidéo de contrôle et repérer les passages faibles sous −35 dBFS ainsi que les pics proches de la saturation. |
| AST-0253, AST-0254, AST-0255, AST-0256 | Vérifié en aperçu | Télécharger la feuille de service avec les horaires triés, le contact dédoublonné et le matériel emprunté. Relier une photo et son accès à un plan, puis retrouver la source, le sujet et le diffuseur annotés après rechargement. |
| AST-0272, AST-0273, AST-0274, AST-0275, AST-0278 | Vérifié en aperçu | Choisir le début sur la forme d’onde, couper et recaler la piste. Écouter l’original et l’extrait traité, mesurer la sonie intégrée et ajuster à la cible. Mesurer dans le WAV le retrait du fond et le passage de gauche à droite, puis exporter le fondu entre deux pistes. |
| AST-0263, AST-0265, AST-0296 | Vérifié en aperçu | Fabriquer une copie de 480 px à partir d’une vidéo de 960 px et garder la position en changeant de source. Rendre un WebM depuis l’original, basculer entre deux angles alignés à 500 ms et mesurer un décalage son/image de 200 ms sur deux repères. |
| AST-0271 | Vérifié avec entrées audio simulées | Enregistrer simultanément deux entrées synthétiques distinctes. Décoder les pistes exportées séparément, mesurer 330 Hz et 880 Hz et vérifier que les deux entrées sont fermées à la fin de la prise. |
| AST-0277 | Vérifié en aperçu | Réimporter deux motifs, les répéter quatre fois et décaler le second de deux temps. Changer le tempo à 90 BPM et vérifier les quatre secondes du WAV résultant et l’activité des signaux aux positions attendues. |
| AST-0281, AST-0282, AST-0283 | Vérifié en aperçu | Importer deux images, comparer leur netteté sur des zones de même taille, classer une prise par sa note et sa couleur, puis exporter la planche filtrée. |
| AST-0284, AST-0285, AST-0286, AST-0287 | Vérifié en aperçu | Corriger un ciel bleu en conservant le sol, neutraliser la couleur d’une zone échantillonnée et exporter un recadrage carré. Restaurer l’état précédent et retrouver la retouche enregistrée en rouvrant la photo originale. |
| AST-0078, AST-0082, AST-0073 | Vérifié en aperçu | Régler la hauteur et la sensibilité de la vue à pied, parcourir un couloir et calculer un trajet en distinguant accès possible et marge de confort insuffisante. |
| AST-0076, AST-0077, AST-0086, AST-0088 | Vérifié en aperçu | Réduire la distance de la caméra en plaçant un mur derrière le personnage, distinguer un repère visible d’un repère masqué, traverser une balise déclencheuse et exporter les coordonnées et temps de la marche. |
| AST-0057, AST-0058, AST-0059, AST-0066, AST-0068 | Vérifié en aperçu | Lever un sommet de huit mètres, poser un repère, répartir 18 sapins, orienter les points d’une route puis comparer été et hiver. Lire les matériaux de sol et de pente, les instances des sapins et le maillage de la route dans le GLB. |
| AST-0074 | Vérifié en aperçu | Régler la gravité et les deux adhérences, choisir une caisse mobile et mesurer son déplacement sous la poussée pendant l’essai sur le terrain. |
| AST-0092, AST-0093 | Vérifié en aperçu | Éloigner puis rapprocher la caméra pour changer le maillage du portail, masquer un volume hors champ et vérifier qu’il reste exportable en GLB. |
| AST-0061, AST-0094 | Vérifié en aperçu | Composer une couleur, un motif et un masque, puis affecter des matériaux aux volumes. Exporter l’atlas PNG et vérifier dans le GLB qu’une même image suffit à deux matériaux aux coordonnées de texture distinctes. |
| AST-0064, AST-0065, AST-0067 | Vérifié en aperçu | Régler le contraste, le brouillard, la mise au point et les ombres de contact. Activer une sonde de réflexion sur un globe et comparer les images rendues avant et après. |
| AST-0801, AST-0802, AST-0803, AST-0841, AST-0842 | Vérifié avec fournisseurs simulés | Retrouver la conversation dans son projet. Comparer les réponses de deux fournisseurs ayant reçu exactement le même contexte et un plafond de 320 jetons. Retrouver modèle, projet et note dans la provenance, puis vérifier deux critères enregistrés à l’avance. |
| AST-0818, AST-0823 | Vérifié avec session Claude simulée | Activer la capture locale, rejouer les changements d’état en observant l’avatar se déplacer et quitter la relecture. Préparer une demande par agent et vérifier qu’elle change de statut après relecture puis envoi explicite. |
| AST-0822 | Vérifié en local | Choisir le sous-dossier Scripts/Porte dans la mission Claude Code et vérifier dans Electron que le dossier de travail correspond au choix. |
| AST-0831, AST-0832 | Vérifié en local | Associer une échéance à deux actions, consulter la simulation et vérifier que le fichier Markdown ne change qu’après l’application explicite. |
| AST-0050 | Vérifié en local | Détecter un fichier jouable et un son absents, afficher la licence du modèle et la licence manquante du son, puis relancer le contrôle après ajout des deux fichiers. |
| VS-23 | Vérifié avec Discord simulé | Créer une mise à jour, corriger son brouillon, inspecter le salon choisi puis vérifier que la publication part après confirmation. |
| VS-24 | Vérifié en aperçu | Reporter une mesure de fréquentation, comparer les abandons et afficher les retours du même passage et de la même version. |
| AST-0003, AST-0004 | Vérifié en aperçu | Peindre deux tuiles d’eau adjacentes, vérifier leurs raccords aux bords puis créer un motif et le poser dans un autre niveau du projet. |
| AST-0027, AST-0028, AST-0032, AST-0035 | Vérifié en aperçu | Activer le HUD, le brouillard de la minicarte, le chronomètre et le barème. Mettre l’essai en pause, ramasser un cristal et vérifier le trajet, le temps et les points dans le jeu exporté. |
| AST-0030 | Vérifié en aperçu | Associer une touche et un bouton de manette à de nouvelles directions et contrôler leur effet dans le jeu HTML exporté. |
| AST-0042, AST-0043, AST-0044 | Vérifié en aperçu | Enregistrer un déplacement, rejouer une commande image par image puis poursuivre au quart de la vitesse. Comparer les cases, les collisions et les cristaux de la partie. |
| AST-0051, AST-0052, AST-0054, AST-0055, AST-0056 | Vérifié en aperçu | Créer et dimensionner des volumes, partager une forme entre deux instances, observer les vues de dessus, face et profil, appliquer une coupe puis réimporter un GLB. |
| AST-0053 | Vérifié en aperçu | Accrocher un volume à la face d’un autre et vérifier la coordonnée résultante. Les sommets sont calculés sur la géométrie des maillages. |
| AST-0062, AST-0081, AST-0083, AST-0084, AST-0085, AST-0087 | Vérifié en aperçu | Comparer les éclairages, renseigner un besoin et une hypothèse sur un volume, changer l’objet au clavier et lire une note ancrée depuis la caméra joueur et la vue à deux caméras. |
| AST-0063, AST-0069, AST-0097 | Vérifié en aperçu | Comparer midi et minuit dans le rendu, lire la hauteur et la direction du soleil, puis parcourir les volumes à partir de leurs miniatures 3D. |
| AST-0091, AST-0095, AST-0096, AST-0098 | Vérifié en aperçu | Dépasser un budget de triangles, lire l’estimation de mémoire, retrouver une géométrie répétée puis vérifier que seuls les objets cochés figurent dans le GLB. |
| AST-0251, AST-0257, AST-0258 | Vérifié en aperçu | Renseigner un lieu et des mots-clés, retrouver le plan dans son groupe de tournage et afficher la marge sûre autour de la vidéo. |
| AST-0261, AST-0262, AST-0267, AST-0268, AST-0269 | Vérifié en aperçu | Rogner et réordonner les extraits. Comparer la durée des versions A et B. Afficher un carton avec un visuel, un nom et une date, puis régler les temps du sous-titre et lire sa vitesse de lecture. |
| AST-0291, AST-0293, AST-0295 | Vérifié en aperçu | Exporter une planche PNG, une piste VTT recalée sur la version choisie et un WebM 640 × 360 contenant le son et les sous-titres inscrits dans l’image. |
| AST-0359, AST-0371, AST-0373, AST-0374 | Vérifié en aperçu | Retrouver la phrase d’exemple, répondre à un QCM avec les explications des distracteurs, comparer un rappel libre aux cartes et vérifier l’appariement de deux réponses. |
| AST-0362, AST-0363, AST-0364, AST-0366 | Vérifié en local | Répartir les cartes en retard, planifier une révision avant un examen, atteindre la fin du temps imparti et vérifier le nombre de cartes révisées par chapitre. |
| AST-0392, AST-0394, AST-0395 | Vérifié en aperçu | Signaler une confusion pendant une séance, retrouver son intensité dans la carte des erreurs et lire les réponses retenues ou à revoir pour cette journée. |
| AST-0571, AST-0572, AST-0573 | Vérifié en aperçu | Configurer un seuil, ajouter des articles, déplacer des quantités entre deux emplacements et retrouver les entrées, sorties et raisons dans le journal. Refuser une sortie supérieure au stock local. |
| AST-0621, AST-0622, AST-0631 | Vérifié en aperçu | Déplacer une tâche entre colonnes, refuser un déplacement quand la limite est atteinte, chronométrer le travail, appliquer une pause réglable et vérifier le temps cumulé dans la tâche Markdown. |
| AST-0623, AST-0624 | Vérifié en aperçu | Personnaliser les listes du matin et du soir, cocher une étape dans chacune et retrouver les deux cases après réouverture du tableau. |
| AST-0632, AST-0633, AST-0634, AST-0671, AST-0672 | Vérifié en aperçu | Estimer un jalon en trois points, lui ajouter un prérequis, repérer le chemin critique dans la frise puis mesurer l’effet d’un retard simulé sur la date finale. |
| AST-0651, AST-0652, AST-0661, AST-0662, AST-0681, AST-0691 | Vérifié en aperçu | Dater et sourcer les hypothèses, noter leur confiance, comparer coûts, marges et durée de trois scénarios, calculer la priorité d’un risque et la note pondérée d’une option. |
| AST-0311, AST-0312, AST-0314 | Vérifié en aperçu | Révéler les deux indices successivement, justifier une étape par sa règle et comparer les mots-clés d’une reformulation avec le cours. |
| AST-0315, AST-0316 | Vérifié en aperçu | Renseigner une expérience de l’hypothèse à la conclusion et retrouver un contre-exemple et son explication dans le devoir. |
| AST-0321, AST-0322, AST-0323, AST-0324 | Vérifié en aperçu | Associer une note à une idée, ouvrir la preuve, calculer le poids des parties et repérer les répétitions dans une variante en gardant l’original. |
| AST-0411, AST-0412, AST-0413 | Vérifié en aperçu | Replier les panneaux, répartir la lecture par vitesse et durée choisies, enregistrer un arrêt annoté en local et cliquer dessus pour y revenir. |
| AST-0421, AST-0422, AST-0431, AST-0432 | Vérifié en aperçu | Déplacer une section du plan, appliquer une variante en conservant la rédaction d’origine, rattacher une source à une affirmation et détecter une variante toponymique. |
| AST-0441, AST-0442 | Vérifié en aperçu | Télécharger EPUB et DOCX depuis la note. Lire la structure, le titre, la rédaction révisée et la note de bas de page dans les archives. |
| AST-0331, AST-0402 | Vérifié en aperçu et Electron | Importer un PDF de deux pages, indexer ses titres, étiquettes et texte, retrouver un résultat sans accents et retrouver un repère annoté après réouverture. |
| AST-0401, AST-0403 | Vérifié en aperçu et Electron | Garder le texte d’un article HTML avec son URL dans une note. Reconnaître le texte d’un scan en français, le chercher et le convertir en note, avec les modèles fournis et aucun appel distant. |
| AST-0332, AST-0333, AST-0334 | Vérifié en aperçu | Retrouver la définition et son exemple par matière, distinguer les prérequis à revoir et situer ensemble un événement ponctuel et une période. |
| AST-0342, AST-0343, AST-0346, AST-0347 | Vérifié en aperçu | Comparer des résultats notés sur deux barèmes, préparer les questions d’un rendez-vous, attribuer une partie d’exposé et cumuler le temps des séances par matière et difficulté. |
| AST-0381, AST-0382, AST-0383 | Vérifié en aperçu | Chronométrer un passage et noter le dépassement. Préparer une relance de jury et sa réponse, puis répartir le temps des exercices et vérifier la réserve ou le dépassement. |
| AST-0353, AST-0355 | Vérifié en aperçu | Masquer deux zones du même schéma et les révéler à leur tour. Lire un fichier audio dans la séance, vérifier l’orthographe, puis inverser la carte pour révéler la prononciation. |
| AST-0157, AST-0159, AST-0162 | Vérifié en aperçu | Régler trois points de fuite, dessiner avec la toile pivotée puis retrouver le trait aux coordonnées attendues. Vérifier la couleur du masque dedans et la transparence à l’extérieur du calque de base. |
| AST-0171, AST-0172, AST-0174, AST-0175, AST-0193 | Vérifié en aperçu | Importer une image et prélever ses couleurs. Comparer les pixels de deux ambiances de la même toile, mélanger deux pigments numériques, garder les teintes et lire les cinq blocs RVB du fichier ASE. |
| AST-0181, AST-0182, AST-0184, AST-0185 | Vérifié en aperçu | Garder deux angles et déplacer la référence flottante au clavier. Comparer deux cadrages colorés puis mesurer les pixels d’une miniature en silhouette. |
| AST-0192, AST-0194 | Vérifié en aperçu | Comparer les dimensions de deux toiles. Exporter une grille de six PNG en ZIP, lire les dimensions du dernier PNG et retrouver sa position dans le CSV. |
| AST-0451, AST-0452, AST-0453, AST-0462, AST-0464 | Vérifié en aperçu | Regrouper les problèmes par public, garder une réponse d’entretien et le prochain contact. Relier une promesse à un élément observé et vérifier qu’une maquette enregistre une demande par adresse. |
| AST-0471, AST-0472, AST-0481, AST-0482, AST-0492, AST-0493 | Vérifié en aperçu | Préparer une validation de lancement et un pilote, lier une ressource à sa preuve, lever le signal de fournisseur unique, mesurer deux taux de rétention et garder la mesure justifiant un tarif. |
| AST-0501, AST-0502, AST-0521, AST-0522, AST-0531 | Vérifié en aperçu | Retrouver la provenance d’un prospect, le suivre dans une colonne personnalisée, ajouter une variante au catalogue, l’utiliser dans un devis avec trois unités et vérifier le total, puis cocher une étape d’accueil. |
| AST-0511, AST-0512, AST-0541 | Vérifié en aperçu | Rattacher une publication datée et son canal à une note, renseigner l’audience et l’appel à l’action d’un brief et vérifier les conversions de visite en demande et de demande en vente. |
| AST-0160, AST-0165, AST-0166, AST-0167 | Vérifié en aperçu | Garder deux profils distincts et vérifier une pression de stylet reçue par le navigateur. Retrouver un lasso après rechargement, créer et masquer sa copie miroir, déplacer le centre du maillage et annuler sans toucher à la zone extérieure. |
| AST-0558, AST-0559 | Vérifié en aperçu | Répartir exactement une réserve sur trois mois et vérifier le calcul d’un montant converti à partir d’un taux saisi et daté. |
| AST-0561, AST-0562, AST-0563 | Vérifié en aperçu | Importer un relevé avec colonnes réordonnées et doublon. Refuser un rapprochement incomplet, pointer deux mouvements totalisant le paiement et répartir son montant entre deux catégories. |
| AST-0581, AST-0582, AST-0583, AST-0591, AST-0592 | Vérifié en aperçu | Retrouver une formalité et son échéance, cocher une pièce attendue, garder une clause avec sa validation, relier un contrat à son original et exporter des coordonnées enregistrées. |
| AST-0601 | Vérifié en aperçu | Créer une règle à deux mots, vérifier la destination proposée sans accents et retrouver le Markdown de la capture dans le dossier choisi. |
| AST-0612, AST-0613, AST-0615, AST-0618 | Vérifié en aperçu | Créer une série Toronto affichée à l’heure de Paris, déplacer une occurrence et en annuler une autre. Importer un ICS avec un doublon, filtrer la semaine par catégorie et contrôler l’ICS des exceptions exporté. |
| AST-0641, AST-0642, AST-0643, AST-0644 | Vérifié en aperçu | Grouper deux projets, calculer une surcharge de 10 h, bloquer une dépendance circulaire puis appliquer une fiche de rôles à un projet distinct. |
| AST-0201, AST-0202, AST-0203, AST-0204 | Vérifié en aperçu | Ajouter un plan d’une autre taille, afficher ses colonnes, répartir trois formes à 75 px d’intervalle et observer les repères pendant le déplacement. |
| AST-0211, AST-0212, AST-0213 | Vérifié en aperçu | Comparer les couples de polices sur un même texte. Changer la taille de base et le rapport, puis vérifier l’application de la couleur principale sur une forme liée. |
| AST-0221, AST-0222, AST-0223 | Vérifié en aperçu | Saisir deux images clés, éditer les poignées de la courbe et vérifier les valeurs intermédiaires de position et d’opacité en cliquant sur un marqueur. |
| AST-0231, AST-0232, AST-0233 | Vérifié en aperçu | Comparer les marges du recto et du verso, répartir un texte sur deux cadres et contrôler les numéros du sommaire généré. |
| AST-0241, AST-0242, AST-0243 | Vérifié en aperçu | Télécharger un PDF de quatre pages puis contrôler ses polices incorporées, son format rogné et son fond perdu. Ouvrir le SVG et vérifier les chemins des images dans son ZIP de ressources. |
| AST-0751, AST-0752 | Vérifié en local | Ouvrir le même dossier avec une invitation de lecture et une de modification via réseau local chiffré. Refuser l’écriture en lecture seule et celle d’une ancienne révision, puis contrôler l’expiration et la révocation. |

| AST-0701 | Vérifié en aperçu | Modifier une note, retrouver la version antérieure dans l’historique puis la reprendre sans effacer l’historique. |
| AST-0702 | Vérifié en aperçu | Créer un identifiant Markdown pour un bloc et copier son lien. Suivre un lien de bloc depuis une autre note et vérifier que le focus se place sur le paragraphe. |
| AST-0711, AST-0712 | Vérifié en aperçu | Relier les lignes de deux tables et suivre le lien. Refuser une valeur hors de la plage d’un champ numérique, puis corriger et enregistrer. |
| AST-0721, AST-0722 | Vérifié en aperçu | Afficher un voisin à deux liens, créer une carte filtrée par dossier et contenu puis vérifier que seule la note attendue reste affichée. |
| AST-0731 | Vérifié en aperçu | Conserver une section d’une note dans la bibliothèque, l’ajouter à une autre note et retrouver le texte dans la note enregistrée. |
| AST-0732 | Vérifié en aperçu | Ouvrir le formulaire HTML exporté, appliquer la validation numérique, enregistrer une réponse en JSON et l’importer dans la table prévue. |
| AST-0743, AST-0746 | Vérifié en aperçu | Retrouver un passage dans les notes liées avec une recherche sans accents et repérer une copie à l’aide du regroupement par titre proche. |
| AST-0761, AST-0762 | Vérifié en aperçu | Ancrer un fil à un bloc Markdown, répondre avec un autre nom et retrouver les messages dans le fil résolu. |
| AST-0771, AST-0772 | Vérifié en aperçu | Créer et voter un sujet de réunion, puis préparer une séance avec date, objectif, lectures liées et décision attendue. |
| AST-0781, AST-0782 | Vérifié en aperçu | Lire les personnes responsables, consultées, informées et chargées de valider dans la matrice. Vérifier la priorité d’une demande interne avant une demande normale. |
| AST-0791, AST-0792 | Vérifié en aperçu | Cocher une étape d’accueil et retrouver sa progression. Valider une réponse de FAQ avec un nom et une note source. |
| AST-0851, AST-0861, AST-0871, AST-0881 | Vérifié en aperçu | Ranger le matériel par quantité et par lieu, composer un planning de repas hebdomadaire, ajouter une étape de voyage et suivre la lecture d’un livre. Vérifier la persistance des fiches. |
| AST-0911 | Vérifié en aperçu | Passer entre le menu, la barre du haut et le contenu avec F6, puis rechercher et ouvrir une note au clavier. |
| AST-0921 | Vérifié avec synthèse locale simulée | Lire une note paragraphe par paragraphe, mettre en pause, reprendre et vérifier le suivi visuel du paragraphe lu. |
| AST-0934 | Vérifié en aperçu | Fixer un objectif, ajouter des mesures et retrouver l’évolution personnelle et l’historique. |
| AST-0941 | Vérifié en aperçu | Importer un fichier de langue JSON, vérifier son application sur les chaînes couvertes, consulter la couverture puis rétablir le français. |
| AST-0952 | Vérifié dans Electron | Ouvrir deux instances avec des coffres et profils séparés, puis vérifier que chacune lit uniquement les fichiers du coffre qui lui est associé. |
| AST-0961 | Vérifié en local | Déclencher une sauvegarde planifiée avec une clé protégée simulée, vérifier le chiffrement, refuser une phrase incorrecte et une archive altérée, puis restaurer dans un autre dossier. Le stockage de clé Windows reste à essayer. |
| AST-0971 | Vérifié dans Electron | Modifier un fichier du coffre depuis le disque, relire le dossier et constater le conflit. Retrouver le texte externe et le brouillon local. |
| AST-0981 | Vérifié avec Google simulé | Accepter le retour OAuth valide en boucle locale, refuser un état inconnu, renouveler l’autorisation puis lire un événement test. |
| AST-0991 | Vérifié dans Electron | Interrompre le processus du bureau avec un brouillon en attente, relancer et reprendre le brouillon proposé par l’écran de récupération. |

Le test `node scripts/roblox-ui.mjs` charge le Luau de l’extension `.rbxmx` exportée par l’application et passe par la liaison HTTP locale. Pour la validation dans Roblox Studio, rejouer la séquence dans une place de test avec l’émulation tactile activée, puis avec deux joueurs dans un serveur de test. Vérifier les déplacements, le journal et l’affichage du rapport dans Asterelle.

## Deuxième série

| Repère | État | Parcours |
| --- | --- | --- |
| VS-07, VS-08 | À vérifier dans Roblox Studio | Créer le projet, exporter le plugin, associer la place, compiler le module, confirmer son dépôt et retrouver la dernière version recevable après un échec. Electron, le protocole local et le script du plugin ont passé les essais avec services Studio simulés. Le parcours de bout en bout dans Roblox Studio reste à vérifier. |
| VS-09 | En cours | Relier deux places au même projet et voir leurs états et leurs versions séparément. La file d’attente entre plusieurs agents pour une même place reste à intégrer. |
| VS-11 | À vérifier dans Roblox Studio | Relier la place et demander un contrôle. Les essais locaux vérifient le calcul avec des données Studio simulées, la réception des résultats, les coordonnées, la version Roblox et la réouverture du rapport. Les mesures de la carte réelle restent à vérifier. |
| VS-12 | Vérifié en local et en ligne | Rechercher et prévisualiser un fichier du projet, puis rechercher des modèles depuis Electron dans le Creator Store. Garder une référence Roblox et retrouver son auteur, son lien et les droits renseignés dans le projet. |
| VS-16 | Vérifié en local | Essayer les écrans d’un projet Roblox au clavier et à la souris. Comparer les aperçus PC et téléphone et retrouver les avertissements de taille, de texte coupé, de proximité et d’accès tactile. |
| VS-19 | Vérifié en local | Enregistrer un point nommé pour le code et les médias. Comparer deux points, sélectionner deux fichiers modifiés et restaurer leur ancien contenu. Retrouver la version créée avant restauration. |
| VS-22 | Vérifié en local | Composer le guide du jeu depuis les règles et une note de commandes, choisir leur ordre, relire et corriger le brouillon, puis contrôler le résultat dans l’export HTML. |
| VS-25 | Vérifié en local | Comparer trois miniatures à une largeur d’aperçu de 200 px, choisir une composition et lire les dimensions du PNG exporté. Retrouver la miniature 1920 × 1080, l’icône 512 × 512 et la présentation dans le ZIP. |
| AST-0031, AST-0033, AST-0040 | Vérifié en local | Utiliser le titre, la partie, la pause, la reprise et les options de la maquette. Vérifier la marge d’un bouton ancré à droite sur PC et téléphone, puis afficher les zones tactiles et l’alerte sur une cible de 35 px. |
| AST-0101, AST-0107 | Vérifié en local | Créer deux concepts avec leur promesse, leur public, leur mécanique et leurs contraintes. Les comparer selon le temps, les compétences et le matériel disponibles. |
| AST-0102, AST-0103 | Vérifié en local | Réordonner les actions de la boucle, lire le retour au début et vérifier le bénéfice de chaque action. Relier la maîtrise à un système de miroirs réglables. |
| AST-0104, AST-0105 | Vérifié en local | Ajouter une référence avec son origine et son influence. Définir un résultat chiffré attendu, relever le résultat réel et conclure sur l’hypothèse. |
| AST-0106, AST-0108 | Vérifié en local | Fixer un plafond de trois niveaux et repérer le dépassement de deux. Dater un changement de décor et retrouver son motif et l’ancien choix. |
| AST-0109, AST-0110 | Vérifié en local | Rédiger une description pour un public du même concept. Réordonner les étapes du tutoriel et vérifier que la rotation précède la chaîne de lumière. |
| AST-0111, AST-0112 | Vérifié en local | Jouer deux embranchements, bloquer l’accès aux archives jusqu’à la prise de la clé et vérifier la condition du choix effectué. |
| AST-0113, AST-0114 | Vérifié en local | Repérer une scène inaccessible et une branche sans fin. Placer un préalable après l’événement qu’il doit permettre et lire l’alerte dans la chronologie. |
| AST-0115, AST-0116 | Vérifié en local | Retrouver les scènes liées à un personnage. Repérer l’usage d’une variante du vocabulaire et ouvrir la scène à corriger. |
| AST-0117, AST-0118 | Vérifié en local | Relier la première apparition d’un indice à sa révélation et à sa résolution. Vérifier la durée d’une réplique selon le rythme et la pause. |
| AST-0119, AST-0120 | Vérifié en local | Exporter les identifiants de scène, répliques, contextes et indications de jeu. Rejouer deux choix et vérifier leurs objectifs respectifs. |
| AST-0121, AST-0128 | Vérifié en local | Afficher les paliers d’expérience et la différence entre deux niveaux. Repérer que la même pioche est offerte sur deux paliers consécutifs. |
| AST-0122 | Vérifié en local | Régler une chance et une quantité par zone. Simuler douze tentatives en grotte puis changer de zone pour comparer les ressources obtenues. |
| AST-0123, AST-0124 | Vérifié en local | Déclencher un objectif d’interaction et comparer un défi avec des quantités au-dessous et au-dessus de son seuil. |
| AST-0125, AST-0126 | Vérifié en local | Repérer une étape d’apprentissage et une pause sur un parcours. Comparer deux améliorations par coût et durée estimée. |
| AST-0127 | Vérifié en local | Préparer une séance sur un niveau avec des temps de découverte, maîtrise et résolution. Vérifier la répartition et le total de 12 minutes. |
| AST-0129, AST-0130 | Vérifié en local | Débloquer la variante d’un contenu au niveau 3. Appliquer deux règles à la même grotte et comparer le temps, les ressources et les vies. |
| AST-0131 | Vérifié en local | Classer des images, un son et une voix à créer par zone. Retrouver la voix manquante dans le compteur de sa scène. |
| AST-0132 | Vérifié en local | Passer une image en revue au statut Validé puis Intégré. Vérifier l’état affiché et enregistré dans la bibliothèque du projet. |
| AST-0133, AST-0134 | Vérifié en local | Appliquer une convention en minuscules et repérer un nom non conforme. Enregistrer l’attribution et la licence d’une image, puis retrouver ces informations dans l’export des crédits. |
| AST-0135, AST-0136 | Vérifié en local | Traduire un bouton, repérer un texte encore à livrer dans la matrice et lire la traduction dans la maquette. Activer la pseudo-traduction et détecter un texte allongé qui dépasse. |
| AST-0137 | Vérifié en local | Geler une version de test. Modifier un module Luau et une carte, puis contrôler leurs différences dans la comparaison des versions. |
| AST-0138, AST-0142 | Vérifié en local | Enregistrer un bug avec les étapes et le résultat attendu, puis un avis sur une mécanique précise. Filtrer les retours du niveau concerné. |
| AST-0139, AST-0140 | Vérifié en local | Renseigner les contrôles, la résolution et le format par plateforme. Ouvrir le ZIP et vérifier le fichier jouable, les commandes, l’image, les crédits et la note de version. |
| AST-0141, AST-0143 | Vérifié en local | Préparer les questions d’entretien, relever une hésitation, un passage contourné et une réussite dans le carnet de test. |
| AST-0144 | Vérifié en local | Attribuer deux codes à deux versions de test et relever le code d’un autre groupe. Vérifier la version réellement utilisée et le signalement de l’écart. |
| AST-0145, AST-0150 | Vérifié en local | Associer deux expressions de joueurs à un même terme du glossaire et retrouver le nombre de testeurs distincts dans la synthèse. |
| AST-0146, AST-0147 | Vérifié en local | Exporter la liste des plateformes compatibles et leurs instructions. Retrouver la description courte, les visuels renseignés et leurs crédits dans le kit. |
| AST-0148, AST-0149 | Vérifié en local | Programmer un correctif et son brouillon d’annonce. Préparer un essai d’accessibilité des sous-titres que l’on peut compléter après le test. |
| AST-0276 | Vérifié en local | Rechercher un son dans les fichiers du jeu et retrouver ses conditions de réutilisation dans sa fiche et l’export des crédits. |
| AST-0279 | Vérifié en local | Ajouter le bruit d’une porte dans la scène d’entrée et préciser le moment où le son doit commencer. Retrouver l’effet dans les ressources à créer. |
| AST-0901 | Vérifié en local | Régler Notes à 125 % puis ouvrir l’agenda. Comparer les tailles et retrouver le réglage de Notes après réouverture. |
| AST-0902, AST-0906 | Vérifié en local | Régler l’interligne, la largeur du texte et les marges, puis relire une note longue avec les valeurs choisies. |
| AST-0903, AST-0914 | Vérifié en local | Activer le contraste renforcé et les grandes cibles. Contrôler les contours et la taille d’un bouton dans le menu. |
| AST-0904, AST-0905 | Vérifié en local | Afficher une note avec Georgia et déplacer sa ligne-guide avec le contrôle de position. |
| AST-0907, AST-0948 | Vérifié en local | Ouvrir l’aperçu d’une note en trois sections, avancer par section et accéder directement à la section choisie. |
| AST-0908 | Vérifié en local | Ouvrir la loupe depuis l’atlas, agrandir la capture à 240 % et déplacer la zone examinée avec les contrôles de position. |
| AST-0909 | Vérifié en local | Afficher l’aperçu de deutéranopie, distinguer les états par leur libellé et leur icône et revenir à la vue habituelle. |
| AST-0910 | Vérifié en local | Passer l’affichage en niveaux de gris et reconnaître les trois états du coworking par leur libellé et leur forme distincte. |
| AST-0912 | Vérifié en local | Affecter un raccourci de recherche à Notes, vérifier le refus de la même combinaison pour la capture, puis ouvrir la recherche au clavier. |
| AST-0913 | Vérifié en local | Saisir « thème » dans la recherche et retrouver la commande Personnaliser Asterelle. |
| AST-0917 | Vérifié en local | Choisir un personnage et parcourir son activité au clavier. Passer par les flèches du mini-plan à une autre salle, puis l’ouvrir avec Entrée. |
| AST-0918 | Vérifié en local | Entrer au clavier, voir le focus sur le bouton d’accès direct au contenu puis transférer le focus au panneau du travail avec Entrée. |
| AST-0920 | Vérifié en local | Activer la confirmation des suppressions et tenter de retirer un rendez-vous. Annuler, vérifier sa présence, puis confirmer et vérifier sa suppression. |
| AST-0923 | Vérifié en local | Donner une description à la miniature et à l’icône. Retrouver celle de la miniature comme nom accessible dans l’aperçu et dans la présentation du ZIP. |
| AST-0924, AST-0937 | Vérifié en local | Choisir le signal aigu, produire une alerte et vérifier la note à 660 Hz. Renseigner un intervalle silencieux qui couvre l’heure de l’essai et vérifier que le signal ne se rejoue pas. |
| AST-0925, AST-0938 | Vérifié en local | Rédiger en mode brouillon, fermer Asterelle et retrouver le texte intact avant écriture du fichier Markdown. Enregistrer et vérifier le retour visuel, puis désactiver la confirmation et enregistrer avec Ctrl+S. |
| AST-0926 | Vérifié en local | Ouvrir une section depuis l’aperçu d’une note. Vérifier le transfert du focus et le titre de niveau 2 associé à la région de lecture. |
| AST-0927 | Vérifié en local | Lancer un export vidéo et vérifier la présence d’une barre nommée pour les technologies d’assistance et d’une progression lisible en pourcentage. Ouvrir le fichier WebM exporté. |
| AST-0931 | Vérifié en local | Réduire les mouvements dans les réglages. Vérifier l’état global après réouverture. |
| AST-0932, AST-0936 | Vérifié en local | Passer l’agenda à la journée et changer de date. Monter l’agenda en première place après l’accueil et masquer un espace. |
| AST-0933 | Vérifié en local | Afficher une seule tâche du projet, avancer vers la suivante puis revenir à la liste complète. |
| AST-0939 | Vérifié en local | Découper une consigne en trois étapes, corriger la deuxième pendant la relecture et retrouver les tâches dans le bon ordre dans le Markdown. |
| AST-0940 | Vérifié en local | Régler une forme pour le travail en cours et retrouver cette même forme dans le coworking et sur une ressource en création. |
| AST-0943, AST-0950 | Vérifié en local | Enregistrer un profil de lecture, réappliquer ses réglages et exporter puis importer un fichier JSON de préférences. |
| AST-0946 | Vérifié en local | Passer un projet en présentation courte, puis revenir à la présentation détaillée et retrouver ses notes secondaires. |
| AST-0949 | Vérifié en local | Avant d’exporter le kit du jeu, vérifier les deux descriptions de visuels, la hiérarchie des titres et le contraste du titre sur la miniature choisie. |
| AST-0951 | Vérifié en local | Placer le coffre à droite et les informations à gauche, régler les largeurs et replier les informations. Après réouverture, retrouver la position, la largeur et l’état des panneaux. |
| AST-0956 | Vérifié en local | Activer la disposition tactile sur une fenêtre de bureau et vérifier le déplacement du menu en bas ainsi que ses cibles d’au moins 53 px. |
| AST-0963, AST-0968 | Vérifié en local | Comparer deux copies avant une restauration. Vérifier les empreintes des fichiers locaux, puis modifier une copie de test et vérifier que l’intégrité signale le fichier atteint. |
| AST-0976, AST-0977 | Vérifié en local | Décompresser l’export du projet et contrôler son manifeste. Retrouver le code, la note et les médias, puis détecter un fichier manquant et un fichier modifié pendant le transfert. |

## Parcours et résultats

| Repère | État | Parcours |
| --- | --- | --- |
| AST-0001, AST-0002 | Vérifié en local | Dans un projet Jeu, créer une carte, basculer entre Sol, Décor et Objets, chercher une tuile par matériau et retrouver les calques après rechargement. |
| AST-0005, AST-0006 | Vérifié en local | Dessiner un segment entre deux cases et régénérer le même sol dans deux niveaux de la même taille avec une graine identique. |
| AST-0007 | Vérifié en local | Relier plusieurs sorties à des départs précis, ouvrir ces liaisons depuis la carte des niveaux et vérifier un embranchement et un aller-retour. |
| AST-0008, AST-0009 | Vérifié en local | Afficher les cases bloquantes, peindre une collision indépendante et poser plusieurs départs orientés. |
| AST-0014, AST-0041 | Vérifié en local | Tester la carte depuis un départ ou une case sélectionnée, puis déplacer le personnage avec les flèches ou les boutons. |
| AST-0025 | Vérifié en local | Activer un repère, recharger l’atelier ou le jeu exporté et reprendre au même endroit. Vérifier la conservation des cristaux des niveaux précédents et l’invalidation d’un repère bloqué. |
| AST-0045 | En cours | Lire la position, les cristaux et les blocages pendant l’essai. L’inspection des variables et des conditions du futur éditeur de règles reste à intégrer. |
| AST-0046 | Vérifié en local | Détecter un départ bloqué, une sortie isolée et une liaison pointant vers un niveau ou un départ introuvable, bloqué ou ambigu. |
| AST-0048 | Vérifié en local | Exporter le projet en HTML autonome et tester le fichier servi sur une adresse locale dans Chromium. Vérifier les collisions, les liaisons, la reprise au repère et l’absence de script externe. |
| AST-0151 | Vérifié en local | Dans un projet Dessin, créer une toile de 96 × 64 px à 144 ppp. Retrouver ces valeurs dans le PNG. |
| AST-0152 | À vérifier avec un stylet | La pression agit sur l’épaisseur et l’opacité. Le calcul est testé en local. Comparer les traits légers et appuyés avec un stylet sur Windows. |
| AST-0153 | Vérifié en local | Comparer les coordonnées obtenues avec deux intensités de stabilisation. La pression du geste reste disponible. |
| AST-0154, AST-0155 | Vérifié en local | Appliquer la brosse Grain de papier et constater la variation d’opacité. Passer à la gomme avec cette brosse et contrôler la transparence à l’endroit gommé. |
| AST-0156 | Vérifié en local | Poser l’axe vertical à 40 % et retrouver le trait et son miroir de part et d’autre de l’axe. |
| AST-0158, AST-0177 | Vérifié en local | Utiliser les brosses Pixel et Trame pixel. Vérifier les bords nets et les pixels laissés transparents entre les points de la trame. |
| AST-0161, AST-0163, AST-0164 | Vérifié en local | Ranger un calque dans un groupe, tester sa visibilité et son ordre. Verrouiller la transparence, dessiner hors du motif, puis comparer les modes Normal et Produit. |
| AST-0170 | Vérifié en local | Annuler et rétablir un changement de calque. Comparer la toile vierge et la toile actuelle, puis recharger le projet et revoir le dessin. |
| AST-0173, AST-0183 | Vérifié en local | Passer l’aperçu en gris et afficher une grille proportionnelle de trois colonnes et quatre lignes. |
| AST-0178 | En cours | Garder une couleur et la retrouver après rechargement. Le rangement en plusieurs nuanciers reste à intégrer. |
| AST-0191 | Vérifié en local | Exporter le groupe Reflets, ouvrir le PNG et vérifier que les pixels du groupe sont présents et que le fond et les zones réservées à d’autres groupes sont transparents. |
| AST-0301 | Vérifié en local | Dans un projet Révisions, saisir deux devoirs de matières différentes. Vérifier le sujet, le thème, la date de remise et le format sur la fiche. |
| AST-0302 | Vérifié en local | Repérer les consignes dans un énoncé qui contient aussi du contexte. Retenir les instructions souhaitées et en cocher une. |
| AST-0303, AST-0304 | Vérifié en local | Vérifier les étapes de la dissertation. Déplacer la date de remise, contrôler les dates proposées, puis ajouter une étape deux jours avant la remise. |
| AST-0305 | Vérifié en local | Préparer deux devoirs de 2 h 30 et 1 h 30 dans la même semaine et retrouver les deux titres et les 4 h de charge estimée. |
| AST-0306 | Vérifié en local | Ajouter la bibliographie à la liste des pièces à remettre, la cocher et retrouver son état après rechargement. |
| AST-0307 | Vérifié en local | Importer un barème TSV, retrouver la source et les points attribués, puis cocher un critère de relecture. |
| AST-0308 | Vérifié en local | Créer une dissertation et un compte rendu scientifique. Comparer les étapes et les pièces proposées pour ces deux structures. |
| AST-0309 | Vérifié en local | Enregistrer un PDF à remettre sur l’ENT et un compte rendu à rendre en classe. Retrouver le canal et le format sur chaque fiche. |
| AST-0310 | Vérifié en local | Noter la date réelle de remise, la version PDF v2 et l’accusé de réception, puis retrouver ces trois éléments dans les devoirs rendus. |
| AST-0313 | Vérifié en local | Ajouter une question sur le document à citer et la retrouver en rouvrant le devoir. |
| AST-0341 | Vérifié en local | Saisir une remarque de l’enseignant et la transformer en point précis à corriger. Marquer l’action terminée et retrouver son état. |
| AST-0344 | Vérifié en local | Ouvrir les Fiches méthode et consulter les étapes d’un calcul et d’un commentaire. |
| AST-0345 | Vérifié en local | Filtrer les devoirs rendus après rechargement. Rouvrir l’énoncé, le corrigé de référence et les difficultés notées pendant la préparation. |
| AST-0351, AST-0352, AST-0354 | Vérifié en local | Créer des questions-réponses et des cartes à trous. Saisir une réponse, révéler la référence et comparer. |
| AST-0356, AST-0357, AST-0358 | Vérifié en local | Sélectionner un chapitre, inverser les questions-réponses et afficher un indice à la fois. |
| AST-0360 | Vérifié en local | Importer un fichier CSV, TSV ou TXT en UTF-8, ou coller un tableau. Les colonnes contiennent la question, la réponse, puis éventuellement le chapitre et les indices. Les doublons conservent leur échéance. |
| AST-0361, AST-0365, AST-0372 | Vérifié en local | Configurer les intervalles, choisir une évaluation, vérifier le prochain rappel et tester l’alternance des chapitres et le mélange des cartes. |
| AST-0391, AST-0393 | Vérifié en local | Saisir sa confiance avant la révélation et retrouver, dans le bilan, l’évaluation et le temps écoulé jusqu’à la réponse. |
| AST-0396, AST-0398 | Vérifié en local | Exporter le bilan Markdown et recommencer uniquement les cartes à revoir dans un entraînement libre. |
| AST-0461 | Vérifié en local | Ouvrir un projet Business puis Tester mon idée. Créer deux hypothèses, noter ce qui manque pour les vérifier, changer leur état et les retrouver après rechargement. |
| AST-0463 | Vérifié en local | Distinguer une déclaration, un essai observé et un engagement pour une même hypothèse. Vérifier la date, la source et le contenu de chaque élément. |
| AST-0466, AST-0491 | Vérifié en local | Fixer les seuils avant l’essai. Enregistrer des mesures à date égale et vérifier les signaux Arrêter, Ajuster et Poursuivre, ainsi que l’historique et le verrouillage des seuils. Tester également une mesure qui s’améliore lorsqu’elle baisse. |
| AST-0470 | Vérifié en local | Noter un changement d’offre, le relier à l’hypothèse concernée et retrouver sa raison et la prochaine action. |
| AST-0494 | Vérifié en local | Exporter un bilan Markdown comprenant les hypothèses, résultats, sources, décisions, limites et questions à approfondir. |
| AST-0499 | En cours | Lier un élément observé à une note du projet et ouvrir cette note depuis le cahier. L’association de pièces jointes et de données à une mesure précise reste à intégrer. |
| AST-0551, AST-0552 | Vérifié en local | Ouvrir le budget d’un projet, fixer deux enveloppes mensuelles, ajouter une dépense réglée et une dépense prévue. Vérifier les écarts par catégorie et l’isolation du budget d’un second projet. |
| AST-0553, AST-0554 | Vérifié en local | Fixer un solde de départ et une réserve. Vérifier le solde de fin de mois et l’alerte sur le point bas en ajoutant des entrées et sorties datées. Comparer les résultats sur plusieurs mois. |
| AST-0555 | Vérifié en local | Préparer une dépense mensuelle au 31. Vérifier l’échéance du 28 en février, puis enregistrer un paiement en mars et vérifier que cette échéance n’est comptée qu’une fois. |
| AST-0556 | Vérifié en local | Répartir un achat simulé entre deux enveloppes et vérifier l’effet sur le solde et le montant restant de chacune. Effacer la simulation et retrouver les montants enregistrés. |
| AST-0557 | Vérifié en local | Réviser un montant et saisir une raison. Comparer le montant initial et le montant révisé, puis retrouver la raison datée dans l’historique. |
| AST-0560 | Vérifié en local | Saisir des dépenses dans plusieurs semaines. Vérifier la répartition des paiements prévus et confirmés dans Sorties par semaine. |
| AST-0602 | Vérifié en local | Capturer une idée, ouvrir la note depuis la boîte de réception puis choisir Transformer en action. Saisir une prochaine action et retrouver le texte initial avec la nouvelle tâche. |
| AST-0603 | Vérifié en local | Ouvrir un projet depuis l’atelier, consulter ses tâches et échéances, cocher une tâche et retrouver l’état après rechargement. |
| AST-0604 | Vérifié en local | Créer une tâche intitulée « À voir » avec des actions plus précises, puis retrouver la tâche vague dans À clarifier. |
| AST-0605 | Vérifié en local | Regrouper les tâches de 12, 25 et 45 minutes par durée, puis vérifier leur répartition et le groupe des tâches sans estimation. |
| AST-0606 | Vérifié en local | Regrouper les tâches par énergie. Vérifier l’ordre des trois niveaux puis filtrer les tâches qui demandent une énergie soutenue. |
| AST-0607 | Vérifié en local | Mémoriser le dossier, la durée maximale et le niveau d’énergie. Recharger l’application, reprendre les filtres et retrouver la même liste. |
| AST-0608 | Vérifié en local | Sélectionner un paragraphe dans une note, créer une tâche et rouvrir le passage d’origine depuis sa ligne dans l’agenda. |
| AST-0609 | Vérifié en local | Repérer « demain » dans une tâche dépourvue de date précise. Saisir une date et vérifier que le signal disparaît. |
| AST-0610 | Vérifié en local | Rédiger deux tâches proches dans des notes différentes. Ouvrir la comparaison et vérifier que les deux intitulés et leurs fichiers sont accessibles. |
| AST-0611 | Vérifié en local | Réserver vingt minutes depuis une tâche et vérifier que le créneau apparaît dans l’agenda. Suivre le lien vers la note Markdown de la tâche. |
| AST-0614 | Vérifié en local | Créer un rendez-vous dans l’agenda, l’exporter en ICS et vérifier les dates, les heures locales et les textes accentués. |
| AST-0616 | Vérifié en local | Ajouter dix minutes avant un créneau et cinq minutes après. Vérifier les marges dans l’agenda et leur prise en compte dans le contrôle de chevauchement. |
| AST-0617 | Vérifié en local | Rechercher un créneau de vingt minutes dans une plage qui contient un rendez-vous. Vérifier les propositions disponibles et l’exclusion d’un horaire dont la marge chevauche le rendez-vous. |
| AST-0629 | Vérifié en local | Choisir Tâches rapides et vérifier que seules les tâches ouvertes estimées à quinze minutes ou moins apparaissent. |
| AST-0741 | Vérifié en local | Filtrer les notes par dossier et dates de modification. Vérifier qu’un sous-dossier est inclus, qu’un dossier voisin reste exclu et que les deux dates sont inclusives. |
| AST-0742 | Vérifié en local | Chercher « faisceau bleu » en expression exacte. Vérifier l’inclusion de la phrase contiguë et l’exclusion de « faisceau de lumière bleuâtre ». |
| AST-0744 | Vérifié en local | Enregistrer une recherche avec ses filtres, ajouter une note au coffre et rejouer la recherche après redémarrage de l’interface. Vérifier que la nouvelle note correspondante apparaît. |
| AST-0745 | Vérifié en local | Ouvrir Vérifier les liens. Retrouver la note qui pointe vers une cible absente ou déplacée. Vérifier que la liste distingue les liens de notes des liens web et des images. |
| AST-0747 | Vérifié en local | Combiner deux tags et vérifier que chaque résultat contient les deux. Couvrir les tags du texte et du frontmatter Markdown, les tags imbriqués et les tags accentués. |
| AST-0748 | Vérifié en local | Ouvrir une note plus ancienne, chercher une expression commune à plusieurs notes et trier par dernière lecture. Vérifier que la note ouverte passe en tête. |
| AST-0749 | Vérifié en local | Ouvrir deux résultats et rouvrir le premier depuis Derniers résultats ouverts. Vérifier leur ordre après rechargement. |
| AST-0750 | Vérifié en local | Ouvrir Notes sur le même sujet depuis une note du coffre. Vérifier la présence d’une note partageant des tags ou des termes et l’absence d’une note sans rapport. |
| AST-0811 | Vérifié en local | Comparer les sessions de deux projets et retrouver leurs agents, les lectures et écritures de l’un et l’activité web de l’autre. Sélectionner une troisième session et retrouver sa propre équipe. |
| AST-0812 | Vérifié en local | Sélectionner un agent et ouvrir États et durées de l’agent. Vérifier la présence et l’ordre des états de travail, d’attente d’autorisation et de fin, avec leurs heures. |
| AST-0813 | Vérifié en local | Faire arriver treize agents, dont l’agent principal. Vérifier l’occupation des deux salles sur le mini-plan puis ouvrir la deuxième et retrouver son personnage. |
| AST-0814 | Vérifié en local | Nommer une salle « Coin dessin ». Ouvrir un autre projet qui porte le même nom et vérifier que sa salle garde son propre nom. Recharger Asterelle, retrouver « Coin dessin » et ses agents dans le premier projet. |
| AST-0815 | Vérifié en local | Recevoir une lecture et une écriture dans le coworking. Filtrer par modifications puis par lectures et vérifier que chaque choix affiche ses propres événements. |
| AST-0816 | Vérifié en local | Recevoir une écriture suivie de 112 lectures identiques. Vérifier que les lectures sont regroupées et que l’écriture reste visible. Désactiver le regroupement pour examiner les événements individuels récents. |
| AST-0817 | Vérifié en local | Recevoir une demande d’autorisation de test via la liaison locale et retrouver l’événement avec le filtre du coworking. |
| AST-0819 | Vérifié en local | Ouvrir le bilan d’un agent et retrouver les durées en activité, en attente et à l’état terminé. Vérifier le calcul avec des heures déterminées et la clôture du compteur à la fermeture de la session. |
| AST-0820 | Vérifié en local | Réduire la largeur de la fenêtre Electron à 800 pixels et replier le plan. Retrouver l’équipe, ses états et le fil dans la vue, sans défilement horizontal ni chevauchement de la navigation. Rouvrir le plan. |
| AST-0821 | Vérifié en local | Enregistrer un modèle de mission avec deux consignes, relancer l’interface et copier le modèle depuis un projet. Retrouver les consignes, l’objectif et le projet dans le texte copié. |
| VS-04 | En cours | Enregistrer des rôles et un objectif réutilisables, puis recopier la mission. La composition des outils et le lancement d’équipe restent à intégrer. |
| VS-21 | En cours | La carte relie les niveaux et ouvre la sortie choisie dans l’éditeur. Les mécaniques, les écrans et les autres fichiers restent à intégrer. |

Les autres idées du catalogue restent à traiter ou à rapprocher des fonctions existantes. Une idée passe à l’état vérifié quand le parcours couvre le résultat attendu avec des données de test adaptées.

Les contrôles du studio de jeu se trouvent dans [les tests du modèle de niveau](../test/levels.test.mjs) et [les essais Chromium et Electron](../scripts/ui-test.mjs). Les niveaux sont des fichiers du dossier `Niveaux` de leur projet. Le format versionné permet de relire la carte et de préserver les notes ajoutées avant ou après le bloc Asterelle. Les liaisons utilisent l’identifiant du niveau et la case du départ. Les parties au repère sont enregistrées localement dans le profil qui joue.

Les contrôles des révisions se trouvent dans [les tests du modèle de cartes](../test/study.test.mjs) et les essais Chromium et Electron. Chaque projet Révisions enregistre ses cartes et échéances dans `Révisions/Cartes de révision.md`. Les notes ajoutées avant ou après le bloc Asterelle sont préservées. Une séance libre conserve les dates du rappel planifié.

Les contrôles de dessin se trouvent dans [les tests du modèle de toile](../test/drawing.test.mjs) et les essais Chromium et Electron. Chaque toile est un fichier Markdown du dossier `Toiles` de son projet, avec un bloc Asterelle qui contient les réglages, les gestes et l’état de l’historique. Le texte autour du bloc est préservé. Les toiles acceptent des dimensions de 16 à 2 048 pixels par côté dans la limite de taille d’une note du coffre.

Le cahier des devoirs est enregistré dans `Devoirs.md` à la racine d’un projet Révisions. Les [tests du cahier](../test/homework.test.mjs) couvrent les modèles, les dates proposées, la grille d’évaluation, le corrigé et la charge hebdomadaire. Le parcours Electron part d’un cahier existant et vérifie que le texte libre reste présent. Les consignes repérées sont soumises à validation dans l’interface et la grille s’importe depuis un texte ou un TSV en UTF-8.

Le cahier Business est enregistré dans `Cahier de tests.md` à la racine du projet. Les [tests du cahier](../test/business.test.mjs) couvrent le calcul du signal, les dates, les liens et la conservation du texte libre autour du bloc Asterelle. Le parcours Chromium couvre la saisie et le bilan exporté. Le parcours Electron part d’un cahier Markdown déjà présent dans le coffre de démonstration et vérifie le contenu sauvegardé sur disque.

Le budget est enregistré dans `Budget.md` à la racine du projet. Les [tests de budget](../test/budget.test.mjs) couvrent la précision au centime, les révisions, les mois courts, le rapprochement des échéances et la prévision. Le parcours Electron vérifie l’écriture dans une note Markdown existante. Le solde saisi correspond au début de la date de départ et les mouvements de cette date entrent dans la prévision.

Les [tests de recherche](../test/search.test.mjs) couvrent les critères combinés, les jours inclusifs, l’expression exacte, les liens locaux et les suggestions. Les recherches enregistrées et les historiques sont conservés dans le profil, par coffre. Le parcours Electron ajoute un fichier Markdown pendant qu’une recherche est ouverte, puis vérifie la mise à jour des résultats et l’intégrité du fichier.

Les [tests de l’agenda et des tâches](../test/planner.test.mjs) couvrent la lecture des anciennes cases Markdown, la conservation de la source, les filtres combinés et les créneaux. La durée estimée et le niveau d’énergie sont stockés avec la tâche Markdown. Les filtres mémorisés restent propres au coffre. Pour la recherche de créneaux, un ancien rendez-vous horaire sans durée bloque trente minutes et un rendez-vous sans heure occupe la journée.

Le parcours Electron du coworking injecte des événements de test sur la liaison locale. La frise suit les changements d’état reçus. Les durées s’arrêtent au dernier événement de la session ou à sa fermeture. Les noms des bureaux sont enregistrés dans le profil, par salle et par empreinte du dossier de projet. Le chemin complet est écarté à la réception. Le fil conserve un historique des répétitions regroupées pour garder les événements distincts visibles. [Parcours Electron](../scripts/coworking-ui.mjs) · [Tests de la frise et du regroupement](../test/coworking.test.mjs)

## Vérifications du cap de 100

- `npm test` a exécuté 69 tests avec succès. Les essais du coffre couvrent notamment les fins de ligne CRLF, le BOM, les modifications externes concurrentes et les liens symboliques. [Tests du coffre](../test/vault.test.mjs)
- `npm run test:ui` a validé les parcours Chromium, dont les notes, la recherche, l’agenda, les jeux, les révisions, le dessin, le cahier Business et le budget. La vérification finale de la navigation a couvert les largeurs de 375 à 1 440 pixels. [Parcours Chromium](../scripts/ui-test.mjs)
- `npm run test:ui -- --native-only` a ouvert et relancé Electron sous Linux. Il a vérifié la relecture des modifications externes et la préservation du texte libre dans les fichiers Markdown existants après des écritures depuis l’application. [Parcours Electron](../scripts/ui-test.mjs)
- Le parcours Electron du coworking a vérifié la liaison, les salles, la persistance des noms de bureaux, la comparaison, les rafales d’événements et la disposition en fenêtre étroite. [Parcours coworking](../scripts/coworking-ui.mjs)
- Le client officiel Claude Code a exécuté deux sous-agents dans un projet de test. Chaque sous-agent a lu un fichier et signalé ses changements d’état jusqu’à sa fin. Les réponses du modèle ont été servies par une API locale de test. [Scénario Claude Code](../scripts/claude-coworking-check.mjs)
- Les sommes SHA-256 du programme d’installation et des deux ZIP Windows x64 de la version 0.3.0 ont été vérifiées. Les routes de téléchargement des deux ZIP ont répondu HTTP 200.

## Retour de test

Dans **Réglages → Préparer un retour de test**, décrire ce qui s’est produit et ce qui était attendu, puis exporter le Markdown. Le fichier contient le texte saisi et les informations de version. Le testeur choisit à qui il le transmet.
