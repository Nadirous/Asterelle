# Version candidate 0.7.3-rc.1 (locale, non publiée)

Cette version candidate rassemble les correctifs vérifiés dans `natif/` sous la forme d’un ZIP portable Windows identique en structure à celui de la 0.7.2. **Elle n’a pas été publiée** : aucune release, aucun tag, aucun lien de téléchargement n’a été créé ou modifié. La publier reste une décision du propriétaire du projet.

## Reconstruire et vérifier

```
npm ci
npm run natif:prepare          # télécharge la 0.7.2, vérifie son SHA-256, applique les correctifs
npm run natif:rc               # → natif/.work/out/Asterelle-0.7.3-rc.1-Windows-x64-portable.zip
ASTERELLE_ELECTRON=/chemin/electron xvfb-run -a npm run natif:rc:verify
```

Le build est **reproductible** : deux constructions successives donnent le même ZIP à l’octet près (date des entrées fixée, ou `SOURCE_DATE_EPOCH`).

| Élément | Valeur (build du 9 décembre 2026) |
|---|---|
| ZIP | `Asterelle-0.7.3-rc.1-Windows-x64-portable.zip`, 168,9 Mo, 94 entrées |
| SHA-256 du ZIP | `df1a047c1b65f7a69e63ac68d3833436bceb8ad439ae9e4fe72000c608399477` |
| SHA-256 de `resources/app.asar` | `9fa8acfa0639198f6a6ade6ce6c07020a64fafc6677ec41e7f53d09de83406a4` |
| Source | `Asterelle-0.7.2-Windows-x64-portable.zip`, SHA-256 `a61d60ac…ebe7` (vérifié avant usage) |

## Contenu par rapport à la 0.7.2

1. **Correctifs du processus principal** (`natif/patches`) : test de fumée réparé, `settings.json` corrompu préservé, sauvegardes chiffrées fiables (notes refusées ignorées, échecs enregistrés et notifiés, rétention de 30 copies, messages d’erreur en français), suivi Roblox corrompu mis de côté.
2. **Correctifs du rendu** (`natif/renderer-patches`) : état d’échec des sauvegardes affiché, budget Claude Code expliqué comme une estimation, CSP sans serveur de développement.
3. **Numéro de version** `0.7.3-rc.1` dans `package.json` et dans l’interface (`#app-version`).
4. **Fusibles Electron durcis** dans `Asterelle.exe` :

   | Fusible | 0.7.2 | RC | Raison |
   |---|---|---|---|
   | RunAsNode | activé | **désactivé** | `ELECTRON_RUN_AS_NODE=1 Asterelle.exe -e …` exécutait n’importe quel script Node avec l’identité de l’app |
   | EnableNodeOptionsEnvironmentVariable | activé | **désactivé** | `NODE_OPTIONS=--require=…` injectait du code au démarrage |
   | EnableNodeCliInspectArguments | activé | **désactivé** | `--inspect` ouvrait un débogueur sur le processus principal (accès aux clés déchiffrées) |
   | OnlyLoadAppFromAsar | désactivé | **activé** | un dossier `resources/app` déposé à côté aurait été chargé |
   | EnableEmbeddedAsarIntegrityValidation | désactivé | désactivé | voir « Limites » |

   L’app n’utilise aucun de ces mécanismes : Claude Code est lancé via son propre exécutable (`claude.exe`), et le seul relancement d’Asterelle (`local-recovery.mjs`) passe des drapeaux applicatifs, pas d’options Node.
5. **Empreinte d’intégrité ASAR** : la ressource `INTEGRITY/ELECTRONASAR` de l’exe 0.7.2 annonce `75fb04c1…` alors que l’en-tête du `app.asar` livré vaut `53a51a78…` : l’archive a été remplacée après l’estampillage par electron-builder. Activer la validation d’intégrité sur la 0.7.2 aurait donc empêché l’app de démarrer. Le RC écrit l’empreinte exacte de sa propre archive (`637a6c9f…`). L’algorithme est confirmé par `default_app.asar`, dont l’empreinte calculée ici est identique à celle embarquée (`e6e13aba…`).
6. **Licences** : ajout dans `Licences/` de FFlate, Liberation, Tesseract.js et son cœur, Bricolage Grotesque, DM Sans, pdf-lib, pdf-lib/fontkit, pdf.js, et d’un fichier `Notices-dependances-app.txt` généré depuis les 102 paquets JavaScript réellement embarqués dans `app.asar` (dont `@anthropic-ai/claude-agent-sdk`, dont la licence renvoie aux conditions commerciales d’Anthropic).

## Preuves (`natif:rc:verify`, Electron 45.7.0 Linux, Xvfb)

- relecture du ZIP écrit : archive identique, empreinte embarquée exacte, fusibles conformes, `blender-import.py` hors archive, version 0.7.3-rc.1 dans l’archive ;
- app empaquetée (même `app.asar` dans `resources/`) : **17/17** au parcours `smoke.mjs` (test de fumée intégré, 7 vues, légende Atlas, budget Claude, CSP, coffre de démonstration, aucune erreur console, réglages corrompus préservés) ;
- binaire aux mêmes fusibles que l’exe du RC : test de fumée intégré réussi ; `ELECTRON_RUN_AS_NODE`, `NODE_OPTIONS=--require` et `--inspect` neutralisés, alors que le témoin non durci exécute bien le code injecté (le test détecte réellement la faille).

Résultats détaillés : `tests/.artefacts/rc-verification.json` et `natif/.work/out/verification-0.7.3-rc.1.json` (non versionnés).

## Limites et risques résiduels

- **Non testé sous Windows.** Les vérifications utilisent Electron 45.7.0 Linux ; l’exe du RC embarque Electron 45.6.1 Windows. Les fusibles sont un format binaire commun (mêmes valeurs par défaut lues sur les deux binaires), mais le comportement Windows (DPAPI de `safeStorage`, corbeille, notifications, chemins) doit être validé sur une machine Windows avant toute publication.
- **Validation d’intégrité ASAR laissée désactivée.** Elle n’existe que sous Windows et macOS et ne peut pas être testée ici ; une erreur rendrait l’app inutilisable. `node natif/scripts/build-rc.mjs --integrite` produit une variante qui l’active, à essayer d’abord sur Windows.
- **Exécutable non signé**, comme la 0.7.2 (table de certificats vide) : modifier les fusibles n’invalide aucune signature, mais SmartScreen continuera d’avertir. La signature de code reste à mettre en place côté source.
- **Programme d’installation NSIS non reconstruit** : seul le ZIP portable est produit.
