import { createHash,randomUUID } from 'node:crypto';
import { lstat,mkdir,readFile,readdir,rm } from 'node:fs/promises';
import { basename,dirname,extname,join,relative,sep } from 'node:path';
import { Vault, atomicWrite, validatePath } from './vault.mjs';
import { mediaTypes } from './project-assets.mjs';

const projectExtensions=new Set([...Object.keys(mediaTypes),'lua','luau','json','md','txt','toml','csv','rbxl','rbxlx','html','webm']);
const textExtensions=new Set(['lua','luau','json','md','txt','toml','csv','rbxlx','rbxmx','html']);
const maxBytes=140_000_000;
const maxFile=60_000_000;
const maxFiles=450;
const digest=data=>createHash('sha256').update(data).digest('hex');
const isHash=value=>typeof value==='string'&&/^[a-f0-9]{64}$/.test(value);
const supported=file=>projectExtensions.has(extname(file).toLowerCase().slice(1));
const missing=error=>error.code==='ENOENT';
const loadIfPresent=filename=>readFile(filename).catch(error=>{if(missing(error)) return null;throw error;});
const formatLabel=value=>typeof value==='string'?value.trim().slice(0,100):'';

function trustedRelative(scope,file) {
  if(typeof file!=='string'||!file.startsWith(scope.folder+'/')||!supported(file)) throw new Error('Choisis un fichier du projet à restaurer.');
  return validatePath(file,false);
}
function report(file,before,after) {
  const state=!before?'new':!after?'missing':before.hash===after.hash?'same':'changed';
  return {file,state,before:before||null,after:after||null};
}
function diff(before,after) {
  const paths=[...new Set([...Object.keys(before),...Object.keys(after)])].sort((a,b)=>a.localeCompare(b,'fr'));
  return paths.map(file=>report(file,before[file],after[file]));
}

export class ProjectSnapshots {
  constructor(profile) {this.profile=profile;this.writing=Promise.resolve();}

  directory(scope) {return join(this.profile,digest(JSON.stringify([scope.target.root,scope.folder])));}
  blobs(scope) {return join(this.directory(scope),'fichiers');}
  index(scope) {return join(this.directory(scope),'versions.json');}

  serial(action) {
    const running=this.writing.then(action);
    this.writing=running.catch(()=>{});
    return running;
  }

  async versions(scope) {
    const raw=await loadIfPresent(this.index(scope));
    if(!raw) return [];
    try {
      const versions=JSON.parse(raw);
      if(!Array.isArray(versions)||versions.length>70) throw new Error();
      const known=new Set();
      for(const version of versions) {
        if(typeof version?.id!=='string'||!/^[a-f0-9-]{36}$/.test(version.id)||known.has(version.id)||!formatLabel(version.name)||
          !Number.isFinite(version.at)||!['test','published','recovery'].includes(version.kind)||!version.files||Array.isArray(version.files)) throw new Error();
        known.add(version.id);
        const files=Object.entries(version.files);
        if(files.length>maxFiles) throw new Error();
        for(const [path,meta] of files) {
          trustedRelative(scope,path);
          if(!isHash(meta.hash)||!Number.isInteger(meta.size)||meta.size<0||meta.size>maxFile) throw new Error();
        }
      }
      return versions;
    } catch {throw new Error('L’index des versions de ce projet est illisible.');}
  }

  async list(scope) {
    return (await this.versions(scope)).map(({files,...metadata})=>{
      const values=Object.values(files);
      return {...metadata,count:values.length,size:values.reduce((sum,file)=>sum+file.size,0)};
    });
  }

  async scan(scope,write=false) {
    const base=dirname(scope.project);
    const entries=[base];
    const files={};
    let size=0,count=0;
    for(let i=0;i<entries.length;i++) {
      const folder=entries[i];
      if(!(await lstat(folder)).isDirectory()) throw new Error('Un dossier du projet a changé pendant la lecture.');
      for(const entry of await readdir(folder,{withFileTypes:true})) {
        if(entry.name.startsWith('.')||entry.isSymbolicLink()) continue;
        const full=join(folder,entry.name);
        if(entry.isDirectory()) {
          if(entries.length>=1250) throw new Error('Le projet contient plus de 1 250 dossiers.');
          entries.push(full);
          continue;
        }
        if(!entry.isFile()||!supported(full)) continue;
        const short=trustedRelative(scope,relative(scope.target.root,full).split(sep).join('/'));
        const path=await scope.target.securePath(short,false,false);
        const stat=await lstat(path);
        if(stat.size>maxFile||size+stat.size>maxBytes||++count>maxFiles) {
          throw new Error('La version dépasse 450 fichiers, 60 Mo par fichier ou 140 Mo au total.');
        }
        const data=await readFile(path);
        if(data.length!==stat.size||data.length>maxFile) throw new Error('Un fichier a changé pendant la lecture. Réessaie.');
        const hash=digest(data);
        files[short]={hash,size:data.length};
        size+=data.length;
        if(write) {
          const blob=join(this.blobs(scope),hash);
          try {
            const saved=await lstat(blob);
            if(!saved.isFile()) throw new Error('Un fichier de sauvegarde est indisponible.');
            if(saved.size!==data.length||digest(await readFile(blob))!==hash) await atomicWrite(blob,data);
          } catch(error) {
            if(!missing(error)) throw error;
            await atomicWrite(blob,data);
          }
        }
      }
    }
    return files;
  }

  async createVersion(scope,name,kind) {
    const versions=await this.versions(scope);
    if(versions.length>=70) throw new Error('Le projet a atteint 70 points de retour.');
    await mkdir(this.blobs(scope),{recursive:true});
    const files=await this.scan(scope,true);
    const record={id:randomUUID(),name,kind,at:Date.now(),files};
    await atomicWrite(this.index(scope),JSON.stringify([record,...versions]));
    return record;
  }

  create(scope,name,kind) {
    const title=formatLabel(name);
    if(!title||!['test','published'].includes(kind)) throw new Error('Nomme la version de test ou la version publiée.');
    return this.serial(()=>scope.target.serial(async()=>{
      await this.createVersion(scope,title,kind);
      return this.list(scope);
    }));
  }

  async find(scope,id) {
    const version=(await this.versions(scope)).find(row=>row.id===id);
    if(!version) throw new Error('Version introuvable pour ce projet.');
    return version;
  }

  async blob(scope,meta) {
    if(!isHash(meta?.hash)) throw new Error('Empreinte invalide.');
    const filename=join(this.blobs(scope),meta.hash);
    const stat=await lstat(filename).catch(error=>{if(missing(error)) throw new Error('Copie absente.');throw error;});
    if(!stat.isFile()||stat.size!==meta.size) throw new Error('La taille de la copie a changé.');
    const data=await readFile(filename);
    if(digest(data)!==meta.hash) throw new Error('L’empreinte de la copie ne correspond plus.');
    return data;
  }

  async compare(scope,id,reference='current') {
    const before=await this.find(scope,id);
    const after=reference==='current'?await this.scan(scope):(await this.find(scope,reference)).files;
    return diff(before.files,after);
  }

  async textDiff(scope,id,file,reference='current') {
    const name=trustedRelative(scope,file);
    const ext=extname(name).slice(1).toLowerCase();
    if(!textExtensions.has(ext)) return null;
    const before=(await this.find(scope,id)).files[name];
    const current=reference==='current';
    const after=current?null:(await this.find(scope,reference)).files[name];
    if(before?.size>180_000||after?.size>180_000) return null;
    const path=current?await scope.target.securePath(name,false,false):'';
    const size=current?await lstat(path).then(stat=>stat.size,error=>{if(missing(error)) return 0;throw error;}):0;
    if(size>180_000) return null;
    const [left,right]=await Promise.all([before?this.blob(scope,before):null,after?this.blob(scope,after):current?loadIfPresent(path):null]);
    return [left?.toString('utf8')??'',right?.toString('utf8')??''];
  }

  async verify(scope,id) {
    const version=await this.find(scope,id);
    const problems=[];
    for(const [file,meta] of Object.entries(version.files)) {
      try {await this.blob(scope,meta);} catch(error) {problems.push({file,message:error.message});}
    }
    return {checked:Object.keys(version.files).length,problems};
  }

  async portable(scope,id) {
    const version=await this.find(scope,id);
    const manifest={format:'asterelle-projet',version:1,project:basename(dirname(scope.project)),
      point:{name:version.name,date:new Date(version.at).toISOString(),kind:version.kind},
      files:Object.entries(version.files).map(([path,data])=>({...data,path:path.slice(scope.folder.length+1)}))};
    const files=[];
    for(const [path,meta] of Object.entries(version.files)) {
      files.push({path:path.slice(scope.folder.length+1),data:new Uint8Array(await this.blob(scope,meta))});
    }
    return {manifest,files};
  }

  restore(scope,id,selection) {
    if(!Array.isArray(selection)||!selection.length||selection.length>maxFiles) throw new Error('Sélectionne les fichiers à restaurer.');
    return this.serial(()=>scope.target.serial(async()=>{
      const version=await this.find(scope,id);
      const live=await this.scan(scope);
      const staged=[];
      const seen=new Set();
      for(const choice of selection) {
        const path=trustedRelative(scope,choice?.file);
        if(seen.has(path)) continue;
        seen.add(path);
        const meta=version.files[path];
        const hash=live[path]?.hash||null;
        if(!meta||hash!==choice.currentHash||hash===meta.hash) throw new Error('Le projet a changé depuis la comparaison. Actualise les différences.');
        staged.push({path,hash,meta,data:await this.blob(scope,meta)});
      }
      const recovery=await this.createVersion(scope,'Avant de restaurer '+version.name,'recovery');
      const written=[];
      try {
        for(const item of staged) {
          const path=await scope.target.securePath(item.path,true,false);
          await atomicWrite(path,item.data,async()=>{
            await scope.target.securePath(item.path,false,false);
            const bytes=await loadIfPresent(path);
            if((bytes?digest(bytes):null)!==item.hash) throw new Error('Un fichier a changé pendant la restauration.');
          });
          written.push(item);
        }
      } catch(error) {
        const problems=[];
        for(const item of written.reverse()) {
          try {
            const path=await scope.target.securePath(item.path,false,false);
            const current=await loadIfPresent(path);
            if(!current||digest(current)!==item.meta.hash) throw new Error();
            if(item.hash) await atomicWrite(path,await this.blob(scope,recovery.files[item.path]));
            else await rm(path);
          } catch {problems.push(item.path);}
        }
        if(problems.length) throw new Error('Restauration interrompue. Le point de retour « '+recovery.name+' » contient tes fichiers précédents.');
        throw new Error('Restauration interrompue. Les changements effectués ont été annulés. '+error.message);
      }
      return {restored:written.length,recovery:recovery.id};
    }));
  }
}

export async function verifyTransfer(folder) {
  const vault=await Vault.open(folder,undefined);
  const manifest=await vault.securePath('Manifeste Asterelle.json',false,false);
  if((await lstat(manifest)).size>500_000) throw new Error('Le manifeste de transfert est trop volumineux.');
  const data=JSON.parse(await readFile(manifest,'utf8'));
  if(data?.format!=='asterelle-projet'||data.version!==1||!Array.isArray(data.files)||data.files.length>maxFiles) {
    throw new Error('Ce dossier ne contient pas un manifeste de projet Asterelle compatible.');
  }
  const paths=new Set();
  const problems=[];
  for(const entry of data.files) {
    const path=validatePath(entry.path,false);
    if(paths.has(path)||!isHash(entry.hash)||!Number.isInteger(entry.size)||entry.size<0||entry.size>maxFile) {
      throw new Error('Un fichier du manifeste est illisible.');
    }
    paths.add(path);
    const opened=await vault.securePath('Projet/'+path,false,false);
    try {
      const {size}=await lstat(opened);
      if(size!==entry.size||digest(await readFile(opened))!==entry.hash) problems.push({path,kind:'changed'});
    } catch(error) {
      if(!missing(error)) throw error;
      problems.push({path,kind:'missing'});
    }
  }
  return {project:formatLabel(data.project),checked:paths.size,problems};
}
