// Outils communs aux tests du code natif d'Asterelle.
// Les modules testés viennent de natif/.work/app (version corrigée) ou, via ASTERELLE_APP_DIR,
// de la copie de référence 0.7.2 pour démontrer un défaut avant correction.
import { mkdtemp, rm } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve, dirname } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const repo = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
export const appDir = resolve(repo, process.env.ASTERELLE_APP_DIR || 'natif/.work/app');

if (!existsSync(join(appDir, 'desktop', 'vault.mjs'))) {
  throw new Error(`Code natif absent dans ${appDir}. Lance d’abord : npm run natif:prepare`);
}

export const load = file => import(pathToFileURL(join(appDir, 'desktop', file)).href);
export const loadApp = file => import(pathToFileURL(join(appDir, file)).href);
export const hasFile = file => existsSync(join(appDir, 'desktop', file));

export async function tempDir(t, prefix = 'asterelle-test-') {
  const dir = await mkdtemp(join(tmpdir(), prefix));
  t.after(() => rm(dir, { recursive: true, force: true }));
  return dir;
}
