// Régénère roblox-0.8.2.json à partir du vrai code 0.8.2 (npm run natif:prepare d’abord) :
// node rust/crates/asterelle-studios/tests/fixtures/roblox-0.8.2.cjs
// Sources : desktop/roblox-project.mjs, src/game-tests.mjs et le bundle (plugin, parcours prêt).
const fs = require('fs');
const path = require('path');
const root = path.join(__dirname, '../../../../..');
const app = path.join(root, 'natif/.work/app-0.8.2');

(async () => {
  const R = await import(path.join(app, 'desktop/roblox-project.mjs'));
  const T = await import(path.join(app, 'src/game-tests.mjs'));
  const s = fs.readFileSync(path.join(app, 'dist/assets/index-3vl61-1Y.js'), 'utf8');
  const tryIt = f => { try { return { ok: f() }; } catch (e) { return { err: e.message }; } };
  const out = { roblox: {}, tests: {} };

  // Plugin (`Qx`) et parcours prêt (`ES`, `DS`) tels que le bundle les fabrique.
  const w = e => String(e ?? '').replace(/[&<>"']/g, e => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[e]);
  const luau = fs.readFileSync(path.join(app, 'desktop/asterelle-studio.luau'), 'utf8');
  out.roblox.plugin = '<?xml version="1.0" encoding="utf-8"?>\n<roblox version="4"><External>null</External><External>nil</External><Item class="Script" referent="RBX0"><Properties><string name="Name">Asterelle Studio</string><bool name="Disabled">false</bool><ProtectedString name="Source">' + w(luau) + '</ProtectedString></Properties></Item></roblox>\n';
  const i = s.indexOf('bS=`Parcours_Asterelle`'), j = s.indexOf(';function TS(', i), k = s.indexOf('function DS(', j);
  out.roblox.starter = new Function('let ' + s.slice(i, j) + ';' + s.slice(j + 1, k) + ';return ES()')();
  const ds = s.slice(k, s.indexOf('var OS=', k));
  out.roblox.starterScenario = new Function('Lx', 'let ' + s.slice(i, j) + ';' + ds + ';return DS()')(T.scenarioFrom);

  const R0 = out.roblox;
  R0.paths = [R.robloxPath({ folder: 'Projets/Jeux Roblox/Obby' }), R.robloxPath({ folder: 'Projets/Jeux Roblox/Obby' }, '123')];
  const project = { folder: 'Projets/Jeux Roblox/Obby' };
  R0.slots = ['Projets/Jeux Roblox/Obby/Studio Roblox.md', 'Projets/Jeux Roblox/Obby/Studio Roblox - 42.md', 'Projets/Jeux Roblox/Obby/Studio Roblox - 042.md',
    'Projets/Jeux Roblox/Obby/Sous/Studio Roblox - 4.md', 'Projets/Autre/Studio Roblox - 4.md', 'Projets/Jeux Roblox/Obby/Notes.md']
    .map(p => [p, R.robloxSlot(project, p)]);
  R0.places = ['0', ' 42 ', '012', 'https://www.roblox.com/games/123456/Mon-jeu', 'https://roblox.com/games/9', 'http://www.roblox.com/games/1',
    'https://www.roblox.com:8443/games/1', 'https://www.roblox.com:443/games/3', 'https://user@www.roblox.com/games/1',
    'https://create.roblox.com/dashboard/creations/experiences/77/places/88/configure', 'https://evil.com/games/1', 'https://WWW.ROBLOX.COM/games/5',
    '', 'abc', '123456789012345678901', '12345678901234567890', 'https://www.roblox.com/games/0', 'https://www.roblox.com/games/12?x=1#y']
    .map(p => [p, R.robloxPlaceId(p)]);
  R0.names = ['Prototype', '1abc', 'a_b9', 'é', 'x'.repeat(48), 'x'.repeat(49), ''].map(n => [n, R.robloxModuleName(n)]);
  R0.versions = ['', '   ', 'Premier parcours', 'x'.repeat(72), 'x'.repeat(73)].map(n => [n, R.robloxVersionName(n)]);
  const base = R.defaultRoblox();
  R0.validate = [
    base,
    { ...base, place: 'https://www.roblox.com/games/99', label: '  Ma place  ' },
    { ...base, place: 'nope' },
    { ...base, label: '  ' },
    { ...base, label: 'a\nb' },
    { ...base, label: 'x'.repeat(73) },
    { ...base, module: '9' },
    { ...base, source: '   ' },
    { ...base, source: 'x'.repeat(60001) },
    { ...base, place: 7 },
  ].map(f => [f, tryIt(() => R.validateRoblox(f))]);
  const block = data => '# Place\n\n```asterelle-roblox\n' + data + '\n```\n';
  R0.read = ['# Place\n', block(JSON.stringify({ version: 1, place: '5', label: 'Test', module: 'M', source: 'return 1' })),
    block('{abîmé'), block(JSON.stringify({ ...base, version: 2 })), block(JSON.stringify({ ...base, place: 12 })),
    block(JSON.stringify({ ...base, module: 5 })), '# P\r\n\r\n```asterelle-roblox\r\n' + JSON.stringify(base) + '\r\n```\r\n']
    .map(t => [t, tryIt(() => R.readRoblox(t))]);
  const fields = { ...base, place: '77', label: 'Place B' };
  R0.write = ['# T', '# T\n', block(JSON.stringify(base)) + 'Suite\n', '# T\r\nLigne\r\n', '# T\r\n\r\n```asterelle-roblox\r\n{}\r\n```\r\nFin\r\n']
    .map(t => [t, R.writeRoblox(t, fields)]);
  R0.writeFields = fields;

  // Essais du jeu.
  const T0 = out.tests;
  T0.path = T.gameTestsPath(project);
  T0.fresh = T.freshTests();
  T0.keys = ['  Élan ', 'CAFÉ', 'Œuvre'].map(k => [k, T.termKey(k)]);
  T0.groups = [
    { id: 'g1', name: ' Classe ', version: ' 0.3 ', code: 'abc234', used: '', notes: 'n' },
    { id: 'g2', name: 'B', version: '1', code: 'ABC1', used: '' },
    { id: 'g3', name: 'B', version: '1', code: 'ABCDEF', used: 'xyz' },
    { id: 'g4', name: '', version: '1', code: 'ABCDEF' },
    { id: 'g5', name: 'N', version: '', code: 'ABCDEF', used: 'ZZZZZZ' },
  ].map(f => [f, tryIt(() => T.groupFrom(f))]);
  const groups = [T.groupFrom({ id: 'g1', name: 'Classe', version: '0.3', code: 'ABC234' })];
  const when = '2026-03-02T10:15:00.000Z';
  T0.reportGroups = groups;
  T0.reports = [
    { id: 'r1', type: 'bug', scene: 'Niveau 1', version: '0.3', steps: 'Sauter', expected: 'Atterrir', body: 'Tombe', minute: '12:30', tags: 'saut, saut ,chute', when },
    { id: 'r2', type: 'bug', scene: 'Niveau 1', steps: 'x', expected: 'y', body: 'z', when },
    { id: 'r3', type: 'feedback', scene: 'Niveau 2', moment: 'Boss', player: 'Lina', body: 'Trop dur', tags: 'difficulté,Boss,a,b,c,d,e,f,g', minute: '4 min', when },
    { id: 'r4', type: 'feedback', scene: 'Niveau 2', body: 'x', when },
    { id: 'r5', type: 'nope', scene: 'x', body: 'y', when },
    { id: 'r6', type: 'success', scene: 'x', body: 'y', group: 'zz', when },
    { id: 'r7', type: 'success', scene: '', body: 'y', when },
    { id: 'r8', type: 'hesitation', scene: 'x', body: '', when },
    { id: 'r9', type: 'workaround', scene: 'x', body: 'y', group: 'g1', minute: '25:00', when: '2026-03-02' },
  ].map(f => [f, tryIt(() => T.reportFrom(f, { groups }))]);
  T0.terms = [
    { id: 't1', title: ' Élan ', definition: 'Saut long', aliases: 'saut, bond,saut' },
    { id: 't2', title: '', definition: 'x' },
    { id: 't3', title: 'x', definition: '' },
  ].map(f => [f, tryIt(() => T.termFrom(f))]);
  T0.plans = [
    { id: 'p1', scene: 'Niveau 1', discover: '5', practice: 10, finish: '0', notes: 'n' },
    { id: 'p2', scene: 'Niveau 1', discover: '1.5', practice: 10, finish: 0 },
    { id: 'p3', scene: 'Niveau 1', discover: '400', practice: 10, finish: 0 },
    { id: 'p4', scene: '', discover: 1, practice: 1, finish: 1 },
  ].map(f => [f, tryIt(() => T.planFrom(f))]);
  T0.checks = ['', '+ Décor/Porte\n- Décor/Mur\n\nCoffre', 'a\nb\nc\nd\ne\nf\ng', '+ a//b', '+ ' + 'x'.repeat(81), '+ a\u200bb']
    .map(v => [v, tryIt(() => T.studioChecks(v))]);
  T0.replays = [
    { platform: 'any', commands: [] },
    { platform: 'mobile', players: '2', commands: [{ action: 'walk', player: 1, seconds: '1.5', path: 'Décor/Porte' }, { action: 'jump', player: 0, seconds: 0.25 }] },
    { platform: 'pc', commands: [] },
    { platform: 'any', players: 5, commands: [] },
    { platform: 'any', commands: [{ action: 'wait', player: 2, seconds: 1 }] },
    { platform: 'any', commands: [{ action: 'wait', player: 1, seconds: 7 }] },
    { platform: 'any', commands: Array(7).fill({ action: 'wait', player: 1, seconds: 1 }) },
    { platform: 'any', commands: [{ action: 'walk', player: 1, seconds: 1 }] },
  ].map(f => [f, tryIt(() => T.studioReplay(f))]);
  T0.scenarios = [
    { id: 's1', name: 'Départ', place: 'Obby', version: '0.3', steps: 'Lancer\r\n\r\nSauter', expected: 'Arriver', result: 'passed', observed: 'ok', studio: '+ Décor/Porte' },
    { id: 's2', name: 'Rejeu', place: 'Obby', steps: 'a', expected: 'b', result: 'pending', replay: { platform: 'any', commands: [{ action: 'jump', player: 1, seconds: 1 }] } },
    { id: 's3', name: 'Rejeu vide', place: 'Obby', steps: 'a', expected: 'b', result: 'pending', replay: { platform: 'any', commands: [] } },
    { id: 's4', name: 'x', place: 'y', steps: '', expected: 'b', result: 'pending' },
    { id: 's5', name: 'x', place: 'y', steps: 'a', expected: 'b', result: 'won' },
    { id: 's6', name: '', place: 'y', steps: 'a', expected: 'b', result: 'failed' },
    { id: 's7', name: 'x', place: '', steps: 'a', expected: 'b', result: 'failed' },
    { id: 's8', name: 'x', place: 'y', steps: 'a', expected: '', result: 'failed' },
  ].map(f => [f, tryIt(() => T.scenarioFrom(f))]);
  T0.activity = [
    { id: 'a1', date: '2026-03-02', version: '0.3', scene: 'Niveau 1', started: '40', continued: '31', source: 'Analytics' },
    { id: 'a2', date: '2026-02-30', version: '0.3', scene: 'Niveau 1', started: 4, continued: 3 },
    { id: 'a3', date: 'hier', version: '0.3', scene: 'Niveau 1', started: 4, continued: 3 },
    { id: 'a4', date: '2026-03-02', version: '0.3', scene: 'Niveau 1', started: '', continued: 3 },
    { id: 'a5', date: '2026-03-02', version: '0.3', scene: 'Niveau 1', started: 4, continued: 5 },
    { id: 'a6', date: '2026-03-02', version: '', scene: 'Niveau 1', started: 4, continued: 3 },
  ].map(f => [f, tryIt(() => T.activityFrom(f))]);

  const book = {
    version: 1,
    groups: [{ id: 'g1', name: 'Classe', version: '0.3', code: 'ABC234', used: 'XYZ789' }, { id: 'g2', name: 'Club', version: '0.4', code: 'XYZ789' }],
    reports: [
      { id: 'r1', type: 'feedback', scene: 'Niveau 2', moment: 'Boss', player: 'Lina', group: 'g1', body: 'Trop dur', tags: ['Difficulté', 'boss'], when },
      { id: 'r2', type: 'feedback', scene: 'Niveau 3', moment: 'Boss', player: 'Hugo', version: '0.3', body: 'Dur', tags: ['difficulte', 'Caméra'], when },
      { id: 'r3', type: 'feedback', scene: 'Niveau 2', moment: 'Fin', player: 'lina', version: '0.3', body: 'Bien', tags: ['élan'], when },
      { id: 'r4', type: 'bug', scene: 'Niveau 2', version: '0.4', steps: 'a', expected: 'b', body: 'c', when },
    ],
    terms: [{ id: 't1', title: 'Difficulté', definition: 'Effort', aliases: ['dur'] }, { id: 't2', title: 'Saut', definition: 'x', aliases: ['élan'] }],
    plans: [{ id: 'p1', scene: 'Niveau 1', discover: 5, practice: 10, finish: 2 }],
    scenarios: [{ id: 's1', name: 'Départ', place: 'Obby', steps: ['Lancer', 'Sauter'], expected: 'Arriver', result: 'failed', studio: [{ path: ['Décor', 'Porte'], absent: false }, { path: ['Mur'], absent: true }],
      replay: { platform: 'mobile', players: 2, commands: [{ action: 'walk', player: 2, seconds: 2, path: ['Décor', 'Porte'] }] } }],
    activity: [{ id: 'a1', date: '2026-03-02', version: '0.3', scene: 'niveau 2', started: 40, continued: 31 }],
    interview: '  Questions  ',
    extra: true,
  };
  const fenced = t => '# Essais du jeu\n\n```asterelle-game-tests\n' + t + '\n```\n';
  T0.book = book;
  T0.read = [
    '# Essais du jeu\n',
    fenced(JSON.stringify(book)),
    fenced('{abîmé'),
    fenced(JSON.stringify({ ...book, version: 2 })),
    fenced(JSON.stringify({ ...book, groups: [book.groups[0], book.groups[0]] })),
    fenced(JSON.stringify({ ...book, scenarios: undefined, activity: undefined })),
    fenced(JSON.stringify({ ...book, reports: [{ ...book.reports[0], tags: 'x' }] })),
    fenced(JSON.stringify({ ...book, terms: [{ ...book.terms[0], id: '' }] })),
  ].map(t => [t, tryIt(() => T.readTests(t))]);
  const read = T.readTests(fenced(JSON.stringify(book)));
  T0.write = ['# Essais du jeu', '# Essais du jeu\n', fenced('{}') + 'Suite\n', '# E\r\nLigne\r\n'].map(t => [t, T.writeTests(t, read)]);
  T0.themes = T.feedbackThemes(read);
  T0.feedback = T.activityFeedback(read.activity[0], read);
  T0.actual = read.groups.map(g => T.actualVersion(g, read.groups));

  fs.writeFileSync(path.join(__dirname, 'roblox-0.8.2.json'), JSON.stringify(out, null, 1) + '\n');
})();
