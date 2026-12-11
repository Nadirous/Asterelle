# Correctifs du code source

La source de la 0.8.2 n'est pas sur GitHub. Ces correctifs s'appliquent à la branche
`source/refonte-atelier` (5f97578), plus ancienne que la 0.8.2 : l'Atlas de la 0.8.2 y ajoute
notamment les points de vue, l'export CSV et les thèmes chauds.

Pour la 0.8.2 elle-même, le même travail est greffé sur l'application compilée par
`natif/renderer-patches/0.8.2/0007-atlas-reseau.json`. Le calcul du graphe y est le module
`files/atlas-graph-reseau.js`, compilé depuis `src/atlas-graph.mjs` de ce correctif.

Appliquer à la source : `git checkout origin/source/refonte-atelier && git am source-patches/0001-atlas-reseau.patch`

| Correctif | Contenu | Preuves |
|---|---|---|
| 0001-atlas-reseau | Projection Réseau (forces), filtre de carte, notes sans lien, voisinage 1–3, repères, tri naturel | 111/111 tests source ; `scripts/atlas-check.mjs` parcours + relevés (2 000 et 10 000 notes à 60 i/s) ; Electron canvas 2D et WebGL, 160 et 5 000 notes, 0 erreur console |

Rien n'est publié : aucune release, aucun tag, aucun lien de téléchargement modifié.
