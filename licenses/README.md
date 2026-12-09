# Composants tiers de la démo web et du site

Ce dossier accompagne les fichiers redistribués dans `apercu/` (démo web) et sur le launcher. Chaque composant dont du code ou une police est servi par le site doit y avoir sa licence.

| Composant | Version | Fichier servi | Licence | Texte |
|---|---:|---|---|---|
| Three.js | 0.187.0 | `apercu/assets/atlas-3d-*.js` | MIT | `Three-MIT.txt` |
| WebM Muxer | 5.1.4 | bundle principal (export vidéo) | MIT | `WebM-Muxer-MIT.txt` |
| fflate | — | bundle principal (archives ZIP) | MIT | `FFlate-MIT.txt` |
| pdf-lib | 1.17.1 | `apercu/assets/pdf-lib.esm-*.js` | MIT | `pdf-lib-MIT.txt` |
| @pdf-lib/fontkit | 1.1.1 | `apercu/assets/fontkit.es-*.js` | MIT | `pdf-lib-fontkit-MIT.txt` |
| PDF.js (pdfjs-dist) | 6.5.438 | `apercu/assets/pdf.worker.min-*.mjs`, `reference-pdf-*.js` | Apache-2.0 | `pdfjs-Apache-2.0.txt` |
| Tesseract.js | 7.0.0 | `apercu/assets/worker.min-*.js`, `reference-ocr-*.js` | Apache-2.0 | `Tesseract.js-Apache-2.0.txt` |
| tesseract.js-core (Tesseract OCR compilé en WebAssembly) | 7.0.0 | `apercu/assets/tesseract-core-lstm.wasm-*.js` | Apache-2.0 | `tesseract.js-core-Apache-2.0.txt` |
| Modèles de langue Tesseract (`fra`, `eng`) | tessdata | `apercu/ocr/*.traineddata.gz` | Apache-2.0 (projet tesseract-ocr/tessdata) | `tesseract.js-core-Apache-2.0.txt` |
| Polices Liberation Sans/Serif/Mono | — | `apercu/assets/Liberation*-Regular-*.ttf` | Licence Liberation (GPL v2 avec exception de police) | `Liberation-fonts.txt` |
| Fraunces | 5.3.1 (Fontsource) | `apercu/assets/fraunces-*.woff2` | SIL OFL 1.1 | `Fraunces-OFL.txt` |
| Bricolage Grotesque | — | launcher et démo | SIL OFL 1.1 | `bricolage-grotesque-OFL.txt` |
| DM Sans | — | launcher et démo | SIL OFL 1.1 | `dm-sans-OFL.txt` |
| JetBrains Mono | 5.3.0 (Fontsource) | `apercu/assets/jetbrains-mono-*.woff2` | SIL OFL 1.1 | `JetBrains-Mono-OFL.txt` |

Les textes de pdf-lib, PDF.js, Tesseract.js, tesseract.js-core, Liberation et Fraunces ont été ajoutés le 9 décembre 2026 à partir des paquets npm publiés correspondant aux versions déclarées par l’application 0.7.2 (contrôle `npm run check:site`). Les dépendances transitives incluses par ces bibliothèques (par exemple les modules de compression embarqués dans fontkit) restent à recenser automatiquement depuis le dépôt source au moment du build (voir `docs/DECISIONS.md`, D-07).
