const block=/^```asterelle-roblox[ \t]*\r?\n([\s\S]*?)^\x60{3}[ \t]*(?=\r?$)/m;
export const maxLuauSource=60_000;
export const robloxPath=(project,slot='')=>project.folder+'/Studio Roblox'+(slot?' - '+slot:'')+'.md';
export const scenarioCapturePath=(folder,id)=>folder+'/Captures Roblox/'+id+'.png';
export function robloxSlot(project,path) {
  if(path===robloxPath(project)) return '';
  if(!path.startsWith(project.folder+'/')) return null;
  return /^Studio Roblox - ([1-9]\d{0,19})\.md$/.exec(path.slice(project.folder.length+1))?.[1]??null;
}
export const robloxVersionName=value=>typeof value==='string'&&value.trim().length>0&&value.trim().length<=72;
export const robloxModuleName=value=>typeof value==='string'&&/^[A-Za-z][A-Za-z0-9_]{0,47}$/.test(value);
const placePattern=/^(?:0|[1-9][0-9]{0,19})$/;

export function robloxPlaceId(value) {
  const text=String(value??'').trim();
  if(placePattern.test(text)) return text;
  try {
    const url=new URL(text);
    if(url.protocol!=='https:'||url.port||url.username||url.password) return null;
    const id=['roblox.com','www.roblox.com'].includes(url.hostname)?/^\/games\/([1-9]\d{0,19})(?:\/|$)/.exec(url.pathname)?.[1]:
      url.hostname==='create.roblox.com'?/^\/dashboard\/creations\/experiences\/\d+\/places\/([1-9]\d{0,19})(?:\/|$)/.exec(url.pathname)?.[1]:null;
    return id??null;
  } catch {return null;}
}

export const defaultRoblox=()=>({version:1,place:'0',label:'Place de test',module:'Prototype',
  source:'local Prototype = {}\n\nfunction Prototype.message(): string\n\treturn "Bonjour depuis Asterelle !"\nend\n\nreturn Prototype\n'});

export function validateRoblox(fields) {
  const place=robloxPlaceId(fields?.place);
  const label=typeof fields?.label==='string'?fields.label.trim():'';
  if(!place) throw new Error('Choisis une place locale ou saisis l’identifiant ou le lien Roblox de la place de test.');
  if(!label||label.length>72||/[\r\n]/.test(label)) throw new Error('Donne un nom à la place de test, sur 72 caractères maximum.');
  if(!robloxModuleName(fields.module)) throw new Error('Le nom du module doit commencer par une lettre et ne contenir que des lettres, chiffres et traits de soulignement.');
  if(typeof fields.source!=='string'||!fields.source.trim()||fields.source.length>maxLuauSource) throw new Error('Écris un module Luau de 60 000 caractères maximum.');
  return {version:1,place,label,module:fields.module,source:fields.source};
}

export function readRoblox(text) {
  const match=block.exec(text);
  if(!match) return defaultRoblox();
  try {
    const data=JSON.parse(match[1]);
    if(data?.version!==1) throw new Error('Version inconnue.');
    return validateRoblox(data);
  } catch {throw new Error('La configuration de cette place est illisible. Corrige le bloc Studio Roblox de la note avant de l’enregistrer.');}
}

export function writeRoblox(text,fields) {
  const newline=text.includes('\r\n')?'\r\n':'\n';
  const data=['```asterelle-roblox',JSON.stringify(validateRoblox(fields)),'```'].join(newline);
  if(block.test(text)) return text.replace(block,()=>data);
  return text+(text.endsWith(newline)?newline:newline+newline)+data+newline;
}
