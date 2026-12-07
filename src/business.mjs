import { dayKey, fromDay } from './model.mjs';

const block=/^```asterelle-business[ \t]*\r?\n([\s\S]*?)^\x60{3}[ \t]*(?=\r?$)/m;
const marker=/^```asterelle-business(?:[ \t]|\r?$)/m;
export const bookPath=project=>project.folder+'/Cahier de tests.md';
export const hypothesisStates=Object.freeze({todo:'À tester',testing:'En cours',supported:'Étayée',revise:'À revoir'});
export const proofKinds=Object.freeze({said:'Déclaration',tried:'Essai observé',committed:'Engagement'});
export const signalNames=Object.freeze({wait:'En attente d’une mesure',go:'Poursuivre',adjust:'Ajuster',stop:'Arrêter'});
export const directions=Object.freeze({higher:'Plus élevé',lower:'Plus bas'});
export const newBook=()=>({version:1,hypotheses:[],proofs:[],trials:[],decisions:[]});
const id=value=>typeof value==='string' && /^[a-zA-Z0-9_-]{1,80}$/.test(value);
const clean=value=>typeof value==='string'?value.trim():'';
const text=(value,max,required=false)=>typeof value==='string' && value.length<=max && (!required||!!value.trim());
const date=value=>typeof value==='string' && /^\d{4}-\d{2}-\d{2}$/.test(value) && dayKey(fromDay(value))===value;
const number=value=>Number.isFinite(value) && Math.abs(value)<=1e9;
const path=value=>text(value,240) && (!value || (/\.md$/i.test(value)&&!/[\\\p{Cc}]/u.test(value) &&
  value.split('/').every(part=>part&&part!=='.'&&part!=='..')));
const bounds=trial=>number(trial.stop)&&number(trial.go)&&
  (trial.direction==='higher'?trial.stop<trial.go:trial.direction==='lower'&&trial.stop>trial.go);
const entry=(items,key)=>items.find(item=>item.id===key);

function unique(items,test) {
  return Array.isArray(items)&&items.every(item=>item&&id(item.id)&&test(item))&&
    new Set(items.map(item=>item.id)).size===items.length;
}

function validBook(book) {
  if(book?.version!==1 || !unique(book.hypotheses,item=>text(item.title,140,true)&&text(item.missing,1200,true)&&
    Object.hasOwn(hypothesisStates,item.state))) return false;
  const hypotheses=new Set(book.hypotheses.map(item=>item.id));
  return unique(book.proofs,item=>hypotheses.has(item.hypothesis)&&Object.hasOwn(proofKinds,item.kind)&&
    text(item.detail,1600,true)&&text(item.source,180,true)&&date(item.on)&&path(item.note)) &&
    unique(book.trials,item=>hypotheses.has(item.hypothesis)&&text(item.title,140,true)&&text(item.metric,80,true)&&
      text(item.unit,30)&&bounds(item)&&unique(item.observations,observation=>date(observation.on)&&
        number(observation.value)&&text(observation.comment,1000))) &&
    unique(book.decisions,item=>(!item.hypothesis||hypotheses.has(item.hypothesis))&&typeof item.hypothesis==='string'&&
      text(item.title,140,true)&&text(item.reason,1800,true)&&text(item.next,1000)&&date(item.on));
}

export function readBook(markdown) {
  const match=block.exec(markdown);
  if(!match) return marker.test(markdown)?null:newBook();
  try {
    const book=JSON.parse(match[1]);
    return validBook(book)?book:null;
  } catch {return null;}
}

export function writeBook(markdown,book) {
  if(!validBook(book)) throw new Error('Une donnée du cahier de tests est invalide.');
  const newline=markdown.includes('\r\n')?'\r\n':'\n';
  const lines=['```asterelle-business',JSON.stringify(book),'```'].join(newline);
  if(block.test(markdown)) return markdown.replace(block,()=>lines);
  if(marker.test(markdown)) throw new Error('Le bloc du cahier est inachevé.');
  return markdown+(markdown.endsWith(newline)?newline:newline+newline)+lines+newline;
}

function numeric(form,name) {
  const raw=clean(form.get(name)).replace(',','.');
  return /^[+-]?(?:\d+(?:\.\d+)?|\.\d+)$/.test(raw)?Number(raw):NaN;
}

function put(items,item) {
  return entry(items,item.id)?items.map(prior=>prior.id===item.id?item:prior):[...items,item];
}

export function reviseBook(book,action,form,makeId) {
  const get=key=>clean(form.get(key));
  const target=get('id');
  const on=get('on');
  const hypothesis=get('hypothesis');
  const title=get('title');
  let next;
  if(action==='hypothesis') {
    const previous=entry(book.hypotheses,target);
    if(target&&!previous) throw new Error('Cette hypothèse n’est plus disponible.');
    const item={id:previous?.id??makeId(),title,missing:get('missing'),state:get('state')};
    next={...book,hypotheses:put(book.hypotheses,item)};
  } else if(action==='proof') {
    const previous=entry(book.proofs,target);
    if(target&&!previous) throw new Error('Cet élément n’est plus disponible.');
    const item={id:previous?.id??makeId(),hypothesis:previous?.hypothesis??hypothesis,
      kind:get('kind'),detail:get('detail'),source:get('source'),on,note:get('note')};
    next={...book,proofs:put(book.proofs,item)};
  } else if(action==='trial') {
    const previous=entry(book.trials,target);
    if(target&&!previous) throw new Error('Cet essai n’est plus disponible.');
    if(previous?.observations.length) throw new Error('Cet essai a déjà des mesures. Crée un autre essai pour changer les seuils.');
    const item={id:previous?.id??makeId(),hypothesis:previous?.hypothesis??hypothesis,title,metric:get('metric'),
      unit:get('unit'),direction:get('direction'),stop:numeric(form,'stop'),go:numeric(form,'go'),observations:[]};
    if(!bounds(item)) throw new Error('Saisis deux seuils distincts dans l’ordre du sens d’amélioration.');
    next={...book,trials:put(book.trials,item)};
  } else if(action==='measure') {
    const trial=entry(book.trials,target);
    if(!trial) throw new Error('Cet essai n’est plus disponible.');
    const observation={id:makeId(),on,value:numeric(form,'value'),comment:get('comment')};
    if(!number(observation.value)) throw new Error('Saisis une mesure numérique entre −1 milliard et 1 milliard.');
    next={...book,trials:put(book.trials,{...trial,observations:[...trial.observations,observation]})};
  } else if(action==='decision') {
    next={...book,decisions:[...book.decisions,{id:makeId(),hypothesis,title,reason:get('reason'),next:get('next'),on}]};
  } else throw new Error('Cette action n’existe plus.');
  if(!validBook(next)) throw new Error('Vérifie les champs et la date avant d’enregistrer.');
  return next;
}

export function signal(trial,observation) {
  if(!observation) return 'wait';
  const value=observation.value;
  if(trial.direction==='higher') {
    if(value>=trial.go) return 'go';
    if(value<=trial.stop) return 'stop';
  } else {
    if(value<=trial.go) return 'go';
    if(value>=trial.stop) return 'stop';
  }
  return 'adjust';
}

export function mostRecent(items) {
  return [...items].reverse().sort((a,b)=>b.on.localeCompare(a.on));
}

const format=new Intl.NumberFormat('fr',{maximumSignificantDigits:17,useGrouping:false});
export const quantity=(value,unit='')=>format.format(value)+(unit?' '+unit:'');

function line(value) {
  return value.trim().replace(/\s+/g,' ').replace(/[\\`*_{}\[\]<>|]/g,'\\$&');
}

export function businessReport(project,book,{on,limits='',questions=''}) {
  const lines=['# Bilan d’exploration — '+line(project),'',on,''];
  for(const item of book.hypotheses) {
    lines.push('## '+line(item.title),'','- État : '+hypothesisStates[item.state],'- À prouver : '+line(item.missing),'');
    for(const proof of mostRecent(book.proofs.filter(proof=>proof.hypothesis===item.id))) {
      lines.push('- '+proof.on+' · '+proofKinds[proof.kind]+' · '+line(proof.source)+' — '+line(proof.detail)+
        (proof.note?' (note du coffre : '+line(proof.note)+')':''));
    }
    for(const trial of book.trials.filter(trial=>trial.hypothesis===item.id)) {
      const results=mostRecent(trial.observations);
      lines.push('','### '+line(trial.title),'','- Mesure : '+line(trial.metric),
        '- Seuil d’arrêt '+(trial.direction==='higher'?'≤ ':'≥ ')+line(quantity(trial.stop,trial.unit)),
        '- Seuil de poursuite '+(trial.direction==='higher'?'≥ ':'≤ ')+line(quantity(trial.go,trial.unit)),
        '- Signal actuel : '+signalNames[signal(trial,results[0])]);
      for(const result of results) lines.push('- '+result.on+' · '+line(quantity(result.value,trial.unit))+
        (result.comment?' — '+line(result.comment):''));
    }
    lines.push('');
  }
  if(book.decisions.length) {
    lines.push('## Décisions prises','');
    for(const decision of mostRecent(book.decisions)) {
      const linked=entry(book.hypotheses,decision.hypothesis);
      lines.push('- '+decision.on+' · '+line(decision.title)+(linked?' · '+line(linked.title):'')+' — '+line(decision.reason)+
        (decision.next?' · Suite : '+line(decision.next):''));
    }
    lines.push('');
  }
  if(limits.trim()) lines.push('## Limites observées','',line(limits),'');
  if(questions.trim()) lines.push('## Questions à creuser','',line(questions),'');
  return lines.join('\n');
}
