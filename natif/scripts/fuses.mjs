// Lecture et réglage des « fusibles » Electron d'un exécutable (format filaire v1, Electron ≥ 12).
// Un fusible est un octet ASCII « 0 » (désactivé) ou « 1 » (activé) placé après une sentinelle fixe.
// Modifier un octet ne change pas la taille du fichier ; sur un exécutable signé, la signature serait
// invalidée : setFuses refuse donc un PE qui porte une table de certificats (sauf allowSigned).
export const sentinel = 'dL7pKGdnNz796PbbjQWNKmHXBZaB9tsX';
export const fuseNames = [
  'RunAsNode',
  'EnableCookieEncryption',
  'EnableNodeOptionsEnvironmentVariable',
  'EnableNodeCliInspectArguments',
  'EnableEmbeddedAsarIntegrityValidation',
  'OnlyLoadAppFromAsar',
  'LoadBrowserProcessSpecificV8Snapshot',
  'GrantFileProtocolExtraPrivileges',
  'WasmTrapHandlers',
];

function locate(buffer) {
  const at = buffer.indexOf(sentinel);
  if (at < 0) throw new Error('Sentinelle des fusibles Electron introuvable.');
  if (buffer.indexOf(sentinel, at + 1) >= 0) throw new Error('Sentinelle des fusibles présente plusieurs fois.');
  const wire = buffer[at + sentinel.length];
  const count = buffer[at + sentinel.length + 1];
  if (wire !== 1) throw new Error(`Format de fusibles ${wire} non pris en charge.`);
  return { start: at + sentinel.length + 2, count };
}

export function readFuses(buffer) {
  const { start, count } = locate(buffer);
  const fuses = {};
  for (let index = 0; index < count; index += 1) {
    const value = String.fromCharCode(buffer[start + index]);
    fuses[fuseNames[index] || `Fusible${index}`] = value === '1' ? true : value === '0' ? false : value;
  }
  return fuses;
}

export function authenticode(buffer) {
  if (buffer.readUInt16LE(0) !== 0x5a4d) return null; // pas un PE Windows
  const pe = buffer.readUInt32LE(0x3c);
  const optional = pe + 24;
  const directories = optional + (buffer.readUInt16LE(optional) === 0x20b ? 112 : 96);
  return { offset: buffer.readUInt32LE(directories + 32), size: buffer.readUInt32LE(directories + 36) };
}

export function setFuses(buffer, changes, { allowSigned = false } = {}) {
  const signature = authenticode(buffer);
  if (signature?.size && !allowSigned) throw new Error('Exécutable signé : modifier un fusible invaliderait la signature.');
  const { start, count } = locate(buffer);
  for (const [name, enabled] of Object.entries(changes)) {
    const index = fuseNames.indexOf(name);
    if (index < 0 || index >= count) throw new Error(`Fusible inconnu pour cet exécutable : ${name}`);
    const current = String.fromCharCode(buffer[start + index]);
    if (current !== '0' && current !== '1') throw new Error(`Fusible ${name} retiré de ce binaire.`);
    buffer[start + index] = enabled ? 0x31 : 0x30;
  }
  return readFuses(buffer);
}

// Valeur d'intégrité ASAR embarquée par electron-builder (ressource Windows « INTEGRITY/ELECTRONASAR »).
// C'est un JSON en clair : la valeur (64 caractères hexadécimaux) peut être remplacée à taille constante.
export function embeddedAsarHash(buffer, file = 'resources\\\\app.asar') {
  const marker = Buffer.from(`{"file":"${file}","alg":"SHA256","value":"`);
  const at = buffer.indexOf(marker);
  if (at < 0) return null;
  if (buffer.indexOf(marker, at + 1) >= 0) throw new Error('Valeur d’intégrité ASAR présente plusieurs fois.');
  const start = at + marker.length;
  return { start, value: buffer.subarray(start, start + 64).toString('latin1') };
}

export function setEmbeddedAsarHash(buffer, hash) {
  if (!/^[0-9a-f]{64}$/.test(hash)) throw new Error('Empreinte SHA-256 attendue.');
  const found = embeddedAsarHash(buffer);
  if (!found || !/^[0-9a-f]{64}$/.test(found.value)) throw new Error('Ressource d’intégrité ASAR introuvable.');
  buffer.write(hash, found.start, 'latin1');
  return found.value;
}
