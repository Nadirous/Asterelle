import { dayKey, fromDay } from './model.mjs';
import { rowsOf, separatorOf } from './tabular.mjs';

const bound=9_999_999_999;
const id=value=>typeof value==='string'&&/^[a-zA-Z0-9_-]{1,80}$/.test(value);
const clean=(value,max=200)=>String(value??'').trim().slice(0,max);
const cents=value=>Number.isSafeInteger(value)&&Math.abs(value)<=bound;
const month=value=>typeof value==='string'&&/^(19\d{2}|20\d{2}|21\d{2})-(0[1-9]|1[0-2])$/.test(value);
const code=value=>['EUR','USD','CAD','GBP','CHF'].includes(value);
const validDay=value=>typeof value==='string'&&month(value.slice(0,7))&&/^\d{4}-\d{2}-\d{2}$/.test(value)&&dayKey(fromDay(value))===value;
const getRows=(source,key,validate,limit=300)=>Array.isArray(source?.[key])?source[key].slice(0,limit).filter(row=>id(row?.id)&&validate(row)):[];
const number=(value,min,max)=>Number.isFinite(value)&&value>=min&&value<=max;

export const adminFields={
  deadlines:{title:'Échéances administratives',add:'Ajouter une échéance',fields:{title:'Formalité ou renouvellement',day:'Date limite',owner:'Responsable',status:'État',source:'Référence ou document'}},
  cases:{title:'Dossiers à compléter',add:'Préparer un dossier',fields:{title:'Nom du dossier',day:'Date à respecter',owner:'Responsable',pieces:'Pièces attendues, une par ligne',source:'Référence ou document'}},
  clauses:{title:'Clauses internes',add:'Garder une clause',fields:{title:'Nom de la clause',body:'Texte validé',approved:'Validée par',day:'Date de validation',source:'Documents auxquels elle s’applique'}},
  contracts:{title:'Résumé des contrats',add:'Résumer un contrat',fields:{title:'Nom du contrat',parties:'Parties au contrat',day:'Date de début',end:'Date de fin',
    body:'Engagements et échéances clés',source:'Fichier original ou lien'}},
  profiles:{title:'Coordonnées d’activité',add:'Ajouter un profil de coordonnées',fields:{title:'Nom ou raison sociale',address:'Adresse de facturation',
    email:'Courriel',phone:'Téléphone',registration:'Identifiant d’activité'}},
};

export function valueCents(value,{signed=false}={}) {
  const match=clean(value,40).replace(/[ \u202f\u00a0]/g,'').match(/^([+-]?)(\d{1,8})(?:[,.](\d{1,2}))?$/);
  if(!match||(!signed&&match[1]==='-')) throw new Error('Saisis un montant avec deux décimales au maximum.');
  return (Number(match[2])*100+Number((match[3]||'').padEnd(2,'0')))*(match[1]==='-'?-1:1);
}

export function bankDate(value) {
  const trimmed=clean(value,40),parts=/^(\d\d)[/.](\d\d)[/.](\d{4})$/.exec(trimmed);
  const converted=parts?parts[3]+'-'+parts[2]+'-'+parts[1]:trimmed;
  if(!validDay(converted)) throw new Error('La date doit être au format AAAA-MM-JJ ou JJ/MM/AAAA.');
  return converted;
}

export const adminList=value=>clean(value,3500).split('\n').map(line=>line.trim()).filter(Boolean).slice(0,60);
export function adminEntry(section,source,key) {
  const schema=adminFields[section];
  if(!schema||!id(key)) throw new Error('Cette fiche n’est plus disponible.');
  const fields={id:key};
  for(const [name,label] of Object.entries(schema.fields)) {
    const value=clean(source[name],['body','pieces','source','address','parties'].includes(name)?3500:220);
    if(!value) throw new Error('Renseigne « '+label+' ».');
    if(['day','end'].includes(name)&&!validDay(value)) throw new Error('Vérifie « '+label+' ».');
    if(name==='email'&&!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(value)) throw new Error('Vérifie le courriel.');
    if(name==='status'&&!['todo','going','done'].includes(value)) throw new Error('Choisis l’état.');
    fields[name]=value;
  }
  if(section==='contracts'&&fields.end<fields.day) throw new Error('La fin doit suivre le début.');
  if(section==='cases') fields.done=Array.isArray(source.done)?source.done.filter(value=>adminList(fields.pieces).includes(value)).slice(0,60):[];
  return fields;
}

export function financeData(source) {
  return {
    reserve:getRows(source,'reserve',row=>row.title&&cents(row.amount)&&cents(row.saved)&&
      row.amount>0&&row.saved>=0&&row.saved<=row.amount&&month(row.start)&&month(row.end)&&row.start<=row.end),
    fx:getRows(source,'fx',row=>row.title&&code(row.currency)&&cents(row.amount)&&validDay(row.day)&&number(row.rate,.000001,10000)),
    bank:getRows(source,'bank',row=>row.title&&validDay(row.day)&&cents(row.amount)&&row.amount!==0,2000).map(row=>({...row,
      links:Array.isArray(row.links)?row.links.filter(id).slice(0,70):[],parts:Array.isArray(row.parts)?row.parts.filter(part=>
        part.category&&cents(part.amount)&&part.amount>0).slice(0,40):[]})),
    ...Object.fromEntries(Object.keys(adminFields).map(section=>[section,(Array.isArray(source?.[section])?source[section]:[]).slice(0,300)
      .flatMap(row=>{try {return [adminEntry(section,row,row.id)];}catch{return [];}})])),
  };
}

export function bankRows(text,columns,already,makeId) {
  const input=String(text).replace(/^\uFEFF/,'').trim();
  if(!input||input.length>2_000_000) throw new Error('Charge un relevé de moins de 2 Mo.');
  const {skip,delimiter}=columns;
  const separator=({semicolon:';',tab:'\t',comma:','})[delimiter]||separatorOf(input);
  const rows=rowsOf(input,separator).slice(skip?1:0);
  if(!rows.length||rows.length>1000) throw new Error('Importe entre une et mille transactions par fichier.');
  const order=['title','day','amount'].map(key=>Number(columns[key])-1);
  if(new Set(order).size!==3||order.some(value=>!Number.isInteger(value)||value<0||value>60)) throw new Error('Choisis trois colonnes distinctes.');
  const identity=row=>JSON.stringify([row.day,row.title.normalize('NFC').toLocaleLowerCase('fr'),row.amount]);
  const seen=new Set(already.map(identity));
  const entries=[];
  let duplicates=0;
  for(const {line,cells} of rows) {
    let entry;
    try {
      entry={title:clean(cells[order[0]]),day:bankDate(cells[order[1]]),amount:valueCents(cells[order[2]],{signed:true})};
      if(!entry.title||!entry.amount) throw new Error('Le libellé et un montant non nul sont requis.');
    } catch(error) {throw new Error('Ligne '+line+' · '+error.message);}
    const key=identity(entry);
    if(seen.has(key)) duplicates++;
    else {seen.add(key);entries.push({...entry,id:makeId(),parts:[],links:[]});}
  }
  return {entries,duplicates};
}

export function allocateAnnual(row) {
  const index=value=>Number(value.slice(0,4))*12+Number(value.slice(5,7))-1;
  const start=index(row.start),last=index(row.end),count=last-start+1;
  if(!Number.isInteger(count)||count<1||count>120) throw new Error('Répartis la réserve sur une période de 1 à 120 mois.');
  const remaining=row.amount-row.saved,minimum=Math.floor(remaining/count),rest=remaining%count;
  return Array.from({length:count},(_,index)=>{
    const value=start+index;
    return {month:Math.floor(value/12)+'-'+String(value%12+1).padStart(2,'0'),amount:minimum+(index<rest?1:0)};
  });
}

export function availableEntries(bank,row,entries) {
  const taken=new Set(bank.filter(item=>item.id!==row.id).flatMap(item=>item.links));
  return entries.filter(item=>item.state==='settled'&&!taken.has(item.id)&&item.kind===(row.amount<0?'expense':'income'));
}

export function linkBank(bank,row,entries,selected) {
  const available=availableEntries(bank,row,entries);
  const ids=new Set(selected),matching=available.filter(entry=>ids.has(entry.id));
  if(!ids.size) return {...row,links:[]};
  if(matching.length!==ids.size||matching.reduce((sum,item)=>sum+item.amount,0)!==Math.abs(row.amount))
    throw new Error('Les mouvements choisis doivent expliquer le montant exact.');
  return {...row,links:matching.map(item=>item.id)};
}

export function splitBank(row,text) {
  const parts=adminList(text).map(line=>{
    const [category,project,amount,...extra]=line.split('|').map(value=>clean(value));
    if(!category||extra.length) throw new Error('Utilise le format catégorie | projet facultatif | montant.');
    const value=valueCents(amount);
    if(!value) throw new Error('Le montant d’une ligne doit être supérieur à zéro.');
    return {category,project,amount:value};
  }).slice(0,40);
  if(parts.length&&parts.reduce((sum,line)=>sum+line.amount,0)!==Math.abs(row.amount))
    throw new Error('Le total des lignes doit correspondre au montant de la transaction.');
  return {...row,parts};
}

export function currencyGroups(list) {
  const groups=new Map();
  for(const row of list) {
    if(!groups.has(row.currency)) groups.set(row.currency,{currency:row.currency,original:0,converted:0});
    const stats=groups.get(row.currency);
    stats.original+=row.amount;stats.converted+=Math.round(row.amount*row.rate);
  }
  return [...groups.values()];
}
