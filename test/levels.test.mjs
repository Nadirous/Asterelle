import test from 'node:test';
import assert from 'node:assert/strict';
import { advanceRun, beginRun, blocked, returnRun, indexLevels, beginJourney, advanceJourney, resolveExit,
  saveCheckpoint, restoreCheckpoint } from '../src/level-runtime.mjs';
import { brush, levelWarnings, makeLevel, makeStarterLevel, readLevel, seedGround, segmentCells, writeLevel } from '../src/levels.mjs';

test('Le parcours des cristaux reste jouable de la plus petite à la plus grande carte',()=>{
  for(const [width,height] of [[6,6],[18,12],[40,40]]) {
    const level=makeStarterLevel(width,height,'premier-parcours');
    assert.deepEqual(readLevel(writeLevel('',level)),level);
    assert.deepEqual(levelWarnings(level),[]);
    assert.equal(level.layers.objects.filter(tile=>tile==='crystal').length,2);
    assert.equal(level.layers.objects.filter(tile=>tile==='checkpoint').length,1);
  }
});

test('Un niveau se relit du Markdown sans modifier le contenu autour du bloc',()=>{
  const text='# Clairière\r\n\r\nObservations de test.\r\n';
  const level=makeLevel(8,6,'clairiere');
  const first=writeLevel(text,level)+'\r\nNotes après la carte.\r\n';
  assert.deepEqual(readLevel(first),level);
  brush(level,'decor',[8,9],'stone');
  const next=writeLevel(first,level);
  assert.ok(next.startsWith(text));
  assert.ok(next.endsWith('\r\nNotes après la carte.\r\n'));
  assert.deepEqual(readLevel(next),level);
  assert.equal(readLevel(next.replace('"stone"', '["stone"]')),null);
  assert.equal(readLevel(next.replace('"stone"', '"grass"')),null);
});

test('Les segments, la graine et les calques restent indépendants',()=>{
  const level=makeLevel(8,8,'a'),other=makeLevel(8,8,'b');
  assert.deepEqual(segmentCells(8,9,13),[9,10,11,12,13]);
  assert.deepEqual(segmentCells(8,29,11),[29,20,11]);
  brush(level,'decor',segmentCells(8,9,13),'pine');
  const scene=structuredClone(level.layers.decor);
  seedGround(level,'Étoile');
  seedGround(other,'Étoile');
  assert.deepEqual(level.layers.ground,other.layers.ground);
  assert.deepEqual(level.layers.decor,scene);
  assert.equal(blocked(level,10),true);
  brush(level,'decor',[10],null);
  assert.equal(blocked(level,10),false);
  brush(level,'walls',[10],'wall');
  assert.equal(blocked(level,10),true);
});

test('AST-0034 : une aide apparaît lors de la première découverte de la mécanique',()=>{
  const level=makeLevel(6,6,'aide');
  brush(level,'objects',[8],'checkpoint');
  brush(level,'objects',[9],'crystal');
  level.hints={spawn:'Utilise les flèches.',crystal:'Ramasse les cristaux pour ouvrir la sortie.'};
  const record={level:readLevel(writeLevel('',level))};
  const levels=indexLevels([record]);
  const journey=beginJourney(levels,record,7);
  assert.equal(journey.run.hint,level.hints.spawn);
  advanceJourney(journey,'right');
  advanceJourney(journey,'right');
  assert.equal(journey.run.hint,level.hints.crystal);
  const restored=restoreCheckpoint(levels,saveCheckpoint(journey));
  advanceJourney(restored,'right');
  assert.equal(restored.run.hint,'');
  assert.equal(beginRun(record.level,7).hint,level.hints.spawn);
});

test('Les départs orientés, le retour et les cristaux se vérifient en jouant',()=>{
  const level=makeLevel(6,6,'parcours');
  brush(level,'objects',[8],'checkpoint');
  brush(level,'objects',[9],'crystal');
  brush(level,'objects',[10],'exit');
  brush(level,'objects',[28],null);
  brush(level,'objects',[19],'spawn','left');
  assert.equal(beginRun(level,19).facing,'left');
  const run=beginRun(level,7);
  assert.equal(run.facing,'right');
  advanceRun(level,run,'right');
  assert.equal(run.checkpoint,8);
  advanceRun(level,run,'right');
  assert.equal(run.collected.size,1);
  returnRun(level,run);
  assert.equal(run.index,8);
  advanceRun(level,run,'right');
  advanceRun(level,run,'right');
  assert.equal(run.won,true);
  const incomplete=beginRun(level,11);
  advanceRun(level,incomplete,'left');
  assert.equal(incomplete.won,false);
  assert.match(incomplete.reason,/cristaux/);
});

test('Les diagnostics signalent un départ bloqué et une sortie isolée',()=>{
  const level=makeLevel(6,6,'impasse');
  brush(level,'objects',[1],'spawn','down');
  brush(level,'walls',[1,3,9,15,21,27,33],'wall');
  assert.ok(levelWarnings(level).some(text=>text.includes('départs sont bloqués')));
  assert.ok(levelWarnings(level).some(text=>text.includes('sans sortie accessible')));
});

test('AST-0007 : une sortie branche vers un départ précis et conserve la progression au retour',()=>{
  const meadow={title:'Prairie',level:makeLevel(6,6,'meadow')};
  const marsh={title:'Marais',level:makeLevel(6,6,'marsh')};
  const grove={title:'Bosquet',level:makeLevel(6,6,'grove')};
  brush(meadow.level,'objects',[8],'crystal');
  brush(meadow.level,'objects',[9,13],'exit');
  brush(marsh.level,'objects',[19],'spawn','left');
  brush(marsh.level,'objects',[20],'exit');
  meadow.level.links[9]={levelId:'marsh',entry:19};
  meadow.level.links[13]={levelId:'grove',entry:7};
  marsh.level.links[20]={levelId:'meadow',entry:7};
  const levels=indexLevels([meadow,marsh,grove]);
  const journey=beginJourney(levels,meadow,7);
  advanceJourney(journey,'right');
  advanceJourney(journey,'right');
  assert.equal(journey.record,marsh);
  assert.equal(journey.run.index,19);
  assert.equal(journey.run.facing,'left');
  advanceJourney(journey,'right');
  assert.equal(journey.record,meadow);
  assert.equal(journey.run.collected.size,1);
  advanceJourney(journey,'down');
  assert.equal(journey.record,grove);
  assert.equal(journey.run.index,7);
  assert.deepEqual(readLevel(writeLevel('# Prairie\n',meadow.level)),meadow.level);
});

test('AST-0046 : une destination absente, bloquée ou ambiguë ne déplace pas le joueur',()=>{
  const source={title:'Prairie',level:makeLevel(6,6,'source')};
  const target={title:'Marais',level:makeLevel(6,6,'target')};
  brush(source.level,'objects',[8],'exit');
  source.level.links[8]={levelId:'target',entry:7};
  const missing=indexLevels([source]);
  assert.match(resolveExit(source.level,8,missing).reason,/introuvable/);
  const duplicate=indexLevels([source,target,{title:'Copie',level:structuredClone(target.level)}]);
  assert.match(resolveExit(source.level,8,duplicate).reason,/même identifiant/);
  const levels=indexLevels([source,target]);
  brush(target.level,'walls',[7],'wall');
  assert.ok(levelWarnings(source.level,levels).some(text=>text.includes('point d’arrivée bloqué')));
  const journey=beginJourney(levels,source,7);
  advanceJourney(journey,'right');
  assert.equal(journey.record,source);
  assert.equal(journey.run.won,false);
  assert.match(journey.run.reason,/bloqué/);
  brush(target.level,'walls',[7],null);
  brush(target.level,'objects',[7],null);
  assert.match(resolveExit(source.level,8,levels).reason,/point d’arrivée introuvable/);
  brush(source.level,'objects',[8],null);
  assert.deepEqual(source.level.links,{});
});

test('Les cartes Markdown de la première version gardent une fin de jeu locale',()=>{
  const level=makeLevel(6,6,'ancienne');
  delete level.links;
  const restored=readLevel(writeLevel('# Ancienne\n',level));
  assert.deepEqual(restored.links,{});
  assert.equal(resolveExit(restored,28,new Map()).kind,'finish');
});

test('AST-0025 : la reprise retrouve le repère actif et les cristaux des scènes précédentes',()=>{
  const meadow={title:'Prairie',level:makeLevel(6,6,'meadow')};
  const marsh={title:'Marais',level:makeLevel(6,6,'marsh')};
  brush(meadow.level,'objects',[8],'crystal');
  brush(meadow.level,'objects',[9],'exit');
  meadow.level.links[9]={levelId:'marsh',entry:7};
  brush(marsh.level,'objects',[8],'checkpoint');
  brush(marsh.level,'objects',[9],'exit');
  marsh.level.links[9]={levelId:'meadow',entry:7};
  const levels=indexLevels([meadow,marsh]);
  const journey=beginJourney(levels,meadow,7);
  advanceJourney(journey,'right');
  advanceJourney(journey,'right');
  assert.equal(advanceJourney(journey,'right'),true);
  const checkpoint=JSON.parse(JSON.stringify(saveCheckpoint(journey)));
  const reopened=restoreCheckpoint(levels,checkpoint);
  assert.equal(reopened.record,marsh);
  assert.equal(reopened.run.index,8);
  assert.equal(reopened.run.facing,'right');
  advanceJourney(reopened,'right');
  assert.equal(reopened.record,meadow);
  assert.equal(reopened.run.collected.size,1);
  brush(marsh.level,'walls',[8],'wall');
  assert.equal(restoreCheckpoint(levels,checkpoint),null);
});
