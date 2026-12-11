#!/usr/bin/env node
// Rassemble les fichiers d'une release à partir des sorties du harnais (natif:rc puis natif:installer).
//   node natif/scripts/assemble-release.mjs --version 0.8.3 [--launcher-from 0.8.2]
// Sortie : natif/.work/release/<version>/ avec
//   Asterelle-Setup-<v>-x64.exe                 (lu par le launcher)
//   Asterelle-<v>-Installation-Windows-x64.zip  (installateur + guide hors ligne, non compressé comme en 0.8.2)
//   Asterelle-<v>-Windows-x64-portable.zip
//   Asterelle-Launcher-Setup-x64.exe            (repris de la release --launcher-from, empreinte vérifiée)
//   SHA256SUMS-<v>.txt
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { copyFile, mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { zipSync } from 'fflate';

const repo = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const argument = name => { const at = process.argv.indexOf(name); return at > 0 ? process.argv[at + 1] : undefined; };
const version = argument('--version') || '';
const launcherFrom = argument('--launcher-from') || '0.8.2';
if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error('Version attendue : X.Y.Z (le launcher refuse les suffixes -rc).');
const sha256 = data => createHash('sha256').update(data).digest('hex');
const out = join(repo, 'natif', '.work', 'out');
const dest = join(repo, 'natif', '.work', 'release', version);
await rm(dest, { recursive: true, force: true });
await mkdir(dest, { recursive: true });

const setupName = `Asterelle-Setup-${version}-x64.exe`;
const portableName = `Asterelle-${version}-Windows-x64-portable.zip`;
for (const name of [setupName, portableName]) {
  if (!existsSync(join(out, name))) throw new Error(`${name} absent : lance natif:rc puis natif:installer avec --version ${version}.`);
  await copyFile(join(out, name), join(dest, name));
}

// Launcher : même binaire que la release précédente, vérifié contre ses empreintes publiées.
const launcherName = 'Asterelle-Launcher-Setup-x64.exe';
const sums = await readFile(join(repo, `SHA256SUMS-${launcherFrom}.txt`), 'utf8');
const expected = sums.split(/\r?\n/).find(line => line.endsWith('  ' + launcherName))?.slice(0, 64);
if (!expected) throw new Error(`Empreinte du launcher absente de SHA256SUMS-${launcherFrom}.txt.`);
const launcherFile = join(dest, launcherName);
execFileSync('curl', ['-fsSL', '--retry', '3', '-o', launcherFile, `https://github.com/Nadirous/Asterelle/releases/download/v${launcherFrom}/${launcherName}`], { stdio: 'inherit' });
const launcherHash = sha256(await readFile(launcherFile));
if (launcherHash !== expected) throw new Error(`Launcher : empreinte ${launcherHash}, attendu ${expected}.`);

// ZIP d'installation : installateur + guide hors ligne, sans compression.
const guide = (await readFile(join(repo, 'natif', 'release', 'Guide-installation-Asterelle.html'), 'utf8')).replaceAll('__VERSION__', version);
const installName = `Asterelle-${version}-Installation-Windows-x64.zip`;
const zipped = zipSync({
  [setupName]: [new Uint8Array(await readFile(join(dest, setupName))), { level: 0 }],
  'Guide-installation-Asterelle.html': [new TextEncoder().encode(guide), { level: 0 }],
});
await writeFile(join(dest, installName), zipped);

// Empreintes, dans l'ordre de la 0.8.2.
const lines = [];
for (const name of [launcherName, setupName, installName, portableName]) lines.push(`${sha256(await readFile(join(dest, name)))}  ${name}`);
const sumsName = `SHA256SUMS-${version}.txt`;
await writeFile(join(dest, sumsName), lines.join('\n') + '\n');
console.log(lines.join('\n'));
console.log(`\nRelease ${version} prête dans ${dest}`);
