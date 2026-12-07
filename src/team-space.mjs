import { dayKey, fromDay } from './model.mjs';

const block=/^```asterelle-team\r?\n([\s\S]*?)^\x60{3}[ \t]*(?=\r?$)/m;
export const teamPath=project=>project.folder+'/Équipe.md';
const clean=value=>String(value??'').trim();
const short=(value,max=180)=>clean(value).slice(0,max);
const id=value=>typeof value==='string'&&/^[a-zA-Z0-9_-]{1,80}$/.test(value);
const date=value=>/^\d{4}-\d{2}-\d{2}$/.test(value)&&dayKey(fromDay(value))===value;
const values=(row,max=200)=>Array.isArray(row)?row.slice(0,max):[];
const field=(label,max=180,required=true)=>({label,max,required});
const area=(label,required=true)=>({...field(label,3000,required),multiline:true});
const when=label=>({label,date:true});
const note=(label,required=false)=>({label,note:true,required});
const who=label=>field(label,160);
const choice=(label,options)=>({label,options});
const names={draft:'À discuter',open:'À traiter',going:'En cours',done:'Terminé',closed:'Résolu'};
export const teamTools={
  agenda:{label:'Ordre du jour',add:'Proposer un sujet',fields:{title:field('Sujet'),author:who('Proposé par'),day:when('Jour de la réunion'),duration:field('Minutes prévues',4),
    owner:who('Pilote du sujet'),body:area('Question à trancher'),note:note('Document à préparer')}},
  meetings:{label:'Préparer une séance',add:'Préparer une réunion',fields:{title:field('Réunion'),day:when('Date de la réunion'),owner:who('Animateur'),
    objective:area('Objectif de la séance'),prep:area('À lire et à préparer'),decision:area('Décisions attendues'),note:note('Document de préparation')}},
  responsibility:{label:'Responsabilités',add:'Répartir un livrable',fields:{title:field('Livrable'),driver:who('Responsable du travail'),approver:who('Personne qui valide'),
    consulted:field('Personnes à consulter',300,false),informed:field('Personnes à informer',300,false),note:note('Note du livrable')}},
  onboarding:{label:'Guide d’accueil',add:'Préparer l’accueil d’un membre',fields:{title:field('Nouveau membre ou guide'),mentor:who('Référent'),
    context:area('Bienvenue et rôle dans l’équipe'),list:area('Étapes à suivre, une par ligne'),note:note('Ressource pour commencer')}},
  requests:{label:'Demandes internes',add:'Déposer une demande',fields:{title:field('Demande'),author:who('Demandeur'),owner:field('Responsable',160,false),day:when('Date souhaitée'),
    priority:choice('Priorité',{high:'Haute',medium:'Normale',low:'Basse'}),state:choice('État',{open:names.open,going:names.going,done:names.done}),body:area('Action demandée'),note:note('Note de contexte')}},
  faq:{label:'FAQ de l’équipe',add:'Rédiger une réponse',fields:{title:field('Question'),body:area('Réponse de l’équipe'),reviewer:field('Validée par',160,false),
    state:choice('Validation',{draft:'Brouillon',approved:'Validée'}),note:note('Source de la réponse')}},
};

export const teamList=value=>clean(value).split('\n').map(line=>line.trim()).filter(Boolean).slice(0,50);

export function teamEntry(section,source,key) {
  const schema=teamTools[section];
  if(!schema||!id(key)) throw new Error('Choisis une rubrique de l’équipe.');
  const row={id:key};
  for(const [name,field] of Object.entries(schema.fields)) {
    const value=short(source[name],field.max||600);
    if(!value) {
      if(field.required!==false) throw new Error('Renseigne « '+field.label+' ».');
      row[name]='';continue;
    }
    if(field.date&&!date(value)) throw new Error('Vérifie la date.');
    if(field.options&&!Object.hasOwn(field.options,value)) throw new Error('Choisis « '+field.label+' ».');
    row[name]=value;
  }
  if(section==='agenda') {
    const minutes=Number(row.duration);
    if(!Number.isInteger(minutes)||minutes<1||minutes>480) throw new Error('Choisis une durée de 1 à 480 minutes.');
    row.duration=minutes;
    row.votes=[...new Set(values(source.votes,100).map(who=>short(who,160)).filter(Boolean))];
  }
  if(section==='faq'&&row.state==='approved'&&!row.reviewer) throw new Error('Indique qui a validé cette réponse.');
  if(section==='onboarding') row.done=values(source.done,50).filter(line=>teamList(row.list).includes(line));
  return row;
}

const comment=(value,at=Date.now())=>({author:short(value.author,160),body:short(value.body,3000),at:Number(value.at)||at});
export function teamThread(input,key) {
  if(!id(key)||typeof input.path!=='string'||!input.path.endsWith('.md')||!id(input.block)) throw new Error('Choisis un bloc adressable du projet.');
  const first=comment(input);
  if(!first.author||!first.body) throw new Error('Indique ton nom et ton commentaire.');
  return {id:key,path:input.path,block:input.block,...first,closed:input.closed===true,
    replies:values(input.replies,100).map(row=>comment(row)).filter(row=>row.author&&row.body)};
}

export function teamBook(text) {
  const match=block.exec(text);
  let input={};
  try {if(match) input=JSON.parse(match[1]);} catch {throw new Error('Le carnet d’équipe ne peut pas être ouvert.');}
  const collect=(rows,normalize)=>values(rows).flatMap(row=>{try {return [normalize(row)];}catch{return [];}});
  return {...Object.fromEntries(Object.keys(teamTools).map(key=>[key,collect(input[key],row=>teamEntry(key,row,row.id))])),
    threads:collect(input.threads,row=>teamThread(row,row.id))};
}

export function writeTeam(text,book) {
  const data='```asterelle-team\n'+JSON.stringify(book)+'\n```';
  return block.test(text)?text.replace(block,()=>data):text.trimEnd()+'\n\n'+data+'\n';
}
