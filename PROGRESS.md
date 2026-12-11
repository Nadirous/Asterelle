# Avancement

Branche `claude/festive-lamport-efrluc`. Mission : `docs/specs/MISSION.md`. Matrice : `docs/MATRICE.md`. Plan : `docs/ASTERELLE_PLAN.md`.

## Reprendre

```
npm ci
npm run natif:prepare                      # télécharge et vérifie la 0.7.2, applique les correctifs
npm test                                   # contrôles statiques + tests natifs + tests navigateur
export ASTERELLE_ELECTRON=/chemin/vers/electron   # Electron 45 (npm i --no-save electron@45)
xvfb-run -a npm run natif:smoke            # app Electron réelle
npm run natif:rc && xvfb-run -a npm run natif:rc:verify
```

Prochaine étape : `docs/ASTERELLE_PLAN.md`, section « Suite proposée ».

## Lots validés

Environnement de tous les lots : Linux x64, Node 22.23.5, Electron 45.7.0 Linux, Chromium (Playwright), Xvfb. Aucun test sous Windows.

### Lot 0 — base et harnais (`155d7b2`)
- Cahier des charges copié dans `docs/specs/`.
- `natif/scripts/prepare.mjs` : ZIP portable 0.7.2 vérifié (SHA-256 `a61d60ac…ebe7`), `app.asar` extrait (`0ad01c6d…7cde`).
- Référence 0.7.2 : `smoke.mjs` 12/14 (test de fumée intégré cassé, réglages corrompus perdus).

### Lot 1 — intégrité des données (`155d7b2`, `9c8f53f`)
- Correctifs 0001 à 0004 et rendu 0001.
- `npm run test:natif` : 43 tests, 41 réussis, 2 ignorés (tests « référence »). `npm run test:natif:base` : 31 réussis, 12 ignorés, 0 échec.
- `xvfb-run -a npm run natif:smoke` : 17/17.
- `natif/scripts/inventaire.mjs` : 114 actions, 0 erreur.

### Lot 2 — site (`2e2abda`)
- CSP, licences, guide relié au lanceur et vérification du ZIP portable.
- `npm run check:site` : 116/116. `npm run test:site` : 32/32, axe WCAG 2.1 AA sans violation.

### Lot 3 — version candidate (`90011ba`)
- `npm run natif:rc` : `Asterelle-0.7.3-rc.1-Windows-x64-portable.zip`, SHA-256 `df1a047c…9477`, identique sur deux builds ; relecture 5/5.
- `npm run natif:rc:verify` : 6/6 (parcours empaqueté 17/17, binaire durci, trois injections neutralisées avec témoins).
- Non publiée.

### Lot 4 — pilotage (ce commit)
- `docs/MATRICE.md` (200 exigences + 12 A-EXT), `docs/AUDIT-NATIF-0.7.2.md`, `docs/DECISIONS.md`, `docs/SOURCES.md`, `docs/ASTERELLE_PLAN.md`, `CLAUDE.md`.

### Portail de téléchargement refait (0.8.2)
- `index.html` et `launcher.css` réécrits : nuit prune et papier rosé repris du thème 0.8.2, vraie fenêtre de l’app qui se redresse au défilement (CSS seul, la CSP interdit les scripts), Atlas en grand, index des essais, grand nom en pied de page.
- Captures 0.8.2 neuves dans `apercu-images/0.8.2/` (anciennes images conservées). Liens de téléchargement inchangés (v0.8.2).
- Preuves : `npm run check:site` 133/133 ; `npm run test:site` 31/32, seul échec connu : axe sur les boutons de semaine de la démo 0.8.2.

### Publication 0.8.3 (validée par l’utilisateur le 11 décembre 2026)
- Release `v0.8.3` : `Asterelle-Setup-0.8.3-x64.exe` (lu par le launcher), ZIP d’installation (installateur + guide hors ligne), ZIP portable, `Asterelle-Launcher-Setup-x64.exe` (identique à la 0.8.2, empreinte `ae498b23…`), `SHA256SUMS-0.8.3.txt`.
- Site passé en 0.8.3 ; la démo du navigateur reste la 0.8.2 (`demoVersion` dans `package.json`). Captures déplacées dans `apercu-images/app/`.
- Preuves : `npm test` — natif 41 réussis, 0 échec ; site 139/139 ; navigateur 31/32 (échec connu de la démo 0.8.2).

## Blocages

- **[S]** Dépôt source de l’application inaccessible : refontes et nouvelles fonctions impossibles ; seuls des correctifs ciblés du code livré.
- **[W]** Pas de Windows : DPAPI, corbeille, notifications, installateur, performances non vérifiés.
- **[X]** Comptes et logiciels tiers non utilisés (Claude, Google, Roblox Studio, Unity, Unreal, Blender, certificat).
