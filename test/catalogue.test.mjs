import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';

test('Chaque idée suivie apparaît une seule fois dans le catalogue validé et dans le suivi',async()=>{
  const [catalogue,suivi]=await Promise.all([
    readFile(new URL('../docs/catalogue-valide.csv',import.meta.url),'utf8'),
    readFile(new URL('../docs/BETA.md',import.meta.url),'utf8'),
  ]);
  const ids=[...catalogue.matchAll(/^(AST-\d{4}|VS-\d{2});/gm)].map(match=>match[1]);
  const source=new Set(ids);
  assert.equal(ids.length,1025);
  assert.equal(source.size,ids.length);
  const alreadyListed=new Set();
  for(const row of suivi.split(/\r?\n/).filter(line=>line.startsWith('| '))) {
    const [,reference,state,check]=row.split('|');
    const tracked=reference.match(/AST-\d{4}|VS-\d{2}/g)||[];
    for(const id of tracked) {
      assert.ok(source.has(id),'Repère hors catalogue '+id);
      assert.ok(!alreadyListed.has(id),'Repère en double '+id);
      assert.ok(state.trim()&&check?.trim(),'État ou essai manquant '+id);
      alreadyListed.add(id);
    }
  }
  assert.ok(alreadyListed.size>0);
});
