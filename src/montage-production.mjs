const text=(value,length)=>typeof value==='string'?value.trim().slice(0,length):'';
export const gearStates={needed:'À prévoir',reserved:'Réservé',packed:'Dans le sac',returned:'Rendu'};
export const lightTypes={subject:'Sujet',key:'Source',soft:'Diffuseur',camera:'Caméra',fill:'Réflecteur'};
export const freshProduction=()=>({days:[],gear:[],locations:[],lights:[]});

export function productionEntry(kind,fields) {
  const name=text(fields.name,90),id=text(fields.id,72);
  if(!id||!name) throw new Error('Donne un nom à cet élément.');
  if(kind==='days') {
    const date=text(fields.date,10),time=text(fields.time,5);
    const day=new Date(date+'T00:00:00Z');
    if(!/^\d{4}-\d{2}-\d{2}$/.test(date)||!Number.isFinite(day.valueOf())||day.toISOString().slice(0,10)!==date||
      !/^([01]\d|2[0-3]):[0-5]\d$/.test(time)) throw new Error('Choisis le jour et l’heure du rendez-vous.');
    return {id,name,date,time,place:text(fields.place,120),contact:text(fields.contact,180),notes:text(fields.notes,320)};
  }
  if(kind==='gear') return {id,name,owner:text(fields.owner,105),lender:text(fields.lender,105),
    returner:text(fields.returner,105),state:Object.hasOwn(gearStates,fields.state)?fields.state:'needed'};
  const shot=text(fields.shot,64);
  if(!shot) throw new Error('Choisis le plan lié à cet élément.');
  if(kind==='locations') {
    const image=fields.image||'';
    if(typeof image!=='string'||image.length>420_000||image&&!/^data:image\/(?:png|jpeg|webp);base64,[a-z0-9+/]+={0,2}$/i.test(image)) {
      throw new Error('Choisis une photo PNG, JPEG ou WebP de moins de 300 Ko.');
    }
    return {id,name,shot,image,access:text(fields.access,320),notes:text(fields.notes,320)};
  }
  const x=Number(fields.x),y=Number(fields.y);
  if(![x,y].every(n=>Number.isInteger(n)&&n>=5&&n<=95)) throw new Error('La position doit se trouver entre 5 et 95 % du plan.');
  return {id,name,shot,type:Object.hasOwn(lightTypes,fields.type)?fields.type:'key',x,y,notes:text(fields.notes,200)};
}

export function productionBook(value) {
  if(!value) return freshProduction();
  const production=freshProduction();
  for(const key of Object.keys(production)) {
    const rows=value[key]||[];
    if(!Array.isArray(rows)||rows.length>(key==='locations'?10:100)) throw new Error('Le carnet de tournage contient trop d’éléments.');
    production[key]=rows.map(row=>productionEntry(key,row));
    if(new Set(production[key].map(row=>row.id)).size!==rows.length) throw new Error('Deux éléments du tournage ont le même identifiant.');
  }
  return production;
}

export function callSheet(title,date,production) {
  const entries=production.days.filter(row=>row.date===date).sort((a,b)=>a.time.localeCompare(b.time));
  if(!entries.length) throw new Error('Ajoute un rendez-vous pour ce jour.');
  const plain=value=>value.replace(/[\r\n]+/g,' ').replace(/([\\<>`*_])/g,'\\$1');
  return ['# Feuille de service · '+plain(title),'','Date · '+date,'','## Horaires',
    ...entries.map(row=>'- '+row.time+' · '+plain(row.name)+(row.place?' · '+plain(row.place):'')+(row.notes?' · '+plain(row.notes):'')),
    '','## Contacts',...new Set(entries.filter(row=>row.contact).map(row=>'- '+plain(row.contact))),
    '','## Matériel',...production.gear.map(row=>'- '+plain(row.name)+' · '+gearStates[row.state]+
      (row.owner?' · Apporté par '+plain(row.owner):'')+(row.lender?' · Prêt de '+plain(row.lender):'')+
      (row.returner?' · Rapporté par '+plain(row.returner):'')),''].join('\n');
}
