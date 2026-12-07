# Vérifications d’Asterelle 0.1.0

## Résultats

- **Compilation** du client de production avec Vite terminée. Les scripts Electron utilisent Node.js et les API Electron. Aucun module natif tiers n’est nécessaire au processus principal. Une installation propre depuis le lockfile a reproduit la compilation et les 21 tests sous Linux. [Reconstruction](reconstruction.log)
- **21 tests Node passés** sur Linux. Ils couvrent les révisions, la manipulation des notes, l’écriture des conflits, le journal, les chemins Obsidian, les flux IA simulés, les connecteurs simulés, l’annulation du réseau et l’encodage WAV. [Journal détaillé](essais-unitaires.log)
- **Deux parcours Electron passés** sous Linux headless. Une note a été créée et enregistrée par IPC, modifiée depuis le disque, puis retrouvée après redémarrage. Un lancement natif a également enregistré une capture. [Journal détaillé](essais-electron.log)
- **Tests d’interface** sous Chromium Linux avec ANGLE SwiftShader. Les parcours couvrent la navigation 3D, la recherche, la création, la capture, la persistance, le journal, l’agenda, les thèmes, les faits et la vue étroite. Aucune erreur JavaScript ou console de niveau error n’est apparue après correction de l’inclusion des polices. [Interface](essais-interface.log) · [Vidéo](essais-video.log)
- **Packaging Windows** réalisé par compilation croisée depuis Linux. L’installateur NSIS et le ZIP portable ont été contrôlés par lecture d’archive. Le binaire extrait est bien PE x86-64, et le conteneur ASAR est identique dans les deux distributions. Le matériel Windows du brief n’était pas accessible. L’installation, le raccourci système, le coffre DPAPI et la voix sont à vérifier sous Windows 11. [Package](packaging-windows.log) · [Installateur](essais-installateur.log) · [Intégrité NSIS](essais-integrite-nsis.log)

## Matrice d’acceptation

**Validé** désigne un parcours ou un test exécuté dans le périmètre précisé. **Partiel** désigne un sous-cas vérifié ou un écart de périmètre. **Non testé** concerne une fonction présente dont le test pertinent demande un autre environnement.

| ID | État | Critère testé et limites |
|---|---|---|
| A01 · Coffre local | Validé | Ouverture vide et réouverture des fichiers dans le test Node. Démonstration chargée dans Chromium et Electron. |
| A02 · Gestion des notes | Validé | Parcours création, saisie, sauvegarde automatique et redémarrage. Déplacement exclusif et copie locale testés. Mise à la corbeille testée via un adaptateur local simulé. La corbeille Windows reste à vérifier. |
| A03 · Éditeur Markdown | Validé | Liens wiki et Markdown, alias, texte source et conservation des retours CRLF et du BOM vérifiés. L’aperçu prend en charge les constructions Markdown usuelles. |
| A04 · Liens entrants | Validé | Résolution des backlinks et ouverture de l’origine depuis la liste. Les liens ambigus ne produisent pas de backlink arbitraire. |
| A05 · Mentions | Validé | Conversion déclenchée dans le panneau. Le test vérifie l’exclusion du code et des liens déjà écrits. |
| A06 · Recherche et commandes | Validé | Ctrl+K, frappe de requêtes, résultats par extrait et ouverture clavier. |
| A07 · Capture | Partiel | Capture et persistance vérifiées depuis l’application. Enregistrement global Electron implémenté et configurable. Activation depuis un autre logiciel Windows à vérifier. |
| A08 · Univers | Validé | Cinq constellations et 48 étoiles dans la démo, liens réels, rotation, zoom, recentrage et filtre. Panoramique avec Maj ou le bouton droit. |
| A09 · Cerveau | Validé | Projection et sélection d’une étoile dans le parcours graphique. Espace ne déclenche pas la projection pendant la saisie dans l’éditeur. |
| A10 · Thèmes | Validé | Les palettes et les variables visuelles changent dans l’application. Les cinq thèmes sont proposés dans Réglages. |
| A11 · Redécouverte | Validé | Ouverture d’une autre note ancienne depuis le panneau. Le tri privilégie les plus anciennes modifications. |
| A12 · Journal | Validé | Réponses matin et soir, écriture de la note du jour et conservation du texte avant et après le bloc journal. |
| A13 · Humeur et assiduité | Validé | Saisie puis enregistrement d’une humeur, série d’un jour et affichage de 30 jours dans l’interface. Les calculs de jour couvrent l’année bissextile. |
| A14 · Chronologie | Partiel | Lancement avec G vérifié. Date de naissance du fichier, repli sur la modification, dates fixes pour la démonstration. La copie de fichiers peut réinitialiser leurs dates de création. |
| A15 · Vidéo | Validé | Trois exports de la démo via l’interface et décodage FFmpeg complet. Les fichiers de 1280 × 720, 720 × 720 et 720 × 1280 contiennent chacun 180 images VP8 à 60 i/s. Scènes Univers, Cerveau et Chronologie vérifiées. |
| A16 · Obsidian | Partiel | Lecture de `daily-notes.json` sans l’altérer. Arborescences, liens ambigus et chemins relatifs testés. Sous-ensemble de motifs Moment et absence d’exécution des extensions et modèles Obsidian. |
| A17 · Synchronisation de dossier | Validé | Relève une modification externe en Electron. Tests directs des révisions dépassées, collisions de création et suppression externe. Le contrôle final n’est pas un verrou distribué entre Asterelle et un logiciel tiers. |
| A18 · Confidentialité | Validé | Les parcours coffre et journal s’exécutent localement. Les liens symboliques sont ignorés et refusés en écriture. Configuration et déclenchement utilisateur sont nécessaires aux appels IA distants et aux lectures de connecteurs. |
| A19 · Performance | Partiel | Le compteur a affiché de 2 à 7 i/s dans Chromium headless avec rendu logiciel, à 1440 × 940. Le moteur cible 30 i/s au repos, 12 i/s en retrait sans focus et 0 quand la vue est cachée. Le mode économie réduit la cadence. Aucune mesure sur GPU Windows et aucune mesure native d’occultation par une autre fenêtre. |
| A20 · Bureau | Partiel | Fenêtre Electron vérifiée sous Linux, mise en page testée en large et en étroit. Plein écran F11 implémenté. La vue étroite masque le panneau d’informations. Le multi-écran, le DPI Windows et le plein écran natif Windows restent à tester. |

## Extensions

- **IA**. Le flux de quatre fournisseurs, le code HTTP 429, les erreurs, l’annulation et les formats d’événement ont été vérifiés avec des réponses artificielles. Les identifiants de modèles réels et leur facturation varient selon le fournisseur. Les conversations, faits et choix de contexte sont locaux. Les pièces jointes sont limitées au texte. Les interfaces live et les clés réelles restent à tester.
- **Voix**. WAV mono 16 bits testé. Sous Windows, la transcription utilise la reconnaissance vocale française de System.Speech après relâchement du micro. Les voix de lecture doivent être locales. Le microphone et la reconnaissance d’une voix réelle sous Windows restent à tester.
- **Connecteurs**. Tests de lecture simulés Gmail, Google Calendar, Drive et Notion. Authentification par saisie manuelle de jetons, sans parcours d’autorisation ou de renouvellement automatique. Les connexions réelles restent à tester.
- **Productivité**. Agenda et tâches Markdown par dossier, notes et documents texte locaux. Les types binaires ne sont pas indexés. Pas de synchronisation des écritures vers les services externes.

## Captures

| Écran | Fichier |
|---|---|
| Univers | [01-atlas.png](captures/01-atlas.png) |
| Cerveau | [02-cerveau.png](captures/02-cerveau.png) |
| Recherche | [03-recherche.png](captures/03-recherche.png) |
| Note et connexions | [04-note.png](captures/04-note.png) |
| Journal | [05-journal.png](captures/05-journal.png) |
| Agenda | [06-agenda.png](captures/06-agenda.png) |
| Assistant | [07-assistant.png](captures/07-assistant.png) |
| Vue étroite | [08-atlas-etroit.png](captures/08-atlas-etroit.png) |
| Export | [09-export.png](captures/09-export.png) |
| Fenêtre Electron Linux | [vue-native.png](vue-native.png) |

## Vidéos de démonstration

- [Univers, 16:9](captures/demo-16x9.webm)
- [Cerveau, 1:1](captures/demo-1x1.webm)
- [Chronologie, 9:16](captures/demo-9x16.webm)
