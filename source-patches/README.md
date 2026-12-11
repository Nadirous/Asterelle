# Correctifs du code source (en attente de la source 0.8.2)

La source de la 0.8.2 n'est pas sur GitHub. Ces correctifs s'appliquent à la branche
`source/refonte-atelier` (5f97578). Son module Atlas 3D compilé est identique, octet pour octet,
à celui de la 0.8.2 : les correctifs de l'Atlas se reporteront tels quels sur la source 0.8.2.

Appliquer : `git checkout origin/source/refonte-atelier && git am source-patches/0001-atlas-reseau.patch`

| Correctif | Contenu | Preuves |
|---|---|---|
| 0001-atlas-reseau | Projection Réseau (forces), filtre de carte, notes sans lien, voisinage 1–3, repères, tri naturel | 111/111 tests source ; `scripts/atlas-check.mjs` parcours + relevés (2 000 et 10 000 notes à 60 i/s) ; Electron canvas 2D et WebGL, 160 et 5 000 notes, 0 erreur console |

Rien n'est publié : aucune release, aucun tag, aucun lien de téléchargement modifié.
