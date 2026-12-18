// Régénère business-0.8.2.json à partir du vrai bundle 0.8.2 (npm run natif:prepare d’abord) :
// node rust/crates/asterelle-studios/tests/fixtures/business-0.8.2.cjs
const fs = require('fs');
const path = require('path');
const root = path.join(__dirname, '../../../../..');
const s = fs.readFileSync(path.join(root, 'natif/.work/app-0.8.2/dist/assets/index-3vl61-1Y.js'), 'utf8');
const a = s.indexOf('d2=/^```asterelle-business'), b = s.indexOf('var B2=', a);
const prelude = 'const $e=s=>{const [y,m,d]=s.split("-").map(Number);return new Date(y,m-1,d)},'
  + 'E=d=>isNaN(d)?"":d.getFullYear()+"-"+String(d.getMonth()+1).padStart(2,"0")+"-"+String(d.getDate()).padStart(2,"0");\nvar ';
const B = new Function(prelude + s.slice(a, b).replace(/,$/, '') + '\nreturn {p2,k2,A2,N2,P2,F2,L2,z2,O2};')();
const tryIt = f => { try { return { ok: f() }; } catch (e) { return { err: e.message }; } };
const form = o => new Map(Object.entries(o));
let n = 0;
const id = () => 'id' + (++n);
const out = {};
out.path = B.p2({ folder: 'Projets/Business/Atelier vélo' });
out.empty = B.k2('# Cahier de tests\n');
out.unfinished = B.k2('# C\n\n```asterelle-business\n{"version":1');
let book = B.k2('# Cahier de tests\n');
const steps = [
  ['hypothesis', { title: ' Les étudiants paieraient 5 € par réparation ', missing: 'Savoir combien reviennent', state: 'testing' }],
  ['hypothesis', { title: 'Un stand au campus suffit', missing: 'Voir le passage', state: 'todo' }],
  ['proof', { hypothesis: 'id1', kind: 'said', detail: '12 étudiants intéressés', source: 'Sondage du hall', on: '2026-11-03', note: '' }],
  ['proof', { hypothesis: 'id1', kind: 'committed', detail: '3 préinscriptions', source: 'Formulaire', on: '2026-11-10', note: 'Projets/Business/Atelier vélo/Formulaire.md' }],
  ['trial', { hypothesis: 'id1', title: 'Stand du jeudi', metric: 'Réparations payées', unit: 'vélos', direction: 'higher', stop: '2', go: '8,5' }],
  ['measure', { id: 'id5', on: '2026-11-12', value: '4', comment: 'Pluie' }],
  ['measure', { id: 'id5', on: '2026-11-19', value: '9', comment: '' }],
  ['trial', { hypothesis: 'id2', title: 'Coût du stand', metric: 'Euros dépensés', unit: '', direction: 'lower', stop: '50', go: '20' }],
  ['decision', { hypothesis: 'id1', title: 'Garder le jeudi', reason: 'Le seuil est atteint', next: 'Tester le mardi', on: '2026-11-20' }],
  ['decision', { hypothesis: '', title: 'Ouvrir un compte', reason: 'Encaisser plus simplement', next: '', on: '2026-11-20' }],
  ['hypothesis', { id: 'id1', title: 'Les étudiants paieraient 5 €', missing: 'Savoir combien reviennent', state: 'supported' }],
];
out.steps = [];
for (const [op, f] of steps) { const r = tryIt(() => B.N2(book, op, form(f), id)); out.steps.push(r); if (r.ok) book = r.ok; }
out.errors = [
  ['trial', { hypothesis: 'id1', title: 'Mal réglé', metric: 'x', unit: '', direction: 'higher', stop: '5', go: '5' }],
  ['trial', { id: 'id5', title: 'Changer', metric: 'x', unit: '', direction: 'higher', stop: '1', go: '5' }],
  ['measure', { id: 'id5', on: '2026-11-20', value: 'beaucoup', comment: '' }],
  ['measure', { id: 'nope', on: '2026-11-20', value: '1', comment: '' }],
  ['proof', { hypothesis: 'id1', kind: 'said', detail: 'x', source: 'y', on: '2026-02-30', note: '' }],
  ['hypothesis', { id: 'nope', title: 'x', missing: 'y', state: 'todo' }],
  ['other', {}],
].map(([op, f]) => tryIt(() => B.N2(book, op, form(f), id)));
out.signals = [[undefined], [{ value: 1 }], [{ value: 2 }], [{ value: 5 }], [{ value: 8.5 }]].map(([o]) => B.P2({ direction: 'higher', stop: 2, go: 8.5 }, o))
  .concat([[{ value: 60 }], [{ value: 30 }], [{ value: 10 }]].map(([o]) => B.P2({ direction: 'lower', stop: 50, go: 20 }, o)));
out.numbers = [0, 8.5, -3.25, 1234567.5, 0.1 + 0.2, 1e9].map(v => B.L2(v, 'vélos'));
out.written = B.A2('# Cahier de tests\r\n', book);
out.replaced = B.A2(out.written, { ...book, decisions: [] });
out.report = B.z2('Atelier vélo', book, { on: '2026-11-21', limits: 'Peu de *données*', questions: '' });
out.parsedBack = JSON.stringify(B.k2(out.written));
out.invalid = [B.k2('```asterelle-business\n{"version":1,"hypotheses":[{"id":"a b","title":"x","missing":"y","state":"todo"}],"proofs":[],"trials":[],"decisions":[]}\n```'),
  B.k2('```asterelle-business\n{"version":1,"hypotheses":[],"proofs":[],"trials":[{"id":"t","hypothesis":"zz","title":"x","metric":"m","unit":"","direction":"higher","stop":1,"go":2,"observations":[]}],"decisions":[]}\n```')];
fs.writeFileSync(path.join(__dirname, 'business-0.8.2.json'), JSON.stringify(out, null, 1));
