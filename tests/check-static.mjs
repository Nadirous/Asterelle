#!/usr/bin/env node
// Contrôle statique du site de distribution (sans navigateur) :
// liens et ressources locales, empreintes SHA-256, cohérence de version, CSP, imports dynamiques de la démo, licences.
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { dirname, join, resolve, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const read = file => readFileSync(join(root, file), 'utf8');
const failures = [];
let checks = 0;
const check = (ok, message) => { checks++; if (!ok) failures.push(message); };

const version = JSON.parse(read('package.json')).version;
const pages = ['index.html', 'guide-installation.html', 'apercu/index.html'];

// 1. Ressources locales référencées par les pages.
for (const page of pages) {
  const html = read(page);
  const base = dirname(join(root, page));
  check(/<html lang="fr"[\s>]/.test(html), `${page} : attribut lang="fr" manquant`);
  check(/<meta name="viewport"/.test(html), `${page} : meta viewport manquante`);
  check(/<title>[^<]+<\/title>/.test(html), `${page} : titre manquant`);
  check(/http-equiv="Content-Security-Policy"/.test(html), `${page} : politique de sécurité du contenu (CSP) absente`);
  for (const [, attr, value] of html.matchAll(/\b(href|src)="([^"]+)"/g)) {
    if (/^(https?:|mailto:|#|data:)/.test(value)) continue;
    const path = value.split(/[?#]/)[0];
    const target = normalize(join(base, decodeURI(path)));
    check(target.startsWith(root) && existsSync(target), `${page} : ${attr}="${value}" introuvable`);
  }
  // Ancres internes (#id) présentes dans la page cible.
  for (const [, value] of html.matchAll(/href="([^"]*#[^"]+)"/g)) {
    if (/^https?:/.test(value)) continue;
    const [file, anchor] = value.split('#');
    const targetPage = file ? normalize(join(base, file.split('?')[0])) : join(root, page);
    if (!existsSync(targetPage)) continue;
    check(readFileSync(targetPage, 'utf8').includes(`id="${anchor}"`), `${page} : ancre ${value} introuvable`);
  }
  check(!/localhost:3000|127\.0\.0\.1:3000/.test(html), `${page} : la CSP autorise encore le serveur de développement`);
}

// 2. Empreintes publiées : format strict, et la version courante est celle des liens de téléchargement.
const sums = readdirSync(root).filter(name => /^SHA256SUMS-\d+\.\d+\.\d+\.txt$/.test(name));
for (const file of sums) {
  const lines = read(file).trim().split(/\r?\n/);
  const v = file.match(/SHA256SUMS-(.+)\.txt/)[1];
  // Depuis 0.8.2 : les deux ZIP, plus éventuellement le launcher et l’installateur Windows.
  const esc = v.replace(/\./g, '\\.');
  const allowed = new RegExp(`^[0-9a-f]{64}  (Asterelle-${esc}-(Installation-Windows-x64|Windows-x64-portable)\\.zip|Asterelle-Launcher-Setup-x64\\.exe|Asterelle-Setup-${esc}-x64\\.exe)$`);
  check(lines.filter(line => /\.zip$/.test(line)).length === 2, `${file} : deux archives ZIP attendues`);
  check(new Set(lines.map(line => line.slice(66))).size === lines.length, `${file} : fichier cité deux fois`);
  for (const line of lines) check(allowed.test(line), `${file} : ligne invalide « ${line} »`);
}
check(sums.includes(`SHA256SUMS-${version}.txt`), `SHA256SUMS-${version}.txt absent`);
const launcher = read('index.html');
for (const kind of ['Installation-Windows-x64', 'Windows-x64-portable']) {
  check(launcher.includes(`releases/download/v${version}/Asterelle-${version}-${kind}.zip`), `index.html : lien ${kind} ${version} absent`);
}

// 3. Cohérence de version entre launcher, guide, README.
for (const file of ['index.html', 'guide-installation.html', 'README.md']) {
  const text = read(file);
  const others = [...new Set([...text.matchAll(/\b0\.\d+\.\d+\b/g)].map(m => m[0]))].filter(v => v !== version);
  check(text.includes(version), `${file} : version ${version} non mentionnée`);
  check(others.every(v => /v0\.7\.1|0\.7\.1/.test(v) ? text.includes('v0.7.1') : false) || others.length === 0, `${file} : autres versions citées ${others.join(', ')}`);
}

// 4. Démo : point d'entrée et tous les fichiers chargés dynamiquement existent.
const demo = read('apercu/index.html');
const entry = demo.match(/src="\.\/assets\/(index-[^"]+\.js)"/)?.[1];
check(!!entry, 'apercu/index.html : point d’entrée introuvable');
if (entry) {
  const bundle = read('apercu/assets/' + entry);
  const imported = new Set([...bundle.matchAll(/["'`]\.\/([A-Za-z0-9_.-]+\.(?:js|mjs|wasm|css|png|woff2|ttf))["'`]/g)].map(m => m[1]));
  for (const file of imported) check(existsSync(join(root, 'apercu', 'assets', file)), `démo : ressource dynamique ${file} absente`);
  check(imported.size > 5, 'démo : aucune ressource dynamique détectée (contrôle inopérant ?)');
}

// 5. Licences des bibliothèques et polices embarquées dans la démo.
const licences = readdirSync(join(root, 'licenses')).join(' ');
for (const name of ['Three', 'JetBrains-Mono', 'bricolage-grotesque', 'dm-sans', 'WebM-Muxer', 'FFlate']) check(licences.includes(name), `licence ${name} absente`);
const assets = readdirSync(join(root, 'apercu', 'assets')).join(' ');
const embedded = { 'pdf-lib': 'pdf-lib', 'pdf.worker': 'pdfjs', 'tesseract': 'Tesseract', 'Liberation': 'Liberation', 'fraunces': 'Fraunces', 'fontkit': 'fontkit' };
for (const [asset, licence] of Object.entries(embedded)) {
  if (assets.includes(asset)) check(new RegExp(licence, 'i').test(licences), `licence ${licence} absente alors que ${asset} est distribué`);
}

console.log(`${checks - failures.length}/${checks} contrôles statiques réussis.`);
for (const failure of failures) console.log('ÉCHEC ' + failure);
process.exit(failures.length ? 1 : 0);
