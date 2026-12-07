import { logicComparisons } from './level-logic.mjs';

const text=(value,length)=>typeof value==='string'?value.trim().slice(0,length):'';
const identity=value=>text(value,72);
const bounded=(value,min,max,label)=>{
  const result=Number(value);
  if(!Number.isInteger(result)||result<min||result>max) throw new Error(label+' doit être compris entre '+min+' et '+max+'.');
  return result;
};
export const spriteStates={idle:'Attente',walk:'Marche',jump:'Saut',interact:'Interaction'};
export const freshSprites=()=>({sheet:null,clips:[],states:{},conditions:{}});
export const spriteLabels=sheet=>Array.from({length:sheet.count},(_,index)=>sheet.labels[index]||'Image '+(index+1));

export function spriteSheet(fields) {
  const width=bounded(fields.width,1,1536,'La largeur'),height=bounded(fields.height,1,1536,'La hauteur');
  const cellWidth=bounded(fields.cellWidth,1,width,'La largeur d’une image');
  const cellHeight=bounded(fields.cellHeight,1,height,'La hauteur d’une image');
  const cols=Math.floor(width/cellWidth),rows=Math.floor(height/cellHeight);
  if(cols*rows>96||typeof fields.data!=='string'||fields.data.length>1_400_000||
    !/^data:image\/png;base64,iVBORw0KGgo[0-9A-Za-z+/]+={0,2}$/.test(fields.data)) {
    throw new Error('Choisis une grille de 96 images au maximum sur une feuille PNG de moins de 1 Mo.');
  }
  const labels=Array.from({length:cols*rows},(_,index)=>text(fields.labels?.[index],45));
  return {data:fields.data,width,height,cellWidth,cellHeight,cols,count:cols*rows,labels};
}

export function spriteClip(fields,sheet) {
  const name=text(fields.name,65);
  if(!name||!Array.isArray(fields.frames)||!fields.frames.length||fields.frames.length>72) {
    throw new Error('Nomme l’animation et ajoute de une à 72 images.');
  }
  const frames=fields.frames.map(frame=>bounded(frame,0,sheet.count-1,'Le numéro de l’image'));
  return {id:identity(fields.id),name,frames,fps:bounded(fields.fps,1,30,'Le nombre d’images par seconde'),
    repeats:bounded(fields.repeats,0,20,'Le nombre de lectures')};
}

export function readSprites(value,logic) {
  if(!value) return freshSprites();
  const sheet=value.sheet?spriteSheet(value.sheet):null;
  if(!Array.isArray(value.clips)||value.clips.length>24||!sheet&&value.clips.length) throw new Error('Les animations du niveau sont illisibles.');
  const clips=value.clips.map(row=>spriteClip(row,sheet));
  if(clips.some(row=>!row.id)||new Set(clips.map(row=>row.id)).size!==clips.length) {
    throw new Error('Deux animations ont le même identifiant.');
  }
  const states=Object.fromEntries(Object.keys(spriteStates).flatMap(state=>
    clips.some(clip=>clip.id===value.states?.[state])?[[state,value.states[state]]]:[]));
  const conditions={};
  for(const key of Object.keys(states)) {
    const rule=value.conditions?.[key];
    if(!rule||!logic?.variables.some(row=>row.id===rule.variable)) continue;
    const amount=Number(rule.value);
    if(!Object.hasOwn(logicComparisons,rule.compare)||!Number.isFinite(amount)||Math.abs(amount)>1e6) {
      throw new Error('Choisis une comparaison et le nombre que la variable doit atteindre.');
    }
    conditions[key]={variable:rule.variable,compare:rule.compare,value:amount};
  }
  return {sheet,clips,states,conditions};
}

