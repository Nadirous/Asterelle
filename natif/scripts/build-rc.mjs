#!/usr/bin/env node
// Construit une version candidate portable LOCALE à partir de l'application corrigée (natif/.work/app).
// Rien n'est publié : la sortie reste dans natif/.work/out (ignoré par git).
//
//   node natif/scripts/build-rc.mjs [--version 0.7.3-rc.1] [--integrite]
//
// Étapes : copie de l'app corrigée → numéro de version RC (package.json + version affichée) →
// app.asar (blender-import.py hors archive, comme electron-builder) → ZIP portable de référence
// reconstruit avec ce app.asar, les licences manquantes et des notices tierces générées →
// fusibles Electron durcis et empreinte d'intégrité ASAR mise à jour dans Asterelle.exe →
// SHA256SUMS et manifeste rc.json.
//
// --integrite active aussi EnableEmbeddedAsarIntegrityValidation. Ce contrôle n'existe que sous
// Windows/macOS : il n'est pas vérifiable ici et reste donc désactivé par défaut.
import { createHash } from 'node:crypto';
import { cp, mkdir, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createPackageWithOptions, getRawHeader } from '@electron/asar';
import { unzipSync, zipSync } from 'fflate';
import { embeddedAsarHash, readFuses, setEmbeddedAsarHash, setFuses } from './fuses.mjs';

const repo = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const work = join(repo, 'natif', '.work');
const argument = name => { const at = process.argv.indexOf(name); return at > 0 ? process.argv[at + 1] : undefined; };
const integrity = process.argv.includes('--integrite');

const state = JSON.parse(await readFile(join(work, 'state.json'), 'utf8').catch(() => {
  throw new Error('Lance d’abord « npm run natif:prepare ».');
}));
const base = state.version;
// Par défaut : version corrective suivante de la référence (0.8.2 → 0.8.3-rc.1).
const rcVersion = argument('--version') || base.replace(/^(\d+\.\d+\.)(\d+)$/, (_, head, patch) => `${head}${Number(patch) + 1}-rc.1`);
if (!/^\d+\.\d+\.\d+(-rc\.\d+)?$/.test(rcVersion)) throw new Error('Version attendue : X.Y.Z ou X.Y.Z-rc.N');
const source = join(work, 'app');
const rc = join(work, 'rc');
const out = join(work, 'out');
const sha256 = data => createHash('sha256').update(data).digest('hex');
const step = text => console.log('• ' + text);

// 1. Copie de l'app corrigée et numéro de version.
await rm(rc, { recursive: true, force: true });
await mkdir(out, { recursive: true });
const stage = join(rc, 'app');
await cp(source, stage, { recursive: true, verbatimSymlinks: true });
const manifestFile = join(stage, 'package.json');
const manifest = JSON.parse(await readFile(manifestFile, 'utf8'));
if (manifest.version !== base) throw new Error(`L’app préparée est en ${manifest.version}, attendu ${base}.`);
manifest.version = rcVersion;
await writeFile(manifestFile, JSON.stringify(manifest, null, 2) + '\n');
const assets = join(stage, 'dist', 'assets');
const bundles = (await readdir(assets)).filter(name => /^index-.*\.js$/.test(name));
let shown = 0;
for (const name of bundles) {
  const file = join(assets, name);
  const text = await readFile(file, 'utf8');
  // Constante minifiée « XY=`0.8.2`, » (son nom change à chaque build).
  const pattern = new RegExp('([,;{ ]\\w{1,3}=`)' + base.replace(/\./g, '\\.') + '(`[,;])', 'g');
  const count = [...text.matchAll(pattern)].length;
  if (count > 1) throw new Error(`Version affichée ambiguë dans ${name}`);
  if (count === 1) { await writeFile(file, text.replace(pattern, (_, head, tail) => head + rcVersion + tail)); shown += 1; }
}
if (shown !== 1) throw new Error('Version affichée introuvable dans le rendu compilé.');
step(`app ${base} corrigée → ${rcVersion} (${state.patches.length} correctifs principaux, ${state.rendererPatches.length} correctifs de rendu)`);

// 2. Archive ASAR (même règle de dépaquetage que le build d'origine).
const asarFile = join(rc, 'app.asar');
// Motif par nom de fichier : « **/… » ne traverse pas les dossiers cachés comme natif/.work.
await createPackageWithOptions(stage, asarFile, { unpack: 'blender-import.py' });
const unpackedEntry = getRawHeader(asarFile).header.files.desktop.files['blender-import.py'];
if (!unpackedEntry?.unpacked) throw new Error('blender-import.py doit rester hors de l’archive (import Blender).');
const asarBytes = await readFile(asarFile);
const asarHeaderHash = sha256(getRawHeader(asarFile).headerString);
const unpacked = join(rc, 'app.asar.unpacked');
step(`app.asar ${(asarBytes.length / 1048576).toFixed(1)} Mo, en-tête ${asarHeaderHash.slice(0, 16)}…`);

// 3. Notices tierces des dépendances réellement embarquées.
async function packages(folder, found = []) {
  if (!existsSync(folder)) return found;
  for (const entry of (await readdir(folder)).sort()) {
    if (entry.startsWith('.')) continue;
    const path = join(folder, entry);
    if (entry.startsWith('@')) { await packages(path, found); continue; }
    const file = join(path, 'package.json');
    if (!existsSync(file)) continue;
    const json = JSON.parse(await readFile(file, 'utf8'));
    const names = await readdir(path);
    const licence = names.find(name => /^(licen[cs]e|copying)/i.test(name));
    found.push({ name: json.name, version: json.version, license: typeof json.license === 'string' ? json.license : JSON.stringify(json.license || json.licenses || 'non déclarée'),
      text: licence ? (await readFile(join(path, licence), 'utf8')).trim() : '' });
    await packages(join(path, 'node_modules'), found);
  }
  return found;
}
const dependencies = await packages(join(stage, 'node_modules'));
const notices = ['Asterelle ' + rcVersion + ' — notices des composants JavaScript embarqués dans resources/app.asar',
  'Généré automatiquement depuis les package.json et fichiers de licence de chaque paquet.', '',
  ...dependencies.map(item => `- ${item.name} ${item.version} : ${item.license}`), '',
  ...dependencies.filter(item => item.text).map(item => `==== ${item.name} ${item.version} (${item.license}) ====\n${item.text}\n`)].join('\n');
step(`${dependencies.length} paquets embarqués recensés dans les notices tierces`);

// 4. ZIP portable reconstruit.
const archive = join(work, 'cache', state.archive);
const original = await readFile(archive);
if (sha256(original) !== state.sha256) throw new Error('Le ZIP de référence en cache ne correspond plus à son empreinte.');
const entries = unzipSync(new Uint8Array(original));
// La 0.7.2 rangeait tout dans un dossier racine ; la 0.8.x place les fichiers à la racine du ZIP.
const rooted = !('resources/app.asar' in entries);
const oldRoot = rooted ? `Asterelle-${base}-Windows-x64/` : '';
const newRoot = rooted ? `Asterelle-${rcVersion}-Windows-x64/` : '';
const files = {};
let exeName = '';
for (const [name, bytes] of Object.entries(entries)) {
  if (!name.startsWith(oldRoot)) throw new Error(`Entrée inattendue dans le ZIP : ${name}`);
  const inner = name.slice(oldRoot.length);
  if (inner === 'resources/app.asar' || inner.startsWith('resources/app.asar.unpacked/')) continue;
  files[newRoot + inner] = bytes;
  if (/^[^/]+\.exe$/i.test(inner)) exeName = newRoot + inner;
}
files[newRoot + 'resources/app.asar'] = new Uint8Array(asarBytes);
async function addTree(folder, prefix) {
  for (const entry of await readdir(folder, { withFileTypes: true })) {
    const path = join(folder, entry.name);
    if (entry.isDirectory()) await addTree(path, prefix + entry.name + '/');
    else files[prefix + entry.name] = new Uint8Array(await readFile(path));
  }
}
if (existsSync(unpacked)) await addTree(unpacked, newRoot + 'resources/app.asar.unpacked/');
const added = [];
for (const name of (await readdir(join(repo, 'licenses'))).filter(name => name.endsWith('.txt')).sort()) {
  const target = newRoot + 'Licences/' + name;
  if (files[target]) continue;
  files[target] = new Uint8Array(await readFile(join(repo, 'licenses', name)));
  added.push(name);
}
files[newRoot + 'Licences/Notices-dependances-app.txt'] = new Uint8Array(Buffer.from(notices));
const readmeName = newRoot + 'Licences/README.md';
files[readmeName] = new Uint8Array(Buffer.concat([Buffer.from(files[readmeName] || ''), Buffer.from(
  `\n## Ajouts de la version ${rcVersion}\n\n` +
  `Licences de composants présents dans l’application mais absentes du dossier en ${base} : ${added.join(', ') || 'aucune'}.\n\n` +
  'Les licences de tous les paquets JavaScript embarqués dans `resources/app.asar` sont regroupées dans `Notices-dependances-app.txt`.\n')]));
step(`licences ajoutées au dossier Licences : ${added.join(', ') || 'aucune'}`);

// 5. Exécutable : fusibles durcis + empreinte d'intégrité ASAR exacte.
if (!exeName) throw new Error('Exécutable introuvable dans le ZIP.');
const exe = Buffer.from(files[exeName]);
const fusesBefore = readFuses(exe);
const hardened = {
  RunAsNode: false, // ELECTRON_RUN_AS_NODE transformerait Asterelle.exe en interpréteur Node générique
  EnableNodeOptionsEnvironmentVariable: false, // NODE_OPTIONS=--require … injecterait du code au démarrage
  EnableNodeCliInspectArguments: false, // --inspect ouvrirait un débogueur sur le processus principal
  OnlyLoadAppFromAsar: true, // ignore un dossier resources/app posé à côté de l'archive
  ...(integrity ? { EnableEmbeddedAsarIntegrityValidation: true } : {}),
};
const fusesAfter = setFuses(exe, hardened);
const previousHash = setEmbeddedAsarHash(exe, asarHeaderHash);
files[exeName] = new Uint8Array(exe);
step(`fusibles durcis : ${Object.keys(hardened).join(', ')}`);
step(`empreinte ASAR embarquée : ${previousHash.slice(0, 12)}… (périmée en ${base}) → ${asarHeaderHash.slice(0, 12)}…`);

// 6. Écriture du ZIP, des empreintes et du manifeste.
const zipName = `Asterelle-${rcVersion}-Windows-x64-portable.zip`;
const mtime = new Date(Number(process.env.SOURCE_DATE_EPOCH || 0) * 1000 || Date.UTC(2026, 11, 9));
const options = Object.fromEntries(Object.keys(files).map(name => [name, [files[name], { mtime, level: /\.(asar|pak|bin|dat)$/.test(name) ? 6 : 9 }]]));
const zipped = zipSync(options, { level: 9 });
const zipFile = join(out, zipName);
await writeFile(zipFile, zipped);
const zipHash = sha256(zipped);
await writeFile(join(out, `SHA256SUMS-${rcVersion}.txt`), `${zipHash}  ${zipName}\n`);

// 7. Relecture du ZIP écrit : ce qui est vérifié est ce qui sera remis.
const check = unzipSync(new Uint8Array(await readFile(zipFile)));
const checkedExe = Buffer.from(check[exeName]);
const checkedAsar = Buffer.from(check[newRoot + 'resources/app.asar']);
const verification = {
  asarIdentique: sha256(checkedAsar) === sha256(asarBytes),
  empreinteEmbarquee: embeddedAsarHash(checkedExe)?.value === asarHeaderHash,
  fusibles: JSON.stringify(readFuses(checkedExe)) === JSON.stringify(fusesAfter),
  blenderHorsArchive: Boolean(check[newRoot + 'resources/app.asar.unpacked/desktop/blender-import.py']),
  versionArchive: JSON.parse(Buffer.from((await import('@electron/asar')).extractFile(asarFile, 'package.json')).toString()).version === rcVersion,
};
const report = {
  version: rcVersion, base, builtAt: new Date().toISOString(), publie: false,
  source: { archive: state.archive, sha256: state.sha256, patches: state.patches, rendererPatches: state.rendererPatches },
  zip: { file: relative(repo, zipFile), sha256: zipHash, size: zipped.length, entries: Object.keys(files).length },
  asar: { sha256: sha256(asarBytes), headerSha256: asarHeaderHash, previousEmbeddedHeaderSha256: previousHash },
  fuses: { before: fusesBefore, after: fusesAfter }, licencesAjoutees: added, dependances: dependencies.length, verification,
};
await writeFile(join(out, `rc-${rcVersion}.json`), JSON.stringify(report, null, 2) + '\n');
for (const [name, ok] of Object.entries(verification)) console.log(`${ok ? 'OK  ' : 'ÉCHEC'} relecture : ${name}`);
console.log(`\n${zipName} — ${(zipped.length / 1048576).toFixed(1)} Mo\nSHA-256 ${zipHash}\n(local, non publié : ${relative(repo, out)})`);
if (!Object.values(verification).every(Boolean)) process.exit(1);
