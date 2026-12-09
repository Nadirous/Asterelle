// Non-régression du coffre Markdown (A04.01, A04.02, A19.01, A19.05) sur le code natif réel.
import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdir, readFile, readdir, symlink, writeFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import { join } from 'node:path';
import { load, tempDir } from './helpers.mjs';

const { Vault, atomicWrite, validatePath, makeDemo } = await load('vault.mjs');
const rev = text => createHash('sha256').update(text).digest('hex');

test('validatePath refuse traversée, noms Windows réservés et caractères interdits', () => {
  for (const bad of ['../x.md', 'a/../b.md', '.obsidian/x.md', 'CON.md', 'dossier/nul.md', 'a\\b.md', 'a:b.md', 'note /x.md', 'fin./x.md', 'x.txt', '', 'a//b.md', 'note?.md']) {
    assert.throws(() => validatePath(bad), /Chemin Markdown non valide/, bad);
  }
  for (const good of ['Note.md', 'Études/Révisions été 2026.md', 'Projets/Jeux/Mon jeu/Mon jeu.md', '日本語/ノート.md']) {
    assert.equal(validatePath(good), good);
  }
  assert.equal(validatePath('Images/plan.png', false), 'Images/plan.png');
});

test('atomicWrite remplace le fichier sans laisser de fichier temporaire', async t => {
  const dir = await tempDir(t);
  const file = join(dir, 'a.md');
  await atomicWrite(file, 'un');
  await atomicWrite(file, 'deux');
  assert.equal(await readFile(file, 'utf8'), 'deux');
  assert.deepEqual((await readdir(dir)).filter(name => name.endsWith('.tmp')), []);
  await assert.rejects(atomicWrite(file, 'trois', async () => { throw new Error('vérification refusée'); }), /vérification refusée/);
  assert.equal(await readFile(file, 'utf8'), 'deux', 'un contrôle refusé ne doit pas modifier le fichier');
  assert.deepEqual((await readdir(dir)).filter(name => name.endsWith('.tmp')), []);
});

test('save crée, modifie, détecte un conflit et conserve une copie de récupération', async t => {
  const dir = await tempDir(t);
  const root = join(dir, 'coffre');
  const recovery = join(dir, 'recup');
  await mkdir(root);
  const vault = await Vault.open(root, recovery);
  const created = await vault.save('Dossier/Été.md', '# Été\n', null);
  assert.equal(created.rev, rev('# Été\n'));
  const updated = await vault.save('Dossier/Été.md', '# Été\nsuite\n', created.rev);
  assert.equal(await readFile(join(root, 'Dossier', 'Été.md'), 'utf8'), '# Été\nsuite\n');
  // Modification extérieure (autre éditeur, synchronisation) : l'ancienne révision ne doit rien écraser.
  await writeFile(join(root, 'Dossier', 'Été.md'), 'modifié ailleurs');
  const conflict = await vault.save('Dossier/Été.md', 'ma version', updated.rev);
  assert.equal(conflict.conflict, true);
  assert.equal(await readFile(join(root, 'Dossier', 'Été.md'), 'utf8'), 'modifié ailleurs');
  assert.equal(await readFile(conflict.backup, 'utf8'), 'ma version');
  // Création concurrente : un fichier apparu entre-temps n'est pas écrasé.
  await writeFile(join(root, 'Nouvelle.md'), 'déjà là');
  const race = await vault.save('Nouvelle.md', 'moi', null);
  assert.equal(race.conflict, true);
  assert.equal(await readFile(join(root, 'Nouvelle.md'), 'utf8'), 'déjà là');
});

test('save préserve BOM et fins de ligne CRLF des notes Obsidian/Windows', async t => {
  const dir = await tempDir(t);
  await writeFile(join(dir, 'crlf.md'), '﻿# Titre\r\nligne\r\n');
  const vault = await Vault.open(dir, join(dir, '..', 'recup-' + Date.now()));
  const snapshot = await vault.snapshot();
  const note = snapshot.notes.find(row => row.path === 'crlf.md');
  assert.equal(note.text, '# Titre\nligne\n', 'le texte présenté à l’éditeur est normalisé');
  await vault.save('crlf.md', '# Titre\nligne\najout\n', note.rev);
  assert.equal(await readFile(join(dir, 'crlf.md'), 'utf8'), '﻿# Titre\r\nligne\r\najout\r\n');
});

test('securePath refuse les liens symboliques et les chemins hors coffre', async t => {
  const dir = await tempDir(t);
  const root = join(dir, 'coffre');
  await mkdir(root);
  await mkdir(join(dir, 'secret'));
  await writeFile(join(dir, 'secret', 'cle.md'), 'confidentiel');
  await symlink(join(dir, 'secret'), join(root, 'lien'));
  const vault = await Vault.open(root, join(dir, 'recup'));
  await assert.rejects(vault.securePath('lien/cle.md'), /lien symbolique refusé/);
  await assert.rejects(vault.save('lien/cle.md', 'x', null), /lien symbolique refusé/);
  const snapshot = await vault.snapshot();
  assert.equal(snapshot.notes.length, 0, 'le contenu derrière un lien n’est pas indexé');
  assert.equal(await readFile(join(dir, 'secret', 'cle.md'), 'utf8'), 'confidentiel');
});

test('snapshot ignore dossiers cachés, signale les notes trop lourdes et renvoie null si rien n’a changé', async t => {
  const dir = await tempDir(t);
  await mkdir(join(dir, '.obsidian'));
  await writeFile(join(dir, '.obsidian', 'daily-notes.json'), JSON.stringify({ folder: 'Journal', format: 'YYYY-MM-DD' }));
  await writeFile(join(dir, 'a.md'), '# A\n[[b]]');
  await writeFile(join(dir, 'grosse.md'), Buffer.alloc(4_000_001, 97));
  const vault = await Vault.open(dir, join(dir, '..', 'r'));
  const first = await vault.snapshot();
  assert.deepEqual(first.notes.map(note => note.path), ['a.md']);
  assert.equal(first.warnings.length, 1);
  assert.deepEqual(first.daily, { folder: 'Journal', format: 'YYYY-MM-DD' });
  assert.equal(await vault.snapshot(first.revision), null);
});

test('relocate et trash vérifient la révision et gardent une copie', async t => {
  const dir = await tempDir(t);
  const root = join(dir, 'coffre');
  await mkdir(root);
  const vault = await Vault.open(root, join(dir, 'recup'));
  const { rev: r1 } = await vault.save('a.md', 'contenu', null);
  await assert.rejects(vault.relocate('a.md', 'A.md', r1), /casse/);
  const moved = await vault.relocate('a.md', 'Archive/b.md', r1);
  assert.equal(await readFile(join(root, 'Archive', 'b.md'), 'utf8'), 'contenu');
  assert.equal(await readFile(moved.backup, 'utf8'), 'contenu');
  await assert.rejects(vault.trash('Archive/b.md', 'f'.repeat(64), async () => {}), /a changé sur le disque/);
  const trashed = [];
  const result = await vault.trash('Archive/b.md', r1, async file => { trashed.push(file); });
  assert.equal(trashed.length, 1);
  assert.equal(await readFile(result.backup, 'utf8'), 'contenu');
});

test('le coffre de démonstration est créé une seule fois et ne réécrit pas les notes modifiées', async t => {
  const dir = await tempDir(t);
  const demo = await makeDemo(join(dir, 'Démonstration'), join(dir, 'recup'));
  const first = await demo.snapshot();
  assert.ok(first.notes.length >= 40, 'notes de démonstration présentes');
  const target = first.notes[0];
  await demo.save(target.path, 'modifié par l’utilisateur', target.rev);
  const again = await makeDemo(join(dir, 'Démonstration'), join(dir, 'recup'));
  const second = await again.snapshot();
  assert.equal(second.notes.find(note => note.path === target.path).text, 'modifié par l’utilisateur');
});
