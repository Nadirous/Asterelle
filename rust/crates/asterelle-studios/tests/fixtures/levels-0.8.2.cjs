// Régénère levels-0.8.2.json à partir du vrai bundle 0.8.2 (npm run natif:prepare d’abord) :
// node rust/crates/asterelle-studios/tests/fixtures/levels-0.8.2.cjs
const fs = require('fs');
const path = require('path');
const root = path.join(__dirname, '../../../../..');
const s = fs.readFileSync(path.join(root, 'natif/.work/app-0.8.2/dist/assets/index-3vl61-1Y.js'), 'utf8');
const a = s.indexOf('jc={ground:'), b = s.indexOf(';function Ic(', a);
const c = s.indexOf('var Mu=/^```asterelle-level'), d = s.indexOf('function Vu(', c);
// Les champs étendus (logique, sprites…) sont gardés tels quels : leurs normaliseurs sont neutralisés ici.
const code = 'const Zl=x=>x,ou=x=>x,su=x=>x,uu=x=>x,gu=x=>x,yu=x=>x,Cu=x=>x,ju=x=>x;\nvar ' + s.slice(a, b) + ';\n' + s.slice(c, d) + '\nreturn {Pu,Fu,Ru,Bu};';
const L = new Function(code)();
const out = {};
out.empty = L.Bu('# Vide\n\n', L.Pu(8, 6, 'vide-1'));
out.starter = L.Bu('# Parcours des cristaux\n', L.Fu(18, 12, 'parcours-1'));
const crlf = '# Niveau\r\n\r\nTexte\r\n\r\n```asterelle-level\r\n' + JSON.stringify(L.Pu(6, 6, 'x')) + '\r\n```\r\n';
const lv = L.Ru(crlf); lv.layers.objects[10] = 'crystal'; out.rewrite = L.Bu(crlf, lv);
out.parsed = JSON.stringify(L.Ru(out.starter));
out.bad = String(L.Ru('```asterelle-level\n{"version":1,"id":"a b","width":6,"height":6}\n```'));
const odd = JSON.parse(JSON.stringify(L.Pu(6, 6, 'o')));
odd.facings = { 7: 'up', 3: 'left' }; odd.layers.objects[3] = 'spawn';
odd.hints = { exit: ' Va  ', crystal: '', spawn: 'x'.repeat(200) }; odd.timer = 99999; odd.score = { crystal: -4, exit: '12' };
odd.links = { 28: { levelId: 'suite', entry: 3 } }; odd.layers.objects[28] = 'exit';
out.normalized = JSON.stringify(L.Ru('```asterelle-level\n' + JSON.stringify(odd) + '\n```'));
fs.writeFileSync(path.join(__dirname, 'levels-0.8.2.json'), JSON.stringify(out, null, 1));
