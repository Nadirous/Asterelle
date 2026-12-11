# Asterelle

Site de téléchargement d’Asterelle pour Windows 11 x64. La page `index.html` présente le launcher, `guide-installation.html` regroupe l’installation et la mise à jour, et `apercu/` contient la démo web. Le site se sert depuis un hébergement statique à la racine ou dans un sous-dossier.

## Téléchargement

Asterelle 0.8.3 comprend un launcher avec mises à jour automatiques, un ZIP d’installation et un ZIP portable. Le fichier `SHA256SUMS-0.8.3.txt` contient leurs empreintes. [Télécharger la version 0.8.3](https://github.com/Nadirous/Asterelle/releases/tag/v0.8.3)

Les licences des polices et des bibliothèques de la démo sont disponibles dans `licenses/`.

## Premiers pas

Le guide s’ouvre au premier démarrage après la mise à jour. Explore l’Atlas Galaxie et ses trois projections, choisis ton thème dans les réglages ou prépare un projet Unity ou Unreal Engine depuis un projet Jeu. Les projets Jeu Roblox utilisent Roblox Studio.

Dans **Coworking → Configurer Claude Code**, connecte ton compte depuis le navigateur. Le guide indique où retrouver les notes et les réglages sur Windows.

## Vérifications et correctifs du code natif

Le dossier `natif/` télécharge la version publiée, vérifie son empreinte, applique des correctifs testés au code réellement livré et peut construire une version candidate locale (jamais publiée automatiquement). Voir `natif/README.md`, `docs/RELEASE-CANDIDATE.md` et l’état des 200 exigences dans `docs/MATRICE.md`.

```
npm ci
npm run natif:prepare
npm test
```
