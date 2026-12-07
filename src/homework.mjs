import { dayKey, fromDay, shiftDay } from './model.mjs';
import { practiceBook } from './homework-practice.mjs';

const block=/^```asterelle-homework[ \t]*\r?\n([\s\S]*?)^\x60{3}[ \t]*(?=\r?$)/m;
const marker=/^```asterelle-homework(?:[ \t]|\r?$)/m;
export const homeworkPath=project=>project.folder+'/Devoirs.md';
export const newHomework=()=>({version:1,works:[]});
export const channels=Object.freeze({class:'En classe',platform:'ENT ou plateforme',email:'Courriel',other:'Autre'});
export const methods=Object.freeze({
  blank:{label:'Libre',steps:[],parts:[]},
  essay:{label:'Dissertation',steps:[['Lire le sujet et rechercher les arguments',7],['Construire le plan',5],
    ['Rédiger les parties',3],['Relire et vérifier les citations',1]],parts:['Copie rédigée'],
    guide:['Reformule la question centrale et définis les mots importants du sujet.',
      'Associe un argument, une explication et un exemple à chaque partie.',
      'Relis la conclusion et vérifie qu’elle répond à la question posée.']},
  commentary:{label:'Commentaire',steps:[['Repérer les passages et les procédés',5],['Organiser une interprétation',3],
    ['Rédiger et vérifier les citations',1]],parts:['Commentaire rédigé'],
    guide:['Choisis des extraits précis et relève les procédés qui produisent un effet dans le texte.',
      'Regroupe les observations par idée et explique l’effet de chaque citation.',
      'Vérifie que les preuves soutiennent ton interprétation.']},
  report:{label:'Rapport',steps:[['Rassembler les sources et les données',7],['Organiser le plan et les résultats',5],
    ['Rédiger le rapport',3],['Vérifier les références et les annexes',1]],parts:['Rapport','Annexes demandées'],
    guide:['Présente la question et la méthode utilisée avant d’exposer les résultats.',
      'Donne un titre aux figures et indique leurs sources.',
      'Vérifie les renvois et l’ordre des annexes.']},
  calculation:{label:'Calcul',steps:[['Relever les données et les unités',3],['Écrire le calcul',2],
    ['Vérifier le résultat',1]],parts:['Calculs détaillés'],
    guide:['Note les grandeurs connues, leurs unités et la grandeur recherchée.',
      'Écris la relation littérale, effectue les conversions puis remplace les variables par leurs valeurs.',
      'Contrôle l’unité et l’ordre de grandeur avant de présenter la réponse.']},
  science:{label:'Compte rendu scientifique',steps:[['Formuler l’hypothèse et préparer le matériel',6],['Recueillir les observations',4],
    ['Présenter les résultats et la conclusion',2],['Vérifier les unités',1]],parts:['Compte rendu','Données ou schéma demandés'],
    guide:['Écris l’hypothèse, le matériel et le protocole avant de relever les mesures.',
      'Sépare les observations mesurées de leur interprétation.',
      'Rapproche la conclusion de l’hypothèse et indique les limites de l’expérience.']},
  oral:{label:'Exposé',steps:[['Rechercher les exemples',7],['Structurer la présentation',5],['Préparer le support',3],
    ['Répéter à voix haute',1]],parts:['Support de présentation'],
    guide:['Annonce le sujet et le plan dès le début.',
      'Prépare un exemple et une transition courte pour chaque partie.',
      'Répète à voix haute avec un chronomètre et ajuste les passages trop longs.']},
});
const clean=value=>typeof value==='string'?value.trim():'';
const text=(value,max,required=false)=>typeof value==='string'&&value.length<=max&&(!required||!!value.trim());
const label=(value,max)=>text(value,max,true)&&!/[\r\n]/.test(value);
const id=value=>typeof value==='string'&&/^[a-zA-Z0-9_-]{1,80}$/.test(value);
const date=value=>typeof value==='string'&&/^(19\d{2}|20\d{2}|21\d{2})-\d{2}-\d{2}$/.test(value)&&dayKey(fromDay(value))===value;
const integer=(value,min,max)=>Number.isInteger(value)&&value>=min&&value<=max;
const lineKinds=['steps','parts','instructions','questions'];
const toggleKinds=[...lineKinds,'criteria','feedback'];
const comparable=value=>value.trim().normalize('NFC').replace(/\s+/gu,' ').toLocaleLowerCase('fr');
const find=(items,value)=>items.find(item=>item.id===value);
const put=(items,item)=>find(items,item.id)?items.map(prior=>prior.id===item.id?item:prior):[...items,item];
const checked=item=>typeof item.done==='boolean';
const validLine=item=>text(item.title,450,true)&&checked(item);
const points=value=>value===null||(Number.isFinite(value)&&value>=0&&value<=1000);
const before=(due,days)=>shiftDay(due,-days);

function unique(items,limit,validate) {
  return Array.isArray(items)&&items.length<=limit&&items.every(item=>item&&id(item.id)&&validate(item))&&
    new Set(items.map(item=>item.id)).size===items.length;
}

function validBook(book) {
  return book?.version===1&&unique(book.works,350,work=>label(work.title,140)&&label(work.subject,80)&&label(work.topic,140)&&
    label(work.format,100)&&Object.hasOwn(channels,work.channel)&&Object.hasOwn(methods,work.method)&&date(work.due)&&
    integer(work.minutes,1,6000)&&text(work.statement,14000,true)&&
    (work.correction===undefined||text(work.correction,14000))&&
    unique(work.steps,100,item=>validLine(item)&&integer(item.days,0,365))&&
    unique(work.parts,100,validLine)&&unique(work.instructions,100,validLine)&&unique(work.questions,100,validLine)&&
    unique(work.criteria,100,item=>validLine(item)&&points(item.points)&&label(item.source,180))&&
    unique(work.receipts,100,item=>date(item.on)&&label(item.edition,120)&&text(item.proof,3000,true))&&
    unique(work.feedback,100,item=>date(item.on)&&validLine(item)&&text(item.quote,3000,true)));
}

export function readHomework(markdown) {
  const match=block.exec(markdown);
  if(!match) return marker.test(markdown)?null:newHomework();
  try {
    const book=JSON.parse(match[1]);
    for(const work of book.works||[]) if(work.practice!==undefined) work.practice=practiceBook(work.practice);
    return validBook(book)?book:null;
  } catch{return null;}
}

export function writeHomework(markdown,book) {
  if(!validBook(book)) throw new Error('Les données du cahier de devoirs sont invalides.');
  book={...book,works:book.works.map(work=>work.practice?{...work,practice:practiceBook(work.practice)}:work)};
  const newline=markdown.includes('\r\n')?'\r\n':'\n';
  const lines=['```asterelle-homework',JSON.stringify(book),'```'].join(newline);
  if(block.test(markdown)) return markdown.replace(block,()=>lines);
  if(marker.test(markdown)) throw new Error('Le bloc des devoirs est inachevé.');
  return markdown+(markdown.endsWith(newline)?newline:newline+newline)+lines+newline;
}

const bullet=/^(?:[-*+]\s+(?:\[[ xX]\]\s+)?|\d+[.)]\s+|[a-z][.)]\s+)/i;
const heading=/^(?:#{1,6}\s*)?(?:consignes?|travail (?:demandé|à faire)|à rendre|critères(?: d[’']évaluation)?)\s*[:.]?$/iu;
const action=/^(?:(?:vous|tu)\s+)?(?:lire|relire|rédig\w*|analys\w*|justifi\w*|expliqu\w*|compar\w*|calcul\w*|répond\w*|présent\w*|citez|citer|constru\w*|décri\w*|joign\w*|joindre|identifi\w*|montr\w*|montrer|démontr\w*|détermin\w*|vérifi\w*|remett\w*|rendez|rendre|choisi\w*|indiq\w*|établi\w*|propos\w*|utilis\w*|complét\w*|tracez|tracer|relev\w*|illustr\w*|donnez|donner)\b/iu;
const obligation=/(?:\bil faut\b|\b(?:doit|doivent|devra|devront|devez|veillez)\b|\b(?:obligatoires?|exigé(?:e|es|s)?|attendu(?:e|es|s)?)\b)/iu;

export function extractInstructions(statement) {
  const found=new Map();
  let section=false;
  for(const raw of statement.split(/\r?\n/)){
    const line=raw.trim();
    if(heading.test(line)) {section=true;continue;}
    if(/^#{1,6}\s+/.test(line)) {section=false;continue;}
    const listed=bullet.test(line);
    const content=line.replace(bullet,'');
    for(const sentence of content.split(/(?<=[.!?;])\s+/u)){
      const value=sentence.trim();
      if(value.length>450||value.length<3) continue;
      if((listed&&section)||action.test(value)||obligation.test(value)) found.set(comparable(value),value);
    }
  }
  return [...found.values()].slice(0,40);
}

function decimal(raw,line) {
  if(!raw) return null;
  if(!/^\d{1,4}(?:[.,]\d{1,2})?$/.test(raw)) throw new Error('Vérifie les points à la ligne '+line+'.');
  const value=Number(raw.replace(',','.'));
  if(!points(value)) throw new Error('Les points dépassent la limite à la ligne '+line+'.');
  return value;
}

export function importRubric(value) {
  const source=value.replace(/^\uFEFF/,'');
  const output=[];
  for(const [index,line] of source.split(/\r?\n/).entries()){
    const raw=line.trim();
    if(!raw||/^#{1,6}\s+/.test(raw)||heading.test(raw)) continue;
    const columns=raw.split('\t');
    const title=columns[0].trim().replace(bullet,'');
    if(/^critères?$/iu.test(title)&&(columns.length===1||/^points$/iu.test(columns[1].trim()))) continue;
    if(columns.length>2||!text(title,450,true)) throw new Error('Vérifie le critère à la ligne '+(index+1)+'.');
    output.push({title,points:decimal(columns[1]?.trim(),index+1)});
  }
  if(!output.length||output.length>60) throw new Error('La grille doit contenir de 1 à 60 critères.');
  return output;
}

const fields=(get,prior,makeId)=>{
  const method=prior?.method??get('method');
  const template=methods[method];
  if(!Object.hasOwn(methods,method)) throw new Error('Choisis une structure de devoir.');
  const minutes=get('minutes');
  return {id:prior?.id??makeId(),title:get('title'),subject:get('subject'),topic:get('topic'),format:get('format'),
    channel:get('channel'),due:get('due'),minutes:/^\d+$/.test(minutes)?Number(minutes):NaN,statement:get('statement'),method,
    steps:prior?.steps??template.steps.map(([title,days])=>({id:makeId(),title,days,done:false})),
    parts:prior?.parts??template.parts.map(title=>({id:makeId(),title,done:false})),
    instructions:prior?.instructions??[],criteria:prior?.criteria??[],questions:prior?.questions??[],
    receipts:prior?.receipts??[],feedback:prior?.feedback??[],correction:prior?.correction??'',
    ...(prior?.practice&&{practice:prior.practice}),
  };
};

function appendDistinct(items,additions,makeId) {
  const known=new Set(items.map(item=>comparable(item.title)));
  const next=[...items];
  for(const item of additions) {
    const key=comparable(item.title);
    if(known.has(key)) continue;
    known.add(key);
    next.push({...item,id:makeId(),done:false});
  }
  return next;
}

export function reviseHomework(book,operation,form,{makeId,today=dayKey()}={}) {
  const get=key=>clean(form.get(key));
  const workId=get('work');
  const prior=find(book.works,workId);
  if((workId||operation!=='work')&&!prior) throw new Error('Ce devoir n’est plus disponible.');
  let work;
  if(operation==='work') work=fields(get,prior,makeId);
  else {
    work={...prior};
    const kind=get('kind');
    const itemId=get('id');
    if(operation==='line') {
      if(!lineKinds.includes(kind)) throw new Error('Cette liste n’est plus disponible.');
      const current=find(work[kind],itemId);
      if(itemId&&!current) throw new Error('Cette ligne a changé.');
      const item={id:current?.id??makeId(),title:get('title'),done:current?.done??false};
      if(kind==='steps') item.days=/^\d+$/.test(get('days'))?Number(get('days')):NaN;
      work[kind]=put(work[kind],item);
    } else if(operation==='toggle') {
      if(!toggleKinds.includes(kind)) throw new Error('Cette liste n’est plus disponible.');
      const current=find(work[kind],itemId);
      if(!current) throw new Error('Cette ligne a changé.');
      work[kind]=put(work[kind],{...current,done:!current.done});
    } else if(operation==='extract') {
      const current=extractInstructions(work.statement);
      const positions=form.getAll('candidate');
      if(!positions.length||positions.some(value=>!/^\d+$/.test(value)||!current[Number(value)])) {
        throw new Error('Sélectionne les consignes à garder.');
      }
      work.instructions=appendDistinct(work.instructions,positions.map(value=>({title:current[Number(value)]})),makeId);
    } else if(operation==='rubric') {
      const source=get('source')||'Grille collée';
      work.criteria=appendDistinct(work.criteria,importRubric(get('content')).map(item=>({...item,source})),makeId);
    } else if(operation==='receipt') {
      work.receipts=[...work.receipts,{id:makeId(),on:get('on'),edition:get('edition'),proof:get('proof')}];
    } else if(operation==='correction') {
      work.correction=get('correction');
    } else if(operation==='feedback') {
      work.feedback=[...work.feedback,{id:makeId(),on:today,title:get('title'),quote:get('quote'),done:false}];
    } else throw new Error('Cette commande du cahier est inconnue.');
  }
  const next={...book,works:put(book.works,work)};
  if(!validBook(next)) throw new Error('Vérifie le sujet, les dates et les champs saisis.');
  return {book:next,id:work.id};
}

export const plannedSteps=work=>[...work.steps].sort((a,b)=>b.days-a.days)
  .map(step=>({...step,on:before(work.due,step.days)}));
export const isSubmitted=work=>work.receipts.length>0;
export const sortedWorks=works=>[...works].sort((a,b)=>a.due.localeCompare(b.due)||a.title.localeCompare(b.title,'fr'));

export function plannedWeeks(book) {
  const weeks=new Map();
  for(const work of sortedWorks(book.works).filter(work=>!isSubmitted(work))){
    const monday=before(work.due,(fromDay(work.due).getDay()+6)%7);
    const week=weeks.get(monday)??{monday,minutes:0,works:[]};
    week.works.push(work);
    week.minutes+=work.minutes;
    weeks.set(monday,week);
  }
  return [...weeks.values()];
}

export function duration(minutes) {
  const hours=Math.floor(minutes/60),rest=minutes%60;
  return (hours?hours+' h':'')+(rest?((hours?' ':'')+rest+' min'):'');
}
