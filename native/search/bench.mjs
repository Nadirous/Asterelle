import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {readFile} from 'node:fs/promises';
import {searchNotes} from '../../src/model.mjs';

const [executable,previousFile]=process.argv.slice(2);
if(!executable) throw new Error('Indique le chemin du binaire Rust compilé en release.');
let previous;
if(previousFile) {
  const source=(await readFile(previousFile,'utf8')).replace("'./note-blocks.mjs'",JSON.stringify(new URL('../../src/note-blocks.mjs',import.meta.url).href));
  previous=(await import('data:text/javascript;base64,'+Buffer.from(source).toString('base64'))).searchNotes;
}

const queries=['lumi','lumie','lumière violette','eclairage technique','québec','zymologie','génération','acoustique', 'entretien 940'];
const requests=Array.from({length:5},()=>queries).flat();
const median=values=>Math.round(values.toSorted((a,b)=>a-b)[Math.floor(values.length/2)]*100)/100;
const fold=text=>text.normalize('NFC').toLowerCase().normalize('NFD').replace(/\p{M}/gu,'');

function prefold(notes) {
  return notes.map(({path,text})=>({
    path:fold(path),title:fold(path.split('/').at(-1).replace(/\.md$/i,'')),text:fold(text),
  }));
}

function coreSearch(entries,query) {
  const words=fold(query).trim().split(/\s+/u);
  const hits=[];
  entries.forEach(({title,path,text},index)=>{
    let score=0;
    for(const word of words) {
      if(title.startsWith(word)) score+=8;
      else if(title.includes(word)) score+=4;
      else if(path.includes(word)) score+=2;
      else if(text.includes(word)) score++;
      else return;
    }
    hits.push({index,score});
  });
  return hits;
}

for(const size of [2_000,10_000]) {
  const notes=Array.from({length:size},(_,i)=>({
    path:`Dossier-${i%31}/Note ${i}${i%17===0?' Acoustique':''}.md`,modified:i,
    text:`# Note ${i}\n`+Array.from({length:14},(_,j)=>` - Méthode d’évaluation n° ${i*14+j}. Détails sur la génération, les opérations et les modèles révisés.`).join('\n')+
      (i%29===0?'\nUne lumière violette dans le jardin.':'')+(i%47===0?'\nÉclairage technique, projet luciole, Québec.':'')+
      (i%79===0?`\nEntretien ${i}\n`:''),
  }));
  const started=performance.now();
  const entries=prefold(notes);
  const jsIndexMs=performance.now()-started;
  const request=JSON.stringify({notes,queries:requests});
  const rust=JSON.parse(execFileSync(executable,{input:request,maxBuffer:40_000_000}));
  const samples={core:[],app:[],previous:[]};
  const indexes=new Map(notes.map((note,index)=>[note,index]));
  for(const [index,query] of requests.entries()) {
    let now=performance.now();
    const core=coreSearch(entries,query);
    samples.core.push(performance.now()-now);
    now=performance.now();
    const app=searchNotes(notes,query);
    samples.app.push(performance.now()-now);
    assert.deepEqual(rust.results[index],core);
    assert.deepEqual(app.map(({note,score})=>({index:indexes.get(note),score})).sort((a,b)=>a.index-b.index),core);
    if(previous) {
      now=performance.now();
      const before=previous(notes,query);
      samples.previous.push(performance.now()-now);
      assert.deepEqual(app,before);
    }
  }
  const warm=times=>median(times.slice(queries.length));
  console.log(JSON.stringify({notes:size,jsIndexMs:Math.round(jsIndexMs),rustIndexMs:Math.round(rust.index_ms),
    jsCoreMs:warm(samples.core),rustCoreMs:warm(rust.query_ms),appMs:warm(samples.app),...(previous?{previousAppMs:warm(samples.previous)}:{})}));
}
