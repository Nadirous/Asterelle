import assert from 'node:assert/strict';
import { test } from 'node:test';
import { beginJourney, levelScore, indexLevels, advanceJourney, tickRun } from '../src/level-runtime.mjs';
import { beginRecording, openReplay, recordStep, replayStep } from '../src/level-replay.mjs';
import { brush, levelPlayOptions, makeLevel, readLevel, writeLevel } from '../src/levels.mjs';
import { freshScene, importModel, readScene, sceneForm, sceneObject, writeScene } from '../src/game-scene.mjs';
import { activityFeedback, activityFrom, freshTests, readTests, writeTests } from '../src/game-tests.mjs';
import { discordWebhook, inspectWebhook, sendDiscord } from '../desktop/discord-release.mjs';
import { updateAnnouncement } from '../src/game-release.mjs';

test('Un rejeu reproduit les déplacements et les collisions et détecte une carte modifiée',()=>{
  const level=makeLevel(6,6,'port');
  level.minimap={enabled:true,fog:true};
  level.score={crystal:10,checkpoint:4,exit:25};
  brush(level,'objects',[8],'crystal');
  brush(level,'walls',[9],'wall');
  brush(level,'objects',[14],'checkpoint');
  const record={title:'Port',level},levels=indexLevels([record]);
  const journey=beginJourney(levels,record,7);
  const trace=beginRecording(record,7);
  for(const direction of ['right','right','down']) {
    advanceJourney(journey,direction);
    recordStep(trace,record,record,direction,150);
  }
  assert.deepEqual([...journey.run.trail],[7,8,14]);
  assert.ok(journey.run.discovered.has(15));
  assert.deepEqual(levelScore(level,journey.run).map(({count,points})=>count*points),[10,4,0]);
  const replay=openReplay(JSON.parse(JSON.stringify(trace)),levels);
  for(let i=0;i<3;i++) assert.ok(replayStep(replay));
  assert.equal(replayStep(replay),false);
  assert.equal(replay.journey.run.index,14);
  assert.equal(replay.journey.run.elapsed,450);
  assert.deepEqual(replay.journey.run.trail,journey.run.trail);
  brush(level,'walls',[9],null);
  assert.equal(openReplay(trace,levels),null);
});

test('Le HUD, le brouillard, le timer et le score sont conservés avec le niveau',()=>{
  const level={...makeLevel(6,6,'jardin'),...levelPlayOptions({minimap:{enabled:true,fog:true},
    hud:{enabled:true,objective:'Trouver la sortie'},timer:2,score:{crystal:10}})};
  const stored=readLevel(writeLevel('# Jardin\n',level));
  assert.deepEqual(stored,level);
  const record={level:stored},journey=beginJourney(indexLevels([record]),record,7);
  tickRun(stored,journey.run,900);
  journey.run.paused=true;
  tickRun(stored,journey.run,2100);
  assert.equal(journey.run.elapsed,900);
  advanceJourney(journey,'right');
  assert.equal(journey.run.index,7);
  journey.run.paused=false;
  tickRun(stored,journey.run,1100);
  assert.equal(journey.run.expired,true);
  advanceJourney(journey,'right');
  assert.equal(journey.run.index,7);
});

test('Les instances gardent leur volume commun et la scène valide les modèles intégrés',()=>{
  const scene=freshScene();
  scene.forms.push(sceneForm({id:'mousse',shape:'box',dimensions:[2,3,4]}));
  scene.objects.push(sceneObject({id:'a',form:'mousse',name:'A'}),sceneObject({id:'b',form:'mousse',name:'B',point:[1,0,2]}));
  assert.deepEqual(readScene(writeScene('# Scène',scene)),scene);
  const encoder=new TextEncoder();
  const valid=encoder.encode(JSON.stringify({asset:{version:'2.0'},meshes:[{primitives:[]}],buffers:[]}));
  assert.equal(atob(importModel(valid,'gltf')),new TextDecoder().decode(valid));
  const remote=encoder.encode(JSON.stringify({asset:{version:'2.0'},meshes:[{}],buffers:[{uri:'https://example.test/a.bin'}]}));
  assert.throws(()=>importModel(remote,'gltf'),/incorporées/);
});

test('Le suivi des étapes rassemble les retours du même niveau et de la bonne version',()=>{
  const row=activityFrom({id:'first',date:'2026-12-07',version:'1.2',scene:'Tutoriel',started:'80',continued:'61'});
  const book={...freshTests(),activity:[row]};
  assert.deepEqual(readTests(writeTests('# Essais',book)),book);
  assert.throws(()=>activityFrom({...row,continued:81}),/joueurs/);
  const good={scene:'tutoriel',version:'',group:'g',body:'Porte invisible'};
  const unrelated={scene:'tutoriel',version:'1.1',body:'Premier essai'};
  assert.deepEqual(activityFeedback(row,{groups:[{id:'g',version:'1.2'}],reports:[good,unrelated]}),[good]);
});

test('La confirmation Discord vise le salon inspecté et ne mentionne aucun utilisateur automatiquement',async()=>{
  const hook='https://discord.com/api/webhooks/123456789012345678/'+ 'a'.repeat(65);
  assert.throws(()=>discordWebhook(hook.replace('discord.com','discord.com.example.test')),/webhook/);
  assert.throws(()=>discordWebhook(hook+'?wait=true'),/webhook/);
  const row={version:'1.2',changes:'Une nouvelle entrée'};
  const text=updateAnnouncement('Les lucioles',{url:'https://www.roblox.com/games/123'},row);
  assert.match(text,/Les lucioles · 1\.2/);
  assert.match(text,/Une nouvelle entrée/);
  const profile={channel_id:'123456789019876543',id:'223456789019876543',guild_id:'323456789019876543',name:'Mises à jour'};
  const inspected=await inspectWebhook(hook,async(url,options)=>{
    assert.equal(url,hook);assert.equal(options.method,undefined);
    return Response.json(profile);
  });
  assert.equal(inspected.channel,profile.channel_id);
  const result=await sendDiscord(inspected,text,async(url,options)=>{
    assert.equal(url,hook+'?wait=true');
    assert.equal(options.method,'POST');
    assert.deepEqual(JSON.parse(options.body),{content:text,allowed_mentions:{parse:[]}});
    return Response.json(profile);
  });
  assert.equal(result.url,'https://discord.com/channels/323456789019876543/123456789019876543/223456789019876543');
});

test('Une coupe assemble ses temps sources et recale les sous-titres séparés',async()=>{
  const {cutList, cutDuration, rangeEntry, readMontage, subtitleFile, writeMontage}=await import('../src/montage.mjs');
  const cuts=[rangeEntry({id:'c2',variant:'A',title:'Deuxième',start:1000,end:1600},'cuts'),
    rangeEntry({id:'c1',variant:'A',title:'Premier',start:0,end:500},'cuts')];
  const titles=[rangeEntry({id:'t',title:'Titre',start:0,end:100,anchor:'upper',style:'color'},'titles')];
  const book={version:1,shots:[],markers:[],cuts,titles};
  const stored=readMontage(writeMontage('# Montage',book));
  assert.deepEqual(stored,book);
  assert.equal(cutDuration(cutList(stored,'A',2600)),1100);
  assert.match(subtitleFile([{start:100,end:1600,title:'Une phrase'}],cuts),/00:00:00\.600\nUne phrase[\s\S]*00:00:00\.700 --> 00:00:01\.100/);
  assert.throws(()=>rangeEntry({id:'t',title:'Image',start:0,end:100,image:'https://example.test/a.png'},'titles'),/visuel/);
});

test('Les prévisions calculent la marge, les notes et les jalons sensibles au retard',async()=>{
  const {freshForecast,hypothesis,criterion,option,projection,rankedOptions,schedule,taskEstimate,readForecast,writeForecast}=await import('../src/forecasts.mjs');
  const book=freshForecast();
  for(const [id,value] of [['quantity',8],['price',40],['unitCost',20],['fixed',13],['days',7]]) {
    book.assumptions.push(hypothesis({id,name:id,source:'Devis',date:'2026-03-16',confidence:'high',values:{optimistic:value*2,base:value,cautious:value/2}}));
    book.projection[id]=id;
  }
  assert.equal(projection(book)[1].margin,147);
  book.criteria=[criterion({id:'time',name:'Délai',weight:2}),criterion({id:'cost',name:'Coût',weight:1})];
  book.options=[option({id:'test',name:'Tester',scores:{time:9,cost:3}},book.criteria)];
  assert.equal(rankedOptions(book)[0].rating,7);
  book.tasks=[taskEstimate({id:'source',name:'Prototype',best:1,usual:3,worst:5}),
    taskEstimate({id:'destination',name:'Mise en ligne',best:1,usual:2,worst:3,deps:['source']}),
    taskEstimate({id:'docs',name:'Guide',best:1,usual:1,worst:1})];
  assert.equal(schedule(book.tasks).end,5);
  assert.deepEqual(schedule(book.tasks).rows.filter(row=>row.critical).map(row=>row.id),['source','destination']);
  assert.equal(schedule(book.tasks,{id:'source',days:2}).end,7);
  assert.throws(()=>schedule([{...book.tasks[0],deps:['destination']},...book.tasks.slice(1)]),/boucle/);
  assert.deepEqual(readForecast(writeForecast('# Prévisions',book)),book);
});

test('Les dates de reprise et la couverture de révision conservent les autres cartes',async()=>{
  const {catchUp,examSchedule,studyProgress,readDeck,writeDeck,newDeck}=await import('../src/study.mjs');
  const make=(id,due,chapter='Physique')=>({id,due,chapter,kind:'qa',question:'Test',prompt:'Question',answer:'Réponse',hints:[],interval:0});
  const first=make('a','2026-04-04'),second=make('b','2026-04-05'),other=make('c','2026-04-09');
  const cards=catchUp([first,second,other],'2026-04-06',1);
  assert.deepEqual(cards.map(row=>row.due),['2026-04-06','2026-04-07','2026-04-09']);
  const history=[{id:'b',date:'2026-04-06',chapter:'Physique',rating:'again',mistake:'confused'}];
  assert.deepEqual(examSchedule(cards,history,'2026-04-06',1,'2026-04-06').days[0].cards.map(row=>row.id),['b']);
  const deck={...newDeck(),cards,history,exam:{date:'2026-04-06',daily:1}};
  assert.deepEqual(readDeck(writeDeck('# Révisions',deck)),deck);
  assert.deepEqual(studyProgress(deck).chapters[0][1],{cards:3,recalled:1,forgot:0,confused:1});
});

test('Un tampon garde ses tuiles et ses orientations sur deux niveaux différents',async()=>{
  const {makeStamp,stampLevel}=await import('../src/levels.mjs');
  const {terrainEdges}=await import('../src/level-runtime.mjs');
  const original=makeLevel(6,6,'a'),other=makeLevel(7,7,'b');
  brush(original,'objects',[8],'spawn','left');
  const stamp=makeStamp(original,'objects',7,8,'Départs','stamp');
  stampLevel(other,stamp,16);
  assert.equal(other.layers.objects[17],'spawn');
  assert.equal(other.facings[17],'left');
  brush(original,'ground',[8,9],'water');
  assert.deepEqual(terrainEdges(original,8,'water'),[true,false,true,true]);
  assert.deepEqual(terrainEdges(original,9,'water'),[true,true,true,false]);
});

test('Les états du tableau et le temps de séance passent par le Markdown ordinaire',async()=>{
  const {ensureTaskId,moveTaskCard,recordTaskWork,tasksIn}=await import('../src/tasks.mjs');
  const initial='## Étapes\r\n- [ ] Terminer le livre @2026-09-11\r\n';
  const assigned=ensureTaskId(initial,1,'task-42');
  const inProgress=moveTaskCard(assigned,1,'doing');
  const [pending]=tasksIn([{path:'Lecture.md',text:inProgress}]);
  assert.equal(pending.column,'doing');
  assert.equal(pending.due,'2026-09-11');
  const timed=recordTaskWork(recordTaskWork(inProgress,1,65),1,30);
  const completed=moveTaskCard(timed,1,'done');
  const [done]=tasksIn([{path:'Lecture.md',text:completed}]);
  assert.ok(done.done);
  assert.equal(done.id,'task-42');
  assert.equal(done.worked,95);
  assert.match(completed,/^## Étapes\r\n- \[x\]/);
});

test('Les stocks refusent une sortie excessive et gardent le total lors d’un transfert',async()=>{
  const {balances,freshInventory,readInventory,stockItem,stockMove,stockPlace,writeInventory}=await import('../src/inventory.mjs');
  const book=freshInventory();
  book.items.push(stockItem({id:'carnet',name:'Carnet',minimum:4}));
  book.places.push(stockPlace({id:'atelier',name:'Atelier'}));
  const move={item:'carnet',date:'2026-03-16',reason:'Préparer les commandes'};
  book.moves.push(stockMove({...move,id:'in',to:'main',quantity:10}),stockMove({...move,id:'carry',from:'main',to:'atelier',quantity:3}));
  assert.deepEqual([...balances(book).get('carnet')],[['main',7],['atelier',3]]);
  assert.deepEqual(readInventory(writeInventory('# Stocks',book)),book);
  assert.throws(()=>balances({...book,moves:[...book.moves,stockMove({...move,id:'too-many',from:'atelier',quantity:4})]}),/dépasse/);
});

test('L’accrochage 3D rapproche les faces et les sommets aux coordonnées attendues',async()=>{
  const { Mesh, BoxGeometry, MeshBasicMaterial }=await import('three');
  const { SceneViewport }=await import('../src/game-scene-view.mjs');
  const target=new Mesh(new BoxGeometry(4,4,4),new MeshBasicMaterial());
  const moving=new Mesh(new BoxGeometry(2,2,2),new MeshBasicMaterial());
  target.position.set(6,2,8);
  const scope={objects:new Map([['target',target],['moving',moving]])};
  const snap=(mode,side)=>SceneViewport.prototype.snap.call(scope,'moving','target',side,mode);
  assert.deepEqual(snap('face','+x'),[9,2,8]);
  assert.deepEqual(snap('vertex','+x'),[9,3,9]);
  assert.deepEqual(snap('face','-z'),[6,2,5]);
});
