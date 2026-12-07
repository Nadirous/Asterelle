import { editCard, studyFields } from './study.mjs';

import { rowsOf, separatorOf } from './tabular.mjs';

export function importCards(input,existing,{chapter,today,makeId}) {
  const text=input.replace(/^\uFEFF/,'').replace(/^(?:[ \r]*\n)+/,'');
  const rows=rowsOf(text,separatorOf(text));
  const signature=card=>JSON.stringify([card.kind,card.prompt.normalize('NFC'),card.answer.normalize('NFC'),card.chapter.normalize('NFC')]);
  const seen=new Set(existing.map(signature));
  const cards=[];
  let duplicate=0;
  if(rows.length && /^(?:question|recto|front)$/i.test(rows[0].cells[0].trim()) &&
    /^(?:réponse|reponse|verso|back|answer)$/i.test(rows[0].cells[1]?.trim()||'')) rows.shift();
  if(!rows.length) throw new Error('Ajoute au moins une ligne avec une question et une réponse.');
  for(const {line,cells} of rows) {
    if(cells.length<2||cells.length>4) throw new Error('Vérifie les colonnes de la ligne '+line+'.');
    let fields;
    try {
      fields=studyFields(new URLSearchParams({kind:'qa',prompt:cells[0],answer:cells[1],
        chapter:cells[2]?.trim()||chapter||'',hints:cells[3]||''}));
    } catch (error) {throw new Error('Ligne '+line+' · '+error.message);}
    const key=signature(fields);
    if(seen.has(key)) duplicate++;
    else {
      seen.add(key);
      cards.push(editCard(fields,today,null,makeId()));
    }
  }
  return {cards,duplicate};
}
