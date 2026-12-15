# Asterelle OS · journal de réalisation

## Point de départ

- Base Git `6ca9c19049fefe5b205609e0a60b8988a31f2c41`, commune à `main` et à la branche de Claude au début du travail. La release 0.8.3 conserve la chaîne de correctifs de Claude sur l'archive vérifiée 0.8.2, dont la projection Réseau et les protections du coffre. La démo publique 0.8.2 est distincte.
- Travail isolé dans `codex/asterelle-os`. Aucun changement du canal de mise à jour, des liens du launcher ou des données des utilisateurs.
- Référence de Melvyn (@melvynx.dev, vidéo 7719113065647688982). La description accessible présente une mémoire texte partagée par Claude Code et Codex et une carte personnalisable. Lecture des images indisponible.
- Environnement de développement indisponible au démarrage (HTTP 429). Vérifications prévues sur un profil jetable du dépôt. Les captures n'utilisent que les exemples fournis par l'application.

## Parcours à conserver

Navigation et historique, recherche, capture, réglages et thèmes, notes et journal, projets et éditeurs, agenda, liens et quatre projections de l’Atlas, coworking, missions, permissions et plafonds, musique, sauvegarde et corbeille. Les intégrations externes doivent rester volontaires. Les contenus du coffre restent locaux par défaut.

## Mesure initiale

- [Exécution 49434001549](https://github.com/Nadirous/Asterelle/actions/runs/49434001549) réussie. Quatorze captures avant modification sur la chaîne préparée par Claude. Deux formats, 1440 × 900 et 1024 × 700, sept vues. La projection Réseau est présente, le numéro du rendu avant empaquetage reste 0.8.2.
- Décision pour le bureau : partir directement du ZIP portable 0.8.3 contrôlé par son empreinte publiée. Le raccourci `npm run os:prepare` reste distinct de la publication réelle pour éviter d'expédier la préversion par erreur.

- [Exécution 49435835277](https://github.com/Nadirous/Asterelle/actions/runs/49435835277) réussie sur la version **0.8.3** extraite directement. SHA-256 du ZIP `f47feec252a9bc137078307b8fa2f5d5b4fa3a39480a081b112b23926bffd943`. Quatre projections et 14 captures du vrai rendu, compte de démonstration, Chromium sous Linux.
- Première brique du bureau : requêtes françaises, chemin le plus court entre notes, sélection explicite d’extraits et contrôle des révisions. Aucune sauvegarde de consigne, de réponse ou de texte de note dans les préférences.

## Bureau et consultations

- [Exécution 49436840906](https://github.com/Nadirous/Asterelle/actions/runs/49436840906) · 16 tests, dont agents simulés, contrôles du dossier et graphe à 10 000 notes. Aucune requête envoyée à un service payant.
- [Exécution 49438765934](https://github.com/Nadirous/Asterelle/actions/runs/49438765934) · nouveau bureau sur l’application 0.8.3, 18/18 contrôles de lancement et 14 captures. Détection visuelle de libellés de dock trop proches et de tâches homonymes dans le coffre de démonstration. Ajustement des règles du dock et regroupement des tâches, sans réduire la liste du jour.
- Le décor en cours de test est dessiné dans Canvas en local, sans transfert d’un fichier d’image. L’illustration générée séparément n’est pas intégrée. Les agents lancés par le bureau ont un dossier temporaire, une confirmation explicite, un arrêt et un délai de trois minutes. Contrôles de compte à vérifier sur un poste équipé.


## Parcours complet et préparation Windows

- [Exécution 49440487525](https://github.com/Nadirous/Asterelle/actions/runs/49440487525) · 16 tests, 18 contrôles de lancement, sept étapes du parcours interactif. Passage Bureau/Atelier, personnalisation persistante, recherche et sélection de deux sources, dossier du Duo sans envoi web, création et ouverture Markdown, index de travail et navigation arrière. L’ambiguïté du sélecteur Accueil du test a été corrigée en ciblant le dock.
- Les commandes du bureau sont ajoutées à Ctrl K. Les sources sont accessibles depuis les notes et les aperçus de l’Atlas. Le Coworking et l’Assistant proposent les connexions et le Duo.
- Préparation d’un premier test du ZIP et de l’installateur 0.9.0-rc.1. Raccourcis, profil et dossier distincts de la version stable. Les livrables de test restent dans les artefacts du contrôle GitHub. Aucun déploiement.

## Essai 0.9.0-rc.1

- [Exécution 49441429656](https://github.com/Nadirous/Asterelle/actions/runs/49441429656) · tests du bureau et du coffre, sept boutons de la mini-semaine corrigés dans la démo, tests du site réussis. Les groupes de sources et le calcul local des correspondances sont utilisables. Aucun transfert automatique vers GitHub.
- Le ZIP source de Claude est déjà durci. La comparaison entre les deux exécutables Windows ne suffisait donc plus à configurer le témoin Linux nu. Le vérificateur doit calculer la différence à partir de ce témoin, puis relire et comparer la totalité des protections avant de valider l’archive.
