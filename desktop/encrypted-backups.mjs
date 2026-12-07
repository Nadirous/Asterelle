import { createCipheriv, createDecipheriv, randomBytes, scryptSync } from 'node:crypto';
import { gzip, gunzip } from 'node:zlib';
import { promisify } from 'node:util';
import { mkdir, mkdtemp, readFile, writeFile, rm } from 'node:fs/promises';
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from 'node:path';
import { atomicWrite, validatePath } from './vault.mjs';

const zip=promisify(gzip),unzip=promisify(gunzip);
const magic=Buffer.from('ASTRBACK1');
const maxBytes=150_000_000;

export function backupKey(passphrase,salt=randomBytes(16)) {
  if(typeof passphrase!=='string'||passphrase.length<10||passphrase.length>256) throw new Error('Choisis une phrase secrète de 10 caractères ou plus.');
  return {salt,key:scryptSync(passphrase,salt,32)};
}

export async function sealBackup(snapshot,{key,salt}) {
  const notes=snapshot.notes.map(({path,text})=>({path:validatePath(path),text}));
  const serialized=Buffer.from(JSON.stringify({version:1,on:new Date().toISOString(),name:snapshot.name,notes}),'utf8');
  if(serialized.length>maxBytes) throw new Error('Le coffre contient trop de données pour cette sauvegarde.');
  const zipped=await zip(serialized,{level:5}),nonce=randomBytes(12),cipher=createCipheriv('aes-256-gcm',key,nonce);
  cipher.setAAD(magic);
  const payload=Buffer.concat([cipher.update(zipped),cipher.final()]);
  return Buffer.concat([magic,salt,nonce,cipher.getAuthTag(),payload]);
}

export async function readBackup(bytes,passphrase) {
  if(bytes.length<magic.length+45||bytes.length>maxBytes||!bytes.subarray(0,magic.length).equals(magic)) throw new Error('Choisis une sauvegarde Asterelle chiffrée valide.');
  let cursor=magic.length;
  const salt=bytes.subarray(cursor,cursor+=16),nonce=bytes.subarray(cursor,cursor+=12),tag=bytes.subarray(cursor,cursor+=16);
  const {key}=backupKey(passphrase,salt),decipher=createDecipheriv('aes-256-gcm',key,nonce);
  decipher.setAAD(magic);decipher.setAuthTag(tag);
  let json;
  try {
    const payload=Buffer.concat([decipher.update(bytes.subarray(cursor)),decipher.final()]);
    json=JSON.parse((await unzip(payload,{maxOutputLength:maxBytes})).toString('utf8'));
  } catch {throw new Error('La phrase secrète est incorrecte ou la sauvegarde a été modifiée.');}
  if(json.version!==1||!Array.isArray(json.notes)||json.notes.length>30_000) throw new Error('Le contenu de la sauvegarde ne peut pas être restauré.');
  const seen=new Set();
  for(const entry of json.notes) {
    const path=validatePath(entry.path),key=path.normalize('NFC').toLocaleLowerCase('fr');
    if(seen.has(key)||typeof entry.text!=='string'||Buffer.byteLength(entry.text)>4_000_000) throw new Error('Une note de la sauvegarde est invalide.');
    seen.add(key);
  }
  return json;
}

export async function restoreBackupFolder(parent,bytes,password) {
  const content=await readBackup(bytes,password);
  const folder=await mkdtemp(join(parent,'Asterelle-Restauration-'));
  try {
    for(const entry of content.notes) {
      const target=join(folder,...entry.path.split('/'));
      await mkdir(dirname(target),{recursive:true});
      await writeFile(target,entry.text,{flag:'wx',encoding:'utf8'});
    }
    return {folder,notes:content.notes.length,on:content.on};
  } catch(error) {await rm(folder,{recursive:true,force:true}).catch(()=>{});throw error;}
}

export function backupDestination(vault,folder) {
  const target=resolve(folder),delta=relative(vault.root,target);
  if(!(delta==='..'||delta.startsWith('..'+sep)||isAbsolute(delta))) throw new Error('Choisis un dossier de sauvegarde hors du coffre.');
  return target;
}

export class EncryptedBackups {
  constructor({vault,settings,unprotect,persist,onError}) {Object.assign(this,{vault,settings,unprotect,persist,onError});}

  start() {
    this.stop();
    this.timer=setInterval(()=>void this.run(false).catch(this.onError),5*60_000);
    this.timer.unref?.();
    void this.run(false).catch(this.onError);
  }

  stop() {clearInterval(this.timer);this.timer=null;}

  async run(force) {
    const config=this.settings(),vault=this.vault();
    if(!config?.enabled||!vault||config.root!==vault.root) {
      if(force) throw new Error('Active d’abord la sauvegarde automatique pour ce coffre.');
      return null;
    }
    if(this.current) return this.current;
    if(!force&&Date.now()-config.last<config.hours*3600_000) return null;
    this.current=this.write(config,vault);
    try {return await this.current;}finally {this.current=null;}
  }

  async write(config,vault) {
    const key=this.unprotect(config.key),salt=Buffer.from(config.salt,'base64');
    if(key.length!==32||salt.length!==16) throw new Error('La clé chiffrée de sauvegarde est invalide.');
    const folder=backupDestination(vault,config.folder);
    const snapshot=await vault.snapshot();
    const bytes=await sealBackup(snapshot,{key,salt});
    const name=basename(vault.root).replace(/[^\p{L}\p{N}-]/gu,'-').slice(0,45)||'Coffre';
    const target=join(folder,'Sauvegarde-'+name+'-'+new Date().toISOString().replace(/[:.]/g,'-')+'.asterelle-backup');
    await atomicWrite(target,bytes);
    const stored=await readFile(target);
    if(!bytes.equals(stored)) throw new Error('Impossible de relire la copie chiffrée.');
    config.last=Date.now();config.lastFile=target;
    await this.persist();
    return {file:target,notes:snapshot.notes.length,on:config.last};
  }
}
