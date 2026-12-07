const fence=/^```asterelle-forecast[ \t]*\r?\n([\s\S]*?)^`{3}[ \t]*(?=\r?$)/m;
export const forecastPath=project=>project.folder+'/Prévisions.md';
export const confidence={low:'À vérifier',medium:'Plausible',high:'Bien établie'};
export const variations={optimistic:'Optimiste',base:'Central',cautious:'Prudent'};
export const assumptions={quantity:'Quantité',price:'Prix unitaire',unitCost:'Coût par unité',fixed:'Frais fixes',days:'Délai (jours)'};
export const freshForecast=()=>({version:1,assumptions:[],risks:[],tasks:[],criteria:[],options:[],projection:{}});

const trim=(value,max=90)=>typeof value==='string'?value.trim().slice(0,max):'';
const id=value=>trim(value,70);
const requireText=(value,label,max=90)=>{
  const result=trim(value,max);
  if(!result) throw new Error('Renseigne '+label+'.');
  return result;
};
const numeric=(value,min,max,label)=>{
  const parsed=Number(value);
  if(value==null||value===''||!Number.isFinite(parsed)||parsed<min||parsed>max) throw new Error('Indique '+label+' entre '+min+' et '+max+'.');
  return parsed;
};

export function hypothesis(fields) {
  const date=trim(fields.date,10),day=new Date(date+'T00:00:00Z');
  if(!/^\d{4}-\d{2}-\d{2}$/.test(date)||!Number.isFinite(day.getTime())||day.toISOString().slice(0,10)!==date) {
    throw new Error('Indique une date de référence valide.');
  }
  return {id:id(fields.id),name:requireText(fields.name,'le nom de l’hypothèse'),date,source:requireText(fields.source,'la source ou le raisonnement',400),
    confidence:Object.hasOwn(confidence,fields.confidence)?fields.confidence:'low',
    values:Object.fromEntries(Object.keys(variations).map(key=>[key,numeric(fields.values?.[key],0,1e9,'une valeur')]))};
}

export function risk(fields) {
  return {id:id(fields.id),name:requireText(fields.name,'le risque'),
    probability:numeric(fields.probability,1,5,'une probabilité'),impact:numeric(fields.impact,1,5,'un impact'),
    consequence:requireText(fields.consequence,'l’effet attendu',350),response:requireText(fields.response,'l’action prévue',350)};
}

export function taskEstimate(fields) {
  const best=numeric(fields.best,0,5000,'une durée favorable'),usual=numeric(fields.usual,0,5000,'une durée habituelle'),
    worst=numeric(fields.worst,0,5000,'une durée défavorable');
  if(best>usual||usual>worst) throw new Error('Respecte l’ordre des durées favorable, habituelle et défavorable.');
  return {id:id(fields.id),name:requireText(fields.name,'le jalon'),best,usual,worst,
    done:fields.done===true||fields.done==='on',deps:[...new Set((Array.isArray(fields.deps)?fields.deps:[]).map(id).filter(Boolean))]};
}

export function criterion(fields) {
  return {id:id(fields.id),name:requireText(fields.name,'le nom du critère'),weight:numeric(fields.weight,1,100,'un poids')};
}
export function option(fields,criteria) {
  return {id:id(fields.id),name:requireText(fields.name,'le nom de l’option'),scores:Object.fromEntries(criteria.flatMap(row=>{
    const value=fields.scores?.[row.id];
    return value==null||value===''?[]:[[row.id,numeric(value,0,10,'une note')]];
  }))};
}

export function projection(book,source=book.projection) {
  const parameters=Object.keys(assumptions).map(key=>book.assumptions.find(row=>row.id===source[key]));
  if(parameters.some(item=>!item)) return [];
  return Object.entries(variations).map(([id,label])=>{
    const [quantity,price,unitCost,fixed,days]=parameters.map(row=>row.values[id]);
    const revenue=quantity*price,expense=fixed+quantity*unitCost;
    return {id,label,quantity,days,revenue,expense,margin:revenue-expense};
  });
}

export function rankedOptions(book) {
  const total=book.criteria.reduce((sum,row)=>sum+row.weight,0);
  return book.options.map(item=>{
    const ready=total&&book.criteria.every(row=>Object.hasOwn(item.scores,row.id));
    return {...item,rating:ready?book.criteria.reduce((sum,row)=>sum+row.weight*item.scores[row.id],0)/total:null};
  }).sort((a,b)=>(b.rating??-1)-(a.rating??-1)||a.name.localeCompare(b.name,'fr'));
}

export function schedule(tasks,delay={}) {
  const ordered=[],byId=new Map(tasks.map(row=>[row.id,row])),pending=new Set(),done=new Map();
  function visit(task) {
    if(pending.has(task.id)) throw new Error('Ces dépendances forment une boucle. Choisis des étapes antérieures.');
    if(done.has(task.id)) return done.get(task.id);
    pending.add(task.id);
    const previous=task.deps.map(key=>{
      const row=byId.get(key);
      if(!row) throw new Error('Un jalon dépend d’une étape absente.');
      return visit(row);
    });
    const length=(task.best+4*task.usual+task.worst)/6+(delay.id===task.id?delay.days:0);
    const start=Math.max(0,...previous.map(row=>row.end));
    const result={...task,length,start,end:start+length};
    pending.delete(task.id);done.set(task.id,result);ordered.push(result);
    return result;
  }
  for(const task of tasks) visit(task);
  const end=Math.max(0,...ordered.map(row=>row.end)),next=new Map();
  for(const row of ordered) for(const key of row.deps) next.set(key,[...(next.get(key)||[]),row.id]);
  const late=new Map();
  for(const row of [...ordered].reverse()) {
    const successors=next.get(row.id)||[];
    late.set(row.id,(successors.length?Math.min(...successors.map(id=>late.get(id))):end)-row.length);
  }
  return {end,rows:ordered.map(row=>({...row,critical:Math.abs(late.get(row.id)-row.start)<1e-8}))};
}

export function normalizeForecast(book) {
  if(book?.version!==1||['assumptions','risks','tasks','criteria','options'].some(key=>!Array.isArray(book[key])||book[key].length>100)) {
    throw new Error('Prévision illisible.');
  }
  const normalized={version:1,assumptions:book.assumptions.map(hypothesis),risks:book.risks.map(risk),
    tasks:book.tasks.map(taskEstimate),criteria:book.criteria.map(criterion),options:[],
    projection:Object.fromEntries(Object.keys(assumptions).map(key=>[key,id(book.projection?.[key])]).filter(([,value])=>value))};
  normalized.options=book.options.map(row=>option(row,normalized.criteria));
  for(const key of ['assumptions','risks','tasks','criteria','options']) {
    const list=normalized[key];
    if(list.some(row=>!row.id)||new Set(list.map(row=>row.id)).size!==list.length) throw new Error('Le carnet contient des identifiants en double.');
  }
  schedule(normalized.tasks);
  return normalized;
}

export function readForecast(text) {
  const match=fence.exec(text);
  if(!match) return freshForecast();
  try {return normalizeForecast(JSON.parse(match[1]));}
  catch {throw new Error('Le carnet de prévision est illisible. Le fichier du projet est conservé.');}
}

export function writeForecast(text,book) {
  const line=text.includes('\r\n')?'\r\n':'\n';
  const contents=['```asterelle-forecast',JSON.stringify(normalizeForecast(book)),'```'].join(line);
  return fence.test(text)?text.replace(fence,()=>contents):text+(text.endsWith(line)?line:line+line)+contents+line;
}
