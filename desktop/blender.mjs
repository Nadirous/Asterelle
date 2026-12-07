import { spawn } from 'node:child_process';
import { lstat, readdir } from 'node:fs/promises';
import { basename, extname, isAbsolute, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const importer=fileURLToPath(new URL('./blender-import.py',import.meta.url)).replace(/([\\/])app\.asar([\\/])/,'$1app.asar.unpacked$2');
const executableName=process.platform==='win32'?'blender.exe':'blender';

export async function blenderExecutable(path) {
  if(typeof path!=='string'||!isAbsolute(path)||basename(path).toLowerCase()!==executableName) return null;
  try {return (await lstat(path)).isFile()?path:null;} catch {return null;}
}

export async function findBlender(preferred) {
  const valid=await blenderExecutable(preferred);
  if(valid) return valid;
  if(process.platform==='darwin') return blenderExecutable('/Applications/Blender.app/Contents/MacOS/Blender');
  if(process.platform!=='win32') return blenderExecutable('/usr/bin/blender');
  if(!process.env.ProgramFiles) return null;
  const root=join(process.env.ProgramFiles,'Blender Foundation');
  const folders=await readdir(root,{withFileTypes:true}).catch(()=>[]);
  for(const entry of folders.filter(folder=>folder.isDirectory()&&/^Blender /.test(folder.name)).sort((a,b)=>b.name.localeCompare(a.name,'en',{numeric:true}))) {
    const file=await blenderExecutable(join(root,entry.name,'blender.exe'));
    if(file) return file;
  }
  return null;
}

export function blenderArgs(file) {
  const extension=extname(file).toLowerCase();
  if(extension==='.blend') return ['--disable-autoexec',file];
  if(extension==='.glb'||extension==='.gltf') return ['--factory-startup','--disable-autoexec','--python',importer,'--',file];
  throw new Error('Choisis un fichier BLEND, GLB ou glTF du projet.');
}

export async function openBlender(executable,file) {
  const args=blenderArgs(file);
  await new Promise((resolve,reject)=>{
    const process=spawn(executable,args,{stdio:'ignore',windowsHide:false,detached:true});
    process.once('error',()=>reject(new Error('Blender n’a pas pu démarrer. Vérifie son installation.')));
    process.once('spawn',()=>{process.unref();resolve();});
  });
}
