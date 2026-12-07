const fence=/^```asterelle-game-progression[ \t]*\r?\n([\s\S]*?)^`{3}[ \t]*(?=\r?$)/m;
export const gameProgressionPath=project=>project.folder+'/Progression du jeu.md';
export const metrics={level:'Niveau',xp:'Expérience',coins:'Ressources',seconds:'Temps (s)',objectives:'Objectifs réalisés',lives:'Vies restantes'};
export const operators={min:'au moins',max:'au plus',eq:'exactement'};
export const obstacles={practice:'Apprentissage',rest:'Pause ou récupération',check:'Vérification',skill:'Passage difficile'};
export const blocks={
  levels:[['title','Niveau ou palier','text',true],['threshold','Expérience cumulée','num',true],['reward','Récompense','text',true]],
  resources:[['zone','Zone','text',true],['title','Ressource','text',true],['probability','Chance par essai (%)','percent',true],['amount','Quantité par apparition','num',true]],
  objectives:[['title','Objectif annexe','text',true],['system','Système qui le déclenche','text',true],['signal','Événement déclencheur','text',true],['reward','Récompense prévue','text',false]],
  challenges:[['title','Défi','text',true],['metric','Variable vérifiée','metric',true],['operation','Condition','operator',true],['goal','Seuil à vérifier','num',true]],
  obstacles:[['scene','Parcours ou scène','text',true],['point','Étape du parcours','num',true],['title','Obstacle ou passage','text',true],['kind','Besoin du joueur','obstacle',true],['hint','Aide ou pause prévue','long',true]],
  upgrades:[['title','Amélioration','text',true],['cost','Ressources nécessaires','num',true],['rate','Ressources gagnées par minute','decimal',true],['prerequisite','Condition préalable','text',false]],
  unlocks:[['title','Contenu bonus','text',true],['variant','Variante déverrouillée','text',true],['metric','Variable vérifiée','metric',true],['operation','Condition','operator',true],['goal','Seuil de déverrouillage','num',true]],
  modes:[['title','Nom du mode','text',true],['scene','Scène utilisée','text',true],['time','Temps disponible (s)','num',true],['lives','Vies au départ','num',true],['multiplier','Ressources obtenues (%)','percentMode',true],['note','Règle particulière','long',false]],
};
export const selectValues={metric:metrics,operator:operators,obstacle:obstacles};
const crop=(value,length)=>typeof value==='string'?value.trim().slice(0,length):'';
const identity=value=>crop(value,64);
const folded=value=>value.trim().normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
export const sampleValues=()=>({level:1,xp:0,coins:0,seconds:0,objectives:0,lives:3});
export const emptyProgression=()=>({version:1,...Object.fromEntries(Object.keys(blocks).map(key=>[key,[]]))});
export const sections=['levels','resources','objectives','challenges','obstacles','upgrades','unlocks','modes'];

export function entryFrom(section,fields) {
  const item={id:identity(fields.id)};
  for(const [key,label,kind,required] of blocks[section]) {
    const value=fields[key];
    let output;
    if(selectValues[kind]) output=Object.hasOwn(selectValues[kind],value)?value:'';
    else if(kind==='num'||kind==='decimal'||kind.startsWith('percent')) {
      const max={num:1000000,decimal:10000000,percent:100,percentMode:500}[kind];
      const min=key==='amount'||key==='point'||key==='rate'||key==='time'?1:0;
      const parsed=value==null||value===''?NaN:Number(value);
      output=Number.isFinite(parsed)&&parsed>=min&&parsed<=max&&(kind==='decimal'||Number.isInteger(parsed))?parsed:'';
    } else output=crop(value,kind==='long'?500:120);
    if(required&&output==='') throw new Error('Renseigne « '+label+' » avec une valeur valide.');
    item[key]=output;
  }
  return item;
}

export function readProgression(text) {
  const match=fence.exec(text);
  if(!match) return emptyProgression();
  try {
    const payload=JSON.parse(match[1]);
    if(payload?.version!==1) throw new Error();
    const book=emptyProgression();
    for(const section of sections) {
      if(!Array.isArray(payload[section])||payload[section].length>150) throw new Error();
      const seen=new Set();
      book[section]=payload[section].map(fields=>{
        const item=entryFrom(section,fields);
        if(!item.id||seen.has(item.id)) throw new Error();
        seen.add(item.id);
        return item;
      });
    }
    return book;
  } catch {throw new Error('Le bloc de progression est illisible. Ouvre la note du projet pour le corriger.');}
}

export function writeProgression(text,book) {
  const line=text.includes('\r\n')?'\r\n':'\n';
  const sep=text.endsWith(line)?line:line+line;
  const block='```asterelle-game-progression'+line+JSON.stringify(book)+line+'```';
  return fence.test(text)?text.replace(fence,()=>block):text+sep+block+line;
}

export function progressionRows(book) {
  const list=[...book.levels].sort((a,b)=>a.threshold-b.threshold);
  return list.map((item,index)=>({item,increment:item.threshold-(list[index-1]?.threshold??0),
    repeat:index>0&&folded(item.reward)===folded(list[index-1].reward)}));
}
export function applies(item,sample) {
  const number=sample[item.metric];
  if(item.operation==='min') return number>=item.goal;
  if(item.operation==='max') return number<=item.goal;
  return number===item.goal;
}
export function settingsForMode(mode,sample) {
  return {...sample,coins:Math.floor(sample.coins*mode.multiplier/100),lives:mode.lives,seconds:sample.seconds};
}
export function resultForMode(mode,sample,book) {
  const state=settingsForMode(mode,sample);
  return {state,withinTime:sample.seconds<=mode.time,possible:book.challenges.filter(item=>applies(item,state))};
}

export function sampleResources(entries,attempts,seed) {
  let state=[...seed].reduce((state,char)=>Math.imul(state^char.codePointAt(0),16_777_619),2_166_136_261)>>>0||1;
  function roll() {
    state^=state<<13;state^=state>>>17;state^=state<<5;
    return (state>>>0)/4_294_967_296;
  }
  return entries.map(item=>{
    let count=0;
    for(let i=0;i<attempts;i++) if(roll()<item.probability/100) count+=item.amount;
    return {item,expected:attempts*item.probability*item.amount/100,count};
  });
}
