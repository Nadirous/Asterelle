# Asterelle — consignes pour Claude Code

Ce dépôt est le **site de distribution** d’Asterelle (GitHub Pages) et un **harnais** qui corrige et teste le code natif livré. Le code source de l’application n’est pas ici.

- Mission et exigences : `docs/specs/` (lire seulement le chapitre du lot en cours).
- État : `PROGRESS.md` (reprise, commandes, commits), `docs/MATRICE.md` (ID → état → preuve), `docs/DECISIONS.md`.
- Code natif : `npm run natif:prepare` puis travailler dans `natif/.work/app` (jamais dans `app-0.7.2`, copie de référence). Nouveau correctif principal : `node natif/scripts/make-patch.mjs <nom>.patch <fichiers…>` ; rendu minifié : JSON `{file, find, replace}` dans `natif/renderer-patches`.
- Toujours prouver : test sur la référence qui montre le défaut, test sur la version corrigée, puis `npm test` et `xvfb-run -a npm run natif:smoke`.
- Electron : `ASTERELLE_ELECTRON` ; retirer `NODE_OPTIONS` de l’environnement d’Electron.
- Ne jamais publier de release, de tag ni modifier les liens de téléchargement sans accord explicite. Ne pas supprimer les anciens bundles de `apercu/assets` (pages en cache).
- Textes destinés aux utilisateurs : en français.
- Ne versionner ni `natif/.work`, ni secrets, ni transcripts.
