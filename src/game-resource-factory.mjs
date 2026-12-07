export const resourceTypes={icon:'Icône',illustration:'Illustration',model:'Modèle 3D',music:'Musique',effect:'Bruitages'};
export const resourceThemes={forest:'Forêt étoilée',dawn:'Aube chaude',neon:'Nuit électrique'};
export const resourceMotifs={lantern:'Lanterne',crystal:'Cristal',arch:'Arche'};
const palettes={
  forest:['#101828','#303858','#586b7c','#6dd6bc','#fff2c4'],
  dawn:['#21182c','#593254','#a36b73','#ffba82','#fff2be'],
  neon:['#15122c','#312064','#584db6','#e38dff','#b8f5fc'],
};

function randomSource(title,variant) {
  let seed=2166136261^variant;
  for(const char of title) seed=Math.imul(seed^char.codePointAt(0),16777619);
  return ()=>{
    seed=(Math.imul(seed,1664525)+1013904223)|0;
    return (seed>>>0)/4294967296;
  };
}

function path(ctx,points) {
  ctx.beginPath();
  points.forEach(([x,y],index)=>index?ctx.lineTo(x,y):ctx.moveTo(x,y));
  ctx.closePath();
}

function drawMark(ctx,motif,palette,cx,cy,scale) {
  const [,low,mid,bright,glow]=palette;
  ctx.save();
  ctx.translate(cx,cy);ctx.scale(scale,scale);
  ctx.strokeStyle=glow;ctx.lineWidth=4;ctx.lineJoin='round';
  if(motif==='crystal') {
    path(ctx,[[0,-63],[39,-27],[28,31],[0,62],[-33,31],[-40,-27]]);
    ctx.fillStyle=bright;ctx.fill();ctx.stroke();
    path(ctx,[[0,-63],[17,-26],[12,31],[0,62],[-33,31],[-40,-27]]);
    ctx.fillStyle=mid;ctx.fill();
    ctx.beginPath();ctx.moveTo(-40,-27);ctx.lineTo(17,-26);ctx.lineTo(39,-27);ctx.stroke();
  } else if(motif==='arch') {
    ctx.fillStyle=bright;
    ctx.beginPath();ctx.arc(0,-14,44,Math.PI,0);ctx.lineTo(44,55);ctx.lineTo(26,55);ctx.lineTo(26,-14);
    ctx.arc(0,-14,26,0,Math.PI,true);ctx.lineTo(-26,55);ctx.lineTo(-44,55);ctx.closePath();
    ctx.fill();ctx.stroke();
    ctx.fillStyle=glow;ctx.fillRect(-6,-18,12,24);
  } else {
    ctx.beginPath();ctx.arc(0,-45,10,0,Math.PI*2);ctx.stroke();
    ctx.fillStyle=low;ctx.fillRect(-33,-39,66,79);
    ctx.fillStyle=bright;ctx.fillRect(-23,-24,46,54);
    ctx.fillStyle=glow;ctx.fillRect(-7,-14,14,30);
    ctx.strokeRect(-33,-39,66,79);
    ctx.beginPath();ctx.moveTo(-27,37);ctx.lineTo(27,-37);ctx.moveTo(27,37);ctx.lineTo(-27,-37);ctx.stroke();
  }
  ctx.restore();
}

function renderPicture(canvas,type,values,variant,random) {
  const {width:w,height:h}=canvas,palette=palettes[values.theme],ctx=canvas.getContext('2d');
  const [ink,shade,mist,bright,glow]=palette;
  const gradient=ctx.createLinearGradient(0,0,w,h);
  gradient.addColorStop(0,ink);gradient.addColorStop(1,shade);
  ctx.fillStyle=gradient;ctx.fillRect(0,0,w,h);
  for(let i=0;i<70;i++) {
    ctx.globalAlpha=.16+random()*.65;ctx.fillStyle=i%3?glow:bright;
    const size=i%7===0?3:1.6;
    ctx.fillRect(Math.floor(random()*w),Math.floor(random()*h*.69),size,size);
  }
  ctx.globalAlpha=1;
  if(type==='icon') {
    ctx.strokeStyle=mist;ctx.lineWidth=2;
    ctx.beginPath();ctx.arc(w/2,h/2,w*.33,0,Math.PI*2);ctx.stroke();
    ctx.strokeStyle=bright;ctx.setLineDash([6,8]);
    ctx.beginPath();ctx.arc(w/2,h/2,w*.37,0,Math.PI*2);ctx.stroke();
    ctx.setLineDash([]);
    drawMark(ctx,values.motif,palette,w/2,h/2,w*.0038);
    return;
  }
  const center=variant%2?w*.64:w*.37;
  const light=ctx.createRadialGradient(center,h*.42,0,center,h*.42,w*.35);
  light.addColorStop(0,bright+'55');light.addColorStop(1,ink+'00');
  ctx.fillStyle=light;ctx.fillRect(0,0,w,h);
  for(let layer=0;layer<3;layer++) {
    const points=Array.from({length:14},(_,index)=>[index*w/13,h*(.50+layer*.13+random()*.11)]);
    path(ctx,[...points,[w,h],[0,h]]);
    ctx.fillStyle=[mist,shade,ink][layer];ctx.fill();
  }
  drawMark(ctx,values.motif,palette,center,h*.53,h*.0026);
  ctx.fillStyle=glow;ctx.globalAlpha=.9;ctx.font='650 32px system-ui';ctx.textBaseline='bottom';
  ctx.fillText(values.name.slice(0,42),w*.07,h*.91,w*.86);
}

function png(canvas) {
  return new Promise((resolve,reject)=>canvas.toBlob(blob=>{
    if(!blob) {reject(new Error('Le rendu de l’image a échoué.'));return;}
    blob.arrayBuffer().then(buffer=>resolve(new Uint8Array(buffer)),reject);
  },'image/png'));
}

async function makeModel(values,variant) {
  const [THREE,{exportMeshes}]=await Promise.all([import('three'),import('./game-scene-view.mjs')]);
  const palette=palettes[values.theme],root=new THREE.Group();
  root.name=values.name;
  const solid=new THREE.MeshStandardMaterial({color:palette[3],roughness:variant?.45:.76});
  const base=new THREE.MeshStandardMaterial({color:palette[1],roughness:.8});
  const light=new THREE.MeshStandardMaterial({color:palette[4],emissive:palette[4],emissiveIntensity:.3});
  const add=(name,geometry,material,x,y,z)=>{
    const mesh=new THREE.Mesh(geometry,material);
    mesh.name=name;mesh.position.set(x,y,z);root.add(mesh);return mesh;
  };
  add('Socle',new THREE.CylinderGeometry(.76,.91,.20,variant?8:6),base,0,.1,0);
  if(values.motif==='crystal') {
    add('Cristal principal',new THREE.OctahedronGeometry(.63),solid,0,.95,0).scale.y=1.5;
    add('Cristal latéral',new THREE.OctahedronGeometry(.31),light,.48,.54,0).rotation.z=-.42;
  } else if(values.motif==='arch') {
    add('Pilier gauche',new THREE.BoxGeometry(.2,1.02,.28),solid,-.48,.65,0);
    add('Pilier droit',new THREE.BoxGeometry(.2,1.02,.28),solid,.48,.65,0);
    add('Arc',new THREE.TorusGeometry(.48,.11,10,24,Math.PI),solid,0,1.13,0);
  } else {
    add('Corps',new THREE.CylinderGeometry(.32,.43,.62,variant?6:8,1,true),solid,0,.57,0);
    add('Lumière',new THREE.SphereGeometry(.21,12,10),light,0,.57,0);
    add('Chapeau',new THREE.ConeGeometry(.46,.29,variant?6:8),base,0,1.02,0);
  }
  try {return new Uint8Array(await exportMeshes([root]));}
  finally {
    root.traverse(node=>node.geometry?.dispose());
    for(const material of [solid,base,light]) material.dispose();
  }
}

function wav(values,variant,random) {
  const rate=22050,music=values.type==='music',seconds=music?6.4:values.motif==='arch'?1.35:.82;
  const size=Math.round(rate*seconds);
  const bytes=new Uint8Array(44+size*2),view=new DataView(bytes.buffer);
  bytes.set(new TextEncoder().encode('RIFF'),0);
  view.setUint32(4,bytes.length-8,true);
  bytes.set(new TextEncoder().encode('WAVEfmt '),8);
  view.setUint32(16,16,true);view.setUint16(20,1,true);view.setUint16(22,1,true);
  view.setUint32(24,rate,true);view.setUint32(28,rate*2,true);view.setUint16(32,2,true);view.setUint16(34,16,true);
  bytes.set(new TextEncoder().encode('data'),36);view.setUint32(40,size*2,true);
  const scale=values.theme==='dawn'?[0,2,4,7,9]:[0,3,5,7,10];
  const base=variant?261.63:196;
  const melody=Array.from({length:16},(_,i)=>base*Math.pow(2,(scale[Math.floor(random()*scale.length)]+(i%4===0?0:12))/12));
  for(let i=0;i<size;i++) {
    const time=i/rate;
    let sample;
    if(music) {
      const beat=time/.4,current=Math.floor(beat),fraction=beat-current;
      const voice=melody[current%16],env=Math.min(1,fraction*26)*Math.exp(-fraction*4.4);
      sample=.42*env*(Math.sin(time*voice*2*Math.PI)+.28*Math.sin(time*voice*4*Math.PI))+.09*Math.sin(time*base*Math.PI);
    } else {
      const envelope=Math.min(1,time*45)*Math.pow(1-time/seconds,2.4);
      const frequency=base*(values.motif==='arch'?2.4:4.7);
      sample=envelope*(.55*Math.sin(time*frequency*2*Math.PI*(1-time*.24))+.17*(2*random()-1));
    }
    const fade=Math.min(1,time/.035,(seconds-time)/.18);
    view.setInt16(44+i*2,Math.round(28_000*Math.max(-1,Math.min(1,sample))*fade),true);
  }
  return bytes;
}

export async function makeResource(fields,variant=0) {
  if(!Object.hasOwn(resourceTypes,fields.type)||!Object.hasOwn(resourceThemes,fields.theme)||
    !Object.hasOwn(resourceMotifs,fields.motif)||typeof fields.name!=='string'||!fields.name.trim()) {
    throw new Error('Choisis un nom, un format et une ambiance pour la ressource.');
  }
  const values={...fields,name:fields.name.trim().slice(0,70)};
  const random=randomSource(values.name,variant);
  if(values.type==='model') return {kind:'glb',mime:'model/gltf-binary',bytes:await makeModel(values,variant)};
  if(values.type==='music'||values.type==='effect') return {kind:'wav',mime:'audio/wav',bytes:wav(values,variant,random)};
  const canvas=document.createElement('canvas');
  canvas.width=values.type==='icon'?512:960;
  canvas.height=values.type==='icon'?512:540;
  renderPicture(canvas,values.type,values,variant,random);
  return {kind:'png',mime:'image/png',bytes:await png(canvas)};
}
