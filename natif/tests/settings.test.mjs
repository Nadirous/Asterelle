// A19.02 / A20.06 — un settings.json corrompu ne doit jamais être perdu silencieusement.
// Avant correctif (0.7.2) : JSON invalide → réglages remis à zéro puis fichier écrasé à la prochaine écriture
// (clés API chiffrées, coffre ouvert, sauvegardes, raccourci perdus). Démontré par le test « référence ».
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile, readdir, writeFile, mkdir } from 'node:fs/promises';
import { join } from 'node:path';
import { appDir, hasFile, load, tempDir } from './helpers.mjs';

const patched = hasFile('settings-store.mjs');

test('référence 0.7.2 : main.mjs avalait l’erreur de lecture des réglages', { skip: patched && 'version corrigée' }, async () => {
  const main = await readFile(join(appDir, 'desktop', 'main.mjs'), 'utf8');
  assert.match(main, /try \{ settings = JSON\.parse\(await readFile\(settingsFile,'utf8'\)\); \} catch \{ settings = \{\}; \}/);
});

test('loadSettings : fichier absent → réglages vides sans alerte', { skip: !patched && 'correctif 0002 absent' }, async t => {
  const { loadSettings } = await load('settings-store.mjs');
  const dir = await tempDir(t);
  assert.deepEqual(await loadSettings(join(dir, 'settings.json'), dir), { settings: {}, problem: null });
});

test('loadSettings : JSON valide (avec BOM) chargé tel quel', { skip: !patched && 'correctif 0002 absent' }, async t => {
  const { loadSettings } = await load('settings-store.mjs');
  const dir = await tempDir(t);
  const file = join(dir, 'settings.json');
  await writeFile(file, '\uFEFF' + JSON.stringify({ root: 'C:\\Notes', shortcut: 'CommandOrControl+Alt+N' }));
  const { settings, problem } = await loadSettings(file, dir);
  assert.equal(problem, null);
  assert.equal(settings.root, 'C:\\Notes');
});

for (const [label, content] of [['tronqué', '{"root":"C:\\\\Notes","tokens":{"openai":"AAA'], ['null', 'null'], ['tableau', '[]'], ['vide', '']]) {
  test(`loadSettings : contenu ${label} → copie intacte conservée, démarrage avec réglages par défaut`, { skip: !patched && 'correctif 0002 absent' }, async t => {
    const { loadSettings } = await load('settings-store.mjs');
    const dir = await tempDir(t);
    const file = join(dir, 'settings.json');
    await writeFile(file, content);
    const { settings, problem } = await loadSettings(file, dir);
    assert.deepEqual(settings, {});
    assert.equal(problem.locked, false);
    assert.equal(problem.reason, 'contenu');
    assert.equal(await readFile(problem.copy, 'utf8'), content, 'la copie est identique octet pour octet');
    assert.match(problem.copy, /settings\.corrompu-.+\.json$/);
  });
}

test('loadSettings : fichier illisible et copie impossible → écritures verrouillées', { skip: !patched && 'correctif 0002 absent' }, async t => {
  const { loadSettings } = await load('settings-store.mjs');
  const dir = await tempDir(t);
  const file = join(dir, 'settings.json');
  await mkdir(file); // un dossier à la place du fichier : lecture EISDIR, copie impossible
  const { settings, problem } = await loadSettings(file, dir);
  assert.deepEqual(settings, {});
  assert.equal(problem.locked, true);
  assert.equal(problem.copy, '');
  assert.deepEqual((await readdir(dir)).filter(name => name.includes('corrompu')), []);
});

test('main.mjs refuse d’écrire les réglages quand la copie de sécurité a échoué', { skip: !patched && 'correctif 0002 absent' }, async () => {
  const main = await readFile(join(appDir, 'desktop', 'main.mjs'), 'utf8');
  assert.match(main, /if \(settingsProblem\?\.locked\) \{/);
  assert.match(main, /loadSettings\(settingsFile,data\)/);
  assert.match(main, /reportSettingsProblem\(\);/);
});
