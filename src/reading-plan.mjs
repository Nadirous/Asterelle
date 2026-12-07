export const wordOffsets=value=>Array.from(value.matchAll(/[\p{L}\p{N}]+(?:['’][\p{L}]+)*/gu),match=>match.index);
export function readingPlan(sections,rate,minutes) {
  if(!Number.isInteger(rate)||rate<80||rate>550||!Number.isInteger(minutes)||minutes<1||minutes>120) {
    throw new Error('Choisis un rythme de 80 à 550 mots par minute et un créneau de 1 à 120 minutes.');
  }
  const total=sections.reduce((sum,section)=>sum+section.count,0),chunk=rate*minutes;
  const results=[];
  let index=0,base=0;
  for(let position=0;position<total;position+=chunk) {
    while(index<sections.length-1&&position>=base+sections[index].count) base+=sections[index++].count;
    const end=Math.min(position+chunk,total);
    results.push({index,word:position-base,count:end-position,minutes:Math.ceil((end-position)/rate)});
    if(results.length>=240) throw new Error('Augmente le créneau de lecture pour répartir le document.');
  }
  return results;
}
