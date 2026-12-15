// Génère la section « Exigences » de rust/PARITE.md depuis docs/MATRICE.md.
// Usage : node rust/outils/parite-exigences.mjs > /tmp/exigences.md
import { readFileSync } from 'node:fs'
const md = readFileSync(new URL('../../docs/MATRICE.md', import.meta.url), 'utf8')
// Chapitre → [crate cible, lot, priorité, famille de preuve]
const plan = {
  '01': ['(pilotage)', '0–7', 'P1', 'PROGRESS-RUST.md, PARITE.md et BENCH.md tenus à jour à chaque lot'],
  '02': ['asterelle-core', '2', 'P0', 'test d’intégration du cœur sur coffre temporaire (`cargo test -p asterelle-core`)'],
  '03': ['asterelle-ui', '1, 3, 7', 'P0', 'capture 1440×900, 1920×1080, 1024×700 nuit et papier + test de mise en page GPUI headless'],
  '04': ['asterelle-core + asterelle-ui', '2, 3', 'P0', 'aller-retour octet pour octet (BOM, CRLF) + test d’éditeur GPUI (IME, sélection)'],
  '05': ['asterelle-search', '2', 'P0', 'parité des scores et extraits avec le moteur JS sur corpus généré + budget Ctrl+K < 16 ms'],
  '06': ['asterelle-atlas', '1, 3', 'P0', 'test de projection déterministe + mesure i/s à 10 000 étoiles'],
  '07': ['asterelle-ui + asterelle-studios', '3, 5', 'P2', 'capture par thème, export comparé à un fichier de référence'],
  '08': ['asterelle-core + asterelle-ui', '3', 'P1', 'test du cœur sur entrées datées + capture'],
  '09': ['asterelle-core', '2, 3', 'P1', 'tests ICS, récurrences et tâches sur coffre temporaire'],
  '10': ['asterelle-core + asterelle-studios', '3, 5', 'P1', 'test d’intégration (corbeille, déplacements, projets)'],
  '11': ['asterelle-agents', '4', 'P1', 'client Claude Code simulé : confirmation, délai, arrêt, dossier temporaire vide'],
  '12': ['asterelle-agents', '4', 'P1', 'clients simulés Claude Code et Codex, aucun appel payant'],
  '13': ['asterelle-agents', '4', 'P1', 'serveur SSE simulé (reqwest), budget Éco affiché'],
  '14': ['asterelle-agents + asterelle-core', '4', 'P2', 'test du cœur + connecteur MCP simulé (rmcp)'],
  '15': ['asterelle-studios', '5', 'P2', 'tests des formats de niveaux et scènes repris de `test/levels*.test.mjs`'],
  '16': ['asterelle-studios', '5', 'P2', 'pont Roblox simulé + `asterelle-studio.luau` inchangé, vérifié par mlua'],
  '17': ['asterelle-studios', '5', 'P3', 'projets Unity et Unreal générés comparés aux gabarits'],
  '18': ['asterelle-studios', '5', 'P2', 'décodage symphonia, export muxé relu'],
  '19': ['asterelle-core + asterelle-launcher', '2, 6', 'P0', 'tests DPAPI, chemins réservés, écriture atomique, empreintes SHA-256 (Windows CI)'],
  '20': ['tous', '1–7', 'P0', 'rust/BENCH.md mesuré sur Linux CI et Windows CI'],
}
let chap = null
const out = []
for (const line of md.split('\n')) {
  const h = line.match(/^## (\d\d) · (.+)/)
  if (h) { chap = h[1]; out.push('', `### ${h[1]} · ${h[2]}`, '', '| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |', '|---|---|---|---|---|---|---|'); continue }
  if (/^## Extensions/.test(line)) { chap = 'EXT'; out.push('', '### Extensions (A-EXT)', '', '| ID | Exigence | État 0.8.3 | Crate cible | Lot | Priorité | Preuve prévue |', '|---|---|---|---|---|---|---|'); continue }
  const r = line.match(/^\| (A\d\d\.\d\d|A-EXT[\w.-]*) \| ([^|]+) \| ([^|]+) \|/)
  if (!r || !chap) continue
  const [crate, lot, prio, proof] = chap === 'EXT' ? ['selon le domaine', '2–5', 'P2', 'reprise du test existant `natif/tests/*` traduit en Rust'] : plan[chap]
  out.push(`| ${r[1]} | ${r[2].trim()} | ${r[3].trim()} | ${crate} | ${lot} | ${prio} | ${proof} |`)
}
console.log(out.join('\n'))
