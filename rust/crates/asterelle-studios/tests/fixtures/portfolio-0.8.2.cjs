// Régénère portfolio-0.8.2.json à partir du vrai bundle 0.8.2 (npm run natif:prepare d’abord) :
// node rust/crates/asterelle-studios/tests/fixtures/portfolio-0.8.2.cjs
const fs = require('fs');
const path = require('path');
const root = path.join(__dirname, '../../../../..');
const s = fs.readFileSync(path.join(root, 'natif/.work/app-0.8.2/dist/assets/index-3vl61-1Y.js'), 'utf8');
const a = s.indexOf('Hg=/^```asterelle-portfolio'), b = s.indexOf(',c_=new Intl', a);
const prelude = 'const $e=s=>{const [y,m,d]=String(s).split("-").map(Number);return new Date(y,m-1,d)},'
  + 'E=d=>isNaN(d)?"":d.getFullYear()+"-"+String(d.getMonth()+1).padStart(2,"0")+"-"+String(d.getDate()).padStart(2,"0"),'
  + 'et=(e,t)=>{let n=$e(e);return n.setDate(n.getDate()+t),E(n)};\nvar ';
const P = new Function(prelude + s.slice(a, b) + '\nreturn {Ug,Qg,$g,e_,t_,n_,r_,a_,s_,Xg};')();
const tryIt = f => { try { return { ok: f() }; } catch (e) { return { err: e.message }; } };
const out = {};
out.path = P.Ug({ folder: 'Projets/Organisation/Année' });
out.empty = P.$g('# Portefeuille de projets\n');
out.broken = tryIt(() => P.$g('# P\n\n```asterelle-portfolio\n{abîmé\n```\n'));
out.normalized = P.Qg({
  items: [
    { path: 'Projets/Jeux/Lucioles/Lucioles.md', goal: '  Finir le prototype  ', start: '2026-03-02', end: '2026-04-30', effort: '7.25', state: 'active', extra: 1 },
    { path: 'Notes/hors projet.md', goal: 'x', start: '2026-03-02', end: '2026-03-03', effort: 3 },
    { path: 'Projets/Révisions/Bac/Bac.md', goal: 'Réussir le bac', start: '2026-02-30', end: 'demain', effort: 500, state: 'bizarre' },
    { path: 'Projets/Dessin/Croquis/Croquis.md', goal: 'x'.repeat(200), start: '2026-03-09', end: '2026-03-20', effort: -4, state: 'done' },
  ],
  edges: [
    { before: 'Projets/Jeux/Lucioles/Lucioles.md', after: 'Projets/Révisions/Bac/Bac.md', reason: ' Réviser après la démo ' },
    { before: 'Projets/Jeux/Lucioles/Lucioles.md', after: 'Projets/Jeux/Lucioles/Lucioles.md' },
    { before: 'Projets/a.md', after: 3 },
  ],
  roles: [
    { id: 'r1', name: ' Club vidéo ', roles: [{ role: 'Cadrage', person: 'Lina', detail: ' Caméra A ' }, { role: '', person: 'Personne' }, { role: 'Son', person: 'Hugo' }] },
    { id: 7, name: 'Sans identifiant' },
    { id: 'r3', name: '   ' },
  ],
  capacity: 0,
});
out.defaultCapacity = P.Qg({ capacity: null }).capacity;
out.stringCapacity = P.Qg({ capacity: '12,5' }).capacity;
out.written = P.e_('# Portefeuille de projets\n\n\n', out.normalized);
out.rewritten = P.e_(out.written + '\nSuite de la note\n', { ...out.normalized, capacity: 20 });
out.reread = P.$g(out.rewritten);
out.items = [
  tryIt(() => P.t_({ path: ' Projets/Jeux/Lucioles/Lucioles.md ', goal: 'Démo', start: '2026-03-02', end: '2026-03-30', effort: '2.55', state: 'planned' })),
  tryIt(() => P.t_({ path: 'Projets/Jeux/Lucioles/Lucioles.md', goal: 'Démo', start: '2026-03-30', end: '2026-03-02', effort: '2', state: 'planned' })),
  tryIt(() => P.t_({ path: 'Projets/Jeux/Lucioles/Lucioles.md', goal: 'Démo', start: '2026-03-02', end: '2026-03-30', effort: '0', state: 'planned' })),
  tryIt(() => P.t_({ path: 'Projets/Jeux/Lucioles/Lucioles.md', goal: ' ', start: '2026-03-02', end: '2026-03-30', effort: '3', state: 'planned' })),
  tryIt(() => P.t_({ path: 'Projets/Jeux/Lucioles/Lucioles.md', goal: 'Démo', start: '2026-03-02', end: '2026-03-30', effort: '999', state: 'done' })),
];
const A = 'Projets/A/A.md', B = 'Projets/B/B.md', C = 'Projets/C/C.md';
let g = P.Qg({});
const edges = [];
for (const [x, y, r] of [[A, B, 'B attend A'], [B, C, ''], [A, B, ''], [C, A, ''], [A, A, ''], [C, 'Notes/x.md', ''], [A, C, ' raccourci ']]) {
  const r2 = tryIt(() => P.n_(g, x, y, r));
  if (r2.ok) g = r2.ok;
  edges.push(r2.err ? { err: r2.err } : { ok: g.edges.length });
}
out.edges = edges;
out.edgeBook = g.edges;
out.monday = ['2026-03-04', '2026-03-02', '2026-03-08', '2026-01-01', '2024-02-29'].map(P.Xg);
out.weeks = P.r_(P.Qg({
  capacity: 10,
  items: [
    { path: A, goal: 'g', start: '2026-03-02', end: '2026-03-15', effort: 6, state: 'active' },
    { path: B, goal: 'g', start: '2026-03-10', end: '2026-04-05', effort: 5.5, state: 'planned' },
    { path: C, goal: 'g', start: '2026-03-01', end: '2026-05-01', effort: 3, state: 'done' },
  ],
}), '2026-03-04');
out.templates = [
  tryIt(() => P.a_({ name: ' Club vidéo ', roles: 'Cadrage | Lina | Caméra A | B\n\n  Son|Hugo  \n' }, 't1')),
  tryIt(() => P.a_({ name: 'Club', roles: 'Cadrage | Lina\nSon' }, 't2')),
  tryIt(() => P.a_({ name: ' ', roles: 'Cadrage | Lina' }, 't3')),
  tryIt(() => P.a_({ name: 'Club', roles: '' }, 't4')),
];
out.sheet = P.s_({ name: 'Club *vidéo*\n<b>', roles: [{ role: 'Cadrage_', person: 'Lina  `x`', detail: '' }, { role: 'Son', person: 'Hugo', detail: 'Perche \\ micro' }] });
fs.writeFileSync(path.join(__dirname, 'portfolio-0.8.2.json'), JSON.stringify(out, null, 1) + '\n');
console.log('ok');
