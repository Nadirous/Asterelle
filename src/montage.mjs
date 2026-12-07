import { productionBook } from './montage-production.mjs';
import { photoBook } from './montage-photos.mjs';

const fence=/^```asterelle-montage[ \t]*\r?\n([\s\S]*?)^`{3}[ \t]*(?=\r?$)/m;
const maxTime=86_400_000;
const text=(value,max)=>typeof value==='string'?value.trim().slice(0,max):'';
export const montagePath=project=>project.folder+'/Montage.md';
export const videoPresets={
  landscape:{label:'Paysage · 1280 × 720',width:1280,height:720,fps:30,bps:4_000_000},
  portrait:{label:'Vertical · 720 × 1280',width:720,height:1280,fps:30,bps:4_000_000},
  compact:{label:'Aperçu léger · 640 × 360',width:640,height:360,fps:24,bps:900_000},
  square:{label:'Carré · 720 × 720',width:720,height:720,fps:30,bps:2_500_000},
};
export const titleAnchors={center:'Au centre',lower:'En bas',upper:'En haut'};
export const titleStyles={dark:'Nuit',light:'Papier',color:'Violet'};

export function toMilliseconds(value) {
  const seconds=typeof value==='string'&&value.trim()?Number(value):value;
  if(!Number.isFinite(seconds)||seconds<0||seconds>maxTime/1000) throw new Error('Indique un temps en secondes entre 0 et 86 400.');
  return Math.round(seconds*1000);
}

function assertTime(value,positive=false) {
  if(!Number.isSafeInteger(value)||value<(positive?1:0)||value>maxTime) throw new Error('Le temps du plan est invalide.');
  return value;
}

export function montageEntry(fields,kind) {
  const id=text(fields.id,64),title=text(fields.title,100).replace(/[\r\n]+/g,' ');
  if(!id||!title) throw new Error('Donne un titre à cet élément.');
  if(kind==='shots') {
    const place=text(fields.place,90),keywords=text(fields.keywords,180);
    return {id,title,length:assertTime(fields.length,true),...(place?{place}:{}),...(keywords?{keywords}:{})};
  }
  return {id,title,at:assertTime(fields.at)};
}

export function rangeEntry(fields,kind) {
  const id=text(fields.id,64),title=text(fields.title,kind==='subtitles'?260:100);
  if(!id||!title) throw new Error('Donne un texte à cet élément.');
  const start=assertTime(fields.start),end=assertTime(fields.end,true);
  if(end<=start) throw new Error('Place la fin après le début.');
  const range={id,title,start,end};
  if(kind==='cuts') return {...range,variant:fields.variant==='B'?'B':'A'};
  if(kind==='subtitles') return range;
  const image=fields.image||'';
  if(typeof image!=='string'||image.length>540_000||image&&!/^data:image\/(?:png|jpeg|webp);base64,[A-Za-z0-9+/]+={0,2}$/.test(image)) {
    throw new Error('Choisis un visuel PNG, JPEG ou WebP de 400 Ko maximum.');
  }
  return {...range,secondary:text(fields.secondary,100),date:text(fields.date,40),
    anchor:Object.hasOwn(titleAnchors,fields.anchor)?fields.anchor:'center',
    style:Object.hasOwn(titleStyles,fields.style)?fields.style:'dark',...(image?{image}:{})};
}

export function cutList(book,variant,duration) {
  assertTime(duration,true);
  if(!book.cuts?.length) return [{start:0,end:duration,title:'Vidéo source'}];
  const cuts=book.cuts.filter(row=>row.variant===variant);
  if(!cuts.length) throw new Error('Ajoute un extrait à la version '+variant+'.');
  if(cuts.some(row=>row.end>duration)) throw new Error('Un extrait dépasse la fin de la vidéo choisie.');
  return cuts;
}

export function cutDuration(cuts) {
  return cuts.reduce((sum,row)=>sum+row.end-row.start,0);
}

export function subtitleFile(subtitles,cuts) {
  if(!subtitles?.length) throw new Error('Ajoute des sous-titres avant l’export.');
  let offset=0;
  const sections=[];
  for(const cut of cuts) {
    for(const cue of subtitles) {
      const start=Math.max(cue.start,cut.start),end=Math.min(cue.end,cut.end);
      if(end>start) sections.push({start:offset+start-cut.start,end:offset+end-cut.start,title:cue.title});
    }
    offset+=cut.end-cut.start;
  }
  if(!sections.length) throw new Error('Aucun sous-titre ne tombe dans cette coupe.');
  return 'WEBVTT\n\n'+sections.sort((a,b)=>a.start-b.start).map(cue=>timeLabel(cue.start)+' --> '+timeLabel(cue.end)+'\n'+
    cue.title.replace(/\r?\n+/g,' ').replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;')).join('\n\n')+'\n';
}

export function readMontage(markdown) {
  const match=fence.exec(markdown);
  if(!match) return {version:1,shots:[],markers:[]};
  try {
    const raw=JSON.parse(match[1]);
    if(raw?.version!==1) throw new Error();
    const record={version:1};
    for(const kind of ['shots','markers']) {
      if(!Array.isArray(raw[kind])||raw[kind].length>250) throw new Error();
      record[kind]=raw[kind].map(row=>montageEntry(row,kind));
      if(new Set(record[kind].map(row=>row.id)).size!==record[kind].length) throw new Error();
    }
    if(new Set(record.markers.map(row=>row.at)).size!==record.markers.length) throw new Error();
    for(const kind of ['cuts','titles','subtitles']) {
      if(raw[kind]===undefined) continue;
      if(!Array.isArray(raw[kind])||raw[kind].length>120) throw new Error();
      record[kind]=raw[kind].map(row=>rangeEntry(row,kind));
      if(new Set(record[kind].map(row=>row.id)).size!==record[kind].length) throw new Error();
    }
    if(raw.production!==undefined) record.production=productionBook(raw.production);
    if(raw.photos!==undefined) record.photos=photoBook(raw.photos);
    return record;
  } catch {throw new Error('Le carnet de montage est illisible. Ouvre la note Montage pour vérifier son contenu.');}
}

export function writeMontage(markdown,record) {
  const newline=markdown.includes('\r\n')?'\r\n':'\n';
  const block='```asterelle-montage'+newline+JSON.stringify(record)+newline+'```';
  if(fence.test(markdown)) return markdown.replace(fence,()=>block);
  return markdown+(markdown.endsWith(newline)?newline:newline+newline)+block+newline;
}

export function timeLabel(milliseconds) {
  return [Math.floor(milliseconds/3_600_000),Math.floor(milliseconds/60_000)%60,Math.floor(milliseconds/1000)%60]
    .map(part=>String(part).padStart(2,'0')).join(':')+'.'+String(milliseconds%1000).padStart(3,'0');
}

export function chapterFile(markers,duration) {
  assertTime(duration,true);
  if(!markers.length) throw new Error('Ajoute un repère pour créer tes chapitres.');
  const sorted=[...markers].sort((a,b)=>a.at-b.at);
  const sections=sorted.map(({at,title},index)=>{
    const end=sorted[index+1]?.at??duration;
    if(at>=end||end>duration) throw new Error('Chaque repère doit être placé à un moment distinct, avant la fin de la vidéo.');
    const label=title.replace(/[\r\n]+/g,' ').replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;');
    return timeLabel(at)+' --> '+timeLabel(end)+'\n'+label;
  });
  return 'WEBVTT\n\n'+sections.join('\n\n')+'\n';
}
