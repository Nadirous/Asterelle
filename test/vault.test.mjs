import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, mkdir, writeFile, readFile, symlink, rm, rename } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { Vault,makeDemo,validatePath } from '../desktop/vault.mjs';
import { dayPath,getJournal,writeJournal } from '../src/model.mjs';

async function fixture(t) {
  const temp=await mkdtemp(join(tmpdir(),'asterelle-test-'));
  t.after(()=>rm(temp,{recursive:true,force:true}));
  const root=join(temp,'Vault');
  const recovery=join(temp,'Recovery');
  await mkdir(root);
  return {temp,root,recovery,vault:await Vault.open(root,recovery)};
}
test('La corbeille reçoit le dossier du projet et conserve ses fichiers ensemble',async t=>{
  const {temp,root,vault}=await fixture(t);
  const path='Projets/Jeux/Lucioles/Lucioles.md';
  const {rev}=await vault.save(path,'# Lucioles',null);
  const source=join(root,'Projets','Jeux','Lucioles');
  const recycled=join(temp,'Projet recyclé');
  const other=await vault.save('Projets/Jeux/Comète/Comète.md','# Comète',null);
  await writeFile(join(source,'Prototype.lua'),'return 12');
  await assert.rejects(vault.trashProject(path,other.rev,()=>assert.fail('Projet obsolète envoyé à la corbeille')));
  await vault.trashFile('Projets/Jeux/Lucioles/Prototype.lua',file=>rename(file,join(temp,'Fichier recyclé.lua')));
  assert.equal(await readFile(join(temp,'Fichier recyclé.lua'),'utf8'),'return 12');
  await writeFile(join(source,'Prototype.lua'),'return 34');
  await vault.trashProject(path,rev,folder=>rename(folder,recycled));
  assert.equal(await readFile(join(recycled,'Prototype.lua'),'utf8'),'return 34');
  assert.deepEqual((await vault.snapshot()).notes.map(note=>note.path),['Projets/Jeux/Comète/Comète.md']);
});
test('A01/A02/A18 — un coffre vide devient un fichier Markdown et se rouvre',async t=>{
  const {root,recovery,vault}=await fixture(t);
  assert.equal((await vault.snapshot()).notes.length,0);
  const created=await vault.save('Études/Optique.md','# Optique\n\nUne note.\n',null);
  const reopened=await Vault.open(root,recovery);
  const [note]=(await reopened.snapshot()).notes;
  assert.equal(note.rev,created.rev);
  assert.equal(note.text,'# Optique\n\nUne note.\n');
  await reopened.save(note.path,note.text+'Modifié.',note.rev);
  assert.match(await readFile(join(root,'Études','Optique.md'),'utf8'),/Modifié\.$/);
});

test('A01 — la démo peut être modifiée sans être réinitialisée',async t=>{
  const {temp,recovery}=await fixture(t);
  const folder=join(temp,'Démonstration');
  const demo=await makeDemo(folder,recovery);
  const {notes}=await demo.snapshot();
  assert.equal(notes.length,48);
  const [note]=notes;
  await demo.save(note.path,'Brouillon de démo',note.rev);
  assert.equal((await (await makeDemo(folder,recovery)).snapshot()).notes[0].text,'Brouillon de démo');
});

test('Un coffre inchangé ne renvoie pas son contenu, les éditions externes changent sa révision',async t=>{
  const {root,vault}=await fixture(t);
  const file=join(root,'Cours.md');
  await writeFile(file,'# Cours\n');
  const before=await vault.snapshot();
  assert.equal(await vault.snapshot(before.revision),null);
  await writeFile(file,'# Cours corrigé\n');
  const after=await vault.snapshot(before.revision);
  assert.equal(after.notes[0].text,'# Cours corrigé\n');
  assert.notEqual(after.revision,before.revision);
  await rm(file);
  assert.deepEqual((await vault.snapshot(after.revision)).notes,[]);
});

test('A02/A03 — conserve le BOM et les retours CRLF d’une note modifiée',async t=>{
  const {root,vault}=await fixture(t);
  const file=join(root,'origin.md');
  await writeFile(file,'\uFEFF# Titre\r\n\r\n[[Sujet|Alias]]\r\n');
  const [note]=(await vault.snapshot()).notes;
  assert.equal(note.text,'# Titre\n\n[[Sujet|Alias]]\n');
  await vault.save(note.path,note.text+'Suite\n',note.rev);
  assert.equal(await readFile(file,'utf8'),'\uFEFF# Titre\r\n\r\n[[Sujet|Alias]]\r\nSuite\r\n');
});

test('A17 — une modification distante est indexée, elle survit à la tentative locale',async t=>{
  const {root,vault}=await fixture(t);
  const file=join(root,'Note.md');
  const {rev}=await vault.save('Note.md','Version une',null);
  await vault.snapshot();
  await writeFile(file,'Version externe');
  assert.equal((await vault.snapshot()).notes[0].text,'Version externe');
  const result=await vault.save('Note.md','Version locale',rev);
  assert.equal(result.conflict,true);
  assert.equal(await readFile(result.backup,'utf8'),'Version locale');
  assert.equal(await readFile(file,'utf8'),'Version externe');
});

test('A17 — création concurrente et suppression externe ne perdent aucun texte',async t=>{
  const {root,vault}=await fixture(t);
  const [first,second]=await Promise.all([vault.save('Simultanée.md','Premier',null),vault.save('Simultanée.md','Second',null)]);
  assert.ok(first.rev);
  assert.ok(second.conflict);
  assert.equal(await readFile(second.backup,'utf8'),'Second');
  await rm(join(root,'Simultanée.md'));
  const deleted=await vault.save('Simultanée.md','Édition post-suppression',first.rev);
  assert.ok(deleted.conflict);
  assert.equal((await vault.snapshot()).notes.length,0);
});

test('A16/A12 — réglages des notes quotidiennes en lecture seule et ajout au Markdown',async t=>{
  const {root,vault}=await fixture(t);
  await mkdir(join(root,'.obsidian'));
  const setting='{"folder":"Quotidien","format":"YYYY/MM/DD"}';
  const file=join(root,'.obsidian','daily-notes.json');
  await writeFile(file,setting);
  const daily=(await vault.snapshot()).daily;
  const path=dayPath('2026-12-05',daily);
  assert.equal(path,'Quotidien/2026/12/05.md');
  const original='# Note quotidienne\n\nMon agenda privé.\n';
  const {rev}=await vault.save(path,original,null);
  const updated=writeJournal(original,{mood:4,good:'Un projet terminé'});
  await vault.save(path,updated,rev);
  const [note]=(await vault.snapshot()).notes;
  assert.ok(note.text.startsWith(original));
  assert.deepEqual(getJournal(note.text),{mood:4,good:'Un projet terminé'});
  assert.equal(await readFile(file,'utf8'),setting);
});

test('A18 — refuse les chemins privés, les sorties du coffre et les liens symboliques',async t=>{
  const {root,temp,vault}=await fixture(t);
  for(const name of ['../Note.md','C:/Note.md','.obsidian/note.md','LPT1.md','A\\B.md','/Note.md','A /B.md']) assert.throws(()=>validatePath(name));
  const external=join(temp,'externe');
  await mkdir(external);
  await writeFile(join(external,'Note.md'),'Privé');
  await symlink(external,join(root,'Raccourci'),process.platform==='win32'?'junction':'dir');
  assert.equal((await vault.snapshot()).notes.length,0);
  await assert.rejects(vault.save('Raccourci/Note.md','Altération',null),/symbolique/);
  assert.equal(await readFile(join(external,'Note.md'),'utf8'),'Privé');
});

test('A02 — déplaçement exclusif et corbeille avec copie locale',async t=>{
  const {root,vault}=await fixture(t);
  const old=await vault.save('Note.md','Texte intégral',null);
  await vault.save('Occupée.md','Ne pas écraser',null);
  await assert.rejects(vault.relocate('Note.md','Occupée.md',old.rev),/occupe déjà/);
  assert.equal(await readFile(join(root,'Occupée.md'),'utf8'),'Ne pas écraser');
  const moved=await vault.relocate('Note.md','Projet/Note.md',old.rev);
  assert.equal(await readFile(moved.backup,'utf8'),'Texte intégral');
  assert.equal(await readFile(join(root,'Projet','Note.md'),'utf8'),'Texte intégral');
  await assert.rejects(readFile(join(root,'Note.md')),{code:'ENOENT'});
  const trashed=await vault.trash('Projet/Note.md',old.rev,file=>rm(file));
  assert.equal(await readFile(trashed.backup,'utf8'),'Texte intégral');
  assert.equal((await vault.snapshot()).notes.length,1);
});
