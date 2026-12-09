import { blocked, layers, tiles, facings, hintLabels, moveIndex, directions, position, resolveExit } from './level-runtime.mjs';
import { readLogic } from './level-logic.mjs';
import { readSprites } from './level-sprites.mjs';
import { levelCamera } from './level-camera.mjs';
import { levelJump } from './level-jump.mjs';
import { readPlatforms } from './level-platforms.mjs';
import { levelEffects } from './level-effects.mjs';
import { levelFont } from './level-font.mjs';
import { levelPeople } from './level-people.mjs';

export const minDimension=6,maxDimension=40;
const block=/^```asterelle-level[ \t]*\r?\n([\s\S]*?)^\x60{3}[ \t]*(?=\r?$)/m;
const validId=value=>typeof value==='string' && /^[a-zA-Z0-9_-]{1,80}$/.test(value);

export function makeLevel(width,height,id) {
  if(![width,height].every(size=>Number.isInteger(size)&&size>=minDimension&&size<=maxDimension)) {
    throw new Error('Choisis une taille de '+minDimension+' à '+maxDimension+' cases.');
  }
  const size=width*height;
  const fields=Object.fromEntries(Object.keys(layers).map(layer=>[layer,Array(size).fill(layer==='ground'?'grass':null)]));
  fields.objects[width+1]='spawn';
  fields.objects[size-width-2]='exit';
  return {version:1,id,width,height,layers:fields,facings:{[width+1]:'right'},seed:'',links:{},hints:{},...levelPlayOptions()};
}

export function makeStarterLevel(width,height,id) {
  const level=makeLevel(width,height,id);
  const {ground,decor,objects}=level.layers;
  const cell=(x,y)=>y*width+x;
  const east=width-2,south=height-2;
  for(let y=0;y<height;y++) for(let x=0;x<width;x++) {
    const index=cell(x,y);
    if(x===0||y===0||x===width-1||y===height-1) decor[index]='pine';
    else if(y===1||x===east) ground[index]='clay';
    else if((x+y)%5===0) decor[index]='flowers';
    else if(x===2&&y>2&&y<south) ground[index]='water';
  }
  objects[cell(2,1)]='crystal';
  objects[cell(east,1)]='checkpoint';
  objects[cell(east,Math.floor(height/2))]='crystal';
  level.hints={spawn:'Suis le chemin, ramasse les cristaux et rejoins la sortie.',checkpoint:'Ce repère te permet de reprendre ici.'};
  return Object.assign(level,levelPlayOptions({minimap:{enabled:true},hud:{enabled:true,objective:'Rejoins la sortie'},score:{crystal:10,exit:25}}));
}

const integer=(value,max)=>Number.isInteger(Number(value))?Math.min(max,Math.max(0,Number(value))):0;
export function levelPlayOptions(value={}) {
  const {minimap,hud,timer,score}=value;
  return {minimap:{enabled:minimap?.enabled===true,fog:minimap?.fog===true},
    hud:{enabled:hud?.enabled===true,clock:hud?.clock!==false,crystals:hud?.crystals!==false,
      objective:typeof hud?.objective==='string'?hud.objective.trim().slice(0,140):''},
    timer:integer(timer,3600),
    score:{crystal:integer(score?.crystal,9999),checkpoint:integer(score?.checkpoint,9999),exit:integer(score?.exit,9999)}};
}

export function readLevel(text) {
  const match=block.exec(text);
  if(!match) return null;
  try {
    const level=JSON.parse(match[1]);
    if(level?.version!==1 || !validId(level.id) ||
      ![level.width,level.height].every(size=>Number.isInteger(size)&&size>=minDimension&&size<=maxDimension)) return null;
    const size=level.width*level.height;
    const fields={};
    for(const layer of Object.keys(layers)) {
      const row=level.layers?.[layer];
      if(!Array.isArray(row)||row.length!==size||row.some(tile=>tile!==null&&
        (typeof tile!=='string'||!Object.hasOwn(tiles,tile)||tiles[tile].layer!==layer))) return null;
      fields[layer]=row;
    }
    const headings={};
    for(const [index,tile] of fields.objects.entries()) {
      if(tile==='spawn') {
        const facing=level.facings?.[index];
        headings[index]=Object.hasOwn(facings,facing)?facing:'down';
      }
    }
    const links={};
    if(level.links!==undefined && (!level.links || typeof level.links!=='object' || Array.isArray(level.links))) return null;
    for(const [cell,link] of Object.entries(level.links||{})) {
      if(!/^(?:0|[1-9]\d*)$/.test(cell)||fields.objects[cell]!=='exit'||!link||!validId(link.levelId)||
        !Number.isInteger(link.entry)||link.entry<0||link.entry>=maxDimension*maxDimension) return null;
      links[cell]={levelId:link.levelId,entry:link.entry};
    }
    const hints=Object.fromEntries(Object.keys(hintLabels).filter(kind=>typeof level.hints?.[kind]==='string'&&level.hints[kind].trim())
      .map(kind=>[kind,level.hints[kind].trim().slice(0,140)]));
    const parsed={version:1,id:level.id,width:level.width,height:level.height,layers:fields,
      facings:headings,seed:typeof level.seed==='string'?level.seed.slice(0,120):'',links,hints,...levelPlayOptions(level)};
    if(level.logic!==undefined) parsed.logic=readLogic(level.logic,parsed);
    if(level.sprites!==undefined) parsed.sprites=readSprites(level.sprites,parsed.logic);
    if(level.camera!==undefined) parsed.camera=levelCamera(level.camera,parsed);
    if(level.jump!==undefined) parsed.jump=levelJump(level.jump);
    if(level.platforms!==undefined) parsed.platforms=readPlatforms(level.platforms,parsed);
    if(level.effects!==undefined) parsed.effects=levelEffects(level.effects,parsed);
    if(level.font!==undefined) parsed.font=levelFont(level.font);
    if(level.people!==undefined) parsed.people=levelPeople(level.people,parsed);
    return parsed;
  } catch {
    return null;
  }
}

export function levelNote(project,note) {
  const folder=project.folder+'/Niveaux/';
  return note.path.startsWith(folder) && !note.path.slice(folder.length).includes('/') && /^```asterelle-level[ \t]*$/m.test(note.text);
}

export function writeLevel(text,level) {
  const newline=text.includes('\r\n')?'\r\n':'\n';
  const record={...level,...(level.logic&&{logic:readLogic(level.logic,level)}),...(level.sprites&&{sprites:readSprites(level.sprites,level.logic)})};
  if(level.camera) record.camera=levelCamera(level.camera,level);
  if(level.jump) record.jump=levelJump(level.jump);
  if(level.platforms) record.platforms=readPlatforms(level.platforms,level);
  if(level.effects) record.effects=levelEffects(level.effects,level);
  if(level.font) record.font=levelFont(level.font);
  if(level.people) record.people=levelPeople(level.people,level);
  const lines=['```asterelle-level',JSON.stringify(record),'```'].join(newline);
  if(block.test(text)) return text.replace(block,()=>lines);
  return text+(text.endsWith(newline)?newline:newline+newline)+lines+newline;
}

export function segmentCells(width,from,to) {
  let x=from%width,y=Math.floor(from/width);
  const tx=to%width,ty=Math.floor(to/width);
  const dx=Math.abs(tx-x),sx=x<tx?1:-1, dy=-Math.abs(ty-y),sy=y<ty?1:-1;
  const cells=[];
  let error=dx+dy;
  for(;;) {
    cells.push(y*width+x);
    if(x===tx&&y===ty) return cells;
    const delta=2*error;
    if(delta>=dy){error+=dy;x+=sx;}
    if(delta<=dx){error+=dx;y+=sy;}
  }
}

export function brush(level,layer,indices,tile,facing='down') {
  if(!Object.hasOwn(layers,layer) || (tile!==null && (!Object.hasOwn(tiles,tile)||tiles[tile].layer!==layer))) return;
  for(const index of indices) {
    if(!Number.isInteger(index)||index<0||index>=level.width*level.height) continue;
    level.layers[layer][index]=tile;
    if(layer==='objects') {
      if(tile==='spawn') level.facings[index]=Object.hasOwn(facings,facing)?facing:'down';
      else delete level.facings[index];
      if(tile!=='exit') delete level.links?.[index];
    }
  }
}

export function makeStamp(level,layer,from,to,name,id) {
  if(!Object.hasOwn(layers,layer)||![from,to].every(cell=>Number.isInteger(cell)&&cell>=0&&cell<level.width*level.height)) {
    throw new Error('Choisis deux coins sur le même calque.');
  }
  const [x0,y0]=position(level,from),[x1,y1]=position(level,to);
  const width=Math.abs(x1-x0)+1,height=Math.abs(y1-y0)+1;
  const label=typeof name==='string'?name.trim().slice(0,60):'';
  if(!label||width>12||height>12) throw new Error('Nomme le motif et sélectionne au maximum 12 × 12 cases.');
  const left=Math.min(x0,x1),top=Math.min(y0,y1);
  const cells=Array.from({length:width*height},(_,index)=>{
    const source=(top+Math.floor(index/width))*level.width+left+index%width;
    return {tile:level.layers[layer][source],facing:level.facings[source]};
  });
  return {id,label,layer,width,height,cells};
}

export function stampLevel(level,stamp,corner) {
  const [left,top]=position(level,corner);
  for(const [index,entry] of stamp.cells.entries()) {
    if(!entry.tile) continue;
    const x=left+index%stamp.width,y=top+Math.floor(index/stamp.width);
    if(x>=0&&x<level.width&&y>=0&&y<level.height) brush(level,stamp.layer,[y*level.width+x],entry.tile,entry.facing);
  }
}

export function seedGround(level,seed) {
  let state=2166136261;
  for(const char of seed) state=Math.imul(state^char.codePointAt(0),16777619);
  const marks=['grass','grass','moss','clay','slate','grass','grass','moss'];
  for(let i=0;i<level.layers.ground.length;i++){
    state=(Math.imul(state,1664525)+1013904223)|0;
    level.layers.ground[i]=marks[state>>>29];
  }
  level.seed=seed;
}

export function levelWarnings(level,levels) {
  const places=level.layers.objects;
  const spawns=[],exits=[],crystals=[];
  for(const [index,tile] of places.entries()) {
    if(tile==='spawn') spawns.push(index);
    if(tile==='exit') exits.push(index);
    if(tile==='crystal') crystals.push(index);
  }
  const warnings=[];
  if(!spawns.length) warnings.push('Ajoute un point de départ.');
  if(!exits.length) warnings.push('Ajoute une sortie.');
  const usable=spawns.filter(index=>!blocked(level,index));
  if(spawns.length!==usable.length) warnings.push('Un ou plusieurs départs sont bloqués.');
  let isolated=0;
  let missingCrystals=false;
  const checked=new Set();
  for(const start of usable) {
    if(checked.has(start)) continue;
    const seen=new Set([start]),queue=[start];
    for(let i=0;i<queue.length;i++) {
      for(const way of Object.keys(directions)) {
        const next=moveIndex(level,queue[i],way);
        if(!seen.has(next)&&!blocked(level,next)){seen.add(next);queue.push(next);}
      }
    }
    const componentSpawns=usable.filter(index=>seen.has(index));
    for(const index of componentSpawns) checked.add(index);
    if(exits.length&&!exits.some(index=>seen.has(index))) isolated+=componentSpawns.length;
    if(crystals.some(index=>!seen.has(index))) missingCrystals=true;
  }
  if(isolated) warnings.push(isolated+' départ(s) sans sortie accessible.');
  if(missingCrystals) warnings.push('Au moins un cristal est inaccessible depuis un départ.');
  if(exits.some(index=>blocked(level,index))) warnings.push('Une ou plusieurs sorties sont bloquées.');
  if(levels) for(const index of exits) {
    const exit=resolveExit(level,index,levels);
    if(exit.kind==='broken') {
      const [x,y]=position(level,index);
      warnings.push('Sortie '+(x+1)+', '+(y+1)+' · '+exit.reason+'.');
    }
  }
  return warnings;
}
