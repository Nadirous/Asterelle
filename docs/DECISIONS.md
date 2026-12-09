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
