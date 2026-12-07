const heading=/^( {0,3})(#{1,6})[ \t]+(.+?)\s*$/;
const fence=/^ {0,3}(`{3,}|~{3,})/;

export function manuscriptSections(text) {
  const sections=[],parents=[];
  let open='',offset=0;
  for(const entry of text.matchAll(/[^\n]*\n|[^\n]+$/g)) {
    const line=entry[0].replace(/\r?\n$/,''),delimiter=fence.exec(line)?.[1];
    if(delimiter) {
      if(!open) open=delimiter;
      else if(open[0]===delimiter[0]&&delimiter.length>=open.length&&line.trim()===delimiter) open='';
    } else if(!open) {
      const match=heading.exec(line);
      if(match) {
        const level=match[2].length;
        while(parents.length&&parents.at(-1).level>=level) parents.pop().end=offset;
        const row={index:sections.length,start:offset,body:offset+entry[0].length,end:text.length,
          level,title:match[3].replace(/\s+#+$/,'').trim(),parent:parents.at(-1)?.index??null};
        sections.push(row);parents.push(row);
      }
    }
    offset+=entry[0].length;
  }
  return sections;
}

export function moveChapter(text,index,direction) {
  const sections=manuscriptSections(text),item=sections[index];
  if(!item||![-1,1].includes(direction)) return text;
  const siblings=sections.filter(row=>row.parent===item.parent),neighbor=siblings[siblings.indexOf(item)+direction];
  if(!neighbor) return text;
  const [a,b]=[item,neighbor].sort((a,b)=>a.start-b.start);
  const aText=text.slice(a.start,a.end),bText=text.slice(b.start,b.end);
  const newline=text.includes('\r\n')?'\r\n':'\n';
  const after=text.slice(b.end);
  const result=text.slice(0,a.start)+bText+(bText.endsWith('\n')?'':newline)+text.slice(a.end,b.start)+aText+after;
  return !text.endsWith('\n')&&result.endsWith(newline)?result.slice(0,-newline.length):result;
}

const fold=value=>value.normalize('NFD').replace(/\p{M}/gu,'').toLocaleLowerCase('fr');
const pattern=value=>new RegExp('(^|[^\\p{L}\\p{N}])'+value.replace(/[.*+?^${}()|[\]\\]/g,'\\$&')+'(?=$|[^\\p{L}\\p{N}])','giu');

export function namesInManuscript(text,entries) {
  const sections=manuscriptSections(text);
  return entries.flatMap(row=>row.variants.flatMap(variant=>Array.from(text.matchAll(pattern(variant)),match=>{
    const position=match.index+match[1].length,section=sections.findLast(part=>part.start<=position);
    return {variant,preferred:row.preferred,position,section:section?.title||'Introduction'};
  }))).sort((a,b)=>a.position-b.position).slice(0,200);
}

const citation=/https?:\/\/|\[\^\w[\w-]*\]|\[\[[^\]]+\]\]|\([A-Za-zÉÈÀ][^)]*,\s*(?:19|20)\d{2}\)/;
export function candidateClaims(text) {
  const sections=manuscriptSections(text),result=[];
  let offset=0,open='';
  for(const row of text.matchAll(/[^\n]*\n|[^\n]+$/g)) {
    const source=row[0];
    const section=sections.findLast(item=>item.start<=offset);
    offset+=source.length;
    const code=fence.exec(source)?.[1];
    if(code) {
      if(!open) open=code;
      else if(open[0]===code[0]&&code.length>=open.length&&source.trim()===code) open='';
      continue;
    }
    if(open) continue;
    const line=source.trim().replace(/^[-*>]+\s*/,'');
    if(!line||/^#|^\x60{3}|^~~~/.test(line)) continue;
    for(const sentence of line.split(/(?<=[.!?])\s+/)) {
      if(sentence.length<24||sentence.length>500||citation.test(sentence)||
        !/\d|(?:prouve|montre que|selon|la majorité|aucun|tous les|toujours|n’a jamais|augmentation|diminué|estimé)/iu.test(sentence)) continue;
      const key=fold(sentence).replace(/\s+/g,' ');
      if(!result.some(row=>row.key===key)) result.push({key,sentence,section:section?.title||'Introduction'});
    }
    if(result.length>=100) break;
  }
  return result;
}
