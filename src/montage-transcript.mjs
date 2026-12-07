import { rangeEntry } from './montage.mjs';

const timing=/^((?:\d{1,2}:)?[0-5]\d:[0-5]\d[.,]\d{3})\s*-->\s*((?:\d{1,2}:)?[0-5]\d:[0-5]\d[.,]\d{3})(?:\s|$)/;
function timestamp(label) {
  const values=label.replace(',','.').split(':').map(Number);
  return Math.round(values.reduce((sum,value)=>sum*60+value,0)*1000);
}
export function transcriptCues(source) {
  if(typeof source!=='string'||source.length>500_000) throw new Error('Choisis un fichier SRT ou VTT de 500 Ko maximum.');
  const rows=[];
  const normalized=source.replace(/^\ufeff/,'').replace(/\r\n?/g,'\n');
  for(const block of normalized.split(/\n(?:\s*\n)+/)) {
    const lines=block.split('\n'),index=lines.findIndex(line=>timing.test(line.trim()));
    if(index<0||/^\s*(NOTE|STYLE|REGION)(?:\s|$)/.test(lines[0])) continue;
    const [,from,to]=timing.exec(lines[index].trim()),start=timestamp(from),end=timestamp(to);
    const title=lines.slice(index+1).join(' ').replace(/<[^<>]*>/g,'').trim().slice(0,260);
    if(end>start&&end<=86_400_000&&title) rows.push({id:'ligne-'+(rows.length+1),start,end,title});
  }
  if(!rows.length||rows.length>1500) throw new Error('Choisis une transcription horodatée avec 1 à 1 500 passages lisibles.');
  return rows.sort((a,b)=>a.start-b.start||a.end-b.end);
}

export function removeFromCuts(cuts,removed,variant,id) {
  if(!removed.length) throw new Error('Sélectionne les paroles à retirer.');
  const merged=[];
  for(const span of [...removed].sort((a,b)=>a.start-b.start||a.end-b.end)) {
    const last=merged.at(-1);
    if(last&&span.start<=last.end) last.end=Math.max(last.end,span.end);
    else merged.push({start:span.start,end:span.end});
  }
  let affected=false;
  const clips=[];
  for(const cut of cuts) {
    let cursor=cut.start,index=0;
    const add=(start,end)=>{
      if(end>start) clips.push(rangeEntry({id:id(),title:cut.title+' · '+(++index),start,end,variant},'cuts'));
    };
    for(const span of merged) {
      if(span.end<=cursor||span.start>=cut.end) continue;
      affected=true;
      add(cursor,Math.min(span.start,cut.end));
      cursor=Math.min(cut.end,span.end);
    }
    add(cursor,cut.end);
  }
  if(!affected) throw new Error('Les paroles choisies se trouvent en dehors de cette coupe.');
  if(!clips.length||clips.length>120) throw new Error('Garde au moins un extrait et limite la coupe à 120 extraits.');
  return clips;
}
