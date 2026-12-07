import { position,tiles } from './level-runtime.mjs';

export const platformLabels={travel:'Durée du trajet (ms)',pauseA:'Arrêt au départ (ms)',pauseB:'Arrêt à l’arrivée (ms)'};
export const platformDefaults={travel:2200,pauseA:700,pauseB:1000};
const time=(fields,key)=>{
  const value=Number(fields[key]??platformDefaults[key]),min=key==='travel'?250:0;
  if(!Number.isInteger(value)||value<min||value>15_000) throw new Error(platformLabels[key]+' · de '+min+' à 15 000 ms.');
  return value;
};

export function platformFields(fields,level) {
  const {start,end}=fields;
  if(![start,end].every(cell=>Number.isInteger(cell)&&cell>=0&&cell<level.width*level.height)||start===end) {
    throw new Error('Choisis deux cases différentes sur la carte.');
  }
  const [a,b]=position(level,start),[c,d]=position(level,end);
  if(a!==c&&b!==d) throw new Error('Place les deux arrêts sur la même ligne ou colonne.');
  const id=typeof fields.id==='string'?fields.id.slice(0,72):'';
  const name=typeof fields.name==='string'?fields.name.trim().slice(0,65):'';
  if(!name||!id) throw new Error('Donne un nom à la plateforme.');
  return {id,name,start,end,...Object.fromEntries(Object.keys(platformLabels).map(key=>[key,time(fields,key)]))};
}

export function platformRouteOpen(level,start,end) {
  const [a,b]=position(level,start),[c,d]=position(level,end);
  const step=Math.sign(c-a)||Math.sign(d-b)*level.width;
  if(!step||a!==c&&b!==d) return false;
  for(let cell=start;;cell+=step) {
    if(tiles[level.layers.decor[cell]]?.solid||tiles[level.layers.walls[cell]]?.solid) return false;
    if(cell===end) return true;
  }
}

export function readPlatforms(value,level) {
  if(!Array.isArray(value)||value.length>12) throw new Error('Ce niveau peut contenir jusqu’à douze plateformes.');
  const platforms=value.map(row=>platformFields(row,level)).filter(row=>platformRouteOpen(level,row.start,row.end));
  if(new Set(platforms.map(row=>row.id)).size!==platforms.length) throw new Error('Deux plateformes ont le même identifiant.');
  return platforms;
}
