const fence=/^```asterelle-game-assets[ \t]*\r?\n([\s\S]*?)^`{3}[ \t]*(?=\r?$)/m;
export const kinds={image:'Image',model:'Modèle 3D',sound:'Son',voice:'Voix',animation:'Animation'};
export const stages={needed:'À créer',making:'En création',review:'À relire',approved:'Validé',integrated:'Intégré'};
export const schemes={none:'Libre',snake:'nom_en_minuscules',kebab:'nom-avec-tirets'};
export const gameAssetsPath=project=>project.folder+'/Ressources du jeu.md';
export const clip=(value,length)=>typeof value==='string'?value.trim().slice(0,length):'';
export const fold=value=>value.normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
export const freshAssets=()=>({version:1,scheme:'none',prefix:'',items:[]});

export function assetLink(value) {
  if(!value) return '';
  try {
    const url=new URL(value);
    if(url.protocol==='https:'&&!url.username&&!url.password&&!url.port&&url.href.length<=500) return url.href;
  } catch { /* l’interface indique le format accepté */ }
  throw new Error('Utilise un lien HTTPS pour la source ou le justificatif.');
}

export function cleanAsset(row) {
  const title=clip(row.title,120);
  if(!title||!Object.hasOwn(kinds,row.type)||!Object.hasOwn(stages,row.stage)) {
    throw new Error('Indique le nom, le type et l’état de la ressource.');
  }
  return {id:clip(row.id,64),title,type:row.type,stage:row.stage,scene:clip(row.scene,100),kind:clip(row.kind,20),
    path:clip(row.path,500),source:assetLink(clip(row.source,500)),author:clip(row.author,100),
    rights:clip(row.rights,190),proof:assetLink(clip(row.proof,500)),cue:clip(row.cue,125),details:clip(row.details,500)};
}

export function readAssets(text) {
  const match=fence.exec(text);
  if(!match) return freshAssets();
  try {
    const data=JSON.parse(match[1]);
    if(data?.version!==1||!Array.isArray(data.items)||data.items.length>500||!Object.hasOwn(schemes,data.scheme)) throw new Error();
    const seen=new Set();
    const items=data.items.map(row=>{
      const asset=cleanAsset(row);
      if(!asset.id||seen.has(asset.id)) throw new Error();
      seen.add(asset.id);
      return asset;
    });
    return {version:1,scheme:data.scheme,prefix:clip(data.prefix,24),items};
  } catch {throw new Error('Le bloc des ressources est illisible. Ouvre la note du projet pour le corriger.');}
}

export function writeAssets(text,value) {
  const line=text.includes('\r\n')?'\r\n':'\n';
  const fallback=text.endsWith(line)?line:line+line;
  const block='```asterelle-game-assets'+line+JSON.stringify(value)+line+'```';
  return fence.test(text)?text.replace(fence,()=>block):text+fallback+block+line;
}

export function assetNameMatches(asset,book) {
  const label=(asset.path.split('/').at(-1)||asset.title).replace(/\.[a-z0-9]+$/i,'');
  if(book.prefix&&!label.startsWith(book.prefix)) return false;
  if(book.scheme==='snake') return /^[a-z0-9]+(?:_[a-z0-9]+)*$/.test(label);
  if(book.scheme==='kebab') return /^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(label);
  return true;
}

export function auditBuildAssets(items,build,local) {
  const found=local===null?null:new Set(local);
  const missing=[];
  if(build&&found&&!found.has(build)) missing.push({title:'Version jouable',detail:build});
  for(const item of items) {
    if(item.path&&found&&!found.has(item.path)) missing.push({title:item.title,detail:item.path});
    else if(!item.path&&!item.source&&item.stage!=='needed') missing.push({title:item.title,detail:'Fichier ou source à renseigner'});
  }
  const licenses=items.map(item=>({title:item.title,author:item.author,rights:item.rights,proof:item.proof,source:item.source}));
  return {missing,licenses,localChecked:found!==null};
}
