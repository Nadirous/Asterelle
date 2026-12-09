import { test } from 'node:test';
import assert from 'node:assert/strict';
import { embeddedAsarHash, readFuses, sentinel, setEmbeddedAsarHash, setFuses } from '../scripts/fuses.mjs';

const fake = (fuses = '101100011', { signed = false } = {}) => {
  const pe = Buffer.alloc(0x200);
  pe.writeUInt16LE(0x5a4d, 0); // MZ
  pe.writeUInt32LE(0x80, 0x3c);
  pe.writeUInt16LE(0x20b, 0x80 + 24); // PE32+
  if (signed) { pe.writeUInt32LE(0x1000, 0x80 + 24 + 112 + 32); pe.writeUInt32LE(0x2000, 0x80 + 24 + 112 + 36); }
  const integrity = '[{"file":"resources\\\\app.asar","alg":"SHA256","value":"' + 'a'.repeat(64) + '"}]';
  return Buffer.concat([pe, Buffer.from(sentinel), Buffer.from([1, fuses.length]), Buffer.from(fuses), Buffer.from(integrity)]);
};

test('lit les fusibles au format v1', () => {
  const fuses = readFuses(fake());
  assert.equal(fuses.RunAsNode, true);
  assert.equal(fuses.EnableEmbeddedAsarIntegrityValidation, false);
  assert.equal(fuses.WasmTrapHandlers, true);
});

test('durcit sans changer la taille et refuse un exécutable signé', () => {
  const buffer = fake();
  const size = buffer.length;
  const after = setFuses(buffer, { RunAsNode: false, OnlyLoadAppFromAsar: true });
  assert.equal(after.RunAsNode, false);
  assert.equal(after.OnlyLoadAppFromAsar, true);
  assert.equal(buffer.length, size);
  assert.throws(() => setFuses(fake('101100011', { signed: true }), { RunAsNode: false }), /signé/);
  assert.throws(() => setFuses(fake(), { Inconnu: true }), /inconnu/);
  assert.throws(() => setFuses(fake('1r1100011'), { EnableCookieEncryption: true }), /retiré/);
});

test('refuse une sentinelle dupliquée ou un format inconnu', () => {
  assert.throws(() => readFuses(Buffer.concat([fake(), fake()])), /plusieurs/);
  const other = fake();
  other[other.indexOf(sentinel) + sentinel.length] = 2;
  assert.throws(() => readFuses(other), /Format/);
});

test('remplace l’empreinte ASAR embarquée à taille constante', () => {
  const buffer = fake();
  const size = buffer.length;
  assert.equal(setEmbeddedAsarHash(buffer, 'b'.repeat(64)), 'a'.repeat(64));
  assert.equal(embeddedAsarHash(buffer).value, 'b'.repeat(64));
  assert.equal(buffer.length, size);
  assert.throws(() => setEmbeddedAsarHash(buffer, 'pas-une-empreinte'), /SHA-256/);
});
