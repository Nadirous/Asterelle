import test from 'node:test';
import assert from 'node:assert/strict';
import { cardQueue, editCard, newDeck, rateCard, readDeck, reviewSides, sameAnswer,
  sessionReport, studyFields, validIntervals, writeDeck } from '../src/study.mjs';
import { importCards } from '../src/study-import.mjs';

const today='2026-12-05';
const fields=(prompt,chapter='Général')=>({kind:'qa',prompt,answer:'Référence',chapter,hints:['Premier indice','Deuxième indice']});
const card=(id,chapter='Général',date=today)=>editCard(fields(id,chapter),date,null,id);

test('Les cartes et les intervalles sont restaurés sans modifier les notes autour du bloc',()=>{
  const deck={...newDeck(),cards:[card('a')]};
  const intro='# Paquet\r\n\r\nContexte du cours.\r\n';
  const trailing='\r\n## Notes privées\r\nÀ compléter.\r\n';
  const starting=writeDeck(intro,deck)+trailing;
  assert.deepEqual(readDeck(starting),deck);
  deck.cards.push(card('b','Vocabulaire'));
  const replaced=writeDeck(starting,deck);
  assert.ok(replaced.startsWith(intro));
  assert.ok(replaced.endsWith(trailing));
  assert.deepEqual(readDeck(replaced),deck);
  assert.equal(readDeck('## Discussion'),null);
  assert.equal(readDeck(replaced.replace('"id":"b"','"id":"a"')),null);
});

test('Les cartes à trous masquent seulement les éléments choisis et acceptent une réponse saisie',()=>{
  const form=new URLSearchParams({kind:'cloze',chapter:'Chimie',prompt:'{{H₂O}} contient {{deux}} atomes d’hydrogène.',
    hints:'Une molécule commune.\r\n\r\nCombien ?'});
  const data=studyFields(form);
  assert.deepEqual(data.hints,['Une molécule commune.','Combien ?']);
  assert.deepEqual(reviewSides(data,true),{
    question:'[…] contient […] atomes d’hydrogène.',
    solution:'H₂O contient deux atomes d’hydrogène.',
    comparison:'H₂O ; deux',
  });
  assert.equal(sameAnswer(' h₂o;deux ',reviewSides(data,false).comparison),true);
  assert.equal(sameAnswer('a','à'),false);
  assert.throws(()=>studyFields(new URLSearchParams({kind:'cloze',prompt:'{{   }}'})),/éléments/);
  assert.equal(reviewSides(fields('Question'),true).question,'Référence');
});

test('Les rappels suivent la difficulté, les dates locales et les intervalles configurés',()=>{
  const intervals={again:2,known:4,easy:9};
  assert.ok(validIntervals(intervals));
  assert.ok(!validIntervals({again:4,known:2,easy:9}));
  const known=rateCard(card('a'),'known',intervals,'2026-12-30');
  assert.equal(known.due,'2027-01-03');
  const easy=rateCard(known,'easy',intervals,known.due);
  assert.equal(easy.interval,12);
  assert.equal(easy.due,'2027-01-15');
  const again=rateCard(easy,'again',intervals,easy.due);
  assert.equal(again.interval,2);
  assert.equal(again.due,'2027-01-17');
  assert.equal(editCard({...fields('a'),chapter:'Révisé'},today,again).due,again.due);
  assert.equal(editCard({...fields('a'),answer:'Corrigé'},today,again).due,today);
});

test('Une séance isole le chapitre, les cartes à échéance et les options de mélange',()=>{
  const cards=[card('a','I','2026-12-03'),card('b','I','2026-12-04'),card('c','II'),card('d','II','2026-12-06')];
  assert.deepEqual(cardQueue(cards,{today,chapter:'II'}).map(x=>x.id),['c']);
  assert.deepEqual(cardQueue(cards,{today,chapter:'II',practice:true}).map(x=>x.id),['c','d']);
  assert.deepEqual(cardQueue(cards,{today,alternate:true}).map(x=>x.id),['a','c','b']);
  assert.deepEqual(cardQueue(cards,{today,shuffle:true,random:()=>0}).map(x=>x.id),['b','c','a']);
});

test('Le bilan Markdown indique les rappels, la confiance et le temps jusqu’à révélation',()=>{
  const report=sessionReport('Chimie',[{question:'Que désigne\nH₂O ?',chapter:'Molécules',rating:'known',
    confidence:'high',due:'2026-12-08',duration:1450}],today);
  assert.match(report,/# Bilan de révision — Chimie/);
  assert.match(report,/## Que désigne H₂O/);
  assert.match(report,/Temps de rappel : 1 s/);
  assert.match(report,/Confiance avant révélation : Très sûr/);
  assert.match(report,/Prochaine révision : 2026-12-08/);
});

test('AST-0360 : import CSV et tabulé, champs multilignes et doublons',()=>{
  const existing=[editCard({kind:'qa',prompt:'Capitale ?',answer:'Paris',chapter:'Europe',hints:[]},today,null,'old')];
  const csv='\uFEFFQuestion;Réponse;Chapitre;Indices\r\n"Capitale ?";Paris;Europe;\r\n'+
    '"Que dit le texte, exactement ?";"« Bonjour » puis ""merci"".\r\nDeuxième ligne.";Français;"Salutation\nPolitesse"';
  const imported=importCards(csv,existing,{today,makeId:()=> 'imported'});
  assert.equal(imported.duplicate,1);
  assert.equal(imported.cards.length,1);
  assert.equal(imported.cards[0].answer,'« Bonjour » puis "merci".\nDeuxième ligne.');
  assert.deepEqual(imported.cards[0].hints,['Salutation','Politesse']);
  const tabbed=importCards('Q\tR\nA\tB',[],{chapter:'Géographie',today,makeId:()=> 'tsv'});
  assert.equal(tabbed.cards[0].chapter,'Géographie');
  assert.throws(()=>importCards('Question ; "Réponse',[],{today,makeId:()=> 'bad'}),/guillemet/);
});
