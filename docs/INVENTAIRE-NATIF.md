# Inventaire des actions de l’application native

Généré par `natif/scripts/inventaire.mjs` sur la 0.7.2 corrigée (Electron 45.7.0, Linux x64, Xvfb, profil jetable), le 2026-12-09. Chaque bouton d’action visible de chaque vue est cliqué ; « ok » signifie un effet observable (DOM, fenêtre, état) sans erreur console.

Résultat : 114 actions, 0 erreur. Les 3 « aucun effet » sont expliqués : `team-join` ouvre un sélecteur de fichier natif (neutralisé par le robot, annulé) ; `zoom-in`/`zoom-out` ne modifient que le canvas de l’Atlas — vérifié séparément par comparaison de pixels et déplacement des étiquettes.

| Vue | Action | Libellé | Résultat |
|---|---|---|---|
| home | `new-project` | Nouveau projet | ok → « Nouveau projet » |
| home | `new` | Nouvelle note | ok → « Nouvelle note » |
| home | `new-project` | Créer un jeu | ok → « Nouveau projet » |
| home | `new-project` | Commencer un dessin | ok → « Nouveau projet » |
| home | `new-project` | Tester une idée | ok → « Nouveau projet » |
| home | `capture` | Noter une idée | ok → « Capture rapide » |
| home | `new-project` | Réviser un cours | ok → « Nouveau projet » |
| home | `team-join` | Ouvrir une invitation | AUCUN EFFET |
| home | `personal-life` | Vie quotidienne | ok → « Vie quotidienne » |
| home | `personal-progress` | Mon suivi | ok → « Mon suivi » |
| home | `today-agenda` | Voir mon agenda | ok |
| home | `note-index` | Ouvrir les notes | ok |
| notes | `reference-capture` | Garder un article | ok → « Garder un article » |
| notes | `reference-library` | Documents de référence | ok → « Documents de référence » |
| notes | `notes-organizer-global` | Outils des notes | ok → « Outils des notes » |
| notes | `vault-tables` | Tables de données | ok → « Tables de données » |
| notes | `new` | Nouvelle note | ok → « Nouvelle note » |
| atlas | `galaxy` | Galaxie | ok |
| atlas | `space` | Univers | ok |
| atlas | `brain` | Cerveau | ok |
| atlas | `atlas-cinema` | Mode cinéma | ok |
| atlas | `atlas-find` | Trouver une note dans l’Atlas | ok → « Trouver une étoile » |
| atlas | `replay` | Rejouer la croissance | ok |
| atlas | `atlas-titles` | Masquer les titres T | ok |
| atlas | `search` | Commandes Ctrl K | ok → « Rechercher » |
| atlas | `map-detail` | Loupe de l’atlas | ok → « Loupe de l’atlas » |
| atlas | `zoom-out` | Dézoomer | AUCUN EFFET |
| atlas | `zoom-in` | Zoomer | AUCUN EFFET |
| atlas | `reset` | Recentrer | ok |
| atlas | `replay` | Rejouer la croissance G | ok |
| atlas | `notes-organizer-global` | Cartes filtrées et outils des notes | ok → « Outils des notes » |
| atlas | `filter` | Études10 | ok |
| atlas | `filter` | Alternance9 | ok |
| atlas | `filter` | Création11 | ok |
| atlas | `filter` | Montage9 | ok |
| atlas | `filter` | Journal9 | ok |
| atlas | `surprise` | Une autre note | ok |
| agenda | `event-advanced` | Rendez-vous détaillé | ok → « Rendez-vous détaillé » |
| agenda | `agenda-week` | Emploi du temps | ok → « Emploi du temps » |
| agenda | `calendar-import` | Importer un agenda | ok → « Importer un agenda ICS » |
| agenda | `calendar-link` | Relier Google Agenda | ok → « Relier Google Agenda » |
| agenda | `month-shift` | Mois précédent | ok |
| agenda | `month-shift` | Mois suivant | ok |
| agenda | `agenda-date` | mardi 1 décembre | ok |
| agenda | `agenda-date` | mercredi 2 décembre | ok |
| agenda | `agenda-date` | jeudi 3 décembre | ok |
| agenda | `agenda-date` | vendredi 4 décembre | ok |
| agenda | `agenda-date` | samedi 5 décembre | ok |
| agenda | `agenda-date` | dimanche 6 décembre | ok |
| agenda | `agenda-date` | lundi 7 décembre | ok |
| agenda | `agenda-date` | mardi 8 décembre | ok |
| agenda | `agenda-date` | mercredi 9 décembre | ok |
| agenda | `agenda-date` | jeudi 10 décembre | ok |
| agenda | `agenda-date` | vendredi 11 décembre | ok |
| agenda | `agenda-date` | samedi 12 décembre | ok |
| agenda | `agenda-date` | dimanche 13 décembre | ok |
| agenda | `agenda-date` | lundi 14 décembre | ok |
| agenda | `agenda-date` | mardi 15 décembre | ok |
| agenda | `agenda-date` | mercredi 16 décembre | ok |
| agenda | `agenda-date` | jeudi 17 décembre | ok |
| agenda | `agenda-date` | vendredi 18 décembre | ok |
| agenda | `agenda-date` | samedi 19 décembre | ok |
| agenda | `agenda-date` | dimanche 20 décembre | ok |
| agenda | `agenda-date` | lundi 21 décembre | ok |
| agenda | `agenda-date` | mardi 22 décembre | ok |
| agenda | `agenda-date` | mercredi 23 décembre | ok |
| agenda | `agenda-date` | jeudi 24 décembre | ok |
| agenda | `agenda-date` | vendredi 25 décembre | ok |
| agenda | `agenda-date` | samedi 26 décembre | ok |
| agenda | `agenda-date` | dimanche 27 décembre | ok |
| agenda | `agenda-date` | lundi 28 décembre | ok |
| agenda | `agenda-date` | mardi 29 décembre | ok |
| agenda | `agenda-date` | mercredi 30 décembre | ok |
| agenda | `agenda-date` | jeudi 31 décembre | ok |
| journal | `journal-shift` | Jour précédent | ok |
| journal | `journal-shift` | Jour suivant | ok |
| journal | `journal-phase` | Matin | ok |
| journal | `journal-phase` | Soir | ok |
| journal | `mood` | Difficile | ok |
| journal | `mood` | Basse | ok |
| journal | `mood` | Stable | ok |
| journal | `mood` | Bonne | ok |
| journal | `mood` | Excellente | ok |
| journal | `journal-date` | mardi 10 novembre | ok |
| journal | `journal-date` | mercredi 11 novembre | ok |
| journal | `journal-date` | jeudi 12 novembre | ok |
| journal | `journal-date` | vendredi 13 novembre | ok |
| journal | `journal-date` | samedi 14 novembre | ok |
| journal | `journal-date` | dimanche 15 novembre | ok |
| journal | `journal-date` | lundi 16 novembre | ok |
| journal | `journal-date` | mardi 17 novembre | ok |
| journal | `journal-date` | mercredi 18 novembre | ok |
| journal | `journal-date` | jeudi 19 novembre | ok |
| journal | `journal-date` | vendredi 20 novembre | ok |
| journal | `journal-date` | samedi 21 novembre | ok |
| journal | `journal-date` | dimanche 22 novembre | ok |
| journal | `journal-date` | lundi 23 novembre | ok |
| journal | `journal-date` | mardi 24 novembre | ok |
| journal | `journal-date` | mercredi 25 novembre | ok |
| journal | `journal-date` | jeudi 26 novembre | ok |
| journal | `journal-date` | vendredi 27 novembre | ok |
| journal | `journal-date` | samedi 28 novembre | ok |
| journal | `journal-date` | dimanche 29 novembre | ok |
| journal | `journal-date` | lundi 30 novembre | ok |
| journal | `journal-date` | mardi 1 décembre | ok |
| journal | `journal-date` | mercredi 2 décembre | ok |
| journal | `journal-date` | jeudi 3 décembre | ok |
| journal | `journal-date` | vendredi 4 décembre | ok |
| journal | `journal-date` | samedi 5 décembre | ok |
| journal | `journal-date` | dimanche 6 décembre | ok |
| journal | `journal-date` | lundi 7 décembre | ok |
| journal | `journal-date` | mardi 8 décembre | ok |
| journal | `journal-date` | mercredi 9 décembre | ok |
| assistant | `claude-mission` | Préparer une mission | ok |
