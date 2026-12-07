import { rigMotion } from './scene-motion.mjs';
import { sceneWalk } from './scene-walk.mjs';
import { terrainFields } from './scene-terrain.mjs';
import { sceneDisplay } from './scene-display.mjs';
import { sceneEffects } from './scene-effects.mjs';
import { sceneMaterials } from './scene-material.mjs';

const block=/^```asterelle-scene-3d[ \t]*\r?\n([\s\S]*?)^`{3}[ \t]*(?=\r?$)/m;
export const scenePath=project=>project.folder+'/Scène 3D.md';
export const primitives={box:'Cube',sphere:'Sphère',column:'Colonne',ramp:'Rampe',model:'Modèle glTF'};
export const maxObjects=180;
export const maxModelBytes=1_500_000;
export const defaultLight={id:'day',name:'Jour doux',sky:'#272d44',color:'#ffe7c0',power:2,fill:1.55,azimuth:40,height:48};

const text=(value,length)=>typeof value==='string'?value.trim().slice(0,length):'';
const identity=value=>text(value,72);
const number=(value,min,max,fallback)=>{
  if(value==null||value==='') return fallback;
  const result=Number(value);
  return Number.isFinite(result)?Math.max(min,Math.min(max,result)):fallback;
};
const color=(value,fallback)=>typeof value==='string'&&/^#[a-f\d]{6}$/i.test(value)?value:fallback;
const vector=(value,min,max,fallback)=>['0','1','2'].map(index=>number(value?.[index],min,max,fallback));
export const freshScene=()=>({version:1,forms:[],objects:[],notes:[],lights:[{...defaultLight}],light:'day',budget:10000,
  player:{point:[0,1.65,7],angle:0}});

export function sceneForm(fields) {
  const shape=Object.hasOwn(primitives,fields.shape)?fields.shape:'box';
  const form={id:identity(fields.id),shape,color:color(fields.color,'#9b82e8'),
    dimensions:vector(fields.dimensions,.05,200,1),sides:Math.round(number(fields.sides,3,48,16))};
  if(shape==='model') {
    const {format,data}=fields;
    if(!['glb','gltf'].includes(format)||typeof data!=='string'||data.length>Math.ceil(maxModelBytes/3)*4||
      !/^[A-Za-z0-9+/]+={0,2}$/.test(data)||data.length%4!==0) throw new Error('Choisis un modèle glTF ou GLB de 1,5 Mo maximum.');
    return {...form,format,data};
  }
  return form;
}

export function sceneObject(fields) {
  const part=fields.part;
  if(part!==undefined&&(!Array.isArray(part)||part.length>64||part.some(index=>!Number.isInteger(index)||index<0||index>10000))) {
    throw new Error('Une pièce importée a un chemin invalide.');
  }
  return {id:identity(fields.id),form:identity(fields.form),name:text(fields.name,80)||'Objet',
    point:vector(fields.point,-200,200,0),angle:number(fields.angle,-360,360,0),scale:number(fields.scale,.05,20,1),
    requirement:text(fields.requirement,240),assumption:text(fields.assumption,240),...(part!==undefined?{part}:{})};
}

export function sceneLight(fields) {
  return {id:identity(fields.id), name:text(fields.name,70)||'Éclairage',sky:color(fields.sky,defaultLight.sky),
    color:color(fields.color,defaultLight.color),power:number(fields.power,0,8,2),fill:number(fields.fill,0,5,1.5),
    azimuth:number(fields.azimuth,-360,360,40),height:number(fields.height,-85,85,48)};
}

export function sceneNote(fields) {
  const body=text(fields.body,500);
  if(!body) throw new Error('Écris ta remarque avant de l’ajouter à la scène.');
  return {id:identity(fields.id),body,point:vector(fields.point,-200,200,0)};
}

export function scenePlayer(fields) {
  return {point:vector(fields?.point,-200,200,0),angle:number(fields?.angle,-360,360,0)};
}

export function solarLight(base,latitude,day,hour) {
  const rad=Math.PI/180;
  const declination=23.44*rad*Math.sin(2*Math.PI*(day-81)/365);
  const lat=latitude*rad,time=(hour-12)*15*rad;
  const vertical=Math.sin(lat)*Math.sin(declination)+Math.cos(lat)*Math.cos(declination)*Math.cos(time);
  const height=Math.asin(Math.max(-1,Math.min(1,vertical)))/rad;
  const azimuth=Math.atan2(-Math.sin(time)*Math.cos(declination),
    Math.sin(declination)*Math.cos(lat)-Math.cos(declination)*Math.sin(lat)*Math.cos(time))/rad;
  const dayBlend=Math.max(0,Math.min(1,(height+7)/50));
  const twilight=Math.max(0,1-Math.abs(height-4)/18);
  const channel=(night,day,warm)=>Math.round(night+(day-night)*dayBlend+warm*twilight).toString(16).padStart(2,'0');
  return {...base,height,azimuth,power:base.power*dayBlend,fill:base.fill*(.16+.84*dayBlend),
    sky:'#'+channel(15,102,45)+channel(14,150,9)+channel(36,211,0),
    color:height<18?'#ffaf72':base.color};
}

export function cleanScene(input) {
  if(input?.version!==1||!Array.isArray(input.forms)||!Array.isArray(input.objects)||!Array.isArray(input.lights)||
    !Array.isArray(input.notes)||input.forms.length>maxObjects||input.objects.length>maxObjects||
    input.notes.length>100||input.lights.length<1||input.lights.length>20) throw new Error('Scène 3D invalide.');
  const forms=input.forms.map(sceneForm),objects=input.objects.map(sceneObject),lights=input.lights.map(sceneLight),notes=input.notes.map(sceneNote);
  for(const list of [forms,objects,lights,notes]) {
    if(list.some(row=>!row.id)||new Set(list.map(row=>row.id)).size!==list.length) throw new Error('Des identifiants de la scène sont en double.');
  }
  const used=new Set(objects.map(item=>item.form));
  if(objects.some(item=>!forms.some(form=>form.id===item.form))) throw new Error('Un objet référence un modèle manquant.');
  if(objects.some(item=>item.part!==undefined&&forms.find(form=>form.id===item.form)?.shape!=='model')) throw new Error('Une pièce référence un modèle absent.');
  const motion=input.motion===undefined?undefined:rigMotion(input.motion,objects);
  const walk=input.walk===undefined?undefined:sceneWalk(input.walk,objects);
  const terrain=input.terrain===undefined?undefined:terrainFields(input.terrain,objects);
  const display=input.display===undefined?undefined:sceneDisplay(input.display,objects);
  const effects=input.effects===undefined?undefined:sceneEffects(input.effects,objects);
  const materials=input.materials===undefined?undefined:sceneMaterials(input.materials,objects);
  return {version:1,forms:forms.filter(form=>used.has(form.id)),objects,notes,lights,
    light:lights.find(item=>item.id===input.light)?.id||lights[0].id,
    budget:Math.round(number(input.budget,10,5_000_000,10000)),player:scenePlayer(input.player||{point:[0,1.65,7]}),
    ...(motion&&{motion}),...(walk&&{walk}),...(terrain&&{terrain}),...(display&&{display}),...(effects&&{effects}),...(materials&&{materials})};
}

export function readScene(text) {
  const match=block.exec(text);
  if(!match) return freshScene();
  try {return cleanScene(JSON.parse(match[1]));}
  catch {throw new Error('La scène 3D est illisible. Le contenu original est conservé dans le projet.');}
}

export function writeScene(text,scene) {
  const newline=text.includes('\r\n')?'\r\n':'\n';
  const body=['```asterelle-scene-3d',JSON.stringify(cleanScene(scene)),'```'].join(newline);
  return block.test(text)?text.replace(block,()=>body):text+(text.endsWith(newline)?newline:newline+newline)+body+newline;
}

export function importModel(bytes,format) {
  if(bytes.byteLength>maxModelBytes) throw new Error('Le modèle doit peser au maximum 1,5 Mo.');
  const header=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength);
  let json;
  try {
    if(format==='glb') {
      if(header.getUint32(0,true)!==0x46546c67||header.getUint32(4,true)!==2||header.getUint32(8,true)!==bytes.byteLength||
        header.getUint32(16,true)!==0x4e4f534a) throw new Error();
      const length=header.getUint32(12,true);
      if(20+length>bytes.byteLength) throw new Error();
      json=JSON.parse(new TextDecoder().decode(bytes.subarray(20,20+length)));
    } else if(format==='gltf') json=JSON.parse(new TextDecoder().decode(bytes));
    else throw new Error();
  } catch {throw new Error('Ce fichier n’est pas un modèle glTF 2.0 lisible.');}
  if(json?.asset?.version!=='2.0'||!json.meshes?.length) throw new Error('Le fichier doit contenir au moins un maillage glTF 2.0.');
  const embedded=uri=>typeof uri==='string'&&/^data:(?:application\/(?:octet-stream|gltf-buffer)|image\/(?:png|jpeg|webp));base64,[a-z0-9+/=\s]+$/i.test(uri);
  if([...(json.buffers||[]),...(json.images||[])].some(item=>item.uri!==undefined&&!embedded(item.uri))) {
    throw new Error('Exporte ton modèle en GLB ou en glTF avec les textures incorporées.');
  }
  let binary='';
  for(let offset=0;offset<bytes.length;offset+=8192) binary+=String.fromCharCode(...bytes.subarray(offset,offset+8192));
  return btoa(binary);
}
