import { advanceJourney, beginJourney, directions, interactAt, jumpAt, levelScore, moveInventory, returnRun, tickRun } from './level-runtime.mjs';
const slots=/^slots:([0-7]):([0-7])$/;
const known=command=>['return','interact','jump'].includes(command)||Object.hasOwn(directions,command)||slots.test(command);

export const maxReplaySteps=1200;
const fingerprint=level=>{
  let hash=2166136261;
  for(const char of JSON.stringify(level)) hash=Math.imul(hash^char.codePointAt(0),16777619);
  return hash>>>0;
};

export function beginRecording(record,cell) {
  return {version:1,start:record.level.id,cell,levels:{[record.level.id]:fingerprint(record.level)},steps:[]};
}

export function recordStep(recording,before,after,command,ms) {
  if(!recording||recording.steps.length>=maxReplaySteps) return;
  for(const record of [before,after]) {
    const {id}=record.level;
    if(!Object.hasOwn(recording.levels,id)) Object.defineProperty(recording.levels,id,{value:fingerprint(record.level),enumerable:true});
  }
  recording.steps.push({command,ms:Math.min(3_600_000,Math.max(0,Math.round(ms)))});
}

export function openReplay(trace,levels) {
  if(trace?.version!==1||!trace.levels||!Array.isArray(trace.steps)||!trace.steps.length||trace.steps.length>maxReplaySteps||
    trace.steps.some(step=>!step||!known(step.command)||!Number.isInteger(step.ms)||step.ms<0||step.ms>3_600_000)) return null;
  const start=levels.get(trace.start);
  if(!start||!Object.hasOwn(trace.levels,trace.start)||Object.keys(trace.levels).length>levels.size||
    Object.entries(trace.levels).some(([id,hash])=>!levels.get(id)||fingerprint(levels.get(id).level)!==hash)) return null;
  const journey=beginJourney(levels,start,trace.cell);
  return journey?{trace,journey,index:0}:null;
}

export function replayStep(replay) {
  const step=replay.trace.steps[replay.index];
  if(!step) return false;
  const {journey}=replay;
  tickRun(journey.record.level,journey.run,step.ms);
  if(step.command==='return') returnRun(journey.record.level,journey.run);
  else if(step.command==='interact') interactAt(journey.record.level,journey.run);
  else if(step.command==='jump') jumpAt(journey.record.level,journey.run);
  else if(slots.test(step.command)) {
    const [,from,to]=slots.exec(step.command);
    moveInventory(journey.run,Number(from),Number(to));
  }
  else advanceJourney(journey,step.command);
  replay.index++;
  return true;
}

export function compareReplayScores(trace,levels,level,variants) {
  const replay=openReplay(trace,levels);
  if(!replay||replay.journey.record.level.id!==level.id) throw new Error('Teste ce niveau une fois pour comparer ses barèmes.');
  const run=replay.journey.run;
  while(replayStep(replay)&&replay.journey.run===run) {}
  const scoreRun={...run,won:run.won||run!==replay.journey.run};
  return variants.map(score=>{
    const rows=levelScore({...level,score},scoreRun);
    return {rows,points:rows.reduce((sum,row)=>sum+row.count*row.points,0),elapsed:scoreRun.elapsed,won:scoreRun.won};
  });
}
