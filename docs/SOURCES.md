# Sources de vérité (A01.02)

| Source | Emplacement | Statut | Usage |
|---|---|---|---|
| Cahier des charges | `docs/specs/MISSION.md`, `docs/specs/DEMARRAGE_CLAUDE.md`, `docs/specs/chapitres/01.md` → `20.md` | Copie fidèle de l’archive fournie le 9 décembre 2026 | 200 exigences A01.01 → A20.10 |
| Dépôt de distribution | `Nadirous/Asterelle` (ce dépôt) | Accessible, modifié sur `claude/festive-lamport-efrluc` | Site de téléchargement, guide, démo web compilée, licences |
| Application native 0.7.2 | Release GitHub `v0.7.2`, `Asterelle-0.7.2-Windows-x64-portable.zip` | Téléchargée et **vérifiée par SHA-256** (`a61d60ac…ebe7`, cf. `SHA256SUMS-0.7.2.txt`) avant toute extraction | Code réellement exécuté par les utilisateurs : `resources/app.asar` (SHA-256 `0ad01c6d…7cde`) |
| Code du processus principal | `desktop/*.mjs`, `desktop/preload.cjs` dans `app.asar` | Lisible (non minifié) | Audit, correctifs `natif/patches/*.patch`, tests |
| Code du rendu | `dist/assets/index-CgP1qB4T.js` dans `app.asar` | Minifié par Vite | Audit, correctifs ponctuels `natif/renderer-patches/*.json` uniquement |
| Démo web | `apercu/` | Build figé, distinct de l’app native (entrée `assets/index-fRbiVzSB.js`) | Tests navigateur ; les anciens bundles hachés sont conservés pour les pages en cache |
| **Dépôt source de l’application** | Inconnu | **Indisponible** : seul `Nadirous/Asterelle` est accessible à cette session, et aucun autre dépôt Asterelle n’apparaît dans la liste des dépôts autorisés | Bloquant pour toute refonte (cause [S] dans `docs/MATRICE.md`) |
| Windows 11 réel | — | **Indisponible** : environnement Linux x64 sans machine Windows attachée | Bloquant pour la recette (cause [W]) |

## Environnement de vérification

Linux x64, Node 22.23.5, Electron 45.7.0 (paquet npm `electron`, binaire Linux), Chromium et Playwright préinstallés, Xvfb. L’app livrée embarque Electron 45.6.1 Windows : même version majeure, mêmes valeurs par défaut des fusibles (vérifié en lisant les deux binaires).

## Règles

- Aucune archive n’est utilisée si son empreinte ne correspond pas.
- La copie de référence `natif/.work/app-0.7.2` n’est jamais modifiée ; les correctifs s’appliquent sur `natif/.work/app`.
- Rien de `natif/.work` (code tiers extrait, binaires) n’est versionné.
- Aucun secret, aucun transcript privé n’est enregistré dans le dépôt.
