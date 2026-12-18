// Régénère montage-0.8.2.json à partir du vrai bundle 0.8.2 (npm run natif:prepare d’abord) :
// node rust/crates/asterelle-studios/tests/fixtures/montage-0.8.2.cjs
const fs = require('fs');
const path = require('path');
const root = path.join(__dirname, '../../../../..');
const s = fs.readFileSync(path.join(root, 'natif/.work/app-0.8.2/dist/assets/index-3vl61-1Y.js'), 'utf8');
const a = s.indexOf('var jD=/^```asterelle-montage'), b = s.indexOf('var $D=e=>', a);
// Préparation du tournage et album photo restent hors de ce portage : gardés tels quels.
const prelude = 'const yD=x=>x,ED=x=>x;\n';
const M = new Function(prelude + s.slice(a, b) + '\nreturn {PD,RD,BD,VD,HD,UD,WD,GD,KD,qD,JD,ZD,QD};')();
const tryIt = f => { try { return { ok: f() }; } catch (e) { return { err: e.message }; } };
const out = {};
out.path = M.PD({ folder: 'Projets/Montage vidéo/Clip' });
out.seconds = ['12.5', ' 3 ', 0, '86400', '86401', '-1', 'abc', '', '1.0004'].map(v => tryIt(() => M.RD(v)));
out.times = [0, 999, 61001, 3600000 + 2 * 60000 + 3004, 86400000].map(M.qD);
out.empty = M.GD('# Montage\n');
const book = {
  version: 1,
  shots: [{ id: 'p1', title: '  Plan large\nde la scène ', length: 5000, place: 'Toit', keywords: 'aube, ville' }, { id: 'p2', title: 'Gros plan', length: 2000 }],
  markers: [{ id: 'm2', title: 'Refrain', at: 45000 }, { id: 'm1', title: 'Intro <début> & co', at: 0 }],
  cuts: [{ id: 'c1', title: 'Début', start: 0, end: 10000, variant: 'A' }, { id: 'c2', title: 'Fin', start: 20000, end: 30000, variant: 'X' }],
  subtitles: [{ id: 's1', title: 'Bonjour', start: 1000, end: 4000 }, { id: 's2', title: 'Au revoir', start: 21000, end: 25000 }, { id: 's3', title: 'Hors coupe', start: 15000, end: 16000 }],
};
const text = '# Montage\r\n\r\n```asterelle-montage\r\n' + JSON.stringify(book) + '\r\n```\r\n';
out.parsed = JSON.stringify(M.GD(text));
const parsed = M.GD(text);
parsed.markers.push(M.BD({ id: 'm3', title: 'Pont', at: 60000 }, 'markers'));
out.written = M.KD(text, parsed);
out.appended = M.KD('# Montage\n', parsed);
out.chapters = M.JD(parsed.markers, 90000);
out.chapterErrors = [tryIt(() => M.JD([], 1000)), tryIt(() => M.JD(parsed.markers, 50000))];
out.cutsA = M.HD(parsed, 'A', 60000);
out.cutsNone = M.HD({ ...parsed, cuts: [] }, 'A', 60000);
out.cutErrors = [tryIt(() => M.HD(parsed, 'B', 60000)), tryIt(() => M.HD(parsed, 'A', 5000))];
out.total = M.UD(M.HD(parsed, 'A', 60000));
out.subtitles = M.WD(parsed.subtitles, parsed.cuts);
out.subtitleErrors = [tryIt(() => M.WD([], parsed.cuts)), tryIt(() => M.WD([parsed.subtitles[2]], parsed.cuts))];
out.bad = ['```asterelle-montage\n{"version":2,"shots":[],"markers":[]}\n```', '```asterelle-montage\n{abc\n```',
  '```asterelle-montage\n{"version":1,"shots":[],"markers":[{"id":"a","title":"x","at":1},{"id":"b","title":"y","at":1}]}\n```',
  '```asterelle-montage\n{"version":1,"shots":[{"id":"a","title":"x","length":0}],"markers":[]}\n```',
  '```asterelle-montage\n{"version":1,"shots":[],"markers":[],"cuts":[{"id":"a","title":"x","start":5,"end":5}]}\n```'].map(t => tryIt(() => M.GD(t)));
out.shotErrors = [tryIt(() => M.BD({ id: 'a', title: ' ' }, 'shots')), tryIt(() => M.BD({ id: 'a', title: 'x', length: 1.5 }, 'shots')),
  tryIt(() => M.VD({ id: 'a', title: 'x', start: 4, end: 2 }, 'cuts'))];
const srt = '\ufeff1\r\n00:00:01,000 --> 00:00:02,500\r\nBonjour <i>à tous</i>\r\n\r\nNOTE rien\r\n00:00:09.000 --> 00:00:10.000\r\nignoré\r\n\r\n2\r\n00:03.000 --> 00:04.000 align:start\r\nDeuxième\r\nligne\r\n\r\n3\r\n00:00:05,000 --> 00:00:05,000\r\nvide\r\n';
out.transcript = M.ZD(srt);
out.transcriptError = tryIt(() => M.ZD('pas de temps'));
let n = 0;
const ids = () => 'x' + (++n);
out.removed = M.QD(M.HD(parsed, 'A', 60000), [{ start: 2000, end: 3000 }, { start: 2500, end: 4000 }, { start: 9000, end: 12000 }], 'A', ids);
out.removeErrors = [tryIt(() => M.QD(parsed.cuts, [], 'A', ids)), tryIt(() => M.QD([parsed.cuts[0]], [{ start: 50000, end: 51000 }], 'A', ids))];
fs.writeFileSync(path.join(__dirname, 'montage-0.8.2.json'), JSON.stringify(out, null, 1));
