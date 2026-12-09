// Sauvegardes chiffrées (A19.02, A19.04, A20.03, A20.06).
import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdir, readFile, readdir, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { load, tempDir } from './helpers.mjs';

const backupsModule = await load('encrypted-backups.mjs');
const { backupKey, sealBackup, readBackup, restoreBackupFolder, backupDestination, EncryptedBackups } = backupsModule;
const { Vault } = await load('vault.mjs');
const patched = typeof backupsModule.backupNotes === 'function';

test('chiffrement AES-GCM : aller-retour, phrase erronée et altération détectées', async () => {
  const material = backupKey('phrase secrète longue');
  const sealed = await sealBackup({ name: 'Coffre', notes: [{ path: 'a.md', text: 'Été ✨' }, { path: 'D/b.md', text: 'b' }] }, material);
  assert.ok(!sealed.includes(Buffer.from('Été')), 'le contenu n’apparaît pas en clair');
  const content = await readBackup(sealed, 'phrase secrète longue');
  assert.deepEqual(content.notes.map(note => note.text), ['Été ✨', 'b']);
  await assert.rejects(readBackup(sealed, 'mauvaise phrase !!'), /incorrecte ou la sauvegarde a été modifiée/);
  const tampered = Buffer.from(sealed);
  tampered[tampered.length - 1] ^= 1;
  await assert.rejects(readBackup(tampered, 'phrase secrète longue'), /modifiée/);
  assert.throws(() => backupKey('court'), /10 caractères/);
});

test('restauration dans un nouveau dossier, sans écraser l’existant', async t => {
  const dir = await tempDir(t);
  const sealed = await sealBackup({ name: 'C', notes: [{ path: 'Études/x.md', text: 'x' }] }, backupKey('phrase secrète longue'));
  const result = await restoreBackupFolder(dir, sealed, 'phrase secrète longue');
  assert.equal(result.notes, 1);
  assert.equal(await readFile(join(result.folder, 'Études', 'x.md'), 'utf8'), 'x');
});

test('une sauvegarde forgée avec un chemin de traversée est refusée', async () => {
  // Simule une archive malveillante chiffrée avec la bonne clé mais un chemin « ../ ».
  const material = backupKey('phrase secrète longue');
  const { createCipheriv, randomBytes } = await import('node:crypto');
  const { gzipSync } = await import('node:zlib');
  const magic = Buffer.from('ASTRBACK1');
  const payload = gzipSync(Buffer.from(JSON.stringify({ version: 1, notes: [{ path: '../evade.md', text: 'x' }] })));
  const nonce = randomBytes(12), cipher = createCipheriv('aes-256-gcm', material.key, nonce);
  cipher.setAAD(magic);
  const body = Buffer.concat([cipher.update(payload), cipher.final()]);
  const forged = Buffer.concat([magic, material.salt, nonce, cipher.getAuthTag(), body]);
  await assert.rejects(readBackup(forged, 'phrase secrète longue'), /Chemin Markdown non valide/);
});

test('le dossier de sauvegarde doit être hors du coffre', () => {
  const vault = { root: '/tmp/coffre' };
  assert.throws(() => backupDestination(vault, '/tmp/coffre/Sauvegardes'), /hors du coffre/);
  assert.equal(backupDestination(vault, '/tmp/ailleurs'), '/tmp/ailleurs');
});

async function setup(t, notes) {
  const dir = await tempDir(t);
  const root = join(dir, 'Coffre');
  const out = join(dir, 'Sauvegardes');
  await mkdir(root); await mkdir(out);
  for (const [path, text] of Object.entries(notes)) {
    await mkdir(join(root, ...path.split('/').slice(0, -1)), { recursive: true });
    await writeFile(join(root, ...path.split('/')), text);
  }
  const vault = await Vault.open(root, join(dir, 'recup'));
  const { salt, key } = backupKey('phrase secrète longue');
  const config = { root: vault.root, folder: out, hours: 24, salt: salt.toString('base64'), key: key.toString('base64'), enabled: true, last: 0 };
  let persisted = 0;
  const discarded = [];
  const results = [];
  const backups = new EncryptedBackups({
    vault: () => vault, settings: () => config, unprotect: value => Buffer.from(value, 'base64'),
    persist: async () => { persisted++; }, onError: () => {},
    onResult: (result, error) => results.push(error ? 'échec' : 'ok'),
    discard: async file => { discarded.push(file); const { rm } = await import('node:fs/promises'); await rm(file); },
  });
  return { dir, root, out, vault, config, backups, discarded, results, persisted: () => persisted };
}

test('une note au nom refusé par Windows n’empêche plus toute la sauvegarde', { skip: !patched && 'correctif 0003 absent' }, async t => {
  // Sous Windows ce nom ne peut exister, mais un coffre synchronisé depuis Linux/macOS peut le contenir.
  const s = await setup(t, { 'ok.md': 'ok', 'Fin.md': 'fin', 'aux.md': 'nom réservé par Windows' });
  const result = await s.backups.run(true);
  assert.equal(result.notes, 2);
  assert.equal(result.skipped, 1);
  assert.deepEqual(s.config.skipped, ['aux.md']);
  const content = await readBackup(await readFile(result.file), 'phrase secrète longue');
  assert.deepEqual(content.notes.map(note => note.path).sort(), ['Fin.md', 'ok.md']);
});

test('référence 0.7.2 : la même note faisait échouer toute la sauvegarde', { skip: patched && 'version corrigée' }, async t => {
  const s = await setup(t, { 'ok.md': 'ok', 'aux.md': 'x' });
  await assert.rejects(s.backups.run(true), /Chemin Markdown non valide/);
});

test('un échec de sauvegarde est enregistré et signalé, puis effacé après succès', { skip: !patched && 'correctif 0003 absent' }, async t => {
  const s = await setup(t, { 'a.md': 'a' });
  const { rm } = await import('node:fs/promises');
  await rm(s.out, { recursive: true });
  await writeFile(s.out, 'un fichier occupe la place du dossier');
  await assert.rejects(s.backups.run(true));
  assert.ok(s.config.failure?.message, 'message d’échec conservé');
  assert.ok(Number.isFinite(s.config.failure.at));
  assert.deepEqual(s.results, ['échec']);
  assert.ok(s.persisted() >= 1, 'l’échec est persisté');
  await rm(s.out); await mkdir(s.out);
  await s.backups.run(true);
  assert.equal(s.config.failure, undefined);
  assert.deepEqual(s.results, ['échec', 'ok']);
});

test('rétention : 30 copies de cette configuration conservées, les plus anciennes vont à la corbeille', { skip: !patched && 'correctif 0003 absent' }, async t => {
  const s = await setup(t, { 'a.md': 'a' });
  const { backupRetention } = backupsModule;
  const salt = Buffer.from(s.config.salt, 'base64');
  const header = Buffer.concat([Buffer.from('ASTRBACK1'), salt, Buffer.alloc(40)]);
  for (let i = 0; i < 35; i++) {
    await writeFile(join(s.out, `Sauvegarde-Coffre-2026-01-${String(i + 1).padStart(2, '0')}T00-00-00-000Z.asterelle-backup`), header);
  }
  // Copies étrangères : autre clé, nom différent, fichier personnel. Elles ne doivent jamais être touchées.
  await writeFile(join(s.out, 'Sauvegarde-Coffre-2025-01-01T00-00-00-000Z.asterelle-backup'), Buffer.concat([Buffer.from('ASTRBACK1'), Buffer.alloc(56, 7)]));
  await writeFile(join(s.out, 'mes-notes.txt'), 'perso');
  const result = await s.backups.run(true);
  assert.equal(result.removed, 36 - backupRetention);
  const left = (await readdir(s.out)).filter(name => name.endsWith('.asterelle-backup'));
  assert.equal(left.length, backupRetention + 1, '30 copies propres + la copie étrangère');
  assert.ok(left.includes('Sauvegarde-Coffre-2025-01-01T00-00-00-000Z.asterelle-backup'));
  assert.ok((await readdir(s.out)).includes('mes-notes.txt'));
  assert.ok(s.discarded.every(file => /2026-01-0[1-6]T/.test(file)), 'seules les plus anciennes partent');
  assert.ok(!s.discarded.includes(result.file));
});

test('messages d’échec compréhensibles : clé illisible, disque plein, dossier absent', { skip: !patched && 'correctif 0003 absent' }, async t => {
  const { backupProblem } = backupsModule;
  assert.match(backupProblem(Object.assign(new Error('x'), { code: 'ENOSPC' })), /disque de sauvegarde est plein/);
  assert.match(backupProblem(Object.assign(new Error('x'), { code: 'ENOENT' })), /introuvable/);
  const s = await setup(t, { 'a.md': 'a' });
  s.backups.unprotect = () => { throw new Error('Error while decrypting the ciphertext provided to safeStorage.decryptString.'); };
  await assert.rejects(s.backups.run(true), /plus lisible sur cette session Windows/);
  assert.match(s.config.failure.message, /Réactive la sauvegarde/);
});
