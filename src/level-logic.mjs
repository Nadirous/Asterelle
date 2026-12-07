import { position } from './level-runtime.mjs';

export const logicScopes={level:'Niveau',player:'Personnage',game:'Partie'};
export const logicEvents={begin:'Au départ',enter:'Entrée dans une zone',interact:'Interaction dans une zone',collect:'Cristal ramassé'};
export const logicActions={message:'Afficher un message',set:'Modifier une variable',add:'Ajouter à une variable',open:'Ouvrir une porte',close:'Fermer une porte'};
export const logicComparisons={eq:'Est égal à',gte:'Vaut au moins',lte:'Vaut au plus'};
export const freshLogic=()=>({variables:[],zones:[],switches:[],rules:[],collectibles:[],items:[],slots:4});

const text=(value,max=90)=>typeof value==='string'?value.trim().slice(0,max):'';
const identity=value=>text(value,72);
const amount=(value,min=-1e6,max=1e6)=>{
  const converted=Number(value);
  if(value==null||value===''||!Number.isFinite(converted)||converted<min||converted>max) throw new Error('Choisis une valeur numérique valide.');
  return converted;
};
const cell=(value,level)=>{
  const index=amount(value,0,level.width*level.height-1);
  if(!Number.isInteger(index)) throw new Error('Choisis une case du niveau.');
  return index;
};
const need=(value,error)=>{if(!value) throw new Error(error);return value;};

export function zoneFields(fields,level) {
  const first=cell(fields.first,level),last=cell(fields.last,level);
  const [a,b]=position(level,first),[c,d]=position(level,last);
  return {id:identity(fields.id),name:need(text(fields.name),'Donne un nom à la zone.'),
    min:[Math.min(a,c),Math.min(b,d)],max:[Math.max(a,c),Math.max(b,d)],
    prompt:text(fields.prompt,110)};
}

export function variableFields(fields) {
  const scope=Object.hasOwn(logicScopes,fields.scope)?fields.scope:'level';
  return {id:identity(fields.id),name:need(text(fields.name,60),'Donne un nom à la variable.'),scope,initial:amount(fields.initial??0)};
}

export function switchFields(fields,level) {
  const at=cell(fields.cell,level);
  if(level.layers.objects[at]!=='switch') throw new Error('Sélectionne la case d’un interrupteur dans le calque Objets.');
  if(!Array.isArray(fields.gates)||!fields.gates.length||fields.gates.length>12) throw new Error('Choisis au moins une porte à relier.');
  const gates=[...new Set(fields.gates.map(value=>cell(value,level)))];
  if(gates.some(index=>level.layers.walls[index]!=='gate')) throw new Error('Sélectionne des portes du calque Collisions.');
  return {cell:at,gates,mode:fields.mode==='toggle'?'toggle':'open'};
}

function condition(fields,logic) {
  const variable=identity(fields?.variable),item=text(fields?.item,80);
  if(item) return {item};
  if(!variable) return null;
  if(!logic.variables.some(entry=>entry.id===variable)||!Object.hasOwn(logicComparisons,fields.compare)) throw new Error('Choisis une variable et une comparaison valides.');
  return {variable,compare:fields.compare,value:amount(fields.value)};
}

export function ruleFields(fields,level,logic) {
  const {trigger,action}=fields;
  if(!Object.hasOwn(logicEvents,trigger)||!Object.hasOwn(logicActions,action)) throw new Error('Choisis un déclencheur et une action.');
  const row={id:identity(fields.id),trigger,action};
  if(trigger==='enter'||trigger==='interact') {
    row.zone=identity(fields.zone);
    if(!logic.zones.some(zone=>zone.id===row.zone)) throw new Error('Crée et sélectionne une zone du niveau.');
  }
  if(action==='set'||action==='add') {
    row.variable=identity(fields.variable);
    if(!logic.variables.some(variable=>variable.id===row.variable)) throw new Error('Crée et sélectionne une variable à modifier.');
    row.value=amount(fields.value);
  }
  if(action==='open'||action==='close') {
    row.gate=cell(fields.gate,level);
    if(level.layers.walls[row.gate]!=='gate') throw new Error('Sélectionne une porte du calque Collisions.');
  }
  if(action==='message') row.message=need(text(fields.message,180),'Écris le message à afficher.');
  const only=condition(fields.condition,logic);
  return {...row,...(only?{condition:only}:{})};
}

export function collectibleFields(fields,level,logic) {
  const at=cell(fields.cell,level);
  if(level.layers.objects[at]!=='crystal') throw new Error('Sélectionne un cristal du niveau.');
  return {cell:at,condition:need(condition(fields.condition,logic),'Choisis ce que le joueur doit avoir pour ramasser le cristal.')};
}

export function itemFields(fields,level) {
  const at=cell(fields.cell,level);
  if(level.layers.objects[at]!=='item') throw new Error('Sélectionne un objet à ramasser dans le calque Objets.');
  return {cell:at,label:need(text(fields.label,80),'Donne un nom à l’objet.')};
}

export function readLogic(value,level) {
  const logic=freshLogic();
  if(!value) return logic;
  for(const key of ['variables','zones','switches','rules','collectibles','items']) {
    if(!Array.isArray(value[key])||value[key].length>100) throw new Error('Les règles du niveau sont illisibles.');
  }
  logic.slots=Number.isInteger(value.slots)&&value.slots>=1&&value.slots<=8?value.slots:4;
  logic.variables=value.variables.map(variableFields);
  if(new Set(logic.variables.map(row=>row.scope+':'+row.name)).size!==logic.variables.length) {
    throw new Error('Donne un nom différent aux variables d’un même périmètre.');
  }
  logic.zones=value.zones.map(row=>zoneFields({...row,first:row.min[1]*level.width+row.min[0],last:row.max[1]*level.width+row.max[0]},level));
  logic.switches=value.switches.filter(row=>level.layers.objects[row.cell]==='switch').flatMap(row=>{
    const gates=row.gates.filter(index=>level.layers.walls[index]==='gate');
    return gates.length?[switchFields({...row,gates},level)]:[];
  });
  logic.rules=value.rules.filter(row=>!['open','close'].includes(row.action)||level.layers.walls[row.gate]==='gate').map(row=>ruleFields(row,level,logic));
  logic.collectibles=value.collectibles.filter(row=>level.layers.objects[row.cell]==='crystal').map(row=>collectibleFields(row,level,logic));
  logic.items=value.items.filter(row=>level.layers.objects[row.cell]==='item').map(row=>itemFields(row,level));
  for(const [list,key] of [[logic.variables,'id'],[logic.zones,'id'],[logic.rules,'id'],[logic.switches,'cell'],
    [logic.collectibles,'cell'],[logic.items,'cell']]) {
    if(list.some(row=>row[key]==null||row[key]==='')||new Set(list.map(row=>row[key])).size!==list.length) {
      throw new Error('Une règle ou une case apparaît en double.');
    }
  }
  return logic;
}
