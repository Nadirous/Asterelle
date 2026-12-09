# Harnais natif d’Asterelle

Le code source de développement d’Asterelle n’est pas dans ce dépôt. Ce dossier permet néanmoins de **vérifier et corriger le vrai code natif** livré dans la version Windows publiée, sans recopier ce code dans le dépôt public :

1. `npm run natif:prepare` télécharge `Asterelle-0.7.2-Windows-x64-portable.zip` depuis la release GitHub, **refuse l’archive si son SHA-256 ne correspond pas** à `SHA256SUMS-0.7.2.txt`, extrait `resources/app.asar` dans `natif/.work/app-0.7.2` (référence intacte) puis applique, dans l’ordre, `natif/patches/*.patch` (processus principal Electron, sources lisibles) et `natif/renderer-patches/*.json` (rendu compilé : remplacements exacts, refusés s’ils ne trouvent pas une occurrence unique) dans `natif/.work/app`.
2. `npm run test:natif` exécute les tests `node:test` sur la version corrigée ; `npm run test:natif:base` les exécute sur la référence 0.7.2 (les tests « référence » y démontrent les défauts corrigés).
3. `xvfb-run -a npm run natif:smoke` (ou `ASTERELLE_ELECTRON=… npm run natif:smoke`) lance l’application Electron réelle avec un profil jetable : test de fumée intégré, parcours des vues, scénario de réglages corrompus. Ajouter un argument (`natif/.work/app-0.7.2`) pour comparer avec la référence.
4. `npm run natif:rc` reconstruit une version candidate portable locale (non publiée) dans `natif/.work/out`, puis `xvfb-run -a npm run natif:rc:verify` (avec `ASTERELLE_ELECTRON`) la vérifie en mode empaqueté et sur un binaire aux fusibles durcis. Voir `docs/RELEASE-CANDIDATE.md`.
5. `natif/scripts/inventaire.mjs` clique chaque action visible de chaque vue et consigne erreurs et effets (`docs/INVENTAIRE-NATIF.md`).

## Reporter les correctifs dans le dépôt source

Les correctifs sont au format unifié (`git apply -p1`) relatif à la racine de l’application (`desktop/…`). Dans le dépôt source :

```
git apply /chemin/vers/Asterelle/natif/patches/0001-test-fumee-atlas.patch
```

Les correctifs de rendu (`renderer-patches/*.json`) ciblent le bundle compilé : ils décrivent le changement à refaire dans le composant source correspondant (fenêtre « Sauvegardes chiffrées »).

## Correctifs

| Fichier | Exigences | Effet |
|---|---|---|
| `0001-test-fumee-atlas.patch` | A20.05, A20.09 | Le test de fumée `--asterelle-smoke` ouvrait l’Atlas implicitement et échouait depuis que l’app démarre sur « Mon atelier » ; il ouvre maintenant l’Atlas, vérifie la légende et la version affichée. |
| `0002-reglages-corrompus-preserves.patch` | A19.02, A20.06, A02.08 | Un `settings.json` illisible était remis à zéro puis écrasé (clés API chiffrées, coffre, sauvegardes perdus). Il est désormais copié (`settings.corrompu-<date>.json`), l’utilisateur est prévenu, et si la copie échoue aucune écriture n’a lieu. |
| `0003-sauvegardes-erreurs-retention.patch` | A19.02, A20.03, A02.08 | Les échecs de sauvegarde automatique étaient silencieux et une seule note au nom refusé bloquait toutes les sauvegardes. Les notes refusées sont ignorées et listées, l’échec est enregistré et notifié une fois, et seules les 30 copies les plus récentes de la configuration sont gardées (les autres vont à la corbeille Windows, récupérables). |
| `0004-roblox-suivi-corrompu.patch` | A16.10, A20.06 | Un `roblox-studio.json` corrompu bloquait la liaison Studio jusqu’au redémarrage. Il est mis de côté et un suivi vide repart. |
| `renderer-patches/0001-sauvegardes-etat-echec.json` | A19.02, A03.06 | Affiche le dernier échec et les notes ignorées dans la fenêtre « Sauvegardes chiffrées ». |
| `renderer-patches/0002-budget-estimation-non-garantie.json` | A11.05 | Explique dans la fenêtre Claude Code que le budget est une estimation qui arrête la session, pas un plafond de facturation garanti. |
| `renderer-patches/0003-csp-sans-serveur-de-dev.json` | A19.07 | Retire `http://localhost:3000` et `ws://localhost:3000` (serveur de développement Vite) de la CSP livrée. |

## Version candidate (`build-rc.mjs`)

En plus des correctifs ci-dessus, la version candidate :

- durcit les fusibles Electron de `Asterelle.exe` (`RunAsNode`, `EnableNodeOptionsEnvironmentVariable`, `EnableNodeCliInspectArguments` désactivés, `OnlyLoadAppFromAsar` activé) — A19.05, A19.09 ;
- réécrit l’empreinte d’intégrité ASAR embarquée, périmée dans la 0.7.2 (l’archive a été remplacée après l’estampillage de l’exécutable) ;
- ajoute au dossier `Licences` les licences manquantes et des notices générées pour les 102 paquets JavaScript embarqués — A02.10, A19.09.
