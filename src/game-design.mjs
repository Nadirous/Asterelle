const fence=/^```asterelle-game-design[ \t]*\r?\n([\s\S]*?)^`{3}[ \t]*(?=\r?$)/m;
export const gameDesignPath=project=>project.folder+'/Conception du jeu.md';
const fields=(...rows)=>rows;
export const designFields={
  concepts:fields(['title','Nom du concept','text',true],['promise','Promesse du jeu','text',true],['audience','Public visé','text',true],
    ['mechanic','Mécanique centrale','text',true],['limits','Contraintes du concept','long',true],['days','Durée estimée (jours)','number',false],
    ['skills','Compétences nécessaires','list',false],['equipment','Matériel nécessaire','list',false]),
  loop:fields(['title','Action du joueur','text',true],['gain','Ce que l’action apporte','text',true]),
  motivations:fields(['motivation','Motivation','motivation',true],['system','Système de jeu','text',true],
    ['payoff','Effet attendu pour le joueur','text',true]),
  references:fields(['title','Nom de la référence','text',true],['author','Auteur ou origine','text',true],['link','Lien source','url',false],
    ['angle','Ce qui inspire le jeu','long',true]),
  hypotheses:fields(['title','Intention à tester','text',true],['expected','Résultat qui confirmerait l’intention','long',true],
    ['protocol','Méthode d’observation','long',true],['status','Résultat','status',false],['observed','Résultat observé','long',false]),
  quotas:fields(['title','Type de contenu','text',true],['maximum','Limite pour cette version','number',true],['planned','Quantité prévue','number',true]),
  decisions:fields(['title','Changement décidé','text',true],['date','Date de décision','date',true],['reason','Raison du changement','long',true],
    ['before','Choix précédent','text',false]),
  promises:fields(['audience','Public','text',true],['promise','Description adaptée','long',true]),
  tutorial:fields(['title','Étape du tutoriel','text',true],['mechanic','Mécanique découverte','text',true],
    ['hint','Consigne affichée au joueur','text',true]),
};
export const motivationLabels={exploration:'Explorer',progress:'Progresser',mastery:'Maîtriser',social:'Jouer ensemble',expression:'Créer'};
export const hypothesisLabels={pending:'À tester',running:'En test',yes:'Confirmée',no:'Infirmée'};
const bound=(value,size=150)=>typeof value==='string'?value.trim().slice(0,size):'';
const normalize=value=>value.normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
const count=value=>value===''||value===undefined?'':Number.isInteger(Number(value))&&Number(value)>=0&&Number(value)<=9999?Number(value):'';
const date=value=>{
  if(typeof value!=='string'||!/^\d{4}-\d{2}-\d{2}$/.test(value)) return '';
  const parsed=new Date(value+'T00:00:00.000Z');
  return Number.isFinite(parsed.getTime())&&parsed.toISOString().slice(0,10)===value?value:'';
};
const list=value=>[...new Set(bound(value,300).split(',').map(item=>bound(item,56)).filter(Boolean))].slice(0,15);
function sourceLink(value) {
  if(!value) return '';
  const url=new URL(value);
  if(url.protocol!=='https:'||url.port||url.username||url.password||url.href.length>500) throw new Error('Choisis un lien HTTPS valide.');
  return url.href;
}
export function normalizeConstraints(value={}) {
  return {days:count(value.days),skills:list(value.skills).join(', '),equipment:list(value.equipment).join(', ')};
}

export function designRow(type,fields) {
  const row={id:bound(fields.id,64),concept:bound(fields.concept,64)};
  for(const [key,label,kind,required] of designFields[type]) {
    const value=fields[key];
    let result;
    if(kind==='number') result=count(value);
    else if(kind==='date') result=date(value);
    else if(kind==='url') result=sourceLink(bound(value,500));
    else if(kind==='list') result=list(value).join(', ');
    else if(kind==='motivation') result=Object.hasOwn(motivationLabels,value)?value:'';
    else if(kind==='status') result=Object.hasOwn(hypothesisLabels,value)?value:'pending';
    else result=bound(value,kind==='long'?1500:150);
    if(required&&result==='') throw new Error('Renseigne « '+label+' ».');
    row[key]=result;
  }
  if(type==='hypotheses'&&['yes','no'].includes(row.status)&&!row.observed) throw new Error('Ajoute le résultat observé avant de conclure.');
  return row;
}

export function emptyDesign() {
  return {version:1,active:'',constraints:normalizeConstraints(),...Object.fromEntries(Object.keys(designFields).map(key=>[key,[]]))};
}

export function readDesign(text) {
  const match=fence.exec(text);
  if(!match) return emptyDesign();
  try {
    const data=JSON.parse(match[1]);
    if(data?.version!==1) throw new Error();
    const book={...emptyDesign(),active:bound(data.active,64),constraints:normalizeConstraints(data.constraints)};
    for(const key of Object.keys(designFields)) {
      if(!Array.isArray(data[key])||data[key].length>160) throw new Error();
      const ids=new Set();
      book[key]=data[key].map(item=>{
        const row=designRow(key,item);
        if(!row.id||ids.has(row.id)) throw new Error();
        ids.add(row.id);
        return row;
      });
    }
    if(book.active&&!book.concepts.some(row=>row.id===book.active)) book.active='';
    return book;
  } catch {throw new Error('Le bloc de conception du jeu est illisible. Ouvre la note du projet pour le corriger.');}
}

export function writeDesign(text,book) {
  const line=text.includes('\r\n')?'\r\n':'\n';
  const sep=text.endsWith(line)?line:line+line;
  const block='```asterelle-game-design'+line+JSON.stringify(book)+line+'```';
  return fence.test(text)?text.replace(fence,()=>block):text+sep+block+line;
}

export function compareConcepts(book) {
  const availableSkills=new Set(list(book.constraints.skills).map(normalize));
  const availableEquipment=new Set(list(book.constraints.equipment).map(normalize));
  return book.concepts.map(concept=>{
    const over=book.constraints.days!==''&&concept.days!==''?Math.max(0,concept.days-book.constraints.days):null;
    const gaps={skills:list(concept.skills).filter(skill=>!availableSkills.has(normalize(skill))),
      equipment:list(concept.equipment).filter(item=>!availableEquipment.has(normalize(item)))};
    const blockers=gaps.skills.length+gaps.equipment.length+(over>0?1:0);
    return {concept,over,gaps,blockers};
  }).sort((a,b)=>a.blockers-b.blockers||(a.concept.days===''?Infinity:a.concept.days)-(b.concept.days===''?Infinity:b.concept.days)||
    a.concept.title.localeCompare(b.concept.title,'fr'));
}
