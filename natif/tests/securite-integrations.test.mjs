// Surfaces réseau locales et intégrations (A11.05, A11.07, A13.02, A14.08, A16.09, A19.05–A19.07, A10.08).
import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { load, tempDir } from './helpers.mjs';

const { TeamSharing } = await load('team-sharing.mjs');
const { Vault } = await load('vault.mjs');
const { streamChat, testProvider } = await load('providers.mjs');
const { discordWebhook } = await load('discord-release.mjs');
const { validClaudeOptions, defaultClaudeOptions, claudeProfiles } = await load('claude-options.mjs');
const { desktopCalendarClient } = await load('calendar-oauth.mjs');
const { startAgentReceiver, observerHooks } = await load('agent-monitor.mjs');
const { ClaudeDesk } = await load('claude-desk.mjs');
const { ProjectSnapshots, verifyTransfer } = await load('project-snapshots.mjs');

async function sharedVault(t) {
  const dir = await tempDir(t);
  const root = join(dir, 'Coffre');
  await mkdir(join(root, 'Projets', 'Libre', 'Atelier'), { recursive: true });
  await writeFile(join(root, 'Projets', 'Libre', 'Atelier', 'Atelier.md'), '# Atelier');
  await writeFile(join(root, 'Projets', 'Libre', 'Atelier', 'Idées.md'), 'idées');
  await writeFile(join(root, 'Privé.md'), 'hors partage');
  const target = await Vault.open(root, join(dir, 'recup'));
  return { root, target, scope: { target, folder: 'Projets/Libre/Atelier' } };
}

test('partage d’équipe : chiffré, limité au projet, rôle lecture respecté, message forgé refusé', async t => {
  const { root, scope } = await sharedVault(t);
  const host = new TeamSharing(), guest = new TeamSharing();
  t.after(() => { host.shutdown(); guest.shutdown(); });
  const expires = new Date(Date.now() + 3600_000).toISOString();
  const { invitation } = await host.invite(scope, { host: '127.0.0.1', role: 'reader', title: 'Relecture', expires });
  const joined = await guest.join(invitation);
  assert.deepEqual(joined.notes.map(note => note.path).sort(), ['Atelier.md', 'Idées.md']);
  const read = await guest.remote(joined.handle, 'read', { path: 'Idées.md' });
  assert.equal(read.text, 'idées');
  await assert.rejects(guest.remote(joined.handle, 'read', { path: '../../../Privé.md' }), /Chemin Markdown non valide/);
  await assert.rejects(guest.remote(joined.handle, 'save', { path: 'Idées.md', text: 'piratage', rev: read.rev }), /accès en lecture/);
  assert.equal(await readFile(join(root, 'Projets', 'Libre', 'Atelier', 'Idées.md'), 'utf8'), 'idées');
  // Sans la clé de l'invitation, le serveur refuse tout.
  const forged = await fetch(invitation.url, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ n: 'A'.repeat(16), t: 'A'.repeat(22), d: 'AA' }) });
  assert.equal(forged.status, 403);
  // Une invitation expirée ou d'un réseau public est refusée à l'ouverture.
  await assert.rejects(guest.join({ ...invitation, expires: Date.now() - 1 }), /invalide ou expiré/);
  await assert.rejects(guest.join({ ...invitation, url: invitation.url.replace('127.0.0.1', '8.8.8.8') }), /réseau privé/);
});

test('partage d’équipe : un éditeur modifie avec contrôle de révision', async t => {
  const { root, scope } = await sharedVault(t);
  const host = new TeamSharing(), guest = new TeamSharing();
  t.after(() => { host.shutdown(); guest.shutdown(); });
  const { invitation } = await host.invite(scope, { host: '127.0.0.1', role: 'editor', title: 'Équipe', expires: new Date(Date.now() + 3600_000).toISOString() });
  const { handle } = await guest.join(invitation);
  const note = await guest.remote(handle, 'read', { path: 'Idées.md' });
  await guest.remote(handle, 'save', { path: 'Idées.md', text: 'idées + ajout', rev: note.rev });
  assert.equal(await readFile(join(root, 'Projets', 'Libre', 'Atelier', 'Idées.md'), 'utf8'), 'idées + ajout');
  await assert.rejects(guest.remote(handle, 'save', { path: 'Idées.md', text: 'écrasement', rev: note.rev }), /a changé/);
});

test('observateur Claude Code : jeton obligatoire, origine navigateur refusée, écoute locale', async t => {
  const events = [];
  const token = 'a'.repeat(64);
  const server = await startAgentReceiver({ port: 0, token, accept: event => events.push(event) });
  t.after(() => server.close());
  const { port, address } = server.address();
  assert.equal(address, '127.0.0.1');
  const url = `http://127.0.0.1:${port}/claude-code/events`;
  assert.equal((await fetch(url, { method: 'POST', body: '{}' })).status, 404);
  assert.equal((await fetch(url, { method: 'POST', body: '{}', headers: { Authorization: 'Bearer ' + token, Origin: 'https://site.example' } })).status, 404);
  assert.equal((await fetch(url, { method: 'POST', body: '{"hook_event_name":"Stop"}', headers: { Authorization: 'Bearer ' + token } })).status, 204);
  assert.equal(events.length, 1);
  const hooks = observerHooks(port, token);
  assert.ok(Object.values(hooks.hooks).every(entry => entry[0].hooks[0].url.startsWith('http://127.0.0.1:')));
});

test('Claude Code : budget Éco 0,25 USD par défaut, bornes 0,05–10 USD, profils connus seulement', () => {
  assert.deepEqual({ ...defaultClaudeOptions }, { profile: 'eco', budget: 0.25, team: false });
  assert.equal(claudeProfiles.eco.model, 'haiku');
  assert.ok(validClaudeOptions(defaultClaudeOptions));
  for (const bad of [{ profile: 'eco', budget: 0.01, team: false }, { profile: 'eco', budget: 11, team: false }, { profile: 'max', budget: 1, team: false }, { profile: 'eco', budget: NaN, team: false }, null]) {
    assert.ok(!validClaudeOptions(bad), JSON.stringify(bad));
  }
});

test('Claude Code : chaque outil attend une décision explicite, l’interruption refuse les demandes en attente', async t => {
  const dir = await tempDir(t);
  const monitor = { plugin: dir, connect: async () => ({ state: 'listening' }) };
  let options;
  const fakeQuery = ({ prompt, options: received }) => {
    options = received;
    const queue = [];
    return {
      async *[Symbol.asyncIterator]() { for await (const message of prompt) { queue.push(message); yield { type: 'result', is_error: false, result: 'fait', total_cost_usd: 0.01 }; } },
      interrupt: async () => {}, close: () => {},
    };
  };
  const desk = new ClaudeDesk(monitor, () => {}, { openQuery: fakeQuery, executable: async () => '/usr/bin/claude' });
  await desk.choose(dir);
  await desk.send('Bonjour', defaultClaudeOptions);
  assert.equal(options.permissionMode, 'default');
  assert.equal(options.maxBudgetUsd, 0.25);
  assert.deepEqual(options.disallowedTools, ['Agent', 'Task', 'TeamCreate']);
  // Le contrôle d'outil ne s'autorise jamais lui-même : il attend decide().
  desk.state = 'working';
  const pending = options.canUseTool('Bash', { command: 'rm -rf build' }, {});
  const [request] = desk.snapshot().requests;
  assert.equal(request.tool, 'Bash');
  desk.decide(request.id, false);
  assert.equal((await pending).behavior, 'deny');
  const second = options.canUseTool('Write', { file_path: 'a.txt' }, {});
  await desk.interrupt();
  assert.equal((await second).behavior, 'deny');
  desk.close();
});

test('fournisseurs IA : flux SSE Anthropic/OpenAI et NDJSON Ollama décodés, erreurs HTTP explicites', async () => {
  const stream = chunks => ({ ok: true, body: (async function* () { for (const c of chunks) yield Buffer.from(c); })() });
  const anthropic = [];
  await streamChat({ id: 'anthropic', model: 'claude', messages: [{ role: 'user', content: 'Salut' }], key: 'k', onText: t => anthropic.push(t) },
    async () => stream(['event: content_block_delta\ndata: {"type":"content_block_delta","delta":{"text":"Bon"}}\n\n', 'data: {"type":"content_block_delta","delta":{"text":"jour"}}\n\n']));
  assert.equal(anthropic.join(''), 'Bonjour');
  const openai = [];
  await streamChat({ id: 'openai', model: 'gpt', messages: [{ role: 'user', content: 'x' }], key: 'k', onText: t => openai.push(t) },
    async () => stream(['data: {"choices":[{"delta":{"content":"é"}}]}\n\ndata: [DONE]\n\n']));
  assert.equal(openai.join(''), 'é');
  const ollama = [];
  await streamChat({ id: 'ollama', model: 'llama', messages: [{ role: 'user', content: 'x' }], key: '', onText: t => ollama.push(t) },
    async () => stream(['{"message":{"content":"a"}}\n{"message":{"content":"b"}}\n']));
  assert.equal(ollama.join(''), 'ab');
  await assert.rejects(streamChat({ id: 'openai', model: '', messages: [{ role: 'user', content: 'x' }], onText() {} }, async () => stream([])), /Sélectionne(z)? un modèle/);
  await assert.rejects(testProvider('openai', 'k', async () => ({ ok: false, status: 401 })), /code HTTP 401/);
  await assert.rejects(testProvider('inconnu', 'k'), /Fournisseur inconnu/);
});

test('Discord : seules les URL de webhook officielles sont acceptées', () => {
  const id = '1'.repeat(18), secret = 'a'.repeat(68);
  assert.equal(discordWebhook(`https://discord.com/api/webhooks/${id}/${secret}`).hostname, 'discord.com');
  for (const bad of [`http://discord.com/api/webhooks/${id}/${secret}`, `https://discord.evil.com/api/webhooks/${id}/${secret}`, `https://discord.com/api/webhooks/${id}/${secret}?x=1`, 'javascript:alert(1)']) {
    assert.throws(() => discordWebhook(bad), /webhook/);
  }
});

test('Google Agenda : seul un client OAuth « Application de bureau » est accepté', () => {
  assert.ok(desktopCalendarClient({ installed: { client_id: 'abc-123.apps.googleusercontent.com', client_secret: 'secret' } }));
  assert.throws(() => desktopCalendarClient({ web: { client_id: 'abc.apps.googleusercontent.com', client_secret: 'secret' } }), /Application de bureau/);
  assert.throws(() => desktopCalendarClient({ installed: { client_id: 'abc.evil.com', client_secret: 'secret' } }), /Application de bureau/);
});

test('versions de projet : point de retour, comparaison, restauration avec copie préalable, transfert vérifié', async t => {
  const dir = await tempDir(t);
  const root = join(dir, 'Coffre');
  const folder = 'Projets/Jeux/Obby';
  await mkdir(join(root, ...folder.split('/'), 'Scripts'), { recursive: true });
  await writeFile(join(root, ...folder.split('/'), 'Obby.md'), '# Obby');
  await writeFile(join(root, ...folder.split('/'), 'Scripts', 'main.luau'), 'print("v1")');
  const target = await Vault.open(root, join(dir, 'recup'));
  const scope = { target, folder, project: join(root, ...folder.split('/'), 'Obby.md') };
  const snapshots = new ProjectSnapshots(join(dir, 'Versions'));
  const [version] = await snapshots.create(scope, 'Playtest 1', 'test');
  assert.equal(version.count, 2);
  await writeFile(join(root, ...folder.split('/'), 'Scripts', 'main.luau'), 'print("v2")');
  const changes = await snapshots.compare(scope, version.id);
  const changed = changes.find(row => row.state === 'changed');
  assert.equal(changed.file, folder + '/Scripts/main.luau');
  const restored = await snapshots.restore(scope, version.id, [{ file: changed.file, currentHash: changed.after.hash }]);
  assert.equal(restored.restored, 1);
  assert.equal(await readFile(join(root, ...folder.split('/'), 'Scripts', 'main.luau'), 'utf8'), 'print("v1")');
  const list = await snapshots.list(scope);
  assert.ok(list.some(row => row.kind === 'recovery'), 'la version courante a été conservée avant restauration');
  // Une comparaison périmée ne peut pas écraser une modification plus récente.
  await writeFile(join(root, ...folder.split('/'), 'Scripts', 'main.luau'), 'print("v3")');
  await assert.rejects(snapshots.restore(scope, version.id, [{ file: changed.file, currentHash: changed.after.hash }]), /a changé depuis la comparaison/);
  // Export portable puis vérification du dossier reçu sur un autre PC.
  const { manifest, files } = await snapshots.portable(scope, version.id);
  const received = join(dir, 'Reçu');
  for (const file of files) {
    const path = join(received, 'Projet', ...file.path.split('/'));
    await mkdir(join(path, '..'), { recursive: true });
    await writeFile(path, file.data);
  }
  await writeFile(join(received, 'Manifeste Asterelle.json'), JSON.stringify(manifest));
  assert.deepEqual((await verifyTransfer(received)).problems, []);
  await writeFile(join(received, 'Projet', 'Scripts', 'main.luau'), 'altéré');
  assert.deepEqual((await verifyTransfer(received)).problems, [{ path: 'Scripts/main.luau', kind: 'changed' }]);
});
