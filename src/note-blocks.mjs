const marker=/[ \t]+\^([a-zA-Z0-9_-]{1,72})[ \t]*$/;
export const blockMarker=line=>marker.exec(line);
export const blockTarget=link=>String(link||'').split('|')[0].match(/#\^([a-zA-Z0-9_-]{1,72})$/)?.[1]||'';

export function noteBlocks(text) {
  const lines=String(text).split(/\r?\n/),rows=[];
  let fence='',metadata=lines[0]?.replace(/^\uFEFF/,'').trim()==='---';
  for(const [index,line] of lines.entries()) {
    if(metadata) {
      if(index&&/^(?:---|\.\.\.)\s*$/.test(line)) metadata=false;
      continue;
    }
    const sign=line.match(/^\s*(```|~~~)/)?.[1];
    if(sign) {if(!fence) fence=sign;else if(fence===sign) fence='';continue;}
    if(fence||!line.trim()||/^\s*(?:---+|<!--.*)\s*$/.test(line)) continue;
    const match=blockMarker(line);
    rows.push({index,id:match?.[1]||'',value:match?line.slice(0,match.index):line});
  }
  return rows;
}

export function tagNoteBlock(text,index,newId) {
  const match=noteBlocks(text).find(row=>row.index===index);
  if(!match||!/^[a-zA-Z0-9_-]{1,72}$/.test(newId)) throw new Error('Choisis un bloc de texte disponible.');
  if(match.id) return {text,id:match.id};
  if(noteBlocks(text).some(row=>row.id===newId)) throw new Error('Cet identifiant est déjà pris.');
  const rows=text.split(/(\r?\n)/);
  rows[index*2]=rows[index*2].trimEnd()+' ^'+newId;
  return {text:rows.join(''),id:newId};
}

export function blockSections(text) {
  const rows=noteBlocks(text),lines=text.split(/\r?\n/),sections=[];
  for(let i=0;i<rows.length;i++) {
    const row=rows[i],header=/^(#{1,6})\s+(.+)$/.exec(row.value);
    if(!header) continue;
    const after=rows.slice(i+1).find(next=>/^#{1,6}\s+/.test(next.value)&&next.value.match(/^#+/)[0].length<=header[1].length);
    const body=lines.slice(row.index+1,after?.index??lines.length).join('\n').trim();
    if(body) sections.push({title:header[2],body,start:row.index});
  }
  return sections;
}
