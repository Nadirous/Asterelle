// Régénère study-0.8.2.json à partir du vrai bundle 0.8.2 (npm run natif:prepare d’abord) :
// node rust/crates/asterelle-studios/tests/fixtures/study-0.8.2.cjs
const fs = require('fs');
const path = require('path');
const root = path.join(__dirname, '../../../../..');
const s = fs.readFileSync(path.join(root, 'natif/.work/app-0.8.2/dist/assets/index-3vl61-1Y.js'), 'utf8');
const a = s.indexOf('var ar=/^```asterelle-study'), b = s.indexOf('function Or(', a);
// Dates du bundle ; médias et oral gardés tels quels (hors de ce portage).
const prelude = "const Qe=e=>String(e).padStart(2,'0'),E=(e=new Date)=>e.getFullYear()+'-'+Qe(e.getMonth()+1)+'-'+Qe(e.getDate()),$e=e=>new Date(e+'T12:00:00'),et=(e,t)=>{let n=$e(e);return n.setDate(n.getDate()+t),E(n)};"
  + "const Qn=e=>!e||typeof e!='object'||Array.isArray(e)?{}:e,er=()=>null,Bn=x=>x;\n";
const S = new Function(prelude + s.slice(a, b) + '\nreturn {ur,dr,gr,_r,yr,br,xr,Sr,Cr,wr,Tr,Er,Dr};')();
const form = o => ({ get: k => (k in o ? o[k] : null) });
const out = {};
out.path = S.dr({ folder: 'Projets/Révisions/Optique' });
let deck = S.ur();
const c1 = S.xr(S._r(form({ kind: 'qa', prompt: 'Foyer d’une lentille ?', answer: 'Le point où convergent les rayons', chapter: 'Lentilles', hints: 'Pense au soleil\n', context: '', choices: 'Le centre | Non, c’est le centre optique.\nLe bord|' })), '2026-12-17', null, 'carte-1');
const c2 = S.xr(S._r(form({ kind: 'cloze', prompt: 'La vitesse de la lumière vaut {{300 000}} km/s dans le {{vide}}.', answer: 'ignoré', chapter: '', hints: '', context: 'Exemple de cours' })), '2026-12-17', null, 'carte-2');
deck.cards.push(c1, c2);
out.created = S.br('# Cartes de révision\n', deck);
const parsed = S.yr(out.created);
out.parsed = JSON.stringify(parsed);
const r1 = S.Cr(parsed.cards[0], 'known', parsed.intervals, '2026-12-17');
const r2 = S.Cr({ ...parsed.cards[1], interval: 5 }, 'easy', parsed.intervals, '2026-12-17');
const r3 = S.Cr({ ...parsed.cards[1], interval: 5 }, 'again', parsed.intervals, '2026-12-17');
out.rated = JSON.stringify([r1, r2, r3]);
const hist = { ...parsed, history: [{ id: 'carte-1', date: '2026-12-17', chapter: 'Lentilles', rating: 'known' }], cards: [r1, parsed.cards[1]] };
out.rewritten = S.br(out.created.replace(/\n/g, '\r\n'), hist);
const edited = S.xr(S._r(form({ kind: 'qa', prompt: 'Foyer d’une lentille ?', answer: 'Le point de convergence', chapter: 'Lentilles', hints: '', context: '', choices: '' })), '2026-12-18', r1, r1.id);
const kept = S.xr(S._r(form({ kind: 'qa', prompt: 'Foyer d’une lentille ?', answer: 'Le point où convergent les rayons', chapter: 'Optique', hints: '', context: '', choices: '' })), '2026-12-18', r1, r1.id);
out.edited = JSON.stringify([edited, kept]);
out.faces = JSON.stringify([S.Tr(parsed.cards[0], false), S.Tr(parsed.cards[0], true), S.Tr(parsed.cards[1], false)]);
out.queue = S.wr([r1, parsed.cards[1], { ...parsed.cards[0], id: 'x', due: '2026-12-10' }], { today: '2026-12-17' }).map(c => c.id);
out.practice = S.wr([r1, parsed.cards[1]], { today: '2026-12-17', practice: true }).map(c => c.id);
out.same = [S.Er(' Le  vide ; 300 000 ', 'le vide;300 000'), S.Er('Paris', 'Lyon')];
const errs = [];
for (const f of [{ kind: 'x', prompt: 'a' }, { kind: 'qa', prompt: '' }, { kind: 'qa', prompt: 'a', answer: '' }, { kind: 'cloze', prompt: 'pas de trou' }, { kind: 'qa', prompt: 'a', answer: 'b', chapter: 'c'.repeat(81) }, { kind: 'qa', prompt: 'a', answer: 'b', choices: 'b' }]) {
  try { S._r(form({ hints: '', context: '', choices: '', chapter: '', answer: '', ...f })); errs.push(null); } catch (e) { errs.push(e.message); }
}
out.errors = errs;
out.bad = [S.yr('```asterelle-study\n{"version":2,"cards":[]}\n```'), S.yr('```asterelle-study\n{"version":1,"intervals":{"again":3,"known":2,"easy":7},"cards":[]}\n```')];
const odd = { version: 1, intervals: { again: 1, known: 3, easy: 7 }, cards: [c1], history: [{ id: 'carte-1', date: '2026-02-30', chapter: 'a', rating: 'known' }, { id: 'carte-1', date: '2026-12-01', chapter: 'a', rating: 'easy', mistake: 'forgot' }], exam: { date: '2027-01-10', daily: 500 }, extra: 1 };
out.normalized = JSON.stringify(S.yr('```asterelle-study\n' + JSON.stringify(odd) + '\n```'));
out.spread = JSON.stringify(S.Dr([{ id: 'a', due: '2026-12-01', chapter: 'x' }, { id: 'b', due: '2026-12-05', chapter: 'x' }, { id: 'c', due: '2026-12-03', chapter: 'y' }, { id: 'd', due: '2026-12-20', chapter: 'x' }], '2026-12-17', 2));
fs.writeFileSync(path.join(__dirname, 'study-0.8.2.json'), JSON.stringify(out, null, 1));
