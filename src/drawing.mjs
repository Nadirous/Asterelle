import { referenceSettings } from './drawing-reference.mjs';
import { selectionPath, validBitmap, validWarp } from './drawing-selection.mjs';

const block=/^```asterelle-drawing[ \t]*\r?\n([\s\S]*?)^\x60{3}[ \t]*(?=\r?$)/m;
export const minCanvas=16,maxCanvas=2048;
export const blendNames=Object.freeze({
  'source-over':'Normal',multiply:'Produit',screen:'Écran',overlay:'Incrustation',darken:'Obscurcir',lighten:'Éclaircir',
});
export const brushNames=Object.freeze({round:'Ronde',grain:'Grain de papier',pixel:'Pixel',dither:'Trame pixel'});
export const baseGroup='illustration';
export const baseLayer='first-layer';
const id=value=>typeof value==='string' && /^[a-zA-Z0-9_-]{1,80}$/.test(value);
const label=value=>typeof value==='string' && !!value.trim() && value.length<=80;
const between=(value,min,max)=>typeof value==='number' && Number.isFinite(value) && value>=min && value<=max;
export const color=value=>typeof value==='string' && /^#[a-fA-F0-9]{6}$/.test(value);

export function makeDrawing(width,height,dpi) {
  if(![width,height].every(value=>Number.isInteger(value)&&between(value,minCanvas,maxCanvas))) {
    throw new Error('Choisis des dimensions entre '+minCanvas+' et '+maxCanvas+' pixels.');
  }
  if(!Number.isInteger(dpi)||!between(dpi,1,1200)) throw new Error('Choisis une résolution entre 1 et 1 200 ppp.');
  return {version:1,width,height,dpi,cursor:0,edits:[]};
}

function validEdit(edit,document) {
  if(!edit || !id(edit.id)) return false;
  if(edit.type==='group') return label(edit.name)&&typeof edit.visible==='boolean';
  if(edit.type==='layer') return label(edit.name)&&id(edit.group)&&typeof edit.visible==='boolean'&&
    between(edit.opacity,0,1)&&Object.hasOwn(blendNames,edit.blend)&&typeof edit.alphaLock==='boolean'&&
    (edit.clip===undefined||edit.clip===''||(id(edit.clip)&&edit.clip!==edit.id));
  if(edit.type==='order') return edit.delta===-1||edit.delta===1;
  if(edit.type==='remove') return true;
  if(edit.type==='warp') return validWarp(edit,document);
  if(edit.type==='bitmap') return validBitmap(edit,document);
  if(edit.type!=='stroke') return false;
  return (edit.tool==='brush'||edit.tool==='erase')&&Object.hasOwn(brushNames,edit.brush)&&color(edit.color)&&
    between(edit.size,1,180)&&between(edit.opacity,0.01,1)&&typeof edit.alphaLock==='boolean'&&
    ['none','vertical','horizontal'].includes(edit.symmetry)&&between(edit.axis,0,1)&&
    Array.isArray(edit.points)&&edit.points.length>0&&edit.points.every(point=>Array.isArray(point)&&point.length===3&&
      between(point[0],0,document.width)&&between(point[1],0,document.height)&&between(point[2],0.05,1));
}

export function readDrawing(text) {
  const match=block.exec(text);
  if(!match) return null;
  try {
    const data=JSON.parse(match[1]);
    if(data?.version!==1||!Array.isArray(data.edits)||!Number.isInteger(data.cursor)||!between(data.cursor,0,data.edits.length)) return null;
    const validated=makeDrawing(data.width,data.height,data.dpi);
    if(data.edits.some(edit=>!validEdit(edit,validated))) return null;
    return {...validated,cursor:data.cursor,edits:data.edits,...(data.references&&
      {references:referenceSettings(data.references,validated.width,validated.height)}),
      ...(data.selection&&{selection:selectionPath(data.selection,validated.width,validated.height)})};
  }catch{return null;}
}

export function drawingNote(project,note) {
  const folder=project.folder+'/Toiles/';
  return note.path.startsWith(folder)&&!note.path.slice(folder.length).includes('/')&&block.test(note.text);
}

export function writeDrawing(text,document) {
  const newline=text.includes('\r\n')?'\r\n':'\n';
  const lines=['```asterelle-drawing',JSON.stringify(document),'```'].join(newline);
  if(block.test(text)) return text.replace(block,()=>lines);
  return text+(text.endsWith(newline)?newline:newline+newline)+lines+newline;
}

export function addEdit(document,edit) {
  if(!validEdit(edit,document)) throw new Error('Ce geste ou réglage de dessin est invalide.');
  return {...document,cursor:document.cursor+1,edits:[...document.edits.slice(0,document.cursor),edit]};
}

export function drawingState(document,at=document.cursor) {
  const groups=new Map([[baseGroup,{id:baseGroup,name:'Illustration',visible:true}]]);
  const layers=[{id:baseLayer,name:'Dessin',group:baseGroup,visible:true,opacity:1,blend:'source-over',alphaLock:false,strokes:[]}];
  for(let i=0;i<at;i++){
    const edit=document.edits[i];
    if(edit.type==='group') {groups.set(edit.id,edit);continue;}
    const current=layers.findIndex(layer=>layer.id===edit.id);
    if(edit.type==='layer') {
      if(!groups.has(edit.group)) continue;
      const updated={id:edit.id,name:edit.name,group:edit.group,visible:edit.visible,opacity:edit.opacity,
        blend:edit.blend,alphaLock:edit.alphaLock,...(edit.clip&&{clip:edit.clip}),strokes:layers[current]?.strokes||[]};
      if(current<0) layers.push(updated); else layers[current]=updated;
    } else if(current>=0) {
      if(['stroke','warp','bitmap'].includes(edit.type)) layers[current].strokes.push(edit);
      else if(edit.type==='remove'&&layers.length>1) layers.splice(current,1);
      else if(edit.type==='order'&&layers[current+edit.delta]) {
        [layers[current],layers[current+edit.delta]]=[layers[current+edit.delta],layers[current]];
      }
    }
  }
  return {width:document.width,height:document.height,groups,layers};
}

export function editLabel(edit) {
  if(edit.type==='stroke') return edit.tool==='erase'?'Gomme':'Trait';
  if(edit.type==='group') return 'Groupe · '+edit.name;
  if(edit.type==='layer') return 'Calque · '+edit.name;
  if(edit.type==='order') return 'Déplacer un calque';
  if(edit.type==='warp') return 'Déformer la sélection';
  if(edit.type==='bitmap') return 'Copier la sélection';
  return 'Retirer un calque';
}

export function stylusPressure(event) {
  return event.pointerType==='pen'&&Number.isFinite(event.pressure)?Math.min(1,Math.max(0.05,event.pressure)):1;
}

export function smoothPoint(previous,point,amount) {
  if(!previous||amount===0) return point;
  const weight=1-Math.max(0,Math.min(95,amount))/100;
  return [
    Math.round((previous[0]+(point[0]-previous[0])*weight)*100)/100,
    Math.round((previous[1]+(point[1]-previous[1])*weight)*100)/100,
    point[2],
  ];
}
