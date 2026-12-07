import { dayKey, fromDay } from './model.mjs';

export const energyLabels=Object.freeze({low:'Légère',medium:'Moyenne',high:'Soutenue'});
export const taskColumns=Object.freeze({todo:'À faire',doing:'En cours',review:'À vérifier',done:'Terminé'});
export const minutesLabel=minutes=>minutes<60?minutes+' min':Math.floor(minutes/60)+' h'+(minutes%60?' '+minutes%60+' min':'');
export const validTaskDay=value=>typeof value==='string'&&/^\d{4}-\d{2}-\d{2}$/.test(value)&&dayKey(fromDay(value))===value;
const validId=value=>typeof value==='string'&&/^[a-zA-Z0-9_-]{1,80}$/.test(value);
const marker=/[ \t]+<!-- asterelle-task ([^\r\n]*?) -->[ \t]*$/;
const taskLine=/^(\s*(?:[-*+]|\d+\.) +)\[([ xX])\] +(.*)$/;
const dueMarker=/(?:📅 |@)(\d{4}-\d{2}-\d{2})(?!\d)/;
const relativeDay=/\b(?:après[- ]demain|demain|aujourd’hui|aujourd'hui|(?:cette|la|le) (?:semaine|mois|week[- ]end) (?:prochain(?:e)?|en cours)|(?:lundi|mardi|mercredi|jeudi|vendredi|samedi|dimanche) prochain)\b|(?:avant|pour|d’ici|d'ici) (?:ce |cet )?(?:lundi|mardi|mercredi|jeudi|vendredi|samedi|dimanche)\b/iu;

function readMeta(line) {
  const match=marker.exec(line);
  if(!match) return {};
  try {
    const source=JSON.parse(decodeURIComponent(match[1]));
    if(!source || typeof source!=='object' || Array.isArray(source)) return {};
    return {
      id:validId(source.id)?source.id:undefined,
      minutes:Number.isInteger(source.minutes)&&source.minutes>=1&&source.minutes<=1440?source.minutes:undefined,
      energy:Object.hasOwn(energyLabels,source.energy)?source.energy:undefined,
      clarify:typeof source.clarify==='boolean'?source.clarify:undefined,
      excerpt:typeof source.excerpt==='string'?source.excerpt.slice(0,1200):undefined,
      column:['doing','review'].includes(source.column)?source.column:undefined,
      worked:Number.isSafeInteger(source.worked)&&source.worked>0?source.worked:undefined,
    };
  } catch{return {};}
}

const encodeMeta=meta=>' <!-- asterelle-task '+encodeURIComponent(JSON.stringify(meta)).replaceAll('-','%2D')+' -->';
export const taskSuffix=meta=>meta?encodeMeta(meta):'';

function describe(line,index,note) {
  const match=taskLine.exec(line);
  if(!match) return null;
  const meta=readMeta(line);
  const title=match[3].replace(marker,'').trimEnd();
  const due=title.match(dueMarker)?.[1];
  const label=title.replace(dueMarker,'').replace(/[ \t]{2,}/g,' ').trim();
  return {note,index,title,label,done:match[2]!==' ',due,id:meta.id,minutes:meta.minutes,energy:meta.energy,
    column:match[2]!==' '?'done':meta.column||'todo',worked:meta.worked||0,
    excerpt:meta.excerpt,needsClarity:meta.clarify??/^(?:à voir|à traiter|à faire|penser à|gérer|se renseigner|idée|en attente|préparer|organiser|faire)[.?! ]*$/iu.test(label),
    vagueDate:!validTaskDay(due)?label.match(relativeDay)?.[0]:undefined};
}

export function tasksIn(notes) {
  const tasks=[];
  for(const note of notes) {
    let fence=null;
    note.text.split('\n').forEach((raw,index)=>{
      const line=raw.replace(/\r$/,'');
      const marker=/^\s*(`{3,}|~{3,})(.*)$/.exec(line);
      if(fence) {
        if(marker&&marker[1][0]===fence[0]&&marker[1].length>=fence.length&&!marker[2].trim()) fence=null;
        return;
      }
      if(marker){fence=marker[1];return;}
      const task=describe(line,index,note);
      if(task) tasks.push(task);
    });
  }
  return tasks;
}

export function captureExcerpt(text) {
  return text.replace(/^#[^\r\n]*\r?\n+/,'').split(/\r?\n/)
    .filter(line=>!taskLine.test(line)||!marker.test(line)).join('\n').trim();
}

export function taskFields(form,{id,excerpt,column,worked}={}) {
  const get=key=>String(form.get(key)||'').trim();
  const title=get('title');
  const due=get('due');
  const minutes=get('minutes');
  const energy=get('energy');
  if(!title||title.length>180||/[\r\n]/.test(title)) throw new Error('Écris un intitulé de 180 caractères maximum sur une ligne.');
  if(due&&!validTaskDay(due)) throw new Error('Choisis une échéance valide.');
  if(minutes&&(!/^\d+$/.test(minutes)||Number(minutes)<1||Number(minutes)>1440)) throw new Error('Indique une durée entre 1 et 1 440 minutes.');
  if(energy&&!Object.hasOwn(energyLabels,energy)) throw new Error('Choisis un niveau d’énergie.');
  const meta={id,minutes:minutes?Number(minutes):undefined,energy:energy||undefined,
    clarify:form.get('clarify')==='yes'?true:undefined,excerpt:excerpt||undefined,
    ...(['doing','review'].includes(column)?{column}:{}),...(worked?{worked}:{})};
  return {title,due,meta};
}

function replaceLine(text,index,edit) {
  const rows=text.split('\n');
  const line=rows[index];
  if(typeof line!=='string') throw new Error('La tâche a changé dans le coffre.');
  const match=taskLine.exec(line.replace(/\r$/,''));
  if(!match) throw new Error('La tâche a changé dans le coffre.');
  rows[index]=edit(match,line.replace(/\r$/,''))+(line.endsWith('\r')?'\r':'');
  return rows.join('\n');
}

export function reviseTask(text,index,{title,due,meta}) {
  return replaceLine(text,index,match=>match[1]+'['+match[2]+'] '+title+(due?' @'+due:'')+encodeMeta(meta));
}

export function ensureTaskId(text,index,id) {
  return replaceLine(text,index,(_,line)=>{
    const meta=readMeta(line);
    if(meta.id) return line;
    return line.replace(marker,'').trimEnd()+encodeMeta({...meta,id});
  });
}

export function moveTaskCard(text,index,column) {
  if(!Object.hasOwn(taskColumns,column)) throw new Error('Choisis une colonne du tableau.');
  return replaceLine(text,index,(match,line)=>{
    const meta={...readMeta(line),column:['doing','review'].includes(column)?column:undefined};
    return match[1]+'['+(column==='done'?'x':' ')+'] '+match[3].replace(marker,'').trimEnd()+encodeMeta(meta);
  });
}

export function recordTaskWork(text,index,seconds) {
  if(!Number.isSafeInteger(seconds)||seconds<1) throw new Error('La séance doit durer au moins une seconde.');
  return replaceLine(text,index,(_,line)=>{
    const meta=readMeta(line);
    const worked=(meta.worked||0)+seconds;
    if(!Number.isSafeInteger(worked)) throw new Error('La durée cumulée de cette tâche est trop grande.');
    return line.replace(marker,'').trimEnd()+encodeMeta({...meta,worked});
  });
}

export const defaultTaskFilters=()=>({status:'all',minutes:'',energy:'',order:'note'});
const statuses=new Set(['all','active','done','clarify','quick']);
const orders=new Set(['note','minutes','energy']);

export function cleanTaskFilters(data) {
  const minutes=String(data?.minutes??'');
  return {
    status:statuses.has(data?.status)?data.status:'all',
    minutes:/^\d+$/.test(minutes)&&Number(minutes)>=1&&Number(minutes)<=1440?String(Number(minutes)):'',
    energy:Object.hasOwn(energyLabels,data?.energy)?data.energy:'',
    order:orders.has(data?.order)?data.order:'note',
  };
}

export function inTaskFolder(task,folder) {
  return !folder||(folder==='/'?!task.note.path.includes('/'):task.note.path.startsWith(folder+'/'));
}

const energyRank={low:0,medium:1,high:2};

export function filteredTasks(tasks,filters) {
  return tasks.filter(task=>{
    if((filters.status==='active'||filters.status==='quick'||filters.status==='clarify')&&task.done) return false;
    if(filters.status==='done'&&!task.done) return false;
    if(filters.status==='clarify'&&!task.needsClarity) return false;
    if(filters.status==='quick'&&!(task.minutes>=1&&task.minutes<=15)) return false;
    if(filters.minutes&&!(task.minutes>=1&&task.minutes<=Number(filters.minutes))) return false;
    return !filters.energy||task.energy===filters.energy;
  }).sort((a,b)=>{
    if(filters.order==='minutes') return (a.minutes??1441)-(b.minutes??1441);
    if(filters.order==='energy') return (energyRank[a.energy]??3)-(energyRank[b.energy]??3);
    return 0;
  });
}

export function taskGroups(tasks,order) {
  const groups=new Map();
  for(const task of tasks) {
    let label='';
    if(order==='minutes') {
      const n=task.minutes;
      label=!n?'Sans estimation':n<=15?'15 min ou moins':n<=30?'16 à 30 min':n<=60?'31 à 60 min':'Plus d’une heure';
    } else if(order==='energy') label=energyLabels[task.energy]||'Énergie non renseignée';
    if(!groups.has(label)) groups.set(label,[]);
    groups.get(label).push(task);
  }
  return [...groups].map(([label,entries])=>({label,entries}));
}

const ignored=new Set(['une','les','des','aux','dans','sur','chez','pour','avec','faire','tout','cette','celui','cela','leur','leurs']);
const plain=value=>value.toLocaleLowerCase('fr').normalize('NFD').replace(/\p{M}/gu,'');
const terms=label=>new Set((plain(label).match(/[\p{L}\p{N}]+/gu)||[]).filter(word=>word.length>=3&&!ignored.has(word)));

export function closeTasks(tasks) {
  const active=tasks.filter(task=>!task.done&&!task.needsClarity).map(task=>({task,words:terms(task.label)}));
  const inverted=new Map();
  const pairs=[];
  const strongest=(a,b)=>b.similarity-a.similarity;
  for(const item of active) {
    const matched=new Map();
    for(const word of item.words) {
      for(const other of inverted.get(word)??[]) matched.set(other,(matched.get(other)||0)+1);
    }
    for(const [prior,shared] of matched) {
      const similarity=shared/(item.words.size+prior.words.size-shared);
      if((item.words.size>=2&&similarity===1)||(shared>=3&&similarity>=0.65)) {
        pairs.push({first:prior.task,second:item.task,similarity});
        if(pairs.length>=120) pairs.sort(strongest).splice(30);
      }
    }
    for(const word of item.words) {
      const known=inverted.get(word)??[];
      if(known.length===64) known.shift();
      known.push(item);
      inverted.set(word,known);
    }
  }
  return pairs.sort(strongest).slice(0,30);
}
