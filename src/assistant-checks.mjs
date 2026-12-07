const lines=value=>String(value??'').split(/\r?\n/).map(line=>line.trim()).filter(Boolean).slice(0,12).map(line=>line.slice(0,150));
const normalize=value=>value.normalize('NFD').replace(/\p{M}/gu,'').toLocaleLowerCase('fr').replace(/\s+/g,' ');

export function answerCase(fields) {
  const name=String(fields.name||'').trim().slice(0,80),must=lines(fields.must),avoid=lines(fields.avoid);
  if(!name||!must.length&&!avoid.length) throw new Error('Donne un nom au cas et ajoute au moins une phrase à vérifier.');
  return {id:fields.id,name,must,avoid};
}

export function checkAnswer(text,cases) {
  const response=normalize(text);
  return cases.map(row=>({name:row.name,checks:[
    ...row.must.map(value=>({value,expected:'à trouver',passed:response.includes(normalize(value))})),
    ...row.avoid.map(value=>({value,expected:'à éviter',passed:!response.includes(normalize(value))})),
  ]}));
}
