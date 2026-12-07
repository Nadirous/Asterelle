const fence=/^```asterelle-inventory[ \t]*\r?\n([\s\S]*?)^`{3}[ \t]*(?=\r?$)/m;
export const inventoryPath=project=>project.folder+'/Stocks.md';
export const freshInventory=()=>({version:1,items:[],places:[{id:'main',name:'Réserve'}],moves:[]});
const clip=(value,max=90)=>typeof value==='string'?value.trim().slice(0,max):'';
const identity=value=>clip(value,64);
const required=(value,label)=>{if(!value) throw new Error('Renseigne '+label+'.');return value;};
const count=(value,min)=>{
  const n=Number(value);
  if(value==null||value===''||!Number.isSafeInteger(n)||n<min||n>10_000_000) throw new Error('Indique une quantité entière valide.');
  return n;
};
export const stockPlace=fields=>({id:identity(fields.id),name:required(clip(fields.name),'le nom de l’emplacement')});
export const stockItem=fields=>({id:identity(fields.id),name:required(clip(fields.name),'le nom de l’article'),
  reference:clip(fields.reference,48),minimum:count(fields.minimum,0),unit:clip(fields.unit,35)||'pièces'});

export function stockMove(fields) {
  const from=identity(fields.from),to=identity(fields.to),date=clip(fields.date,10);
  if(!from&&!to||from===to) throw new Error('Choisis des emplacements différents pour le départ et l’arrivée.');
  const at=new Date(date+'T00:00:00Z');
  if(!/^\d{4}-\d{2}-\d{2}$/.test(date)||!Number.isFinite(at.getTime())||at.toISOString().slice(0,10)!==date) {
    throw new Error('Choisis la date de ce mouvement.');
  }
  return {id:identity(fields.id),item:identity(fields.item),date,from,to,quantity:count(fields.quantity,1),
    reason:required(clip(fields.reason,300),'la raison du mouvement')};
}

export function balances(book) {
  const table=new Map(book.items.map(item=>[item.id,new Map(book.places.map(place=>[place.id,0]))]));
  for(const move of book.moves) {
    const row=table.get(move.item);
    if(!row||move.from&&!row.has(move.from)||move.to&&!row.has(move.to)) throw new Error('Un mouvement référence un article ou un emplacement absent.');
    if(move.from) {
      const remaining=row.get(move.from)-move.quantity;
      if(remaining<0) throw new Error('Cette sortie dépasse le stock disponible à l’emplacement de départ.');
      row.set(move.from,remaining);
    }
    if(move.to) row.set(move.to,row.get(move.to)+move.quantity);
  }
  return table;
}

export function normalizeInventory(source) {
  if(source?.version!==1||!Array.isArray(source.items)||source.items.length>300||
    !Array.isArray(source.places)||source.places.length>60||!source.places.length||
    !Array.isArray(source.moves)||source.moves.length>3000) throw new Error('Inventaire illisible.');
  const result={version:1,items:source.items.map(stockItem),places:source.places.map(stockPlace),moves:source.moves.map(stockMove)};
  for(const list of Object.values(result).filter(Array.isArray)) {
    if(list.some(row=>!row.id)||new Set(list.map(row=>row.id)).size!==list.length) throw new Error('Des fiches de stock sont en double.');
  }
  balances(result);
  return result;
}

export function readInventory(text) {
  const match=fence.exec(text);
  if(!match) return freshInventory();
  try {return normalizeInventory(JSON.parse(match[1]));}
  catch {throw new Error('La note Stocks est illisible. Le fichier du projet est conservé.');}
}

export function writeInventory(text,book) {
  const line=text.includes('\r\n')?'\r\n':'\n';
  const contents=['```asterelle-inventory',JSON.stringify(normalizeInventory(book)),'```'].join(line);
  return fence.test(text)?text.replace(fence,()=>contents):text+(text.endsWith(line)?line:line+line)+contents+line;
}
