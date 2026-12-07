import { terrainHeight, terrainSlope } from './scene-terrain.mjs';

const number=(value,fallback,min,max)=>{
  const n=Number(value??fallback);
  if(!Number.isFinite(n)||n<min||n>max) throw new Error('Choisis une valeur entre '+min+' et '+max+'.');
  return n;
};
export const defaultWalk={eye:1.65,radius:.28,comfort:.65,speed:2.8,sensitivity:1,distance:3.2,triggers:[]};

export function sceneWalk(value,objects) {
  const triggers=value.triggers||[];
  if(!Array.isArray(triggers)||triggers.length>24) throw new Error('Tu peux définir jusqu’à 24 volumes déclencheurs.');
  const surfaces=value.surfaces;
  const physics=surfaces?{
    gravity:number(surfaces.gravity,9.81,1,24),flat:number(surfaces.flat,.85,.08,2),slope:number(surfaces.slope,.46,.05,2),
    slide:number(surfaces.slide,25,5,75),push:number(surfaces.push,.5,.15,1),
    movable:(Array.isArray(surfaces.movable)?surfaces.movable:[]).filter(id=>objects.some(row=>row.id===id)).slice(0,20),
  }:undefined;
  return {eye:number(value.eye,1.65,.6,3),radius:number(value.radius,.28,.16,1.3),comfort:number(value.comfort,.65,.25,2.4),
    speed:number(value.speed,2.8,.4,9),sensitivity:number(value.sensitivity,1,.2,3),distance:number(value.distance,3.2,1.3,9),
    triggers:triggers.filter(row=>objects.some(object=>object.id===row.object)).map(row=>{
      const text=typeof row.message==='string'?row.message.trim().slice(0,160):'';
      if(!text) throw new Error('Écris un message pour le volume déclencheur.');
      return {object:row.object,message:text};
    }),...(physics&&{surfaces:physics})};
}

export function walkBlocked(boxes,x,z,radius,base,height) {
  return boxes.some(box=>box.max[1]>base+.11&&box.min[1]<base+height&&
    Math.hypot(Math.max(box.min[0]-x,0,x-box.max[0]),Math.max(box.min[2]-z,0,z-box.max[2]))<=radius);
}

export function pathOnFloor(boxes,start,target,{radius=.28,height=1.65,base=0,grid=.4,terrain=null}={}) {
  const minX=Math.floor((Math.min(start[0],target[0])-5)/grid)*grid;
  const minZ=Math.floor((Math.min(start[1],target[1])-5)/grid)*grid;
  const width=Math.ceil((Math.max(start[0],target[0])+5-minX)/grid)+1;
  const depth=Math.ceil((Math.max(start[1],target[1])+5-minZ)/grid)+1;
  if(width*depth>65_000) throw new Error('Choisis deux points à moins de 75 mètres environ pour calculer le chemin.');
  const point=key=>[minX+(key%width)*grid,minZ+Math.floor(key/width)*grid];
  const cell=([x,z])=>Math.round((z-minZ)/grid)*width+Math.round((x-minX)/grid);
  const a=cell(start),b=cell(target);
  const closed=new Uint8Array(width*depth),parents=new Int32Array(width*depth).fill(-1);
  const blockedPoint=(x,z)=>{
    const elevation=terrainHeight(terrain,x,z);
    return elevation!==null&&terrainSlope(terrain,x,z)>45||walkBlocked(boxes,x,z,radius,elevation??base,height);
  };
  const blocked=key=>{
    if(closed[key]>=2) return closed[key]===3;
    const [x,z]=point(key),isBlocked=blockedPoint(x,z);
    closed[key]=isBlocked?3:2;
    return isBlocked;
  };
  if(blocked(a)||blocked(b)||blockedPoint(...start)||blockedPoint(...target)) return [];
  const queue=[a];
  parents[a]=a;
  for(let head=0;head<queue.length;head++) {
    const current=queue[head],x=current%width,z=Math.floor(current/width);
    if(current===b) {
      const points=[];
      for(let node=b;node!==a;node=parents[node]) points.push(point(node));
      return [start,...points.reverse(),target];
    }
    const adjacent=[];
    if(x>0) adjacent.push(current-1);
    if(x<width-1) adjacent.push(current+1);
    if(z>0) adjacent.push(current-width);
    if(z<depth-1) adjacent.push(current+width);
    for(const next of adjacent) {
      if(parents[next]!==-1||blocked(next)) continue;
      const [u,v]=point(current),[p,q]=point(next);
      if(blockedPoint((u+p)/2,(v+q)/2)) continue;
      parents[next]=current;queue.push(next);
    }
  }
  return [];
}
