import { dayKey, fromDay, shiftDay } from './model.mjs';
import { oralPreparation } from './oral-preparation.mjs';
import { cardMedia, mediaItems } from './study-media.mjs';

const block=/^```asterelle-study[ \t]*\r?\n([\s\S]*?)^\x60{3}[ \t]*(?=\r?$)/m;
export const defaultIntervals=Object.freeze({again:1,known:3,easy:7});
export const ratingNames=Object.freeze({again:'À revoir',known:'Retenu',easy:'Facile'});
export const confidenceNames=Object.freeze({low:'Incertain',medium:'Assez sûr',high:'Très sûr'});
export const mistakeNames=Object.freeze({forgot:'Oubli',confused:'Confusion'});
export const newDeck=()=>({version:1,intervals:{...defaultIntervals},cards:[]});
export const studyPath=project=>project.folder+'/Révisions/Cartes de révision.md';
const clean=(value)=>typeof value==='string'?value.trim():'';
const day=value=>typeof value==='string' && /^\d{4}-\d{2}-\d{2}$/.test(value) && dayKey(fromDay(value))===value;
const validId=value=>typeof value==='string'&&/^[a-zA-Z0-9_-]{1,80}$/.test(value);
const maxInterval=3650;

export function clozeParts(text) {
  const parts=[];
  let offset=0;
  for(const match of text.matchAll(/\{\{([^{}\r\n]+)\}\}/g)) {
    if(!match[1].trim()) continue;
    if(match.index>offset) parts.push({text:text.slice(offset,match.index),blank:false});
    parts.push({text:match[1],blank:true});
    offset=match.index+match[0].length;
  }
  if(offset<text.length) parts.push({text:text.slice(offset),blank:false});
  return parts;
}

export function studyFields(form) {
  const kind=form.get('kind');
  const prompt=clean(form.get('prompt'));
  const answer=kind==='qa'?clean(form.get('answer')):'';
  const hints=clean(form.get('hints')).split(/\r?\n/).map(clean).filter(Boolean);
  if(!['qa','cloze'].includes(kind)) throw new Error('Choisis un type de carte.');
  if(!prompt || prompt.length>4000) throw new Error('Écris une question ou un texte de 4 000 caractères maximum.');
  if(kind==='qa' && (!answer || answer.length>4000)) throw new Error('Écris une réponse de 4 000 caractères maximum.');
  if(kind==='cloze' && !clozeParts(prompt).some(part=>part.blank)) throw new Error('Entoure les éléments à cacher avec {{ et }}.');
  const chapter=clean(form.get('chapter'))||'Général';
  if(chapter.length>80 || hints.some(hint=>hint.length>1000) || hints.join('\n').length>4000) throw new Error('Raccourcis le chapitre ou les indices.');
  const context=clean(form.get('context')).slice(0,500);
  const choices=kind==='qa'?clean(form.get('choices')).split(/\r?\n/).map(line=>{
    const [label,...reason]=line.split('|');
    return {label:label.trim().slice(0,260),reason:reason.join('|').trim().slice(0,420)};
  }).filter(row=>row.label):[];
  if(choices.length>5||new Set(choices.map(row=>row.label.toLocaleLowerCase('fr'))).size!==choices.length||
    choices.some(row=>sameAnswer(row.label,answer))) throw new Error('Choisis au plus cinq propositions différentes de la bonne réponse.');
  return {kind,prompt,answer,chapter,hints,...(context?{context}:{}),...(choices.length?{choices}:{})};
}

export function validIntervals(intervals) {
  return intervals && ['again','known','easy'].every(key=>Number.isInteger(intervals[key])&&intervals[key]>=1&&intervals[key]<=365)
    && intervals.again<=intervals.known && intervals.known<=intervals.easy;
}

export function readDeck(text) {
  const match=block.exec(text);
  if(!match) return null;
  try {
    const source=JSON.parse(match[1]);
    if(source?.version!==1||!Array.isArray(source.cards)||!validIntervals(source.intervals)) return null;
    const ids=new Set();
    const cards=[];
    const media=mediaItems(source.media);
    for(const card of source.cards) {
      if(!validId(card?.id)||ids.has(card.id)||!['qa','cloze'].includes(card.kind)||!clean(card.chapter)||!clean(card.prompt)||
        (card.kind==='qa'?!clean(card.answer):!clozeParts(card.prompt).some(part=>part.blank))||
        !Array.isArray(card.hints)||!card.hints.every(hint=>typeof hint==='string')||
        !day(card.due)||!Number.isInteger(card.interval)||card.interval<0||card.interval>maxInterval) return null;
      ids.add(card.id);
      if(card.context!==undefined&&(typeof card.context!=='string'||card.context.length>500)) return null;
      if(card.choices!==undefined&&(!Array.isArray(card.choices)||card.choices.length>5||
        card.choices.some(item=>typeof item?.label!=='string'||typeof item.reason!=='string'||!item.label||item.label.length>260||item.reason.length>420))) return null;
      const {media:unused,...rest}=card;
      const selected=cardMedia(card,media);
      cards.push({...rest,answer:card.kind==='qa'?card.answer:'',...(selected?{media:selected}:{})});
    }
    const history=source.history===undefined?undefined:source.history.filter(row=>validId(row?.id)&&day(row.date)&&
      typeof row.chapter==='string'&&row.chapter.length<=80&&Object.hasOwn(ratingNames,row.rating)).slice(-3000);
    const exam=day(source.exam?.date)&&Number.isInteger(source.exam.daily)&&source.exam.daily>=1&&source.exam.daily<=100?source.exam:undefined;
    return {version:1,intervals:{again:source.intervals.again,known:source.intervals.known,easy:source.intervals.easy},cards,
      ...(history?{history}:{}),...(exam?{exam}:{}),...(source.oral?{oral:oralPreparation(source.oral)}:{}),
      ...(Object.keys(media).length?{media}:{})};
  } catch {return null;}
}

export function writeDeck(text,deck) {
  const newline=text.includes('\r\n')?'\r\n':'\n';
  const lines=['```asterelle-study',JSON.stringify(deck),'```'].join(newline);
  if(block.test(text)) return text.replace(block,()=>lines);
  return text+(text.endsWith(newline)?newline:newline+newline)+lines+newline;
}

export function editCard(fields,today,previous=null,id=previous?.id) {
  const changed=previous && ['kind','prompt','answer'].some(key=>fields[key]!==previous[key]);
  const {context,choices,...base}=fields;
  const next={...previous,...base,id,due:previous&&!changed?previous.due:today,interval:previous&&!changed?previous.interval:0};
  if(context) next.context=context;else delete next.context;
  if(choices?.length) next.choices=choices;else delete next.choices;
  if(fields.kind!=='qa') delete next.media;
  return next;
}

export function ratingInterval(card,rating,intervals) {
  if(!Object.hasOwn(ratingNames,rating)) throw new Error('Évaluation inconnue.');
  if(rating==='again') return intervals.again;
  return Math.min(maxInterval,Math.max(intervals[rating],card.interval*(rating==='easy'?3:2)));
}

export function rateCard(card,rating,intervals,today) {
  const interval=ratingInterval(card,rating,intervals);
  return {...card,interval,due:shiftDay(today,interval)};
}

export function cardQueue(cards,{today,chapter='',practice=false,shuffle=false,alternate=false,random=Math.random}) {
  const queue=cards.filter(card=>(!chapter||card.chapter===chapter) && (practice||card.due<=today));
  queue.sort((a,b)=>a.due.localeCompare(b.due));
  if(shuffle) {
    for(let i=queue.length-1;i>0;i--) {
      const index=Math.floor(random()*(i+1));
      [queue[i],queue[index]]=[queue[index],queue[i]];
    }
  }
  if(!alternate||chapter) return queue;
  const counts=new Map();
  const rounds=[];
  for(const card of queue){
    const position=counts.get(card.chapter)||0;
    counts.set(card.chapter,position+1);
    rounds[position]??=[];
    rounds[position].push(card);
  }
  return rounds.flat();
}

export function reviewSides(card,reverse) {
  if(card.kind==='cloze') {
    const parts=clozeParts(card.prompt);
    return {question:parts.map(part=>part.blank?'[…]':part.text).join(''),solution:parts.map(part=>part.text).join(''),
      comparison:parts.filter(part=>part.blank).map(part=>part.text.trim()).join(' ; ')};
  }
  if(card.media?.type==='mask') reverse=false;
  const question=reverse?card.answer:card.prompt;
  const solution=reverse?card.prompt:card.answer;
  return {question,solution,comparison:solution};
}

export function sameAnswer(entered,expected) {
  const normalize=value=>value.normalize('NFC').trim().replace(/\s+/g,' ').replace(/\s*;\s*/g,';').toLocaleLowerCase('fr');
  return normalize(entered)===normalize(expected);
}

export function catchUp(cards,today,daily,chapter='') {
  const due=cards.filter(row=>row.due<today&&(!chapter||row.chapter===chapter));
  due.sort((a,b)=>a.due.localeCompare(b.due));
  const dates=new Map(due.map((row,index)=>[row.id,shiftDay(today,Math.floor(index/daily))]));
  return cards.map(row=>dates.has(row.id)?{...row,due:dates.get(row.id)}:row);
}

export function studyProgress(deck) {
  const touched=new Set((deck.history||[]).map(row=>row.id));
  const chapters=new Map(),timeline=new Map();
  for(const card of deck.cards) {
    const info=chapters.get(card.chapter)||{cards:0,recalled:0,forgot:0,confused:0};
    info.cards++;
    if(card.interval>0||touched.has(card.id)) info.recalled++;
    chapters.set(card.chapter,info);
  }
  for(const row of deck.history||[]) {
    const interval=timeline.get(row.date)||{ok:0,missed:0};
    interval[row.rating==='again'?'missed':'ok']++;
    timeline.set(row.date,interval);
    const chapter=chapters.get(row.chapter);
    if(chapter&&row.rating==='again'&&Object.hasOwn(mistakeNames,row.mistake)) chapter[row.mistake]++;
  }
  return {chapters:[...chapters],timeline:[...timeline].sort(([a],[b])=>a.localeCompare(b))};
}

export function examSchedule(cards,history,date,daily,today) {
  const levels=new Map();
  for(const row of history||[]) levels.set(row.id,row.rating);
  const priority=row=>levels.get(row.id)==='again'?0:row.interval===0?1:levels.get(row.id)==='easy'?3:2;
  const ordered=[...cards].sort((a,b)=>priority(a)-priority(b)||a.due.localeCompare(b.due));
  const days=[],unplanned=[];
  ordered.forEach((card,index)=>{
    const offset=Math.floor(index/daily),day=shiftDay(today,offset);
    if(day>date) unplanned.push(card);
    else {
      days[offset]??={date:day,cards:[]};
      days[offset].cards.push(card);
    }
  });
  return {days,unplanned};
}

export function sessionReport(project,results,date) {
  const known=results.filter(item=>item.rating!=='again').length;
  const lines=['# Bilan de révision — '+project,'',date+' · '+results.length+' '+(results.length>1?'cartes':'carte')+' · '+known+' '+(known>1?'retenues':'retenue'),''];
  for(const item of results) {
    lines.push('## '+item.question.replace(/\s+/g,' ').trim(),'',
      '- Chapitre : '+item.chapter,'- Évaluation : '+ratingNames[item.rating],
      '- Temps de rappel : '+Math.round(item.duration/1000)+' s');
    if(item.confidence) lines.push('- Confiance avant révélation : '+confidenceNames[item.confidence]);
    if(item.due) lines.push('- Prochaine révision : '+item.due);
    lines.push('');
  }
  return lines.join('\n');
}
