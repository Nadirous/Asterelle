export const tileSize=20;
export const layers={ground:'Sol',decor:'Décor',objects:'Objets',walls:'Collisions'};
export const tiles={
  grass:{label:'Herbe',group:'Végétation',color:'#556650',layer:'ground'},
  moss:{label:'Mousse',group:'Végétation',color:'#687d53',layer:'ground'},
  clay:{label:'Terre',group:'Matériaux',color:'#996954',layer:'ground'},
  slate:{label:'Dalles',group:'Matériaux',color:'#646a85',layer:'ground'},
  water:{label:'Eau',group:'Eau',color:'#437d8a',layer:'ground',solid:true},
  pine:{label:'Sapin',group:'Végétation',color:'#a6c484',layer:'decor',solid:true},
  stone:{label:'Rocher',group:'Matériaux',color:'#aca1ac',layer:'decor',solid:true},
  flowers:{label:'Fleurs',group:'Végétation',color:'#edb1ae',layer:'decor'},
  fence:{label:'Palissade',group:'Matériaux',color:'#e4ae78',layer:'decor',solid:true},
  spawn:{label:'Départ',group:'Parcours',color:'#ffe5a7',layer:'objects'},
  crystal:{label:'Cristal',group:'Objets à ramasser',color:'#a1d9ff',layer:'objects'},
  checkpoint:{label:'Point de retour',group:'Parcours',color:'#d8a8ee',layer:'objects'},
  exit:{label:'Sortie',group:'Parcours',color:'#f8ac80',layer:'objects'},
  switch:{label:'Interrupteur',group:'Mécanismes',color:'#ffd886',layer:'objects'},
  item:{label:'Objet à ranger',group:'Mécanismes',color:'#faafd2',layer:'objects'},
  gate:{label:'Porte fermée',group:'Mécanismes',color:'#d89dc2',layer:'walls',solid:true},
  hurdle:{label:'Obstacle à sauter',group:'Mécanismes',color:'#b9896d',layer:'walls',solid:true},
  wall:{label:'Blocage invisible',group:'Collisions',color:'#f09692',layer:'walls',solid:true},
};
export const facings={down:'Sud',left:'Ouest',right:'Est',up:'Nord'};
export const directions={down:[0,1],left:[-1,0],right:[1,0],up:[0,-1]};
export const hintLabels={spawn:'Au départ',crystal:'Au premier cristal',checkpoint:'Au premier repère',exit:'À la première sortie'};

function reveal(level,run) {
  if(!level.minimap?.enabled) return;
  run.trail.add(run.index);
  const [x,y]=position(level,run.index);
  for(let dy=-2;dy<=2;dy++) for(let dx=-2;dx<=2;dx++) {
    if(x+dx>=0&&x+dx<level.width&&y+dy>=0&&y+dy<level.height) run.discovered.add((y+dy)*level.width+x+dx);
  }
}

function showHint(level,run,kind) {
  const hint=kind&&level.hints?.[kind];
  if(!hint||run.seenHints.has(kind)) return;
  run.seenHints.add(kind);
  run.hint=hint;
}

export function position(level,index) {
  return [index%level.width,Math.floor(index/level.width)];
}

export function blocked(level,index,run) {
  return !Number.isInteger(index) || index<0 || index>=level.width*level.height ||
    Object.keys(layers).some(layer=>{
      const tile=level.layers[layer][index];
      return tiles[tile]?.solid&&(tile!=='gate'||!run?.openGates?.has(index))&&
        (tile!=='water'||!platformAt(level,run,index));
    });
}

export function moveIndex(level,index,direction) {
  const offset=directions[direction];
  if(!offset) return -1;
  const [x,y]=position(level,index);
  const nx=x+offset[0],ny=y+offset[1];
  return nx>=0 && nx<level.width && ny>=0 && ny<level.height ? ny*level.width+nx : -1;
}

function newGameState() {
  return {player:Object.create(null),game:Object.create(null),inventory:[]};
}

function variableValues(run,definition) {
  return definition.scope==='level'?run.variables:run.shared[definition.scope];
}

function meets(level,run,condition) {
  if(!condition) return true;
  if(condition.item) return run.shared.inventory.some(item=>item?.label.toLocaleLowerCase('fr')===condition.item.toLocaleLowerCase('fr'));
  const entry=level.logic?.variables.find(row=>row.id===condition.variable);
  if(!entry) return false;
  const value=variableValues(run,entry)[entry.name];
  if(condition.compare==='eq') return value===condition.value;
  return condition.compare==='gte'?value>=condition.value:value<=condition.value;
}

function zonesAt(level,index) {
  const [x,y]=position(level,index);
  return (level.logic?.zones||[]).filter(zone=>x>=zone.min[0]&&y>=zone.min[1]&&x<=zone.max[0]&&y<=zone.max[1]);
}

function applyRules(level,run,trigger,zones=[]) {
  for(const row of level.logic?.rules||[]) {
    if(row.trigger!==trigger||row.zone&&!zones.includes(row.zone)||!meets(level,run,row.condition)) continue;
    if(row.action==='message') run.hint=row.message;
    if(row.action==='open') run.openGates.add(row.gate);
    if(row.action==='close') run.openGates.delete(row.gate);
    if(row.action==='set'||row.action==='add') {
      const entry=level.logic.variables.find(item=>item.id===row.variable);
      if(!entry) continue;
      const values=variableValues(run,entry);
      values[entry.name]=row.action==='set'?row.value:Math.min(1e6,Math.max(-1e6,values[entry.name]+row.value));
    }
  }
}

export function interactionPrompt(level,run,device='keyboard') {
  if(!run||run.won||run.expired||run.paused) return '';
  const zone=zonesAt(level,run.index).find(zone=>level.logic.rules.some(row=>row.trigger==='interact'&&row.zone===zone.id&&meets(level,run,row.condition)));
  if(!zone) return '';
  return (device==='pad'?'Y / △':device==='touch'?'Interagir':'E')+' · '+(zone.prompt||zone.name);
}

export function interactAt(level,run) {
  if(!run||run.paused||run.won||run.expired) return false;
  const zones=zonesAt(level,run.index).map(zone=>zone.id);
  if(!zones.length) return false;
  if(!run.jumpMotion) changePose(run,'interact');
  applyRules(level,run,'interact',zones);
  return true;
}

export function moveInventory(run,from,to) {
  const bag=run?.shared.inventory;
  if(!bag||!Number.isInteger(from)||!Number.isInteger(to)||from<0||to<0||from>=bag.length||to>=bag.length) return false;
  [bag[from],bag[to]]=[bag[to],bag[from]];
  return true;
}

export function drawInventory(container,run,selected=-1) {
  const slots=run?.shared.inventory||[];
  container.hidden=!slots.length;
  const names=slots.map(item=>item?.label||'');
  const signature=JSON.stringify([names,selected]);
  if(container.dataset.inventory===signature) return;
  container.dataset.inventory=signature;
  container.replaceChildren(...names.map((name,index)=>{
    const button=document.createElement('button');
    button.type='button';
    button.className='button';
    button.dataset.inventorySlot=String(index);
    button.setAttribute('aria-pressed',String(index===selected));
    button.textContent=(index+1)+' · '+(name||'Vide');
    return button;
  }));
}

function pickItem(level,run,index) {
  if(run.pickedItems.has(index)) return;
  const bag=run.shared.inventory;
  const slot=bag.indexOf(null);
  if(slot===-1) {run.reason='Le sac est plein.';return;}
  const label=level.logic?.items.find(row=>row.cell===index)?.label||'Objet '+(index+1);
  bag[slot]={label,level:level.id,cell:index};
  run.pickedItems.add(index);
  run.reason=label+' placé dans le sac.';
}

export function beginRun(level,index,{shared=newGameState(),previous=null,restored=false}={}) {
  if(blocked(level,index,previous)) return null;
  const facing=level.facings[index]||'down';
  const run={index,checkpoint:index,checkpointFacing:facing,facing,collected:new Set(),won:false,reason:'',seenHints:new Set(),hint:'',
    elapsed:0,paused:false,expired:false,checkpoints:new Set(),trail:new Set(),discovered:new Set(),pose:{key:'idle',since:0,latest:0},
    shared,variables:previous?.variables||Object.create(null),openGates:previous?.openGates||new Set(),pickedItems:previous?.pickedItems||new Set()};
  if(level.layers.objects.includes('item')) {
    while(shared.inventory.length<(level.logic?.slots??4)) shared.inventory.push(null);
  }
  for(const definition of level.logic?.variables||[]) {
    const values=variableValues(run,definition);
    if(!Object.hasOwn(values,definition.name)) values[definition.name]=definition.initial;
  }
  reveal(level,run);
  if(level.layers.objects[index]==='spawn') showHint(level,run,'spawn');
  if(!restored) applyRules(level,run,'begin');
  return run;
}

export function advanceRun(level,run,direction) {
  if(!run || run.won || run.paused || run.expired || !Object.hasOwn(directions,direction)) return;
  run.facing=direction;
  run.hint='';
  const before=run.index;
  let next=moveIndex(level,before,direction);
  if(level.layers.walls[next]==='hurdle'&&jumpHeight(level.jump,run.elapsed-(run.jumpMotion?.start??Infinity))>=9) {
    const landing=moveIndex(level,next,direction);
    if(!blocked(level,landing,run)) next=landing;
  }
  if(blocked(level,next,run)){run.reason='Passage bloqué.';return;}
  run.index=next;
  run.riding=platformAt(level,run,next)?.id;
  if(['dust','trail'].includes(level.effects?.particle)) {
    run.particles??=[];
    run.particles.push({cell:before,time:run.elapsed});
    if(run.particles.length>6) run.particles.shift();
  }
  if(!run.jumpMotion) changePose(run,'walk');
  reveal(level,run);
  run.reason='';
  const tile=level.layers.objects[next];
  showHint(level,run,tile);
  const left=zonesAt(level,before);
  const entered=zonesAt(level,next).filter(zone=>!left.includes(zone)).map(zone=>zone.id);
  applyRules(level,run,'enter',entered);
  if(tile==='switch') {
    const control=level.logic?.switches.find(row=>row.cell===next);
    if(control) for(const gate of control.gates) {
      if(control.mode==='toggle'&&run.openGates.has(gate)) run.openGates.delete(gate);
      else run.openGates.add(gate);
    }
    if(control) run.reason='Interrupteur activé.';
  }
  if(tile==='item') pickItem(level,run,next);
  if(tile==='crystal'&&!run.collected.has(next)) {
    const requirement=level.logic?.collectibles.find(row=>row.cell===next);
    if(meets(level,run,requirement?.condition)) {
      run.collected.add(next);
      applyRules(level,run,'collect');
    } else run.reason='Ce cristal demande une condition ou un objet du sac.';
  }
  if(tile==='checkpoint') {
    run.checkpoints.add(next);
    run.checkpoint=next;
    run.checkpointFacing=run.facing;
    run.reason='Point de retour activé.';
    return true;
  }
  if(tile==='exit') {
    run.won=run.collected.size===level.layers.objects.filter(tile=>tile==='crystal').length;
    run.reason=run.won?'Sortie atteinte !':'Ramasse tous les cristaux pour ouvrir la sortie.';
  }
}

export function returnRun(level,run) {
  if(!run) return;
  run.index=run.checkpoint;
  run.facing=run.checkpointFacing||level.facings[run.index]||'down';
  run.won=false;
  if(run.expired) {
    run.elapsed=0;run.expired=false;
  }
  run.jumpMotion=null;
  run.riding=undefined;
  run.particles=[];
  run.nearActors=null;
  changePose(run,'idle');
  reveal(level,run);
  run.hint='';
  run.reason='Retour au dernier repère.';
}

export function tickRun(level,run,ms) {
  if(!run||run.paused||run.won||run.expired||!Number.isFinite(ms)||ms<0) return;
  run.elapsed+=ms;
  const jump=run.jumpMotion;
  if(jump&&run.elapsed>=jump.end) {
    run.jumpMotion=null;
    if(jump.queued) launchJump(level,run,jump.end);
    else changePose(run,'idle');
  }
  if(level.sprites?.sheet&&run.pose.key!=='idle'&&run.pose.key!=='jump') {
    const clip=poseClip(level,run);
    const speed=(level.people?.variants.find(row=>row.id===level.people.player)?.speed??100)/100;
    const duration=run.pose.key==='walk'?235:clip?clip.frames.length*1000/(clip.fps*speed)*Math.max(1,clip.repeats):480;
    if(run.elapsed-run.pose.latest>=duration) changePose(run,'idle');
  }
  if(level.timer&&run.elapsed>=level.timer*1000) {
    run.elapsed=level.timer*1000;
    run.expired=true;
    run.reason='Temps écoulé. Reviens au repère pour relancer le chrono.';
  }
  const ride=level.platforms?.find(row=>row.id===run.riding);
  if(ride) {
    run.index=platformPosition(level,ride,run.elapsed).cell;
    reveal(level,run);
  }
  if(level.people?.actors.length) {
    const [x,y]=position(level,run.index),near=new Set();
    for(const actor of level.people.actors) {
      const location=platformPosition(level,actor,run.elapsed);
      if(Math.abs(x-location.x)+Math.abs(y-location.y)>actor.radius) continue;
      near.add(actor.id);
      if(actor.message&&!run.nearActors?.has(actor.id)) run.hint=actor.name+' · '+actor.message;
    }
    run.nearActors=near;
  }
}

export function platformPosition(level,platform,time) {
  const {start,end,travel,pauseA,pauseB}=platform;
  const [a,b]=position(level,start),[c,d]=position(level,end);
  const elapsed=time%(pauseA+travel*2+pauseB);
  let ratio;
  if(elapsed<pauseA) ratio=0;
  else if(elapsed<pauseA+travel) ratio=(elapsed-pauseA)/travel;
  else ratio=Math.min(1,1-(elapsed-pauseA-travel-pauseB)/travel);
  const x=a+(c-a)*ratio,y=b+(d-b)*ratio;
  return {x,y,cell:Math.round(y)*level.width+Math.round(x)};
}

function platformAt(level,run,index) {
  return run&&level.platforms?.find(row=>platformPosition(level,row,run.elapsed).cell===index);
}

export function jumpHeight(options,time) {
  if(!options||!Number.isFinite(time)||time<0||time>=options.rise+options.fall) return 0;
  if(time<options.rise) return options.height*(1-(1-time/options.rise)**2);
  return options.height*(1-((time-options.rise)/options.fall)**2);
}

function launchJump(level,run,start) {
  run.jumpMotion={start,end:start+level.jump.rise+level.jump.fall,queued:false};
  changePose(run,'jump');
  run.pose.since=start;
}

export function jumpAt(level,run) {
  if(!level.jump||!run||run.paused||run.won||run.expired) return false;
  const current=run.jumpMotion;
  if(current) {
    if(current.queued||current.end-run.elapsed>level.jump.buffer) return false;
    current.queued=true;
    return true;
  }
  launchJump(level,run,run.elapsed);
  return true;
}

function changePose(run,key) {
  if(run.pose.key!==key||key==='interact') run.pose={key,since:run.elapsed,latest:run.elapsed};
  else run.pose.latest=run.elapsed;
}

const spriteImages=new WeakMap();
function poseClip(level,run) {
  const {states,conditions,clips}=level.sprites;
  for(const key of [run.pose.key,'idle']) {
    if(states[key]&&meets(level,run,conditions?.[key])) return clips.find(row=>row.id===states[key]);
  }
}

function drawSprite(canvas,ctx,level,clip,x,y,elapsed,variant) {
  const {sheet}=level.sprites||{};
  if(!sheet||!clip) return false;
  let cached=spriteImages.get(canvas);
  if(cached?.data!==sheet.data) {
    const image=new Image();
    cached={image,data:sheet.data};
    spriteImages.set(canvas,cached);
    image.src=sheet.data;
  }
  const {image}=cached;
  if(!image.complete||!image.naturalWidth) return false;
  const speed=(variant?.speed??100)/100;
  const step=Math.max(0,Math.floor(elapsed*speed*clip.fps/1000));
  const limit=clip.repeats*clip.frames.length;
  const frame=clip.frames[limit&&step>=limit?clip.frames.length-1:step%clip.frames.length];
  const {cellWidth:w,cellHeight:h,cols}=sheet,scale=Math.min(tileSize/w,tileSize/h);
  let source=image,sx=frame%cols*w,sy=Math.floor(frame/cols)*h;
  if(variant) {
    const tinted=cached.tinted??=document.createElement('canvas');
    const tw=Math.max(1,Math.round(w*scale)),th=Math.max(1,Math.round(h*scale));
    if(tinted.width!==tw) tinted.width=tw;
    if(tinted.height!==th) tinted.height=th;
    const tint=tinted.getContext('2d');
    tint.clearRect(0,0,tw,th);tint.imageSmoothingEnabled=false;
    tint.drawImage(image,sx,sy,w,h,0,0,tw,th);
    tint.save();
    tint.globalCompositeOperation='source-atop';tint.globalAlpha=.52;tint.fillStyle=variant.color;tint.fillRect(0,0,tw,th);
    tint.restore();
    source=tinted;sx=0;sy=0;
  }
  ctx.imageSmoothingEnabled=false;
  ctx.drawImage(source,sx,sy,variant?source.width:w,variant?source.height:h,x+(tileSize-w*scale)/2,y+tileSize-h*scale,w*scale,h*scale);
  return true;
}

function drawPerson(ctx,x,y,color,facing='down') {
  ctx.fillStyle='#212238';
  ctx.fillRect(x+4,y+3,12,15);
  ctx.fillStyle='#ede2ad';
  ctx.fillRect(x+6,y+5,8,7);
  ctx.fillStyle=color;
  ctx.fillRect(x+6,y+12,8,4);
  ctx.fillStyle='#30253b';
  const offset=directions[facing]||directions.down;
  ctx.fillRect(x+9+offset[0]*2,y+9+offset[1],2,2);
}

export function levelScore(level,run) {
  return [
    {label:'Cristaux',count:run.collected.size,points:level.score?.crystal||0},
    {label:'Repères',count:run.checkpoints.size,points:level.score?.checkpoint||0},
    {label:'Sortie',count:run.won?1:0,points:level.score?.exit||0},
  ].filter(row=>row.points>0);
}

export function drawHUD(element,level,run) {
  element.hidden=!run||(!level.hud?.enabled&&!level.timer&&!Object.values(level.score||{}).some(Boolean));
  if(element.hidden) return;
  const values=[];
  if(level.hud?.enabled&&level.hud.objective) values.push(level.hud.objective);
  if(level.hud?.enabled&&level.hud.crystals) values.push(run.collected.size+'/'+level.layers.objects.filter(tile=>tile==='crystal').length+' cristaux');
  if(level.timer||level.hud?.enabled&&level.hud.clock) {
    const time=level.timer?Math.max(0,Math.ceil(level.timer-run.elapsed/1000)):Math.floor(run.elapsed/1000);
    values.push((level.timer?'Reste ':'Temps ')+Math.floor(time/60)+':'+String(time%60).padStart(2,'0')+(run.paused?' · En pause':''));
  }
  const score=levelScore(level,run);
  if(score.length) values.push(score.reduce((sum,row)=>sum+row.count*row.points,0)+' pts');
  const next=values.join(' · ');
  if(element.textContent!==next) element.textContent=next;
  element.hidden=!next;
}

export function drawScore(element,level,run) {
  const rows=run?levelScore(level,run):[];
  element.hidden=!run||!rows.length;
  const content=rows.map(({label,count,points})=>label+' '+count+' × '+points+' = '+(count*points)).join(' · ');
  if(element.textContent!==content) element.textContent=content;
}

export function drawMinimap(canvas,level,run) {
  canvas.hidden=!run||!level.minimap?.enabled;
  if(canvas.hidden) return;
  const gw=level.width,gh=level.height,cell=7;
  const width=gw*cell,height=gh*cell;
  if(canvas.width!==width) canvas.width=width;
  if(canvas.height!==height) canvas.height=height;
  const ctx=canvas.getContext('2d');
  if(!ctx) return;
  ctx.fillStyle='#25213a';ctx.fillRect(0,0,width,height);
  for(let index=0;index<gw*gh;index++) {
    if(level.minimap.fog&&!run.discovered.has(index)) continue;
    const [x,y]=position(level,index),marker=level.layers.objects[index];
    ctx.fillStyle=blocked(level,index,run)?'#675977':run.trail.has(index)?'#a2beb2':'#48435d';
    ctx.fillRect(x*cell,y*cell,cell-1,cell-1);
    if(marker&&marker!=='spawn'&&!run.collected.has(index)&&!run.pickedItems.has(index)) {
      ctx.fillStyle=tiles[marker].color;
      ctx.fillRect(x*cell+1,y*cell+1,cell-3,cell-3);
    }
  }
  const [x,y]=position(level,run.index);
  ctx.fillStyle='#fff0c1';ctx.fillRect(x*cell,y*cell,cell-1,cell-1);
}

const sceneFonts=new WeakMap();
let fontCount=0;
export function applyLevelFont(target,font) {
  let style=sceneFonts.get(target);
  if(style?.data!==font?.data) {
    if(style?.face) document.fonts.delete(style.face);
    target.style.removeProperty('--game-font');
    style={data:font?.data,face:null};
    sceneFonts.set(target,style);
    if(font) {
      try {
        const bytes=Uint8Array.from(atob(font.data),char=>char.charCodeAt(0));
        const face=new FontFace('AsterelleJeu'+(++fontCount),bytes);
        style.face=face;
        void face.load().then(()=>{
          if(!target.isConnected||sceneFonts.get(target)!==style) return;
          document.fonts.add(face);
          target.style.setProperty('--game-font',face.family);
        }).catch(()=>{});
      } catch { /* La police du système reste disponible. */ }
    }
  }
  if(font) {
    target.style.setProperty('--game-size',font.size+'px');
    target.style.setProperty('--game-spacing',font.spacing+'px');
    target.classList.add('game-custom-font');
  } else target.classList.remove('game-custom-font');
}

export function indexLevels(records) {
  const levels=new Map();
  for(const record of records) {
    if(record.level) levels.set(record.level.id,levels.has(record.level.id)?null:record);
  }
  return levels;
}

export function resolveExit(level,index,levels) {
  const link=level.links?.[index];
  if(!link) return {kind:'finish'};
  if(!levels.has(link.levelId)) return {kind:'broken',reason:'niveau de destination introuvable'};
  const record=levels.get(link.levelId);
  if(!record) return {kind:'broken',reason:'plusieurs niveaux portent le même identifiant'};
  if(record.level.layers.objects[link.entry]!=='spawn') return {kind:'broken',reason:'point d’arrivée introuvable',record};
  if(blocked(record.level,link.entry)) return {kind:'broken',reason:'point d’arrivée bloqué',record};
  return {kind:'linked',record,entry:link.entry};
}

export function beginJourney(levels,record,index) {
  const shared=newGameState();
  const run=beginRun(record.level,index,{shared});
  return run?{levels,record,run,visited:new Map(),shared}:null;
}

export function advanceJourney(journey,direction) {
  if(!journey || journey.run.won) return;
  const {record,run}=journey;
  const checkpoint=advanceRun(record.level,run,direction);
  if(!run.won) return checkpoint;
  const exit=resolveExit(record.level,run.index,journey.levels);
  if(exit.kind==='finish') return;
  run.won=false;
  if(exit.kind==='broken') {
    run.reason='Sortie indisponible · '+exit.reason+'.';
    return;
  }
  journey.visited.set(record,run);
  const old=journey.visited.get(exit.record);
  const next=beginRun(exit.record.level,exit.entry,{shared:journey.shared,previous:old});
  next.transition=true;
  if(old) {
    next.collected=old.collected;
    next.checkpoints=old.checkpoints;
    next.trail=old.trail;
    next.discovered=old.discovered;
    reveal(exit.record.level,next);
    next.checkpoint=old.checkpoint;
    next.checkpointFacing=old.checkpointFacing;
    next.seenHints=old.seenHints;
    next.hint='';
  }
  if(run.hint) next.hint=[run.hint,next.hint].filter(Boolean).join(' ');
  journey.record=exit.record;
  journey.run=next;
}

export function saveCheckpoint(journey) {
  const {record,run,levels}=journey;
  if(levels.get(record.level.id)!==record || record.level.layers.objects[run.checkpoint]!=='checkpoint') return null;
  const states=new Map(journey.visited);
  states.set(record,run);
  const visits=[];
  for(const [scene,visit] of states) {
    if(levels.get(scene.level.id)!==scene) continue;
    const seenHints=[...visit.seenHints];
    const progress={};
    if(scene.level.minimap?.enabled) Object.assign(progress,{trail:[...visit.trail],discovered:[...visit.discovered]});
    if(visit.checkpoints.size&&scene.level.score?.checkpoint) progress.checkpoints=[...visit.checkpoints];
    if(scene.level.logic||visit.pickedItems.size) Object.assign(progress,{variables:visit.variables,
      gates:[...visit.openGates],items:[...visit.pickedItems]});
    visits.push({levelId:scene.level.id,cell:visit.checkpoint,facing:visit.checkpointFacing,crystals:[...visit.collected],
      ...(seenHints.length?{seenHints}:{}),...progress});
  }
  const {shared}=journey;
  const state=shared.inventory.length||Object.keys(shared.player).length||Object.keys(shared.game).length?
    {inventory:shared.inventory,player:shared.player,game:shared.game}:null;
  return {version:1,active:record.level.id,visits,...(state?{logic:state}:{})};
}

function restoreVariables(values,source) {
  if(!source||typeof source!=='object'||Array.isArray(source)) return;
  for(const [name,value] of Object.entries(source).slice(0,200)) {
    if(name.length<=60&&Number.isFinite(value)&&Math.abs(value)<=1e6) values[name]=value;
  }
}

export function restoreCheckpoint(levels,saved) {
  if(saved?.version!==1||!Array.isArray(saved.visits)||saved.visits.length>levels.size||typeof saved.active!=='string') return null;
  const record=levels.get(saved.active);
  if(!record) return null;
  const shared=newGameState();
  restoreVariables(shared.player,saved.logic?.player);
  restoreVariables(shared.game,saved.logic?.game);
  if(Array.isArray(saved.logic?.inventory)) shared.inventory=saved.logic.inventory.slice(0,8).map(item=>
    typeof item?.label==='string'&&levels.get(item.level)?.level.layers.objects[item.cell]==='item'?
      {label:item.label.slice(0,80),level:item.level,cell:item.cell}:null);
  const visited=new Map();
  for(const visit of saved.visits) {
    const scene=levels.get(visit?.levelId);
    if(!scene||!Array.isArray(visit.crystals)) continue;
    const previous={variables:Object.create(null),openGates:new Set(),pickedItems:new Set()};
    if(Array.isArray(visit.gates)) previous.openGates=new Set(visit.gates.filter(index=>scene.level.layers.walls[index]==='gate'));
    if(Array.isArray(visit.items)) previous.pickedItems=new Set(visit.items.filter(index=>scene.level.layers.objects[index]==='item'));
    restoreVariables(previous.variables,visit.variables);
    const run=beginRun(scene.level,visit.cell,{shared,previous,restored:true});
    if(!run) continue;
    if(Object.hasOwn(facings,visit.facing)) run.facing=run.checkpointFacing=visit.facing;
    run.collected=new Set(visit.crystals.filter(cell=>Number.isInteger(cell)&&scene.level.layers.objects[cell]==='crystal'));
    if(Array.isArray(visit.checkpoints)) run.checkpoints=new Set(visit.checkpoints.filter(cell=>Number.isInteger(cell)&&scene.level.layers.objects[cell]==='checkpoint'));
    if(scene.level.minimap?.enabled) {
      const valid=cell=>Number.isInteger(cell)&&cell>=0&&cell<scene.level.width*scene.level.height;
      if(Array.isArray(visit.trail)) run.trail=new Set(visit.trail.filter(valid));
      if(Array.isArray(visit.discovered)) run.discovered=new Set(visit.discovered.filter(valid));
      reveal(scene.level,run);
    }
    if(Array.isArray(visit.seenHints)) run.seenHints=new Set(visit.seenHints.filter(kind=>Object.hasOwn(hintLabels,kind)));
    run.hint='';
    visited.set(scene,run);
  }
  const run=visited.get(record);
  if(!run || record.level.layers.objects[run.checkpoint]!=='checkpoint') return null;
  run.reason='Partie reprise au repère.';
  visited.delete(record);
  return {levels,record,run,visited,shared};
}

export function runStatus(level,run) {
  const [x,y]=position(level,run.index);
  const total=level.layers.objects.filter(tile=>tile==='crystal').length;
  return 'Case '+(x+1)+', '+(y+1)+' · '+run.collected.size+'/'+total+' cristaux'+(run.reason?' · '+run.reason:'');
}

export function directionForKey(key) {
  return {ArrowLeft:'left',ArrowUp:'up',ArrowRight:'right',ArrowDown:'down'}[key];
}

export function terrainEdges(level,cell,tile) {
  return ['up','right','down','left'].map(direction=>{
    const neighbor=moveIndex(level,cell,direction);
    return neighbor<0||level.layers.ground[neighbor]!==tile;
  });
}

function paintTerrainEdge(ctx,level,cell,tile,x,y) {
  if(!tile||tile==='grass'||tile==='moss') return;
  const [top,right,bottom,left]=terrainEdges(level,cell,tile);
  const line=tile==='water'?'#adccc4':tile==='clay'?'#c89872':'#9a9daf';
  const shade=tile==='water'?'#346170':tile==='clay'?'#855b4f':'#51566c';
  ctx.fillStyle=line;
  if(top) ctx.fillRect(x+(left?1:0),y,tileSize-(left?1:0)-(right?1:0),2);
  if(left) ctx.fillRect(x,y+(top?1:0),2,tileSize-(top?1:0)-(bottom?1:0));
  ctx.fillStyle=shade;
  if(right) ctx.fillRect(x+tileSize-2,y+(top?1:0),2,tileSize-(top?1:0)-(bottom?1:0));
  if(bottom) ctx.fillRect(x+(left?1:0),y+tileSize-2,tileSize-(left?1:0)-(right?1:0),2);
  ctx.fillStyle=tiles[tile].color;
  for(const [a,b,px,py] of [[top,left,x,y],[top,right,x+tileSize-1,y],
    [bottom,left,x,y+tileSize-1],[bottom,right,x+tileSize-1,y+tileSize-1]]) {
    if(a&&b) ctx.fillRect(px,py,1,1);
  }
}

export function cameraView(level,run) {
  const camera=run&&level.camera;
  if(!camera) return {x:0,y:0,width:level.width,height:level.height};
  const {left,top,right,bottom,width,height,neutralWidth,neutralHeight}=camera;
  const [col,row]=position(level,run.index);
  const center=(at,before,size,neutral,min,max)=>{
    const near=Math.floor((size-neutral)/2),far=near+neutral-1;
    const origin=before===undefined?at-Math.floor(size/2):Math.min(at-near,Math.max(at-far,before));
    return Math.max(min-1,Math.min(max-size,origin));
  };
  const x=center(col,run.view?.x,width,neutralWidth,left,right);
  const y=center(row,run.view?.y,height,neutralHeight,top,bottom);
  return run.view={x,y,width,height};
}

function drawParticles(ctx,level,run) {
  const {particle,cell,intensity,color}=level.effects||{};
  if(!['dust','trail','spark'].includes(particle)) return;
  const sources=particle==='spark'?[{cell,time:run.elapsed-(run.elapsed%850)}]:run.particles||[];
  ctx.fillStyle=color;
  for(const entry of sources) {
    const [x,y]=position(level,entry.cell).map(value=>value*tileSize);
    const life=particle==='trail'?400:850,baseAge=(run.elapsed-entry.time)/life;
    for(let i=0;i<intensity;i++) {
      const age=particle==='spark'?(baseAge+i/intensity)%1:baseAge;
      if(age>=1) continue;
      const angle=i*2.399963,drift=age*(particle==='dust'?12:17);
      ctx.globalAlpha=(1-age)*(particle==='dust'?.48:.9);
      const dx=Math.cos(angle)*drift,dy=Math.sin(angle)*drift-age*(particle==='spark'?14:4);
      const size=particle==='trail'?3+i%2:1+(i%3===0?2:0);
      ctx.fillRect(x+10+dx,y+14+dy,size,size);
    }
  }
  ctx.globalAlpha=1;
}

export function drawLevel(canvas,level,{cursor=-1,run=null,collisions=false}={}) {
  const ctx=canvas.getContext('2d');
  if(!ctx) return;
  const view=cameraView(level,run);
  const width=view.width*tileSize,height=view.height*tileSize;
  if(canvas.width!==width) canvas.width=width;
  if(canvas.height!==height) canvas.height=height;
  ctx.clearRect(0,0,width,height);
  ctx.save();
  ctx.translate(-view.x*tileSize,-view.y*tileSize);
  for(let row=view.y;row<view.y+view.height;row++) for(let column=view.x;column<view.x+view.width;column++) {
    const cell=row*level.width+column;
    const x=column*tileSize,y=row*tileSize;
    const ground=level.layers.ground[cell],decor=level.layers.decor[cell],object=level.layers.objects[cell];
    ctx.fillStyle=tiles[ground]?.color||'#27283b';
    ctx.fillRect(x,y,tileSize,tileSize);
    if(ground) {
      ctx.fillStyle='#efe3d521';
      const shift=(column*3+row*7)%7;
      ctx.fillRect(x+3+shift,y+6,ground==='water'?6:2,ground==='water'?1:2);
      ctx.fillRect(x+13-shift,y+15,ground==='slate'?6:5,1);
      paintTerrainEdge(ctx,level,cell,ground,x,y);
    }
    if(decor) drawDecoration(ctx,decor,x,y);
    if(object && !run?.collected.has(cell)&&!run?.pickedItems.has(cell)&&(!run||object!=='spawn')) drawObject(ctx,object,x,y,level.facings[cell]);
    if(level.layers.walls[cell]==='gate') {
      ctx.fillStyle=run?.openGates.has(cell)?'#e5b7d37a':tiles.gate.color;
      ctx.fillRect(x+4,y+3,2,14);
      ctx.fillRect(x+14,y+3,2,14);
      if(!run?.openGates.has(cell)) {ctx.fillRect(x+6,y+5,8,2);ctx.fillRect(x+6,y+12,8,2);}
    }
    if(level.layers.walls[cell]==='hurdle') {
      ctx.fillStyle=tiles.hurdle.color;
      ctx.fillRect(x+2,y+11,16,6);
      ctx.fillStyle='#ffdbab';
      ctx.fillRect(x+2,y+9,16,3);
    }
    if(collisions && blocked(level,cell)) {
      ctx.fillStyle='#ed7f7551';
      ctx.fillRect(x,y,20,20);
      ctx.strokeStyle='#ffb8a3';
      ctx.lineWidth=1;
      ctx.strokeRect(x+.5,y+.5,19,19);
      ctx.beginPath();
      ctx.moveTo(x+2,y+18);ctx.lineTo(x+18,y+2);ctx.stroke();
    }
    if(!run){
      ctx.strokeStyle='#19152352';
      ctx.lineWidth=1;
      ctx.strokeRect(x+.5,y+.5,19,19);
    }
  }
  if(!run) for(const zone of level.logic?.zones||[]) {
    const [x,y]=zone.min.map(value=>value*tileSize);
    const width=(zone.max[0]-zone.min[0]+1)*tileSize,height=(zone.max[1]-zone.min[1]+1)*tileSize;
    ctx.fillStyle='#ab8cff2a';ctx.fillRect(x,y,width,height);
    ctx.strokeStyle='#e2bbff';ctx.lineWidth=1;ctx.strokeRect(x+.5,y+.5,width-1,height-1);
  }
  for(const platform of level.platforms||[]) {
    const [a,b]=position(level,platform.start),[c,d]=position(level,platform.end);
    const {x,y}=platformPosition(level,platform,run?.elapsed||0);
    if(!run) {
      ctx.strokeStyle='#ffdc96';ctx.lineWidth=1;ctx.setLineDash([3,3]);ctx.beginPath();
      ctx.moveTo(a*tileSize+10,b*tileSize+10);ctx.lineTo(c*tileSize+10,d*tileSize+10);ctx.stroke();ctx.setLineDash([]);
    }
    ctx.fillStyle='#484674';
    ctx.fillRect(x*tileSize+1,y*tileSize+9,18,8);
    ctx.fillStyle='#ffd992';
    ctx.fillRect(x*tileSize+1,y*tileSize+6,18,8);
    ctx.strokeStyle='#7b4a57';ctx.lineWidth=1;
    ctx.strokeRect(x*tileSize+4,y*tileSize+8,12,4);
  }
  if(cursor>=0 && !run){
    const [x,y]=position(level,cursor).map(value=>value*tileSize);
    ctx.strokeStyle='#fff0bb';
    ctx.lineWidth=2;
    ctx.strokeRect(x+2,y+2,16,16);
  }
  for(const actor of level.people?.actors||[]) {
    const location=platformPosition(level,actor,run?.elapsed||0),x=location.x*tileSize,y=location.y*tileSize;
    const variant=level.people.variants.find(row=>row.id===actor.variant);
    const states=level.sprites?.states;
    const chosen=actor.start!==actor.end&&states?.walk||states?.idle;
    const clip=level.sprites?.clips.find(row=>row.id===chosen);
    if(!drawSprite(canvas,ctx,level,clip,x,y,run?.elapsed||0,variant)) drawPerson(ctx,x,y,variant?.color||'#8cd9aa');
    if(run?.nearActors?.has(actor.id)) {
      ctx.fillStyle='#fff0bb';
      ctx.fillRect(x+9,y-2,2,4);
      ctx.fillRect(x+9,y+3,2,1);
    }
  }
  if(run) {
    drawParticles(ctx,level,run);
    const ride=level.platforms?.find(row=>row.id===run.riding);
    const aboard=ride&&platformPosition(level,ride,run.elapsed);
    const [x,ground]=(aboard?[aboard.x,aboard.y]:position(level,run.index)).map(value=>value*tileSize);
    const height=jumpHeight(level.jump,run.elapsed-(run.jumpMotion?.start??Infinity));
    const y=ground-height;
    if(height>0) {
      ctx.fillStyle='#26243585';
      ctx.beginPath();ctx.ellipse(x+10,ground+17,6,2,0,0,Math.PI*2);ctx.fill();
    }
    const look=level.people?.variants.find(row=>row.id===level.people.player);
    const clip=level.sprites&&poseClip(level,run);
    if(!drawSprite(canvas,ctx,level,clip,x,y,run.elapsed-run.pose.since,look)) drawPerson(ctx,x,y,look?.color||'#db83a0',run.facing);
  }
  ctx.restore();
  if(run?.transition&&!globalThis.matchMedia?.('(prefers-reduced-motion: reduce)').matches) {
    const {transition,duration}=level.effects||{};
    const remaining=Math.max(0,1-run.elapsed/duration);
    if(transition!=='off'&&remaining>0) {
      ctx.fillStyle=transition==='fade'?'rgba(26,20,42,'+remaining+')':'#1a142a';
      ctx.fillRect(0,0,transition==='fade'?width:Math.ceil(width*remaining),height);
    }
  }
}

function drawDecoration(ctx,tile,x,y) {
  ctx.fillStyle='#25253866';
  ctx.fillRect(x+4,y+15,13,3);
  ctx.fillStyle=tiles[tile].color;
  if(tile==='pine') {
    ctx.fillRect(x+9,y+3,3,12);
    ctx.fillRect(x+6,y+7,9,7);
    ctx.fillRect(x+4,y+11,13,4);
    ctx.fillStyle='#544d4b';
    ctx.fillRect(x+9,y+15,3,3);
  } else if(tile==='stone') {
    ctx.fillRect(x+5,y+7,11,9);
    ctx.fillRect(x+7,y+5,7,3);
    ctx.fillStyle='#6b687e';
    ctx.fillRect(x+7,y+13,9,3);
  } else if(tile==='flowers'){
    ctx.fillRect(x+5,y+8,4,4);
    ctx.fillRect(x+12,y+5,4,4);
    ctx.fillRect(x+13,y+13,3,3);
  } else {
    ctx.fillRect(x+4,y+7,13,3);
    ctx.fillRect(x+4,y+12,13,3);
    ctx.fillRect(x+5,y+5,2,12);
    ctx.fillRect(x+14,y+5,2,12);
  }
}

function drawObject(ctx,tile,x,y,facing) {
  ctx.fillStyle='#22263b';
  ctx.fillRect(x+3,y+3,14,14);
  ctx.fillStyle=tiles[tile].color;
  if(tile==='crystal') {
    ctx.beginPath();
    ctx.moveTo(x+10,y+4);ctx.lineTo(x+15,y+9);ctx.lineTo(x+10,y+16);ctx.lineTo(x+5,y+9);ctx.fill();
  } else if(tile==='exit') {
    ctx.fillRect(x+6,y+5,8,11);
    ctx.fillStyle='#8c5749';
    ctx.fillRect(x+8,y+7,4,9);
  } else if(tile==='checkpoint') {
    ctx.fillRect(x+6,y+4,2,12);
    ctx.fillRect(x+8,y+4,7,6);
  } else if(tile==='switch'||tile==='item') {
    ctx.fillRect(x+6,y+6,8,8);
    ctx.fillStyle='#413450';
    ctx.fillRect(x+8,y+8,tile==='switch'?4:2,2);
  } else {
    const [dx,dy]=directions[facing]||directions.down;
    ctx.beginPath();
    ctx.moveTo(x+10+dx*5,y+10+dy*5);
    ctx.lineTo(x+10-dx*3+dy*4,y+10-dy*3-dx*4);
    ctx.lineTo(x+10-dx*3-dy*4,y+10-dy*3+dx*4);
    ctx.fill();
  }
}
