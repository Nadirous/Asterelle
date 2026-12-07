import { dayKey, fromDay } from './model.mjs';

const text=(label,max=200,required=true)=>({label,max,required});
const number=(label,min,max)=>({label,min,max});
const date=(label)=>({label,date:true});
const long=(label,required=true)=>({...text(label,2000,required),multiline:true});
const choice=(label,options)=>({label,options});
const subject=text('Matière',80);
export const schoolSections={
  glossary:{label:'Dictionnaire',action:'Ajouter une définition',fields:{subject,title:text('Terme'),definition:long('Définition'),example:long('Exemple court')}},
  concepts:{label:'Notions',action:'Ajouter une notion',fields:{subject,title:text('Notion'),description:long('À retenir'),expected:long('Prérequis, un par ligne',false),known:long('Prérequis maîtrisés, un par ligne',false)}},
  timeline:{label:'Chronologie',action:'Ajouter un événement ou une période',fields:{title:text('Événement ou période'),from:number('Année de début',-10000,3000),to:{...number('Année de fin',-10000,3000),required:false},description:long('Contexte',false)}},
  scores:{label:'Résultats',action:'Ajouter un résultat',fields:{subject,skill:text('Compétence'),title:text('Devoir'),day:date('Date'),earned:{...number('Points obtenus',0,1000),step:'.25'},total:{...number('Barème',.25,1000),step:'.25'}}},
  meetings:{label:'Rendez-vous',action:'Préparer un rendez-vous',fields:{title:text('Personne ou rendez-vous'),day:date('Date'),difficulties:long('Difficultés à aborder'),works:long('Travaux à montrer'),questions:long('Questions à poser')}},
  groups:{label:'Exposé de groupe',action:'Attribuer une partie',fields:{title:text('Partie de l’exposé'),owner:text('Participant'),document:text('Document à préparer',300),rehearsal:date('Date de répétition'),done:choice('État',{todo:'À préparer',done:'Prêt'})}},
  sessions:{label:'Temps de travail',action:'Noter une séance',fields:{subject,day:date('Date'),minutes:number('Minutes travaillées',1,720),effort:choice('Difficulté',{easy:'Facile',medium:'Moyenne',hard:'Difficile'}),description:long('Travail fait',false)}},
};

export const foldSchool=value=>String(value??'').normalize('NFD').replace(/\p{M}/gu,'').trim().toLocaleLowerCase('fr');
const split=value=>value.split('\n').map(line=>line.trim()).filter(Boolean);
const calendarDay=value=>/^\d{4}-\d{2}-\d{2}$/.test(value)&&dayKey(fromDay(value))===value;

export function schoolEntry(section,source,id) {
  const fields=schoolSections[section]?.fields;
  if(!fields||!/^[a-zA-Z0-9_-]{1,80}$/.test(id)) throw new Error('Cette fiche n’est plus disponible.');
  const entry={id};
  for(const [key,field] of Object.entries(fields)) {
    const value=String(source[key]??'').trim();
    const required=field.required!==false;
    if(!value) {
      if(required) throw new Error('Renseigne « '+field.label+' ».');
      entry[key]='';continue;
    }
    if(field.date&&!calendarDay(value)) throw new Error('Vérifie la date.');
    if(field.options&&!Object.hasOwn(field.options,value)) throw new Error('Choisis '+field.label.toLocaleLowerCase('fr')+'.');
    if(field.min!==undefined) {
      const num=Number(value);
      if(!Number.isFinite(num)||num<field.min||num>field.max||(!field.step&&!Number.isInteger(num))) throw new Error('Vérifie « '+field.label+' ».');
      entry[key]=num;
    } else entry[key]=field.max?value.slice(0,field.max):value;
  }
  if(section==='scores'&&entry.earned>entry.total) throw new Error('Les points obtenus dépassent le barème.');
  if(section==='timeline'&&entry.to!==''&&entry.to<entry.from) throw new Error('L’année de fin précède le début.');
  return entry;
}

export function schoolJournal(value) {
  return Object.fromEntries(Object.keys(schoolSections).map(section=>[section,(Array.isArray(value?.[section])?value[section]:[]).slice(0,200).flatMap(entry=>{
    try {return [schoolEntry(section,entry,entry.id)];} catch {return [];}
  })]));
}

export function prerequisites(entry) {
  const known=new Set(split(entry.known).map(foldSchool));
  return split(entry.expected).map(name=>({name,known:known.has(foldSchool(name))}));
}

export function timelineLayout(rows) {
  if(!rows.length) return [];
  const sorted=[...rows].sort((a,b)=>a.from-b.from||a.title.localeCompare(b.title,'fr'));
  const min=sorted[0].from,max=Math.max(...sorted.map(row=>row.to===''?row.from:row.to));
  return sorted.map(row=>({...row,position:100*(row.from-min)/Math.max(1,max-min),
    width:100*((row.to===''?row.from:row.to)-row.from)/Math.max(1,max-min)}));
}

export function scoreSeries(rows) {
  const groups=new Map();
  for(const row of rows) {
    const key=JSON.stringify([foldSchool(row.subject),foldSchool(row.skill)]);
    if(!groups.has(key)) groups.set(key,{label:row.subject+' · '+row.skill,points:[]});
    groups.get(key).points.push({...row,percent:Math.round(row.earned/row.total*1000)/10});
  }
  return [...groups.values()].map(group=>({...group,points:group.points.sort((a,b)=>a.day.localeCompare(b.day))}));
}

export function studyTotals(rows) {
  const groups=new Map();
  for(const row of rows) {
    const key=foldSchool(row.subject);
    if(!groups.has(key)) groups.set(key,{subject:row.subject,minutes:0,easy:0,medium:0,hard:0});
    const group=groups.get(key);
    group.minutes+=row.minutes;group[row.effort]++;
  }
  return [...groups.values()].sort((a,b)=>b.minutes-a.minutes);
}
