import test from 'node:test';
import assert from 'node:assert/strict';
import { duration, extractInstructions, importRubric, isSubmitted, newHomework, plannedSteps, plannedWeeks,
  readHomework, reviseHomework, writeHomework } from '../src/homework.mjs';

const message='Le jardin reçoit des visiteurs chaque été.\n\n## Consignes\n1. Analysez les deux documents.\n'+
  '2. Joignez la bibliographie.\n\n## Indications\nLes annexes doivent être numérotées.\nVous rédigerez une conclusion.';
const work={title:'Les jardins des villes',subject:'Histoire',topic:'Paysages urbains',format:'PDF',
  channel:'platform',statement:message,due:'2027-03-19',minutes:'150',method:'essay'};

function model() {
  let index=0,book=newHomework();
  const apply=(operation,fields)=>{
    const edited=reviseHomework(book,operation,new URLSearchParams(fields),{today:'2027-03-13',makeId:()=>String(++index)});
    book=edited.book;
    return edited.id;
  };
  return {apply,book:()=>book};
}

test('Le devoir par matière démarre avec la bonne méthode et conserve le Markdown existant',()=>{
  const {apply,book}=model();
  const first=apply('work',work);
  apply('work',{...work,title:'Prisme',method:'science'});
  const [essay,lab]=book().works;
  assert.equal(essay.steps[0].title,'Lire le sujet et rechercher les arguments');
  assert.equal(lab.steps[0].title,'Formuler l’hypothèse et préparer le matériel');
  assert.equal(lab.parts[0].title,'Compte rendu');
  const before='# Devoirs\r\n\r\nUne remarque libre.\r\n';
  const after='\r\n## Texte à conserver\r\n';
  const edited=writeHomework(writeHomework(before,newHomework())+after,book());
  assert.ok(edited.startsWith(before)&&edited.endsWith(after));
  assert.equal(edited.replaceAll('\r\n','').includes('\n'),false);
  assert.deepEqual(readHomework(edited),book());
  assert.equal(readHomework(before+'\x60\x60\x60asterelle-homework\n{'),null);
  assert.throws(()=>writeHomework(before+'\x60\x60\x60asterelle-homework\n{',book()),/inachevé/);
  const old=plannedSteps(essay);
  assert.equal(old[0].on,'2027-03-12');
  apply('work',{...work,work:first,due:'2027-04-02',method:'oral'});
  assert.equal(plannedSteps(book().works[0])[0].on,'2027-03-26');
  assert.equal(book().works[0].method,'essay');
  assert.throws(()=>apply('work',{...work,due:'2027-02-29'}),/dates/);
});

test('Les consignes reconnues restent distinctes du contexte et des pièces à remettre',()=>{
  assert.deepEqual(extractInstructions(message),['Analysez les deux documents.','Joignez la bibliographie.',
    'Les annexes doivent être numérotées.','Vous rédigerez une conclusion.']);
  const {apply,book}=model();
  const first=apply('work',work);
  apply('extract',[['work',first],['candidate','0'],['candidate','1']]);
  apply('extract',[['work',first],['candidate','1']]);
  apply('line',{work:first,kind:'parts',title:'Bibliographie finale'});
  let current=book().works[0];
  assert.deepEqual(current.instructions.map(item=>item.title),['Analysez les deux documents.','Joignez la bibliographie.']);
  const piece=current.parts.find(item=>item.title==='Bibliographie finale');
  apply('toggle',{work:first,kind:'parts',id:piece.id});
  current=book().works[0];
  assert.equal(current.parts.find(item=>item.id===piece.id).done,true);
  assert.ok(current.instructions.every(item=>!item.done));
  assert.throws(()=>apply('extract',[['work',first],['candidate','999']]),/sélectionne/i);
});

test('Une grille importée conserve les critères, leurs points et leur source',()=>{
  const grid='\uFEFFCritère\tPoints\r\nClarté du plan\t7,5\r\nRéférences citées\t2,5\r\nPrésentation lisible';
  const {apply,book}=model();
  const first=apply('work',work);
  apply('rubric',{work:first,content:grid,source:'Barème histoire.tsv'});
  const entries=book().works[0].criteria;
  assert.deepEqual(entries.map(item=>[item.title,item.points,item.source]),[
    ['Clarté du plan',7.5,'Barème histoire.tsv'],['Références citées',2.5,'Barème histoire.tsv'],
    ['Présentation lisible',null,'Barème histoire.tsv'],
  ]);
  apply('rubric',{work:first,content:grid,source:'Barème histoire.tsv'});
  apply('toggle',{work:first,kind:'criteria',id:entries[0].id});
  assert.equal(book().works[0].criteria.length,3);
  assert.equal(book().works[0].criteria[0].done,true);
  assert.throws(()=>importRubric('Plan\tquelques points'),/ligne 1/);
});

test('Le planning regroupe les charges, puis l’historique conserve la remise et la correction',()=>{
  const {apply,book}=model();
  const first=apply('work',work);
  apply('work',{...work,title:'Le prisme',subject:'Physique',minutes:'90',method:'science',due:'2027-03-17'});
  const week=plannedWeeks(book())[0];
  assert.equal(week.monday,'2027-03-15');
  assert.equal(duration(week.minutes),'4 h');
  assert.deepEqual(week.works.map(item=>item.title),['Le prisme','Les jardins des villes']);
  apply('line',{work:first,kind:'questions',title:'Quelle source citer en premier ?'});
  apply('receipt',{work:first,on:'2027-03-18',edition:'PDF v2',proof:'Accusé ENT 18 mars à 14 h 12.'});
  apply('correction',{work:first,correction:'La conclusion doit mettre en relation les paysages et la densité.'});
  apply('feedback',{work:first,title:'Citer le deuxième document',quote:'Une référence manque dans le dernier paragraphe.'});
  const handed=book().works[0];
  assert.ok(isSubmitted(handed));
  assert.equal(handed.questions[0].title,'Quelle source citer en premier ?');
  assert.equal(handed.receipts[0].edition,'PDF v2');
  assert.equal(handed.receipts[0].on,'2027-03-18');
  assert.equal(handed.correction,'La conclusion doit mettre en relation les paysages et la densité.');
  assert.equal(handed.feedback[0].quote,'Une référence manque dans le dernier paragraphe.');
  apply('toggle',{work:first,kind:'feedback',id:handed.feedback[0].id});
  assert.equal(book().works[0].feedback[0].done,true);
  assert.equal(duration(plannedWeeks(book())[0].minutes),'1 h 30 min');
});
