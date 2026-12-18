// Régénère drawing-0.8.2.json à partir du vrai bundle 0.8.2 (npm run natif:prepare d’abord) :
// node rust/crates/asterelle-studios/tests/fixtures/drawing-0.8.2.cjs
const fs = require('fs');
const path = require('path');
const root = path.join(__dirname, '../../../../..');
const s = fs.readFileSync(path.join(root, 'natif/.work/app-0.8.2/dist/assets/index-3vl61-1Y.js'), 'utf8');
const a = s.indexOf('var nm=/^```asterelle-drawing'), b = s.indexOf('var Sm=w', a);
// Déformations, copies, références et sélection restent hors de ce portage.
const prelude = 'const Jp=()=>false,Yp=()=>false,fd=x=>x,Gp=x=>x;\n';
const D = new Function(prelude + s.slice(a, b) + '\nreturn {fm,mm,hm,gm,_m,vm,ym};')();
const out = {};
const errs = [];
for (const args of [[8, 600, 96], [900, 600, 0], [900.5, 600, 96]]) { try { D.fm(...args); errs.push(null); } catch (e) { errs.push(e.message); } }
out.errors = errs;
let d = D.fm(900, 600, 96);
out.created = D.gm('# Ciel\n', d);
const stroke = { type: 'stroke', id: 'first-layer', tool: 'brush', brush: 'round', color: '#f0b495', size: 14, opacity: 1, alphaLock: false, symmetry: 'none', axis: 0.5, points: [[10, 20, 1], [30.5, 40.25, 1]] };
d = D._m(d, stroke);
d = D._m(d, { type: 'layer', id: 'calque-2', name: 'Calque 2', group: 'illustration', visible: true, opacity: 1, blend: 'source-over', alphaLock: false, clip: '' });
d = D._m(d, { ...stroke, id: 'calque-2', tool: 'erase', color: '#25243a', points: [[100, 100, 0.5]] });
out.three = D.gm(out.created.replace(/\n/g, '\r\n'), d);
const undone = { ...d, cursor: 1 };
const branched = D._m(undone, { ...stroke, color: '#83a99b' });
out.branched = JSON.stringify(branched);
out.scene = JSON.stringify(D.vm(d), (k, v) => (v instanceof Map ? [...v.values()] : v));
out.sceneAt1 = JSON.stringify(D.vm(d, 1), (k, v) => (v instanceof Map ? [...v.values()] : v));
out.labels = d.edits.map(D.ym);
out.parsed = JSON.stringify(D.mm(out.three));
out.bad = [D.mm('```asterelle-drawing\n{"version":1,"width":900,"height":600,"dpi":96,"cursor":2,"edits":[]}\n```'),
  D.mm('```asterelle-drawing\n' + JSON.stringify({ ...d, edits: [{ ...stroke, points: [[901, 1, 1]] }], cursor: 1 }) + '\n```'),
  D.mm('```asterelle-drawing\n' + JSON.stringify({ ...d, edits: [{ ...stroke, color: 'red' }], cursor: 1 }) + '\n```')];
out.isNote = [D.hm({ folder: 'Projets/Dessin/Ciel' }, { path: 'Projets/Dessin/Ciel/Toiles/Aube.md', text: out.created }),
  D.hm({ folder: 'Projets/Dessin/Ciel' }, { path: 'Projets/Dessin/Ciel/Toiles/a/Aube.md', text: out.created }),
  D.hm({ folder: 'Projets/Dessin/Ciel' }, { path: 'Projets/Dessin/Ciel/Aube.md', text: out.created })];
fs.writeFileSync(path.join(__dirname, 'drawing-0.8.2.json'), JSON.stringify(out, null, 1));
