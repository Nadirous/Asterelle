#!/usr/bin/env node
// Prépare l'espace de travail natif à partir de la version Windows publiée.
// 1. télécharge le ZIP portable de la version de référence (ou réutilise le cache) ;
// 2. vérifie son empreinte SHA-256 contre SHA256SUMS-<version>.txt du dépôt ;
// 3. extrait resources/app.asar dans natif/.work/app-<version> (copie de référence, jamais modifiée) ;
// 4. recopie cette référence dans natif/.work/app puis applique natif/patches/*.patch dans l'ordre.
// Aucun fichier personnel n'est lu : seuls le dépôt et natif/.work sont touchés.
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { cp, mkdir, readFile, readdir, rm, stat, writeFile } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { unzipSync } from 'fflate';
import { extractAll } from '@electron/asar';

const repo = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const version = process.env.ASTERELLE_BASE_VERSION || '0.7.2';
const work = join(repo, 'natif', '.work');
const cache = join(work, 'cache');
const archiveName = `Asterelle-${version}-Windows-x64-portable.zip`;
const archive = join(cache, archiveName);
const url = `https://github.com/Nadirous/Asterelle/releases/download/v${version}/${archiveName}`;
const pristine = join(work, `app-${version}`);
const patched = join(work, 'app');
const resourcesDir = join(work, `resources-${version}`);

const sha256 = data => createHash('sha256').update(data).digest('hex');
const log = message => console.log('[natif:prepare] ' + message);

async function expectedHash() {
  const sums = await readFile(join(repo, `SHA256SUMS-${version}.txt`), 'utf8');
  const line = sums.split(/\r?\n/).find(row => row.trim().endsWith(archiveName));
  if (!line) throw new Error(`Empreinte de ${archiveName} absente de SHA256SUMS-${version}.txt`);
  return line.trim().split(/\s+/)[0].toLowerCase();
}

async function download(target) {
  await mkdir(dirname(target), { recursive: true });
  log('Téléchargement de ' + url);
  try {
    // curl respecte les proxys d'entreprise (HTTPS_PROXY) sans configuration supplémentaire.
    execFileSync('curl', ['-fsSL', '--retry', '3', '-o', target + '.part', url], { stdio: 'inherit' });
  } catch {
    const response = await fetch(url, { redirect: 'follow' });
    if (!response.ok) throw new Error('Téléchargement impossible : HTTP ' + response.status);
    await writeFile(target + '.part', Buffer.from(await response.arrayBuffer()));
  }
  await rm(target, { force: true });
  await cp(target + '.part', target);
  await rm(target + '.part', { force: true });
}

async function main() {
  const expected = await expectedHash();
  if (!existsSync(archive)) await download(archive);
  const bytes = await readFile(archive);
  const actual = sha256(bytes);
  if (actual !== expected) {
    throw new Error(`Empreinte SHA-256 inattendue pour ${archiveName} : ${actual} au lieu de ${expected}. Archive refusée.`);
  }
  log(`SHA-256 vérifiée : ${actual}`);

  const prefix = `Asterelle-${version}-Windows-x64/resources/`;
  const entries = unzipSync(new Uint8Array(bytes), { filter: file => file.name.startsWith(prefix) });
  await rm(resourcesDir, { recursive: true, force: true });
  for (const [name, data] of Object.entries(entries)) {
    if (name.endsWith('/')) continue;
    const relative = name.slice(prefix.length);
    if (!relative || relative.split('/').some(part => part === '..' || part === '')) throw new Error('Entrée d’archive refusée : ' + name);
    const target = join(resourcesDir, ...relative.split('/'));
    await mkdir(dirname(target), { recursive: true });
    await writeFile(target, data);
  }
  const asar = join(resourcesDir, 'app.asar');
  await stat(asar);
  log('app.asar SHA-256 : ' + sha256(await readFile(asar)));

  await rm(pristine, { recursive: true, force: true });
  extractAll(asar, pristine);
  // Les fichiers « unpacked » (blender-import.py) restent disponibles à côté de l'archive.
  await rm(patched, { recursive: true, force: true });
  await cp(pristine, patched, { recursive: true });

  const patchDir = join(repo, 'natif', 'patches');
  const patches = (await readdir(patchDir)).filter(name => name.endsWith('.patch')).sort();
  for (const name of patches) {
    execFileSync('git', ['apply', '--whitespace=nowarn', '-p1', join(patchDir, name)], { cwd: patched, stdio: 'inherit' });
    log('Correctif appliqué : ' + name);
  }
  // Le rendu n'existe qu'en version compilée (minifiée) : ses correctifs sont des remplacements exacts,
  // refusés si le texte attendu n'apparaît pas exactement une fois.
  const rendererDir = join(repo, 'natif', 'renderer-patches');
  const rendererPatches = existsSync(rendererDir) ? (await readdir(rendererDir)).filter(name => name.endsWith('.json')).sort() : [];
  for (const name of rendererPatches) {
    const { file, find, replace } = JSON.parse(await readFile(join(rendererDir, name), 'utf8'));
    const target = join(patched, ...file.split('/'));
    const source = await readFile(target, 'utf8');
    const count = source.split(find).length - 1;
    if (count !== 1) throw new Error(`Correctif de rendu ${name} : texte attendu trouvé ${count} fois dans ${file}.`);
    await writeFile(target, source.replace(find, () => replace));
    log('Correctif de rendu appliqué : ' + name);
  }
  await writeFile(join(work, 'state.json'), JSON.stringify({ version, archive: archiveName, sha256: actual, patches, rendererPatches, preparedAt: new Date().toISOString() }, null, 2));
  log(`Prêt : référence ${pristine}, version corrigée ${patched} (${patches.length} correctif(s) natifs, ${rendererPatches.length} de rendu).`);
}

main().catch(error => { console.error('[natif:prepare] ÉCHEC : ' + error.message); process.exit(1); });
