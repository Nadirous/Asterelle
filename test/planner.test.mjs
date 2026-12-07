import test from 'node:test';
import assert from 'node:assert/strict';
import { calendarFile, canReserve, eventTimeLabel, freeSlots, slotOptions } from '../src/calendar.mjs';
import { addProjectTask } from '../src/projects.mjs';
import { captureExcerpt, cleanTaskFilters, closeTasks, ensureTaskId, filteredTasks, inTaskFolder, reviseTask, taskFields,
  taskGroups, tasksIn } from '../src/tasks.mjs';

const note=(path,text)=>({path,text,rev:'a'});
const form=value=>new Map(Object.entries(value));

test('Les métadonnées laissent intacts le Markdown, les anciennes tâches et le passage source',()=>{
  const existing='---\r\ntheme: atelier\r\n---\r\n# Notes\r\n\r\nTexte d’origine.\r\n- [x] Une ancienne action @2027-01-03\r\n\x60\x60\x60\r\n- [ ] Code à ignorer\r\n\x60\x60\x60\r\n';
  const fields=taskFields(form({title:'Envoyer le relevé pour demain',minutes:'12',energy:'low'}),{id:'one',
    excerpt:'Texte d’origine avec --> et accents.'});
  const generated=addProjectTask(existing,fields.title,fields.due,fields.meta);
  assert.match(generated,/^---\r\ntheme: atelier\r\n---\r\n# Notes\r\n/);
  assert.ok(generated.includes('Texte d’origine.\r\n- [x] Une ancienne action @2027-01-03\r\n'));
  assert.ok(!generated.replaceAll('\r\n','').includes('\n'));
  const [task,old]=tasksIn([note('Essais/Notes.md',generated)]);
  assert.equal(task.vagueDate,'demain');
  assert.equal(task.excerpt,'Texte d’origine avec --> et accents.');
  assert.equal(task.minutes,12);
  assert.equal(task.energy,'low');
  assert.equal(old.done,true);
  assert.equal(old.due,'2027-01-03');
  const next=reviseTask(generated,task.index,{...fields,due:'2027-01-06'});
  assert.equal(tasksIn([note('Essais/Notes.md',next)])[0].vagueDate,undefined);
  assert.equal(tasksIn([note('Essais/Notes.md',next)])[0].due,'2027-01-06');
  const registered=ensureTaskId(next,old.index,'older');
  assert.equal(ensureTaskId(registered,old.index,'other'),registered);
  assert.equal(tasksIn([note('Essais/Notes.md',registered)])[1].id,'older');
  const capture='# Capture rapide\n\nLa lumière manque à l’entrée.\n';
  assert.equal(captureExcerpt(addProjectTask(capture,fields.title,fields.due,fields.meta)),'La lumière manque à l’entrée.');
});

test('Les filtres se combinent avec le dossier et les différentes durées et énergies',()=>{
  const fill=(title,minutes,energy,id)=>addProjectTask('# Tâches\n',title,'',
    taskFields(form({title,minutes,energy}),{id}).meta);
  const items=tasksIn([
    note('Projets/Pont/Actions.md',fill('Dessiner le plan','12','low','one')+'- [ ] À voir\n'),
    note('Projets/Pont/Sub/Fiche.md',fill('Chercher des idées','45','medium','two')),
    note('Projets/Pont voisin/Actions.md',fill('Examiner le site','15','low','three')),
    note('Racine.md','- [ ] Un billet pour vendredi\n- [x] Archive\n'),
  ]);
  const project=items.filter(task=>inTaskFolder(task,'Projets/Pont'));
  assert.deepEqual(filteredTasks(project,cleanTaskFilters({status:'clarify'})).map(task=>task.label),['À voir']);
  assert.deepEqual(filteredTasks(project,cleanTaskFilters({status:'quick'})).map(task=>task.id),['one']);
  const byTime=cleanTaskFilters({minutes:'60',order:'minutes'});
  assert.deepEqual(taskGroups(filteredTasks(project,byTime),byTime.order).map(group=>group.label),['15 min ou moins','31 à 60 min']);
  const byEnergy=cleanTaskFilters({energy:'medium',order:'energy'});
  assert.deepEqual(taskGroups(filteredTasks(project,byEnergy),byEnergy.order).map(group=>group.label),['Moyenne']);
  assert.equal(items.find(task=>task.label==='Un billet pour vendredi').vagueDate,'pour vendredi');
  assert.equal(items.filter(task=>inTaskFolder(task,'/')).length,2);
});

test('Les tâches proches signalent les répétitions probables et conservent les deux sources',()=>{
  const tasks=tasksIn([
    note('A.md','- [ ] Envoyer le devis du jardin @2027-01-03\n- [x] Transférer le devis'),
    note('B.md','- [ ] Envoyer le devis pour le jardin municipal'),
    note('C.md','- [ ] Acheter de la peinture\n- [ ] À voir'),
  ]);
  const pairs=closeTasks(tasks);
  assert.equal(pairs.length,1);
  assert.deepEqual([pairs[0].first.note.path,pairs[0].second.note.path],['A.md','B.md']);
  const repeated=Array.from({length:260},(_,i)=>note('Page '+i+'.md','- [ ] Envoyer le devis du jardin'));
  assert.equal(closeTasks(tasksIn(repeated)).length,30);
});

test('Le créneau libre comprend les marges et respecte les rendez-vous antérieurs',()=>{
  const day='2027-01-12';
  const events=[{day,time:'10:00',duration:30,bufferBefore:5,bufferAfter:10},{day,time:'12:00'}];
  const options=slotOptions(form({duration:'20',bufferBefore:'5',bufferAfter:'10'}));
  assert.deepEqual(freeSlots(events,day,'09:00','11:30',options),['09:05','09:20','10:50']);
  assert.equal(canReserve(events,day,'10:45',options),true);
  assert.equal(canReserve(events,day,'10:40',options),false);
  assert.equal(canReserve(events,day,'11:25',options),true);
  assert.equal(canReserve(events,day,'11:40',options),false);
  assert.equal(canReserve(events,day,'00:00',options),false);
  assert.deepEqual(freeSlots([{day,time:''}],day,'09:00','18:00',options),[]);
  assert.throws(()=>freeSlots(events,day,'18:00','09:00',options),/plage/);
  const taskEvent={day,time:'10:45',title:'Vérifier le plan',...options,id:'linked',task:{id:'one',path:'Essais/Notes.md'}};
  assert.equal(eventTimeLabel(taskEvent),'10:45–11:05 · 5 min avant · 10 min après');
  assert.match(calendarFile([taskEvent]),/DTSTART:20270112T104500\r\nDTEND:20270112T110500/);
});
