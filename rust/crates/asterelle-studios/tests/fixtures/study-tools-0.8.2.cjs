// Régénère study-tools-0.8.2.json à partir du vrai bundle 0.8.2 (npm run natif:prepare d’abord) :
// node rust/crates/asterelle-studios/tests/fixtures/study-tools-0.8.2.cjs
const fs = require('fs');
const path = require('path');
const root = path.join(__dirname, '../../../../..');
const s = fs.readFileSync(path.join(root, 'natif/.work/app-0.8.2/dist/assets/index-3vl61-1Y.js'), 'utf8');
const cut = (from, to) => { const a = s.indexOf(from); if (a < 0) throw Error(from); return s.slice(a, s.indexOf(to, a)); };
const prelude = "const Qe=e=>String(e).padStart(2,'0'),E=(e=new Date)=>e.getFullYear()+'-'+Qe(e.getMonth()+1)+'-'+Qe(e.getDate()),$e=e=>new Date(e+'T12:00:00'),et=(e,t)=>{let n=$e(e);return n.setDate(n.getDate()+t),E(n)};\n";
const oral = 'var ' + cut('Rn=(e,t)=>String(', ',zn=') + ';var ' + cut('zn=(e,t)=>Math.min(', 'function Bn(') + cut('function Bn(', 'var Vn=');
const media = 'var ' + cut('Yn=e=>typeof e==', 'function Qn(') + cut('function Qn(', 'var tr=');
const deck = cut('var ar=/^```asterelle-study', 'var jr=');
const table = cut('function _y(', 'var by=');
const S = new Function(prelude + oral + media + deck + table + '\nreturn {Bn,Qn,$n,er,yr,br,xr,wr,Or,kr,Ar,yy};')();
const today = '2026-12-17';
const card = (id, chapter, due, interval, extra = {}) => ({ id, kind: 'qa', prompt: 'Q ' + id, answer: 'R ' + id, chapter, hints: [], due, interval, ...extra });
const png = 'data:image/png;base64,iVBORw0KGgo=', wav = 'data:audio/wav;base64,UklGRg==';
const out = { today };
out.raw = {
  version: 1, intervals: { again: 1, known: 3, easy: 7 },
  cards: [
    card('a', 'Optique', '2026-12-01', 0, { media: { type: 'mask', asset: 'img', region: [10.123, 20, 25.5, 30], plus: 1 }, extra: true }),
    card('b', 'Optique', '2026-12-05', 4, { media: { type: 'audio', asset: 'son' } }),
    card('c', 'Ondes', '2026-12-03', 0, { media: { type: 'mask', asset: 'absent', region: [1, 1, 5, 5] } }),
    card('d', 'Ondes', '2026-12-20', 9, { media: { type: 'mask', asset: 'img', region: [90, 1, 50, 5] } }),
    card('e', 'Mécanique', '2026-12-02', 0, { choices: [{ label: 'X', reason: '' }, { label: 'Y', reason: 'Non' }] }),
  ],
  history: [
    { id: 'a', date: '2026-12-10', chapter: 'Optique', rating: 'again', mistake: 'forgot' },
    { id: 'a', date: '2026-12-11', chapter: 'Optique', rating: 'again', mistake: 'confused' },
    { id: 'b', date: '2026-12-10', chapter: 'Optique', rating: 'easy' },
    { id: 'z', date: '2026-12-09', chapter: 'Perdu', rating: 'known' },
    { id: 'c', date: '2026-12-11', chapter: 'Ondes', rating: 'again', mistake: 'autre' },
  ],
  exam: { date: '2026-12-18', daily: 2 },
  oral: { limit: '95.7', parts: [{ title: '  Introduction ', seconds: 90.9, actual: 100, note: ' plus vite ' }, { title: '' }, { title: 'Fin', seconds: 99999, actual: -4 }], questions: [{ title: 'Pourquoi ?', answer: 'Car', ready: true }, { title: 'Et alors', ready: 'oui' }], exercises: [{ title: 'Ex 1', minutes: '30', priority: 'Commencer' }, { title: 'Ex 2', minutes: 70 }] },
  media: { img: png, son: wav, 'mauvais id': png, texte: 'data:text/plain;base64,AAAA' },
};
const parsed = S.yr('```asterelle-study\n' + JSON.stringify(out.raw) + '\n```');
out.parsed = JSON.stringify(parsed);
out.progress = S.Or(parsed);
const plan = (p) => ({ days: p.days.map((d) => ({ date: d.date, cards: d.cards.map((c) => c.id) })), unplanned: p.unplanned.map((c) => c.id) });
out.plan = plan(S.kr(parsed.cards, parsed.history, '2026-12-18', 2, today));
out.planOne = plan(S.kr(parsed.cards, undefined, '2027-01-02', 1, today));
const seq = [0.9, 0.1, 0.5, 0.3];
let k = 0;
out.shuffled = S.wr(parsed.cards, { today, practice: true, shuffle: true, alternate: true, random: () => seq[k++ % seq.length] }).map((c) => c.id);
out.report = S.Ar('Optique', [
  { question: ' Foyer\n d’une   lentille ', chapter: 'Lentilles', rating: 'known', duration: 4501, confidence: 'high', due: '2026-12-20' },
  { question: 'Indice', chapter: 'Général', rating: 'again', duration: 400, confidence: '', due: null },
], today);
out.reportOne = S.Ar('Optique', [{ question: 'Indice', chapter: 'Général', rating: 'easy', duration: 0 }], today);
out.regions = [[1, 2, 3, 4], [1.005, 2.5, 33.333, 4], [0, 0, 1, 5], [60, 0, 41, 5], ['1', 0, 5, 5]].map((r) => S.$n(r));
out.tables = [
  '\uFEFF\n \r\nQuestion;Réponse;Chapitre;Indices\r\n"Capitale ; France";Paris;Géo;"Seine\nTour"\r\nQ a;R a;Optique;\r\nLune;Satellite\r\nLune;Satellite\r\n\r\n',
  'recto\tverso\nA\t"dit ""oui"""  \n',
  'A,B,C,D,E', 'Seul', '"ouvert;x', '"a"b;c', 'question;reponse', '', ';R', 'Q;R;' + 'c'.repeat(90),
].map((text) => {
  let n = 0;
  try { const r = S.yy(text, parsed.cards, { chapter: '', today, makeId: () => 'n' + ++n }); return { text, cards: JSON.stringify(r.cards), duplicate: r.duplicate }; } catch (e) { return { text, error: e.message }; }
});
fs.writeFileSync(path.join(__dirname, 'study-tools-0.8.2.json'), JSON.stringify(out, null, 1));
