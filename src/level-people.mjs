import { position,tiles } from './level-runtime.mjs';

const text=(value,length)=>typeof value==='string'?value.trim().slice(0,length):'';
const number=(value,fallback,min,max)=>{
  const amount=Number(value??fallback);
  if(!Number.isInteger(amount)||amount<min||amount>max) throw new Error('Choisis une valeur entre '+min+' et '+max+'.');
  return amount;
};

export const freshPeople=()=>({variants:[],actors:[],player:''});

export function actorVariant(fields) {
  const name=text(fields.name,65),id=text(fields.id,72);
  if(!name||!id) throw new Error('Indique le nom de la variante.');
  return {id,name,color:/^#[0-9a-f]{6}$/i.test(fields.color||'')?fields.color:'#f4b4d7',
    speed:number(fields.speed,100,25,250)};
}

export function levelActor(fields,level,variants) {
  const id=text(fields.id,72),name=text(fields.name,65);
  if(!id||!name) throw new Error('Indique le nom du personnage.');
  const start=number(fields.start,-1,0,level.width*level.height-1),end=number(fields.end,start,0,level.width*level.height-1);
  const [a,b]=position(level,start),[c,d]=position(level,end);
  if(a!==c&&b!==d) throw new Error('Les deux points du trajet doivent se trouver sur la même ligne ou colonne.');
  return {id,name,start,end,variant:variants.some(row=>row.id===fields.variant)?fields.variant:'',
    travel:number(fields.travel,1400,300,12000),pauseA:500,pauseB:500,
    radius:number(fields.radius,1,1,5),message:text(fields.message,160)};
}

export function actorRouteOpen(level,start,end) {
  const [a,b]=position(level,start),[c,d]=position(level,end);
  const step=Math.sign(c-a)||Math.sign(d-b)*level.width;
  if(a!==c&&b!==d) return false;
  for(let cell=start;;cell+=step) {
    if(['ground','decor','walls'].some(layer=>tiles[level.layers[layer][cell]]?.solid)) return false;
    if(cell===end) return true;
  }
}

export function levelPeople(fields,level) {
  if(!fields) return freshPeople();
  if(!Array.isArray(fields.actors)||fields.actors.length>12||!Array.isArray(fields.variants)||fields.variants.length>12) {
    throw new Error('Tu peux définir jusqu’à 12 personnages et 12 variantes par niveau.');
  }
  const variants=fields.variants.map(actorVariant),actors=fields.actors.map(row=>levelActor(row,level,variants))
    .filter(row=>actorRouteOpen(level,row.start,row.end));
  for(const rows of [actors,variants]) {
    if(new Set(rows.map(row=>row.id)).size!==rows.length) throw new Error('Deux personnages ou variantes partagent le même identifiant.');
  }
  return {variants,actors,player:variants.some(row=>row.id===fields.player)?fields.player:''};
}
