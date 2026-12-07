import { test } from 'node:test';
import assert from 'node:assert/strict';
import { makeLevel, readLevel, writeLevel } from '../src/levels.mjs';
import { freshLogic, zoneFields } from '../src/level-logic.mjs';
import { advanceJourney, beginJourney, blocked, indexLevels, interactAt, interactionPrompt,
  moveInventory, restoreCheckpoint, saveCheckpoint } from '../src/level-runtime.mjs';
import { beginRecording, openReplay, recordStep, replayStep } from '../src/level-replay.mjs';

test('Les règles, la porte et le sac agissent dans le jeu, le rejeu et la reprise',()=>{
  const level=makeLevel(8,6,'chapelle');
  level.layers.walls[10]='gate';
  for(const [cell,tile] of [[17,'switch'],[11,'crystal'],[19,'item'],[12,'checkpoint'],[13,'crystal']]) level.layers.objects[cell]=tile;
  level.logic={...freshLogic(),slots:2,
    variables:[{id:'local',name:'Serment',initial:0,scope:'level'},
      {id:'player',name:'Serment',initial:1,scope:'player'},{id:'game',name:'Serment',initial:3,scope:'game'}],
    zones:[zoneFields({id:'guide',name:'Guide',prompt:'Parler au guide',first:17,last:18},level)],
    rules:[{id:'local',trigger:'interact',zone:'guide',action:'set',variable:'local',value:1},
      {id:'player',trigger:'interact',zone:'guide',action:'add',variable:'player',value:2},
      {id:'game',trigger:'interact',zone:'guide',action:'set',variable:'game',value:4,
        condition:{variable:'player',compare:'gte',value:3}}],
    switches:[{cell:17,gates:[10],mode:'open'}],
    collectibles:[{cell:11,condition:{item:'Clé'}},{cell:13,condition:{variable:'local',compare:'eq',value:1}}],
    items:[{cell:19,label:'Clé'}]};
  const next=makeLevel(6,6,'clocher');
  next.logic={...freshLogic(),variables:[{id:'local',name:'Serment',initial:5,scope:'level'},
    {id:'player',name:'Serment',initial:15,scope:'player'},{id:'game',name:'Serment',initial:30,scope:'game'}]};
  level.links[38]={levelId:'clocher',entry:7};
  const first={level:readLevel(writeLevel('# Chapelle',level))},second={level:next};
  const levels=indexLevels([first,second]);
  const journey=beginJourney(levels,first,9);
  const trace=beginRecording(first,9);
  const play=command=>{
    const before=journey.record;
    if(command==='interact') interactAt(before.level,journey.run);
    else if(command==='slots:0:1') moveInventory(journey.run,0,1);
    else advanceJourney(journey,command);
    recordStep(trace,before,journey.record,command,30);
  };
  assert.ok(blocked(first.level,10,journey.run));
  play('right');
  assert.equal(journey.run.index,9);
  play('down');
  assert.equal(blocked(first.level,10,journey.run),false);
  assert.equal(interactionPrompt(first.level,journey.run),'E · Parler au guide');
  assert.equal(interactionPrompt(first.level,journey.run,'pad'),'Y / △ · Parler au guide');
  play('right');play('up');play('right');
  assert.equal(journey.run.collected.size,0);
  play('down');play('slots:0:1');play('left');play('interact');play('right');play('up');
  assert.equal(journey.run.shared.inventory[1].label,'Clé');
  assert.deepEqual([...journey.run.collected],[11]);
  assert.equal(journey.run.variables.Serment,1);
  assert.equal(journey.shared.player.Serment,3);
  assert.equal(journey.shared.game.Serment,4);
  play('right');
  const checkpoint=restoreCheckpoint(levels,JSON.parse(JSON.stringify(saveCheckpoint(journey))));
  assert.equal(checkpoint.run.index,12);
  assert.equal(checkpoint.run.openGates.has(10),true);
  assert.equal(checkpoint.run.pickedItems.has(19),true);
  assert.equal(checkpoint.shared.inventory[1].label,'Clé');
  play('right');
  assert.deepEqual([...journey.run.collected],[11,13]);
  for(const command of ['right','down','down','down']) play(command);
  assert.equal(journey.record,second);
  assert.equal(journey.run.variables.Serment,5);
  assert.equal(journey.shared.player.Serment,3);
  assert.equal(journey.shared.game.Serment,4);
  const replay=openReplay(trace,levels);
  while(replayStep(replay)) {}
  assert.equal(replay.journey.record,second);
  assert.equal(replay.journey.shared.inventory[1].label,'Clé');
  assert.equal(replay.journey.shared.game.Serment,4);
});
