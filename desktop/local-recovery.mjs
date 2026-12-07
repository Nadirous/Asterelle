import { createHash, randomUUID } from 'node:crypto';
import { spawn } from 'node:child_process';
import { existsSync, unlinkSync } from 'node:fs';
import { mkdir, realpath, stat, writeFile } from 'node:fs/promises';
import { isAbsolute, join } from 'node:path';

export class RunRecovery {
  constructor(profile) {this.marker=join(profile,'session-active.json');this.prior=existsSync(this.marker);}
  async start() {await writeFile(this.marker,JSON.stringify({id:randomUUID(),started:new Date().toISOString()}),{mode:0o600});}
  done() {try {unlinkSync(this.marker);}catch(error) {if(error.code!=='ENOENT') throw error;}}
}

export async function separateVault(target,{profile,program,appPath,packaged}) {
  if(!isAbsolute(target)||!(await stat(target)).isDirectory()) throw new Error('Choisis un dossier de notes.');
  const root=await realpath(target),hash=createHash('sha256').update(root).digest('hex').slice(0,20);
  const nested=join(profile,'Fenêtres de coffres',hash);
  await mkdir(nested,{recursive:true});
  const flags=['--user-data-dir='+nested,'--asterelle-secondary-vault='+root];
  if(process.platform==='linux'&&process.argv.includes('--no-sandbox')) flags.push('--no-sandbox');
  if(process.platform==='linux'&&process.argv.includes('--ozone-platform=headless')) flags.push('--headless','--ozone-platform=headless');
  return new Promise((resolve,reject)=>{
    const child=spawn(program,[...(packaged?[]:[appPath]),...flags],{stdio:'ignore',detached:true});
    child.once('error',reject);child.once('spawn',()=>{child.unref();resolve({root,profile:nested});});
  });
}
