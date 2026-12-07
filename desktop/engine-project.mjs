import { spawn } from 'node:child_process';
import { constants } from 'node:fs';
import { access, mkdir, mkdtemp, rm, stat, writeFile } from 'node:fs/promises';
import { basename, dirname, isAbsolute, join } from 'node:path';

const common=['Lisez-moi.txt','Source Asterelle.json'];
const engineFiles={
  unity:[...common,'ProjectSettings/ProjectVersion.txt','Packages/manifest.json','Assets/Asterelle/Projet.json',
    'Assets/Asterelle/AsterelleLevel.cs','Assets/Asterelle/AsterelleWalk.cs','Assets/Editor/AsterelleImport.cs'],
  unreal:[...common,'AsterelleGame.uproject','Config/DefaultEngine.ini','Source/AsterelleGame.Target.cs','Source/AsterelleGameEditor.Target.cs',
    'Source/AsterelleGame/AsterelleGame.Build.cs','Source/AsterelleGame/AsterelleGameMode.h','Source/AsterelleGame/AsterelleGameMode.cpp',
    'Content/Python/init_unreal.py','Content/AsterelleData/Projet.json'],
};
const glb={unity:'Assets/Asterelle/Decor.glb',unreal:'Content/AsterelleData/Decor.glb'};
const programs={unity:'Unity',unreal:'UnrealEditor'};

function entriesFor(engine,name,files) {
  const required=engineFiles[engine];
  if(!Object.hasOwn(engineFiles,engine)||typeof name!=='string'||!/^[a-zA-Z0-9-]{5,90}$/.test(name)||
    !files||typeof files!=='object'||Array.isArray(files)) throw new Error('Choisis un projet Unity ou Unreal valide.');
  const expected=new Set([...required,glb[engine]]),entries=Object.entries(files);
  if(required.some(path=>!Object.hasOwn(files,path))||entries.some(([path,bytes])=>
    !expected.has(path)||!(bytes instanceof Uint8Array)||!bytes.byteLength)||entries.reduce((sum,[,bytes])=>sum+bytes.byteLength,0)>85_000_000) {
    throw new Error('Le projet du moteur est incomplet ou trop volumineux.');
  }
  return entries;
}

export async function writeEngineProject(parent,engine,name,files) {
  if(!isAbsolute(parent)||!(await stat(parent)).isDirectory()) throw new Error('Sélectionne un dossier de destination.');
  const entries=entriesFor(engine,name,files);
  const location=await mkdtemp(join(parent,name+'-'));
  try {
    for(const [path,bytes] of entries) {
      const target=join(location,...path.split('/'));
      await mkdir(dirname(target),{recursive:true});
      await writeFile(target,bytes,{flag:'wx'});
    }
    return location;
  } catch(error) {
    await rm(location,{recursive:true,force:true}).catch(()=>{});
    throw error;
  }
}

export async function checkedEngineExecutable(engine,path) {
  if(!Object.hasOwn(programs,engine)||typeof path!=='string'||!isAbsolute(path)) return null;
  const expected=programs[engine]+(process.platform==='win32'?'.exe':'');
  if(basename(path).toLowerCase()!==expected.toLowerCase()) return null;
  try {
    if(!(await stat(path)).isFile()) return null;
    await access(path,constants.X_OK);
    return path;
  } catch {return null;}
}

export function launchEngineProject(engine,program,location) {
  const args=engine==='unity'?['-projectPath',location]:[join(location,'AsterelleGame.uproject')];
  return new Promise((resolve,reject)=>{
    const process=spawn(program,args,{cwd:location,detached:true,stdio:'ignore'});
    process.once('error',reject);
    process.once('spawn',()=>{process.unref();resolve();});
  });
}
