import { lstat, open, readdir } from 'node:fs/promises';
import { extname,join,relative,sep } from 'node:path';
import { validatePath } from './vault.mjs';

export const mediaTypes={
  png:['image','image/png'],jpg:['image','image/jpeg'],jpeg:['image','image/jpeg'],webp:['image','image/webp'],avif:['image','image/avif'],
  wav:['sound','audio/wav'],mp3:['sound','audio/mpeg'],ogg:['sound','audio/ogg'],m4a:['sound','audio/mp4'],
  fbx:['model'],obj:['model'],glb:['model','model/gltf-binary'],gltf:['model','model/gltf+json'],blend:['model'],rbxm:['model'],rbxmx:['model'],
};
const extension=path=>extname(path).toLowerCase().slice(1);
const playable=new Set(['rbxl','rbxlx','html','zip']);
const storeTypes={model:'Model',image:'Decal',sound:'Audio'};
const storeEndpoint='https://apis.roblox.com/toolbox-service/v2/assets:search';
const clean=(value,max)=>typeof value==='string'?value.trim().slice(0,max):'';

async function scanProject(vault,projectFile,fileType) {
  const parent=projectFile.slice(0,projectFile.lastIndexOf(sep));
  const pending=[parent];
  const files=[];
  let visited=0;
  while(pending.length&&files.length<800&&visited<150) {
    const folder=pending.shift();
    if(!(await lstat(folder)).isDirectory()) continue;
    visited++;
    const entries=await readdir(folder,{withFileTypes:true}).catch(error=>{if(error.code==='ENOENT') return [];throw error;});
    for(const entry of entries) {
      if(entry.name.startsWith('.')||entry.isSymbolicLink()) continue;
      const path=join(folder,entry.name);
      const short=relative(vault.root,path).split(sep).join('/');
      try {validatePath(short,false);} catch {continue;}
      if(entry.isDirectory()&&short.split('/').length<8&&pending.length<200) pending.push(path);
      const type=entry.isFile()&&fileType(extension(path));
      if(!type) continue;
      files.push({path:short,title:entry.name,type});
      if(files.length===800) break;
    }
  }
  return files.sort((a,b)=>a.path.localeCompare(b.path,'fr'));
}

export const scanAssets=(vault,projectFile,builds=false)=>scanProject(vault,projectFile,ext=>
  builds?(playable.has(ext)?'build':''):mediaTypes[ext]?.[0]);

export const scanProjectFiles=(vault,projectFile)=>scanProject(vault,projectFile,()=> 'file');

export function generatedAssetTemplate(kind,name,bytes) {
  const valid='Choisis une variante PNG, GLB ou WAV de 4 Mo maximum.';
  if(!(bytes instanceof Uint8Array)||bytes.length<24||bytes.length>4_000_000||
    typeof name!=='string'||name.length>100||!/^[\p{L}\p{M}\p{N}][\p{L}\p{M}\p{N} _-]*\.(png|wav|glb)$/u.test(name)||
    extension(name)!==kind) throw new Error(valid);
  validatePath(name,false);
  const data=Buffer.from(bytes);
  const signatures={
    png:()=>data.subarray(0,8).toString('hex')==='89504e470d0a1a0a'&&data.toString('ascii',12,16)==='IHDR',
    glb:()=>data.toString('ascii',0,4)==='glTF'&&data.readUInt32LE(4)===2&&data.readUInt32LE(8)===data.length,
    wav:()=>data.toString('ascii',0,4)==='RIFF'&&data.toString('ascii',8,12)==='WAVE'&&data.readUInt32LE(4)===data.length-8,
  };
  if(!Object.hasOwn(signatures,kind)||!signatures[kind]()) throw new Error(valid);
  return {name,bytes:data};
}

export async function previewAsset(vault,folder,path) {
  if(typeof path!=='string'||!path.startsWith(folder+'/')) throw new Error('Choisis un média du projet actif.');
  const mime=Object.hasOwn(mediaTypes,extension(path))?mediaTypes[extension(path)][1]:'';
  if(!mime) throw new Error('Cet aperçu est disponible pour les images, les sons et les modèles GLB ou glTF.');
  return {mime,bytes:await projectFileBytes(vault,folder,path,14_000_000)};
}

export async function releaseBytes(vault,folder,path) {
  if(typeof path!=='string'||!playable.has(extension(path))) throw new Error('Choisis un fichier jouable dans le projet.');
  return projectFileBytes(vault,folder,path,42_000_000);
}

async function projectFileBytes(vault,folder,path,limit) {
  if(!path.startsWith(folder+'/')) throw new Error('Choisis un fichier du projet actif.');
  const file=await vault.securePath(path,false,false);
  const handle=await open(file,'r');
  try {
    const stat=await handle.stat();
    if(!stat.isFile()||stat.size>limit) throw new Error('Le fichier doit peser moins de '+limit/1_000_000+' Mo.');
    const bytes=Buffer.alloc(stat.size);
    let read=0;
    while(read<bytes.length) {
      const result=await handle.read(bytes,read,bytes.length-read,read);
      if(result.bytesRead===0) break;
      read+=result.bytesRead;
    }
    if(read!==stat.size) throw new Error('Le fichier a changé pendant sa lecture.');
    return new Uint8Array(bytes);
  } finally {await handle.close();}
}

export async function searchCreatorStore(type,query,after='',request=fetch) {
  if(!Object.hasOwn(storeTypes,type)||typeof query!=='string'||!query.trim()||query.length>100||
    typeof after!=='string'||after.length>500) throw new Error('Saisis un mot-clé avant de rechercher dans le Creator Store.');
  const body=JSON.stringify({searchCategoryType:storeTypes[type],query:query.trim(),maxPageSize:16,searchView:'Core',...(after?{pageToken:after}:{})});
  const signal=AbortSignal.timeout(9000);
  const search=token=>request(storeEndpoint,{method:'POST',headers:{'Content-Type':'application/json',...(token?{'X-CSRF-Token':token}:{})},
    body,signal,credentials:'omit',redirect:'error'});
  let result;
  try {
    result=await search();
    const token=result.status===403&&result.headers.get('x-csrf-token');
    if(token) {
      await result.body?.cancel();
      result=await search(token);
    }
  } catch {throw new Error('Le Creator Store est indisponible. Vérifie ta connexion puis relance la recherche.');}
  if(!result.ok) {
    await result.body?.cancel();
    throw new Error(result.status===429?'Le Creator Store reçoit trop de demandes. Réessaie dans un instant.':'Le Creator Store a refusé la recherche.');
  }
  const response=await result.json();
  if(!Array.isArray(response.creatorStoreAssets)) throw new Error('La réponse du Creator Store est illisible.');
  const seen=new Set(),rows=[];
  for(const entry of response.creatorStoreAssets.slice(0,16)) {
    const asset=entry?.asset;
    const id=typeof asset?.id==='string'?asset.id:Number.isSafeInteger(asset?.id)?String(asset.id):'';
    const title=clean(asset?.name,120);
    if(!/^[1-9]\d{0,19}$/.test(id)||!title||seen.has(id)) continue;
    seen.add(id);
    rows.push({id,title,type,author:clean(entry.creator?.name,100),summary:clean(asset.description,210),
      url:'https://create.roblox.com/store/asset/'+id,hasScripts:asset.hasScripts===true});
  }
  return {rows,after:clean(response.nextPageToken,500)};
}
