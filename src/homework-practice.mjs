const text=(value,length)=>typeof value==='string'?value.trim().slice(0,length):'';
const lines=(value,length=180)=>String(value??'').split(/\r?\n/).map(line=>text(line,length)).filter(Boolean).slice(0,20);
const normalize=value=>value.normalize('NFD').replace(/\p{M}/gu,'').toLocaleLowerCase('fr');
const tokens=value=>normalize(value).match(/[\p{L}\p{N}]+(?:’[\p{L}]+)?/gu)||[];
const stopwords=new Set('allez ainsi alors après assez aucun aussi aux avec avoir c’est dans déjà depuis donc elle elles encore entre est étaient être eux fait faire faut il ils leur leurs lui mais même moins nous notre on par parce pas pendant plus pour puis quand quel quelle quels quelles quoi sans sera seulement ses sous sur tant tous tout très trop une vers vous votre voici'.split(' ').map(normalize));

export const practiceDefaults=()=>({hints:[],reasons:[],examples:[],arguments:[],rephrase:{points:[],answer:''},
  lab:{question:'',hypothesis:'',equipment:'',observations:'',conclusion:''},drafts:{original:'',alternative:''}});
export const labFields={question:'Question à étudier',hypothesis:'Hypothèse',equipment:'Matériel et méthode',
  observations:'Mesures et observations',conclusion:'Conclusion et interprétation'};

export function practiceItem(kind,value) {
  const title=text(value.title,140),id=text(value.id,72);
  if(!id||!title) throw new Error('Donne un nom à cet élément.');
  if(kind==='hints') {
    const body=text(value.body,1250);
    if(!body) throw new Error('Écris le texte de l’indice.');
    return {id,title,body};
  }
  if(kind==='reasons') {
    const rule=text(value.rule,220),body=text(value.body,1250);
    if(!rule||!body) throw new Error('Relie l’étape à sa règle et explique pourquoi elle s’applique.');
    return {id,title,rule,body};
  }
  if(kind==='examples') {
    const body=text(value.body,1250);
    if(!body) throw new Error('Explique pourquoi ce cas entre ou non dans la définition.');
    return {id,title,body,type:value.type==='counter'?'counter':'example'};
  }
  return {id,title,evidence:text(value.evidence,1100),source:text(value.source,500),draft:text(value.draft,3200)};
}

export function practiceBook(value={}) {
  const created=practiceDefaults();
  for(const key of ['hints','reasons','examples','arguments']) {
    const rows=value[key]||[];
    if(!Array.isArray(rows)||rows.length>30) throw new Error('Ce devoir peut contenir trente entrées par rubrique.');
    created[key]=rows.map(row=>practiceItem(key,row));
    if(new Set(created[key].map(row=>row.id)).size!==rows.length) throw new Error('Une entrée est en double.');
  }
  created.rephrase=rephraseFields({points:Array.isArray(value.rephrase?.points)?value.rephrase.points.join('\n'):'',
    answer:value.rephrase?.answer});
  created.lab=Object.fromEntries(Object.keys(labFields).map(key=>[key,text(value.lab?.[key],1600)]));
  created.drafts={original:text(value.drafts?.original,6000),alternative:text(value.drafts?.alternative,6000)};
  return created;
}

export function rephraseFields(fields) {
  return {points:lines(fields.points,125),answer:text(fields.answer,3200)};
}
export function reformulation(rephrase) {
  const vocabulary=new Set(tokens(rephrase.answer));
  return rephrase.points.map(point=>{
    const useful=tokens(point).filter(word=>word.length>2&&!stopwords.has(word));
    const present=useful.filter(word=>vocabulary.has(word)).length;
    return {point,present,total:useful.length,found:useful.length>0&&present>=Math.ceil(useful.length*.55)};
  });
}
export const words=value=>tokens(value).length;

export function repetitions(value) {
  const counts=new Map();
  for(const word of tokens(value)) {
    if(word.length>=4&&!stopwords.has(word)) counts.set(word,(counts.get(word)||0)+1);
  }
  return [...counts].filter(([,count])=>count>=3).sort((a,b)=>b[1]-a[1]||a[0].localeCompare(b[0],'fr')).slice(0,16);
}
