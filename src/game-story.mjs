const fence=/^```asterelle-game-story[ \t]*\r?\n([\s\S]*?)^`{3}[ \t]*(?=\r?$)/m;
export const gameStoryPath=project=>project.folder+'/Récit du jeu.md';
const text=(value,length=130)=>typeof value==='string'?value.trim().slice(0,length):'';
const identity=value=>text(value,64);
const number=(value,min,max,base)=>Number.isInteger(Number(value))&&value!==''?Math.min(max,Math.max(min,Number(value))):base;
const need=(value,label)=>{if(!value) throw new Error('Renseigne '+label+'.');return value;};
export const key=value=>(typeof value==='string'?value.trim():'').normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
export const freshStory=()=>({version:1,start:'',scenes:[],characters:[],terms:[],clues:[],events:[]});

export function sceneFrom(fields) {
  return {id:identity(fields.id),title:need(text(fields.title),'le nom de la scène'),speaker:identity(fields.speaker),
    chapter:number(fields.chapter,1,100,1),line:need(text(fields.line,2000),'la réplique'),context:text(fields.context,500),
    pause:number(fields.pause,0,45,0),ending:fields.ending===true||fields.ending==='yes',choices:fields.choices||[]};
}
export function choiceFrom(fields) {
  return {id:identity(fields.id),label:need(text(fields.label),'le texte du choix'),target:need(identity(fields.target),'la scène suivante'),
    item:text(fields.item,80),prior:identity(fields.prior),gives:text(fields.gives,80),objective:text(fields.objective,190)};
}
export function characterFrom(fields) {
  return {id:identity(fields.id),name:need(text(fields.name),'le nom du personnage'),role:need(text(fields.role,400),'son rôle dans le récit'),
    arc:text(fields.arc,700),voice:text(fields.voice,400)};
}
export function termFrom(fields) {
  return {id:identity(fields.id),title:need(text(fields.title,66),'le terme'),meaning:need(text(fields.meaning,400),'sa définition'),
    aliases:[...new Set(text(fields.aliases,370).split(',').map(item=>text(item,66)).filter(Boolean))].slice(0,10)};
}
export function clueFrom(fields) {
  return {id:identity(fields.id),title:need(text(fields.title),'l’indice'),found:need(identity(fields.found),'la première apparition'),
    reveal:need(identity(fields.reveal),'la scène qui révèle son sens'),solved:need(identity(fields.solved),'la résolution'),
    notes:text(fields.notes,600)};
}
export function eventFrom(fields) {
  return {id:identity(fields.id),title:need(text(fields.title),'le nom de l’événement'),scene:need(identity(fields.scene),'la scène liée'),
    day:number(fields.day,0,999,0),hour:number(fields.hour,0,23,0),after:identity(fields.after),notes:text(fields.notes,550)};
}

export function readStory(source) {
  const match=fence.exec(source);
  if(!match) return freshStory();
  try {
    const data=JSON.parse(match[1]);
    if(data?.version!==1||['scenes','characters','terms','clues','events'].some(id=>!Array.isArray(data[id])||data[id].length>140)) throw new Error();
    const seen=new Set(),choiceIds=new Set();
    const scenes=data.scenes.map(row=>{
      const scene=sceneFrom(row);
      if(!scene.id||seen.has(scene.id)||!Array.isArray(scene.choices)||scene.choices.length>20) throw new Error();
      seen.add(scene.id);
      scene.choices=scene.choices.map(value=>{
        const choice=choiceFrom(value);
        if(!choice.id||choiceIds.has(choice.id)) throw new Error();
        choiceIds.add(choice.id);
        return choice;
      });
      return scene;
    });
    const base={version:1,start:identity(data.start),scenes,
      characters:data.characters.map(characterFrom),terms:data.terms.map(row=>termFrom({...row,aliases:row.aliases?.join(', ')})),
      clues:data.clues.map(clueFrom),events:data.events.map(eventFrom)};
    for(const entries of [base.characters,base.terms,base.clues,base.events]) {
      if(entries.some(row=>!row.id)||new Set(entries.map(row=>row.id)).size!==entries.length) throw new Error();
    }
    return base;
  } catch {throw new Error('Le bloc du récit est illisible. Ouvre la note du projet pour le corriger.');}
}
export function writeStory(source,book) {
  const line=source.includes('\r\n')?'\r\n':'\n';
  const sep=source.endsWith(line)?line:line+line;
  const block='```asterelle-game-story'+line+JSON.stringify(book)+line+'```';
  return fence.test(source)?source.replace(fence,()=>block):source+sep+block+line;
}
export function inspectStory(book) {
  const map=new Map(book.scenes.map(row=>[row.id,row]));
  function walk(seeds,edges) {
    const reached=new Set();
    const queue=[...seeds];
    for(let i=0;i<queue.length;i++) {
      const id=queue[i];
      if(reached.has(id)||!map.has(id)) continue;
      reached.add(id);
      queue.push(...edges(id));
    }
    return reached;
  }
  const backlinks=new Map(book.scenes.map(row=>[row.id,[]]));
  const broken=[];
  const endings=[];
  for(const scene of book.scenes) {
    if(scene.ending) endings.push(scene.id);
    for(const choice of scene.choices) {
      if(backlinks.has(choice.target)) backlinks.get(choice.target).push(scene.id);
      else broken.push({scene,choice});
    }
  }
  const connected=walk([book.start||book.scenes[0]?.id],id=>map.get(id).choices.map(row=>row.target));
  const finished=walk(endings,id=>backlinks.get(id));
  return {unreachable:book.scenes.filter(row=>!connected.has(row.id)),blocked:book.scenes.filter(row=>!finished.has(row.id)),broken};
}

export function mayChoose(choice,progress) {
  return (!choice.item||progress.items.has(key(choice.item)))&&(!choice.prior||progress.choices.has(choice.prior));
}
export function estimatedLine(scene,bpm) {
  const words=(scene.line.match(/[\p{L}\p{N}]+(?:['’][\p{L}\p{N}]+)*/gu)||[]).length;
  return {words,seconds:words*60/bpm+scene.pause};
}

export function inconsistency(events,scenes) {
  const track=new Map(events.map(item=>[item.id,item]));
  const chapters=new Map(scenes.map(item=>[item.id,item.chapter]));
  function after(a,b) {return a.day*24+a.hour>b.day*24+b.hour;}
  const warnings=[];
  for(const event of events) {
    const prior=track.get(event.after);
    if(event.after&&!prior) warnings.push({event,message:'Préalable introuvable'});
    if(prior&&(after(prior,event)||chapters.get(prior.scene)>chapters.get(event.scene))) {
      warnings.push({event,message:'Le préalable « '+prior.title+' » arrive après l’événement.'});
    }
    const seen=new Set([event.id]);
    let cursor=prior;
    while(cursor&&!seen.has(cursor.id)) {seen.add(cursor.id);cursor=track.get(cursor.after);}
    if(cursor) warnings.push({event,message:'Le lien de causalité forme une boucle.'});
  }
  return warnings;
}

export function voiceCsv(book) {
  const actors=new Map(book.characters.map(row=>[row.id,row]));
  const cells=[['ID de scène','Scène','Chapitre','Personnage','Réplique','Contexte','Indication de jeu','Pause (s)']];
  for(const row of book.scenes) {
    const speaker=actors.get(row.speaker);
    cells.push([row.id,row.title,row.chapter,speaker?.name||'',row.line,row.context,speaker?.voice||'',row.pause]);
  }
  const encode=value=>{
    const raw=String(value);
    const safe=/^[\s]*[=@+\-\t\r]/.test(raw)?"'"+raw:raw;
    return '"'+safe.replaceAll('"','""')+'"';
  };
  return '\uFEFF'+cells.map(row=>row.map(encode).join(';')).join('\r\n')+'\r\n';
}
