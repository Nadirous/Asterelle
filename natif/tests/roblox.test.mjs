// Pont local Roblox Studio (A16.02, A16.03, A16.10, A20.06).
import test from 'node:test';
import assert from 'node:assert/strict';
import { readdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { appDir, load, tempDir } from './helpers.mjs';

const { RobloxBridge } = await load('roblox-bridge.mjs');
const project = await load('roblox-project.mjs');
const scope = { root: '/coffre', path: 'Projets/Jeux Roblox/Obby/Obby.md', place: '0' };

test('robloxPlaceId accepte identifiants et liens officiels, refuse le reste', () => {
  assert.equal(project.robloxPlaceId('0'), '0');
  assert.equal(project.robloxPlaceId('https://www.roblox.com/games/1234567/Mon-jeu'), '1234567');
  assert.equal(project.robloxPlaceId('https://create.roblox.com/dashboard/creations/experiences/9/places/42/configure'), '42');
  for (const bad of ['http://www.roblox.com/games/1', 'https://evil.example/games/1', 'https://www.roblox.com:8443/games/1', '01', '-1', 'abc']) {
    assert.equal(project.robloxPlaceId(bad), null, bad);
  }
});

test('readRoblox / writeRoblox : aller-retour et préservation CRLF', () => {
  const fields = { place: '0', label: 'Test', module: 'Proto', source: 'return {}' };
  const text = project.writeRoblox('# Studio\r\n', fields);
  assert.ok(text.includes('\r\n```asterelle-roblox\r\n'));
  assert.deepEqual(project.readRoblox(text), { version: 1, ...fields });
  assert.throws(() => project.validateRoblox({ ...fields, module: '1abc' }), /nom du module/);
});

test('le pont n’écoute que 127.0.0.1 et refuse les requêtes sans code ou venant d’un navigateur', async t => {
  const dir = await tempDir(t);
  const bridge = new RobloxBridge(join(dir, 'roblox-studio.json'), () => {});
  t.after(() => bridge.shutdown());
  const state = await bridge.start(scope);
  assert.equal(state.state, 'waiting');
  const [port, token] = state.code.split('.');
  assert.equal(bridge.server.address().address, '127.0.0.1');
  const url = `http://127.0.0.1:${port}/asterelle/v1/ping`;
  const body = JSON.stringify({ place: '0', client: '11111111-1111-4111-8111-111111111111', universe: '0', name: 'Studio' });
  assert.equal((await fetch(url, { method: 'POST', body })).status, 404, 'sans code');
  assert.equal((await fetch(url, { method: 'POST', body, headers: { 'x-asterelle-link': token, origin: 'https://evil.example' } })).status, 404, 'origine navigateur');
  const ok = await fetch(url, { method: 'POST', body, headers: { 'x-asterelle-link': token } });
  assert.equal(ok.status, 200);
  assert.equal((await bridge.snapshot(scope)).state, 'paired');
  const other = JSON.stringify({ place: '0', client: '22222222-2222-4222-8222-222222222222', universe: '0' });
  assert.equal((await fetch(url, { method: 'POST', body: other, headers: { 'x-asterelle-link': token } })).status, 409, 'second Studio refusé');
});

test('un suivi Studio corrompu est mis de côté au lieu de bloquer la liaison', async t => {
  const dir = await tempDir(t);
  const file = join(dir, 'roblox-studio.json');
  await writeFile(file, '{"abc": {"title": "v1"'); // fichier tronqué (coupure de courant)
  const bridge = new RobloxBridge(file, () => {});
  t.after(() => bridge.shutdown());
  const patched = (await readFile(join(appDir, 'desktop', 'roblox-bridge.mjs'), 'utf8')).includes('corrompu-');
  if (!patched) {
    await assert.rejects(bridge.snapshot(scope), 'référence 0.7.2 : le suivi corrompu bloque la liaison');
    await assert.rejects(bridge.start(scope), 'et le blocage persiste jusqu’au redémarrage');
    return;
  }
  const state = await bridge.snapshot(scope);
  assert.equal(state.state, 'off');
  const started = await bridge.start(scope);
  assert.equal(started.state, 'waiting');
  const kept = (await readdir(dir)).find(name => name.startsWith('roblox-studio.corrompu-'));
  assert.ok(kept, 'le fichier corrompu est conservé');
  assert.equal(await readFile(join(dir, kept), 'utf8'), '{"abc": {"title": "v1"');
});
