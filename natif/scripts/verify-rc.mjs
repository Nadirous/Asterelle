#!/usr/bin/env node
// Vérifie la version candidate construite par build-rc.mjs avec un Electron Linux (ASTERELLE_ELECTRON) :
// 1. le même app.asar est installé dans resources/ d'une copie d'Electron (mode empaqueté) ;
// 2. parcours complet smoke.mjs sur cette copie ;
// 3. copie durcie avec les mêmes fusibles que Asterelle.exe : test de fumée intégré, puis preuves que
//    ELECTRON_RUN_AS_NODE, NODE_OPTIONS et --inspect sont neutralisés. Chaque preuve est comparée à un
//    témoin non durci, pour montrer que le test sait détecter la faille.
//
//   xvfb-run -a node natif/scripts/verify-rc.mjs [--version 0.7.3-rc.1]
import { spawnSync } from 'node:child_process';
import { chmod, copyFile, cp, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { readFuses, setFuses } from './fuses.mjs';

const repo = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const work = join(repo, 'natif', '.work');
const at = process.argv.indexOf('--version');
// Par défaut : la version candidate que build-rc.mjs produit depuis la référence préparée (0.8.2 → 0.8.3-rc.1).
const base = JSON.parse(await readFile(join(work, 'state.json'), 'utf8')).version;
const version = at > 0 ? process.argv[at + 1] : base.replace(/^(\d+\.\d+\.)(\d+)$/, (_, head, patch) => `${head}${Number(patch) + 1}-rc.1`);
const report = JSON.parse(await readFile(join(work, 'out', `rc-${version}.json`), 'utf8'));
const electron = process.env.ASTERELLE_ELECTRON;
if (!electron || !existsSync(electron)) { console.error('Définis ASTERELLE_ELECTRON (binaire Electron Linux).'); process.exit(2); }

const results = [];
const record = (name, ok, detail = '') => { results.push({ name, ok, detail }); console.log(`${ok ? 'OK  ' : 'ÉCHEC'} ${name}${detail ? ' — ' + detail : ''}`); };

// 1. Copie d'Electron avec l'archive du RC.
const layout = join(work, 'rc', 'linux');
await rm(layout, { recursive: true, force: true });
await cp(dirname(electron), layout, { recursive: true });
await rm(join(layout, 'resources', 'default_app.asar'), { force: true });
await copyFile(join(work, 'rc', 'app.asar'), join(layout, 'resources', 'app.asar'));
await cp(join(work, 'rc', 'app.asar.unpacked'), join(layout, 'resources', 'app.asar.unpacked'), { recursive: true });
const plain = join(layout, 'electron');
const hard = join(layout, 'electron-durci');
const binary = Buffer.from(await readFile(plain));
// Depuis la 0.8.3 le ZIP source Windows est déjà durci. Comparer aux réglages
// réels du témoin Linux pour lui appliquer toutes les protections de la cible.
const linuxFuses = readFuses(binary);
const wanted = Object.fromEntries(Object.entries(report.fuses.after).filter(([name, value]) => linuxFuses[name] !== value));
setFuses(binary, wanted);
await writeFile(hard, binary);
await chmod(hard, 0o755);
record('fusibles de la copie durcie identiques à Asterelle.exe du RC',
  JSON.stringify(readFuses(await readFile(hard))) === JSON.stringify(report.fuses.after), Object.keys(wanted).join(', '));

// 2. Parcours complet (Playwright a besoin de --inspect : binaire non durci, même archive).
const env = { ...process.env };
delete env.NODE_OPTIONS;
const full = spawnSync(process.execPath, [join(repo, 'natif', 'scripts', 'smoke.mjs'), join(layout, 'resources', 'app.asar')],
  { env: { ...env, ASTERELLE_ELECTRON: plain }, encoding: 'utf8', timeout: 600_000 });
const summary = (full.stdout || '').trim().split('\n');
for (const line of summary) if (/^(OK|ÉCHEC)/.test(line)) console.log('   ' + line);
record('parcours complet smoke.mjs sur l’app empaquetée', full.status === 0, summary.at(-1));

// 3. Binaire durci.
const sandbox = ['--no-sandbox'];
const run = async (program, extraEnv = {}, args = []) => {
  const profile = await mkdtemp(join(tmpdir(), 'asterelle-rc-'));
  const result = spawnSync(program, [...args, ...sandbox, '--user-data-dir=' + profile, '--asterelle-smoke'],
    { env: { ...env, ...extraEnv }, encoding: 'utf8', timeout: 120_000 });
  await rm(profile, { recursive: true, force: true });
  return { status: result.status, output: (result.stdout || '') + (result.stderr || '') };
};
const smokeLine = output => output.split('\n').find(line => line.includes('Electron :'))?.trim() || '';

const hardSmoke = await run(hard);
record('copie durcie : test de fumée intégré', hardSmoke.status === 0 && smokeLine(hardSmoke.output).includes(version), smokeLine(hardSmoke.output));

const probe = ['-e', "process.stdout.write('MODE-NODE');process.exit(0)"];
const asNodePlain = spawnSync(plain, probe, { env: { ...env, ELECTRON_RUN_AS_NODE: '1' }, encoding: 'utf8', timeout: 30_000 });
const asNodeHard = await run(hard, { ELECTRON_RUN_AS_NODE: '1' }, probe);
record('ELECTRON_RUN_AS_NODE neutralisé', asNodePlain.stdout.includes('MODE-NODE') && !asNodeHard.output.includes('MODE-NODE') && asNodeHard.status === 0,
  `témoin : ${asNodePlain.stdout.includes('MODE-NODE') ? 'exécute du Node arbitraire' : 'inattendu'} ; durci : ${asNodeHard.output.includes('MODE-NODE') ? 'exécute du Node' : 'lance l’app normalement'}`);

const marker = join(await mkdtemp(join(tmpdir(), 'asterelle-rc-')), 'injection.cjs');
const witness = marker + '.trace';
await writeFile(marker, `require('fs').writeFileSync(${JSON.stringify(witness)}, 'injecté');\n`);
const nodeOptions = { NODE_OPTIONS: '--require=' + marker };
await run(plain, nodeOptions);
const injectedPlain = existsSync(witness);
await rm(witness, { force: true });
const optionsHard = await run(hard, nodeOptions);
const injectedHard = existsSync(witness);
record('NODE_OPTIONS=--require neutralisé', injectedPlain && !injectedHard && optionsHard.status === 0,
  `témoin : ${injectedPlain ? 'code injecté' : 'non injecté'} ; durci : ${injectedHard ? 'code injecté' : 'non injecté'}`);
await rm(dirname(marker), { recursive: true, force: true });

const inspectPlain = await run(plain, {}, ['--inspect=0']);
const inspectHard = await run(hard, {}, ['--inspect=0']);
const listening = output => /Debugger listening/.test(output);
record('--inspect neutralisé', listening(inspectPlain.output) && !listening(inspectHard.output) && inspectHard.status === 0,
  `témoin : ${listening(inspectPlain.output) ? 'débogueur ouvert' : 'fermé'} ; durci : ${listening(inspectHard.output) ? 'débogueur ouvert' : 'fermé'}`);

const passed = results.filter(item => item.ok).length;
const output = { version, at: new Date().toISOString(), electron: (await readFile(join(layout, 'version'), 'utf8')).trim(), results };
await writeFile(join(work, 'out', `verification-${version}.json`), JSON.stringify(output, null, 2) + '\n');
await writeFile(join(repo, 'tests', '.artefacts', `rc-verification.json`), JSON.stringify(output, null, 2) + '\n');
console.log(`\n${passed}/${results.length} vérifications du RC réussies (Electron ${output.electron} Linux).`);
process.exit(passed === results.length ? 0 : 1);
