import { addProjectTask } from './projects.mjs';

export const routineTriggers={manual:'À ma demande',due:'Quand une tâche arrive à échéance',empty:'Quand le projet n’a plus de tâche ouverte'};
export const routineActions={task:'Créer une tâche',note:'Ajouter un point de suivi',mission:'Noter une consigne pour Claude Code'};

const text=(value,length)=>typeof value==='string'?value.trim().replace(/[\r\n]+/g,' ').slice(0,length):'';
export function routineFields(fields) {
  const name=text(fields.name,65),project=text(fields.project,500),id=text(fields.id,72);
  if(!id||!name||!project||!Object.hasOwn(routineTriggers,fields.trigger)||!Array.isArray(fields.actions)||
    fields.actions.length<1||fields.actions.length>8) throw new Error('Choisis un projet, un déclencheur et une à huit actions.');
  const actions=fields.actions.map(row=>{
    const value=text(row.text,220);
    if(!value||!Object.hasOwn(routineActions,row.kind)) throw new Error('Complète le texte de chaque action.');
    return {kind:row.kind,text:value};
  });
  return {id,name,project,trigger:fields.trigger,actions};
}

export function previewRoutine(routine,{text,day,tasks}) {
  const open=tasks.filter(task=>!task.done),due=open.filter(task=>task.due&&task.due<=day);
  const ready=routine.trigger==='manual'||routine.trigger==='due'&&due.length>0||routine.trigger==='empty'&&!open.length;
  const newLine=text.includes('\r\n')?'\r\n':'\n';
  let updated=text;
  if(ready) {
    for(const action of [...routine.actions].reverse()) {
      if(action.kind==='task') updated=addProjectTask(updated,action.text);
    }
    const log=routine.actions.filter(row=>row.kind!=='task');
    if(log.length) updated+=newLine+newLine+'## '+routine.name+' · '+day+newLine+
      log.map(row=>'- '+(row.kind==='mission'?'Consigne Claude Code · ':'')+row.text).join(newLine)+newLine;
  }
  return {ready,due:due.length,open:open.length,text:updated,actions:ready?routine.actions:[]};
}
