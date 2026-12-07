import test from 'node:test';
import assert from 'node:assert/strict';
import { dayPath,getJournal,indexNotes,markdown,searchNotes,shiftDay,unlinkedMentions,writeJournal } from '../src/model.mjs';
import { addProjectTask, projectContaining, projectFromPath } from '../src/projects.mjs';
import { tasksIn } from '../src/productivity.mjs';
import { calendarFile } from '../src/calendar.mjs';

const n=(path,text='')=>({path,text,modified:0});
test('Une tâche de projet conserve le frontmatter et reste hors du code Markdown',()=>{
  const path='Projets/Jeux/Lucioles/Lucioles.md';
  const old='---\r\n---\r\n# Lucioles\r\n\r\n1. [ ] Écrire une règle\r\n\r\n```\r\n- [ ] Exemple';
  const next=addProjectTask(old,'Tester le niveau','2027-01-03');
  assert.equal(next.replace('- [ ] Tester le niveau @2027-01-03\r\n\r\n',''),old);
  assert.deepEqual(tasksIn([n(path,next)]).map(task=>[task.title,task.due]),[
    ['Tester le niveau @2027-01-03','2027-01-03'],['Écrire une règle',undefined],
  ]);
  assert.equal(projectFromPath(path).type,'game');
  assert.equal(projectContaining('Projets/Jeux/Lucioles/Références.md').path,path);
  assert.equal(projectFromPath('Projets/Jeux/Lucioles/Autre.md'),null);
});

test('AST-0614 — export ICS avec événements jour entier ou heure locale et échappement',()=>{
  const title='Résumé, équipe; '+ 'étoile '.repeat(15)+'\\b\nSUIVI:en clair';
  const result=calendarFile([
    {id:'jour',title,day:'2026-12-05',time:''},
    {id:'heure',title:'Démonstration',day:'2026-12-06',time:'09:45'},
    {id:'impossible',title:'Hors calendrier',day:'2026-02-31',time:''},
  ],new Date('2026-12-05T18:00:00Z'));
  const unfolded=result.replace(/\r\n /g,'');
  assert.match(unfolded,/UID:jour@asterelle\.local\r\nDTSTAMP:20261205T180000Z/);
  assert.match(unfolded,/DTSTART;VALUE=DATE:20261205/);
  assert.match(unfolded,/DTSTART:20261206T094500/);
  assert.match(unfolded,/SUMMARY:Résumé\\, équipe\\;/);
  assert.ok(unfolded.includes('\\\\b\\nSUIVI:en clair'));
  assert.doesNotMatch(unfolded,/Hors calendrier/);
  assert.ok(result.split('\r\n').every(line=>Buffer.byteLength(line)<=75));
});

test('A03/A04/A16 — liens wiki, alias, fragments, chemins relatifs et ambiguïtés',()=>{
  const notes=[n('A/Origine.md','[[Cible#Partie|la cible]]\n[Interne](../B/Cible.md)\n\n`[[Lointain]]`\n\n```\n[[Lointain]]\n```'),n('A/Cible.md'),n('B/Cible.md'),n('C/Extérieure.md','[[Cible]] [[B/Cible]]'),n('Lointain.md')];
  const {incoming,links,edges}=indexNotes(notes);
  assert.equal(incoming.get('A/Cible.md').length,1);
  assert.deepEqual(incoming.get('B/Cible.md').map(note=>note.path),['A/Origine.md','C/Extérieure.md']);
  assert.ok(!incoming.has('Lointain.md'));
  assert.equal(links.get('A/Origine.md')[0].label,'la cible');
  assert.equal(links.get('C/Extérieure.md')[0].to,null);
  assert.equal(edges.length,3);
});

test('A05 — mention distincte des liens existants, du code et des mots composés lexicalement',()=>{
  const note=n('Page.md','[[Méthode]] ; `Méthode` ; méthodes ; la MÉTHODE !');
  const notes=[note,n('Méthode.md')];
  const [match]=unlinkedMentions(note,notes,indexNotes(notes).resolve);
  assert.equal(match.start,note.text.lastIndexOf('MÉTHODE'));
  assert.equal(match.label,'MÉTHODE');
});

test('A06 — recherche accentuée en plein texte et classement par titre',()=>{
  const notes=[n('Notes.md','Une étude en optique'),n('Optique.md','Sujet'),n('Audio.md','Écouter')];
  assert.deepEqual(searchNotes(notes,'optique').map(result=>result.note.path),['Optique.md','Notes.md']);
  assert.equal(searchNotes(notes,'etude optique')[0].note.path,'Notes.md');
  assert.equal(searchNotes(notes,'etude audio').length,0);
});

test('A12/A13 — mise à jour du bloc journal et limites calendaires',()=>{
  const custom='# Ma note\n\nAvant la zone.\n';
  const first=writeJournal(custom,{good:'Une réussite',mood:4});
  const withAfter=first+'\nAprès la zone.\n';
  const updated=writeJournal(withAfter,{good:'Je progresse $&',mood:5});
  assert.equal((updated.match(/<!-- Asterelle journal début -->/g)||[]).length,1);
  assert.ok(updated.startsWith(custom));
  assert.ok(updated.endsWith('Après la zone.\n'));
  assert.deepEqual(getJournal(updated),{good:'Je progresse $&',mood:5});
  assert.equal(shiftDay('2024-03-01',-1),'2024-02-29');
  assert.equal(dayPath('2026-12-05',{folder:'',format:'[Jour] YYYY-MM-DD'}),'Jour 2026-12-05.md');
});

test('Le rendu des notes échappe le HTML et n’ouvre pas d’URL active',()=>{
  const result=markdown('<img src=x onerror=alert(1)>\n[test](javascript:alert)');
  assert.match(result,/&lt;img/);
  assert.doesNotMatch(result,/<img|href=/);
});

test('Encodage vocal en PCM WAV mono sur 16 bits',async()=>{
  const {wavPCM}=await import('../src/wave.mjs');
  const bytes=wavPCM([Float32Array.from([-2,-.5,0,.5,2])],16000);
  const view=new DataView(bytes.buffer);
  assert.equal(bytes.length,54);
  assert.equal(new TextDecoder().decode(bytes.slice(0,4)),'RIFF');
  assert.equal(view.getUint32(24,true),16000);
  assert.equal(view.getInt16(44,true),-32768);
  assert.equal(view.getInt16(52,true),32767);
});
