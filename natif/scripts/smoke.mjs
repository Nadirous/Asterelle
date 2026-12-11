#!/usr/bin/env node
// Vérifications de bout en bout de l'application Electron réelle (processus principal + rendu compilé).
// Chaque lancement utilise un profil jetable (--user-data-dir) : aucun dossier personnel n'est lu ni modifié.
//
//   node natif/scripts/smoke.mjs [dossier-app]       (défaut : natif/.work/app)
//   node natif/scripts/smoke.mjs <chemin/app.asar>   (mode empaqueté : ASTERELLE_ELECTRON doit être un
//                                                     exécutable dont resources/app.asar est cette archive)
//
// Électron : variable ASTERELLE_ELECTRON, sinon node_modules/electron (npm i --no-save electron@45).
// Sous Linux sans écran, lancer via xvfb-run -a.
import { createRequire } from 'node:module';
import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { mkdtemp, readFile, readdir, rm, writeFile, mkdir } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const require = createRequire(import.meta.url);
const repo = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const app = resolve(repo, process.argv[2] || 'natif/.work/app');
const artefacts = join(repo, 'tests', '.artefacts');
const packaged = app.endsWith('.asar');
const appArgs = packaged ? [] : [app]; // empaqueté : Electron charge resources/app.asar tout seul
const manifest = async () => JSON.parse(packaged
  ? require('@electron/asar').extractFile(app, 'package.json').toString('utf8')
  : await readFile(join(app, 'package.json'), 'utf8'));
const electron = process.env.ASTERELLE_ELECTRON || (() => { try { return require('electron'); } catch { return ''; } })();
if (!electron || !existsSync(electron)) {
  console.error('Électron introuvable : définis ASTERELLE_ELECTRON ou lance « npm i --no-save electron@45 ».');
  process.exit(2);
}
const env = { ...process.env };
delete env.NODE_OPTIONS; // Electron refuse certaines options Node héritées (ex. --use-openssl-ca)
const sandbox = process.platform === 'linux' ? ['--no-sandbox'] : [];
const results = [];
const record = (name, ok, detail = '') => { results.push({ name, ok, detail }); console.log(`${ok ? 'OK  ' : 'ÉCHEC'} ${name}${detail ? ' — ' + detail : ''}`); };
const profile = async () => mkdtemp(join(tmpdir(), 'asterelle-e2e-'));

async function builtInSmoke() {
  const dir = await profile();
  const capture = join(artefacts, 'natif-atlas.png');
  const runOnce = extra => spawnSync(electron, [...appArgs, ...sandbox, '--user-data-dir=' + dir, '--asterelle-smoke', ...extra], { env, encoding: 'utf8', timeout: 90_000 });
  let run = runOnce(['--asterelle-capture=' + capture]);
  let note = '';
  // Sans carte graphique (machines de GitHub), la capture d'écran échoue parfois (UnknownVizError) APRÈS
  // la réussite du contrôle. La capture n'est qu'un artefact : on refait alors le contrôle une fois sans elle.
  if (run.status !== 0 && /Electron : rendu natif/.test(run.stdout) && /UnknownVizError/.test(run.stderr)) {
    run = runOnce([]);
    note = ' (capture d’écran impossible sur cette machine : UnknownVizError ; contrôle refait sans capture)';
  }
  const line = (run.stdout + run.stderr).split('\n').find(row => row.includes('Electron :') || row.includes('Error')) || '';
  // En cas d'échec, dire pourquoi : code de sortie, signal, délai dépassé, dernières lignes d'erreur.
  const why = run.status === 0 ? '' : ` [sortie ${run.status ?? '—'}${run.signal ? ', signal ' + run.signal : ''}${run.error ? ', ' + run.error.message : ''}] `
    + (run.stderr || '').trim().split('\n').filter(Boolean).slice(-6).join(' | ');
  record('test de fumée intégré (--asterelle-smoke)', run.status === 0, (line.trim() + note + why).trim());
  await rm(dir, { recursive: true, force: true });
}

async function launch(dir) {
  const { _electron } = require('playwright');
  const instance = await _electron.launch({ executablePath: electron, args: [...appArgs, ...sandbox, '--user-data-dir=' + dir], env });
  const page = await instance.firstWindow();
  const problems = [];
  page.on('pageerror', error => problems.push('exception : ' + error.message));
  page.on('console', message => { if (message.type() === 'error') problems.push('console : ' + message.text()); });
  await page.waitForSelector('#app-version:not(:empty)', { timeout: 30_000 });
  return { instance, page, problems };
}

// 0.8.x ouvre un guide de bienvenue (et parfois le guide de mise à jour) au premier lancement.
const dismiss = page => page.evaluate(() => { for (const box of document.querySelectorAll('dialog[open]')) box.close(); });
// Sur une machine lente, le guide peut s'ouvrir après la fermeture : on le referme et on réessaie le clic.
async function clickPast(page, selector) {
  for (let attempt = 1; ; attempt++) {
    await dismiss(page);
    try { return await page.click(selector, { timeout: 3_000 }); }
    catch (error) { if (attempt >= 8) throw error; await page.waitForTimeout(500); }
  }
}

async function views() {
  const dir = await profile();
  const { instance, page, problems } = await launch(dir);
  try {
    const version = await page.textContent('#app-version');
    const expected = 'v' + (await manifest()).version;
    record('version affichée', version === expected, `${version} (attendu ${expected})`);
    await page.keyboard.press('Escape');
    await page.waitForTimeout(400);
    await dismiss(page);
    for (const view of ['notes', 'atlas', 'agenda', 'journal', 'coworking', 'assistant', 'home']) {
      await clickPast(page, `.station-rail [data-view="${view}"]`);
      await page.waitForTimeout(700);
      const title = await page.evaluate(() => document.querySelector('.view:not([hidden]) h1')?.textContent?.trim() || '');
      record(`vue ${view}`, title.length > 0, title);
    }
    record('légende Atlas (5 constellations)', (await page.locator('.legend-row').count()) === 5);
    // Atlas : projection Réseau et filtre de carte (correctif 0007-atlas-reseau).
    await clickPast(page, '.station-rail [data-view="atlas"]');
    await page.waitForTimeout(900);
    const network = await page.evaluate(async () => {
      const button = document.querySelector('[data-action=network]');
      if (!button) return { ok: false, detail: 'bouton Réseau absent' };
      button.click();
      await new Promise(done => setTimeout(done, 1500));
      const field = document.querySelector('#atlas-query');
      if (field) { field.value = 'liens:0'; field.dispatchEvent(new Event('input', { bubbles: true })); }
      await new Promise(done => setTimeout(done, 600));
      return { ok: button.getAttribute('aria-pressed') === 'true' && /RÉSEAU/.test(document.querySelector('#projection-label')?.textContent || '') && !!field,
        detail: (document.querySelector('#projection-label')?.textContent || '') + ' · ' + (document.querySelector('#atlas-query-count')?.textContent || 'pas de filtre') };
    });
    record('Atlas : projection Réseau et filtre de carte', network.ok, network.detail);
    await page.evaluate(() => { const field = document.querySelector('#atlas-query'); if (field) { field.value = ''; field.dispatchEvent(new Event('input', { bubbles: true })); } document.querySelector('[data-action=galaxy]')?.click(); });
    // Fenêtre Claude Code : limites de session et explication du budget estimé (A11.05).
    await clickPast(page, '[data-action="claude-mission"]');
    await page.waitForTimeout(1200);
    const budget = await page.evaluate(() => ({
      value: document.querySelector('[name=budget]')?.value || '',
      note: document.querySelector('.claude-budget-note')?.textContent?.trim() || '',
    }));
    record('Claude Code : budget Éco par défaut 0,25 USD', budget.value === '0.25', 'valeur ' + budget.value);
    record('Claude Code : estimation expliquée (pas un plafond garanti)', /pas un plafond/.test(budget.note), budget.note.slice(0, 70));
    await page.keyboard.press('Escape');
    const csp = await page.evaluate(() => document.querySelector('meta[http-equiv="Content-Security-Policy"]')?.content || '');
    record('CSP sans serveur de développement', !/localhost:3000|127\.0\.0\.1:3000/.test(csp), csp.match(/connect-src[^;]*/)?.[0] || '');
    // Coffre de démonstration réellement écrit dans le profil via l'IPC natif.
    const demo = await readdir(join(dir, 'Démonstration'));
    record('coffre de démonstration créé dans le profil', demo.length >= 5, demo.slice(0, 5).join(', '));
    await mkdir(artefacts, { recursive: true });
    await page.screenshot({ path: join(artefacts, 'natif-accueil.png') });
    record('aucune erreur console ni exception', problems.length === 0, problems.slice(0, 3).join(' | '));
  } finally { await instance.close(); await rm(dir, { recursive: true, force: true }); }
}

async function corruptedSettings() {
  const dir = await profile();
  const original = '{"root":"C:\\\\Users\\\\moi\\\\Notes","tokens":{"openai":"QUFBQUFB';
  await writeFile(join(dir, 'settings.json'), original);
  const { instance, page } = await launch(dir);
  try {
    // Une écriture de réglage (changement de raccourci) déclenche persist().
    await page.evaluate(() => window.asterelle.shortcut('CommandOrControl+Alt+K')).catch(() => {});
    await page.waitForTimeout(500);
  } finally { await instance.close(); }
  const files = await readdir(dir);
  const copy = files.find(name => name.startsWith('settings.corrompu-'));
  const kept = copy ? await readFile(join(dir, copy), 'utf8') : '';
  record('settings.json corrompu : contenu d’origine conservé', kept === original, copy || 'aucune copie : contenu perdu');
  const current = JSON.parse(await readFile(join(dir, 'settings.json'), 'utf8').catch(() => '{}'));
  record('settings.json corrompu : l’app reste utilisable et réécrit un fichier valide', current.shortcut === 'CommandOrControl+Alt+K', JSON.stringify(current));
  await rm(dir, { recursive: true, force: true });
}

await mkdir(artefacts, { recursive: true });
await builtInSmoke();
await views();
await corruptedSettings();
await writeFile(join(artefacts, packaged ? 'natif-e2e-rc.json' : 'natif-e2e.json'), JSON.stringify({ app, at: new Date().toISOString(), platform: process.platform, results }, null, 2));
const failed = results.filter(row => !row.ok).length;
console.log(`\n${results.length - failed}/${results.length} vérifications réussies.`);
process.exit(failed ? 1 : 0);
