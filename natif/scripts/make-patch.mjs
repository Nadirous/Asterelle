#!/usr/bin/env node
// Produit un correctif unifié (format git apply -p1) entre une copie de base et la copie corrigée.
// Usage : node natif/scripts/make-patch.mjs 0002-nom.patch desktop/main.mjs [autres fichiers…]
// ASTERELLE_PATCH_BASE désigne la base (par défaut la copie de référence intacte).
// Un fichier absent de la base est traité comme une création.
import { spawnSync } from 'node:child_process';
import { existsSync, writeFileSync } from 'node:fs';
import { join, resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const repo = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const version = process.env.ASTERELLE_BASE_VERSION || '0.8.2';
const [name, ...files] = process.argv.slice(2);
if (!name || !files.length) {
  console.error('Usage : make-patch.mjs <nom.patch> <fichier relatif>…');
  process.exit(2);
}
const base = resolve(process.env.ASTERELLE_PATCH_BASE || join(repo, 'natif', '.work', `app-${version}`));
const work = join(repo, 'natif', '.work', 'app');
let output = '';
for (const file of files) {
  const before = join(base, file);
  const created = !existsSync(before);
  const result = spawnSync('diff', ['-u', '--label', created ? '/dev/null' : 'a/' + file, '--label', 'b/' + file,
    created ? '/dev/null' : before, join(work, file)], { encoding: 'utf8' });
  if (result.status === 2) throw new Error(result.stderr);
  output += result.stdout;
}
if (!output) throw new Error('Aucune différence.');
writeFileSync(join(repo, 'natif', 'patches', version, name), output);
console.log('Correctif écrit : natif/patches/' + version + '/' + name);
