import assert from 'node:assert/strict';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { setTimeout as delay } from 'node:timers/promises';
import { ClaudeConnection } from '../desktop/claude-connection.mjs';

test('La configuration transmet le code au client local et protège le lien de connexion',async t=>{
  const folder=await mkdtemp(join(tmpdir(),'asterelle-claude-connection-'));
  const file=join(folder,'claude');
  const marker=join(folder,'connected');
  await writeFile(file,`#!/usr/bin/env node
const fs=require('node:fs');
const marker=${JSON.stringify(marker)};
if(process.argv[3]==='status') {
  const loggedIn=fs.existsSync(marker);
  console.log(JSON.stringify({loggedIn}));
  process.exitCode=loggedIn?0:1;
} else if(process.argv[3]==='login') {
  console.log('https://example.com/oauth/authorize?fake=1');
  process.stdout.write('https://claude.ai/oauth/authorize?state=');
  setTimeout(()=>console.log('test\\nPaste code here if prompted >'),15);
  process.stdin.once('data',data=>{
    if(data.toString().trim()==='test-code#state') fs.writeFileSync(marker,'ok');
    process.exit();
  });
}
`,{mode:0o700});
  const opened=[];
  const connection=new ClaudeConnection({changed:()=>{},openExternal:url=>opened.push(url),preferred:()=>null});
  t.after(async()=>{connection.cancel(false);await rm(folder,{recursive:true,force:true});});
  t.mock.method(connection,'executable',async()=>file);
  const wait=async predicate=>{
    for(let i=0;i<80;i++) {
      if(predicate(connection.snapshot())) return;
      await delay(25);
    }
    assert.fail('L’état de Claude Code ne s’est pas mis à jour.');
  };
  assert.equal((await connection.check()).state,'signed-out');
  await connection.start();
  await wait(snapshot=>snapshot.canOpen&&snapshot.needsCode);
  await connection.openLogin();
  assert.deepEqual(opened,['https://claude.ai/oauth/authorize?state=test']);
  assert.doesNotMatch(JSON.stringify(connection.snapshot()),/https:|state=test|test-code/);
  assert.throws(()=>connection.submitCode('bad\ninput'),/Copie le code/);
  connection.submitCode('test-code#state');
  await wait(snapshot=>snapshot.state==='ready');
  assert.equal(connection.snapshot().canOpen,false);
});
