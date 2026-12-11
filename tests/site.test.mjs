#!/usr/bin/env node
// Tests navigateur du site de distribution et de la démo web (Chromium via Playwright).
// Sert le dépôt depuis un serveur statique local, comme un hébergement en sous-dossier.
//   node tests/site.test.mjs
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { createServer } from 'node:http';
import { readFile, stat, mkdir, writeFile } from 'node:fs/promises';
import { extname, join, normalize, resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const require = createRequire(import.meta.url);
const { chromium } = require('playwright');
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const artefacts = join(root, 'tests', '.artefacts');
const axeSource = await readFile(require.resolve('axe-core/axe.min.js'), 'utf8');
const types = { '.html': 'text/html; charset=utf-8', '.css': 'text/css', '.js': 'text/javascript', '.mjs': 'text/javascript', '.png': 'image/png', '.jpg': 'image/jpeg', '.webp': 'image/webp', '.woff2': 'font/woff2', '.ttf': 'font/ttf', '.txt': 'text/plain; charset=utf-8', '.gz': 'application/gzip', '.wasm': 'application/wasm' };

const server = createServer(async (request, response) => {
  const url = new URL(request.url, 'http://localhost');
  const path = normalize(join(root, decodeURIComponent(url.pathname.replace(/^\/Asterelle/, ''))));
  try {
    if (!path.startsWith(root)) throw new Error();
    const file = (await stat(path)).isDirectory() ? join(path, 'index.html') : path;
    response.writeHead(200, { 'Content-Type': types[extname(file)] || 'application/octet-stream' });
    response.end(await readFile(file));
  } catch { response.writeHead(404); response.end('introuvable'); }
});
await new Promise(done => server.listen(0, '127.0.0.1', done));
const base = `http://127.0.0.1:${server.address().port}/Asterelle/`;

const results = [];
const record = (name, ok, detail = '') => { results.push({ name, ok, detail }); console.log(`${ok ? 'OK  ' : 'ÉCHEC'} ${name}${detail ? ' — ' + detail : ''}`); };
const browser = await chromium.launch();
await mkdir(artefacts, { recursive: true });

async function open(path, options = {}) {
  const context = await browser.newContext({ viewport: { width: 1366, height: 900 }, bypassCSP: true, ...options }); // bypassCSP : uniquement pour injecter axe-core
  const page = await context.newPage();
  const problems = [];
  page.on('pageerror', error => problems.push('exception : ' + error.message));
  page.on('console', message => { if (message.type() === 'error') problems.push('console : ' + message.text()); });
  page.on('response', response => { if (response.status() >= 400 && response.url().startsWith(base)) problems.push('HTTP ' + response.status() + ' ' + response.url().slice(base.length)); });
  await page.goto(base + path, { waitUntil: 'load' });
  return { context, page, problems };
}

async function axe(page, label, selector) {
  await page.addScriptTag({ content: axeSource });
  const result = await page.evaluate(async scope => {
    const run = await window.axe.run(scope || document, { runOnly: { type: 'tag', values: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'] } });
    return run.violations.map(v => ({ id: v.id, impact: v.impact, nodes: v.nodes.length, target: v.nodes[0]?.target?.join(' ') }));
  }, selector);
  const serious = result.filter(v => ['serious', 'critical'].includes(v.impact));
  record(`accessibilité WCAG 2.1 AA (axe) : ${label}`, serious.length === 0, result.map(v => `${v.id}×${v.nodes} (${v.impact}) ${v.target}`).join(' | ') || 'aucune violation');
  return result;
}

// Launcher
{
  const { context, page, problems } = await open('index.html');
  record('launcher : titre', (await page.title()).includes('Asterelle'));
  const links = await page.$$eval('a[href]', anchors => anchors.map(a => a.href));
  const local = [...new Set(links.filter(href => href.startsWith(base)).map(href => href.split('#')[0]))];
  const broken = [];
  for (const href of local) { const r = await page.request.get(href); if (!r.ok()) broken.push(href); }
  record('launcher : liens internes accessibles', broken.length === 0, `${local.length} liens${broken.length ? ' ; cassés : ' + broken.join(', ') : ''}`);
  await page.keyboard.press('Tab');
  record('launcher : lien d’évitement au premier Tab', await page.evaluate(() => document.activeElement?.classList.contains('skip')));
  await axe(page, 'launcher');
  await page.screenshot({ path: join(artefacts, 'site-launcher.png'), fullPage: true });
  record('launcher : aucune erreur', problems.length === 0, problems.join(' | '));
  await context.close();
}
// Launcher et guide sur mobile : pas de débordement horizontal.
for (const path of ['index.html', 'guide-installation.html']) {
  const { context, page } = await open(path, { viewport: { width: 375, height: 760 }, deviceScaleFactor: 1, isMobile: true });
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  record(`${path} : pas de défilement horizontal à 375 px`, overflow <= 0, overflow + ' px');
  await page.screenshot({ path: join(artefacts, 'site-mobile-' + path.replace('.html', '') + '.png'), fullPage: true });
  await context.close();
}
// Guide
{
  const { context, page, problems } = await open('guide-installation.html');
  const anchors = await page.$$eval('nav a[href^="#"]', links => links.map(a => [a.getAttribute('href'), !!document.querySelector(a.getAttribute('href'))]));
  record('guide : sommaire relié à des sections existantes', anchors.every(([, ok]) => ok), anchors.length + ' entrées');
  record('guide : retour vers les téléchargements', await page.locator('a[href="index.html"], a[href="https://nadirous.github.io/Asterelle/"]').count() > 0);
  await axe(page, 'guide');
  record('guide : aucune erreur', problems.length === 0, problems.join(' | '));
  await context.close();
}
// Démo web
{
  const { context, page, problems } = await open('apercu/index.html');
  await page.waitForSelector('#app-version:not(:empty)', { timeout: 30_000 });
  record('démo : version affichée', (await page.textContent('#app-version')) === 'v' + (pkg => pkg.demoVersion || pkg.version)(JSON.parse(readFileSync(new URL('../package.json', import.meta.url), 'utf8'))), await page.textContent('#app-version'));
  await page.waitForTimeout(1200);
  await page.evaluate(() => document.querySelector('#modal')?.open && document.querySelector('#modal').close());
  for (const view of ['notes', 'atlas', 'agenda', 'journal', 'coworking', 'assistant', 'home']) {
    await page.evaluate(v => document.querySelector(`.station-rail [data-view="${v}"]`).click(), view);
    await page.waitForTimeout(700);
    const title = await page.evaluate(() => document.querySelector('.view:not([hidden]) h1')?.textContent?.trim() || '');
    record(`démo : vue ${view}`, title.length > 0, title);
  }
  await axe(page, 'démo · Mon atelier', '.workspace');
  await page.screenshot({ path: join(artefacts, 'demo-accueil.png') });
  record('démo : aucune erreur console ni ressource manquante', problems.length === 0, problems.slice(0, 4).join(' | '));
  const csp = await page.evaluate(() => document.querySelector('meta[http-equiv="Content-Security-Policy"]').content);
  record('démo : CSP sans serveur de développement', !/localhost:3000/.test(csp));
  await context.close();
}
// Parcours « Essaie la 0.7.2 » depuis le launcher.
const essais = {
  atlas: page => page.evaluate(() => !document.querySelector('#atlas-view').hidden),
  // L’essai ouvre une note : son titre varie, mais l’action « Voir dans l’Atlas » doit être proposée.
  notes: page => page.getByRole('button', { name: /Voir dans l’Atlas/ }).first().isVisible(),
  coworking: page => page.evaluate(() => /Coworking/.test(document.querySelector('.view:not([hidden]) h1')?.textContent || '')),
  roblox: page => page.evaluate(() => /Roblox/.test(document.querySelector('#modal[open]')?.textContent || document.querySelector('.view:not([hidden])')?.textContent || '')),
  musique: page => page.evaluate(() => !document.querySelector('#music-dock').hidden),
};
for (const [essai, check] of Object.entries(essais)) {
  const { context, page, problems } = await open('apercu/index.html?essai=' + essai);
  await page.waitForSelector('#app-version:not(:empty)', { timeout: 30_000 });
  await page.waitForTimeout(2000);
  record(`essai « ${essai} » ouvre l’écran annoncé`, await check(page));
  record(`essai « ${essai} » sans erreur`, problems.length === 0, problems.slice(0, 3).join(' | '));
  await page.screenshot({ path: join(artefacts, 'essai-' + essai + '.png') });
  await context.close();
}

await browser.close();
server.close();
await writeFile(join(artefacts, 'site-tests.json'), JSON.stringify({ at: new Date().toISOString(), results }, null, 2));
const failed = results.filter(row => !row.ok).length;
console.log(`\n${results.length - failed}/${results.length} vérifications réussies.`);
process.exit(failed ? 1 : 0);
