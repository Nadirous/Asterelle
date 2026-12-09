import fs from 'node:fs/promises';
import { constants } from 'node:fs';
import path from 'node:path';
import { createHash, randomUUID } from 'node:crypto';
import { demoNotes } from './demo.mjs';

const demoCreated = new Map(demoNotes.map(note=>[note.path,note.created]));
const revision = buffer => createHash('sha256').update(buffer).digest('hex');
const isMissing = error => error.code === 'ENOENT';
const utf8 = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });
const windowsReserved = /^(con|prn|aux|nul|com[1-9¹²³]|lpt[1-9¹²³])(?:\.|$)/i;
let vaultCodec;
export function setVaultCodec(codec) { vaultCodec=codec; }
export const validatePath = (name, note = true) => {
  if (typeof name !== 'string' || name.length > 1024 || name.split('/').some(part => !part || part.startsWith('.') || /[<>:"\\|?*\p{Cc}]/u.test(part) || /[. ]$/.test(part) || windowsReserved.test(part)) || (note && !/\.md$/i.test(name))) {
    throw new Error('Chemin Markdown non valide.');
  }
  return name;
};

export async function atomicWrite(file, data, check = async () => {}) {
  const temp = path.join(path.dirname(file), '.asterelle-'+randomUUID()+'.tmp');
  try {
    const handle = await fs.open(temp, 'wx', 0o600);
    try {
      await handle.writeFile(data);
      await handle.sync();
    } finally {
      await handle.close();
    }
    await check();
    await fs.rename(temp,file);
  } finally {
    await fs.rm(temp,{force:true}).catch(()=>{});
  }
}

export function previewText(buffer) {
  return vaultCodec?.read(buffer)??utf8.decode(buffer).replace(/^\uFEFF/,'').replace(/\r\n?/g,'\n');
}

function editorBytes(old, text) {
  if (!old) return Buffer.from(text);
  const native=vaultCodec?.write(old,text);
  if(native) return native;
  const oldText = utf8.decode(old);
  const bom = oldText.startsWith('\uFEFF') ? '\uFEFF' : '';
  const lines = oldText.slice(bom.length).split(/(\r\n|\n|\r)/);
  const endings = new Map();
  for (let i=0;i<lines.length-1;i+=2) {
    if (!endings.has(lines[i])) endings.set(lines[i],lines[i+1]);
    else if (endings.get(lines[i])!==lines[i+1]) endings.set(lines[i],null);
  }
  const fallback = lines[1] || '\n';
  const next = text.split('\n');
  return Buffer.from(bom+next.map((line,i) => i===next.length-1 ? line : line+(lines[i*2]===line && lines[i*2+1] || endings.get(line) || fallback)).join(''));
}

export class Vault {
  static async open(folder, recovery) {
    const root=await fs.realpath(folder);
    if(!(await fs.lstat(root)).isDirectory()) throw new Error('Choisis un dossier qui contient tes fichiers Markdown.');
    return new Vault(root,recovery);
  }

  constructor(root, recovery) {
    this.root = root;
    this.recovery = recovery;
    this.sequence = Promise.resolve();
    this.cache = new Map();
  }

  serial(callback) {
    const result = this.sequence.then(callback);
    this.sequence = result.catch(()=>{});
    return result;
  }

  async securePath(relative, create = false, markdown = true) {
    const parts = validatePath(relative,markdown).split('/');
    const base = await fs.lstat(this.root);
    if (!base.isDirectory() || base.isSymbolicLink() || await fs.realpath(this.root)!==this.root) throw new Error('Le dossier du coffre a changé.');
    const root = this.root;
    let current = root;
    for (const [i,part] of parts.entries()) {
      current = path.join(current,part);
      const final = i===parts.length-1;
      const stat = await fs.lstat(current).catch(error=>{ if (!isMissing(error)) throw error; });
      if (stat && (stat.isSymbolicLink() || (final ? !stat.isFile() : !stat.isDirectory()))) throw new Error('Type de fichier ou lien symbolique refusé.');
      if (stat) {
        const real = await fs.realpath(current);
        const relative = path.relative(root,real);
        if (relative.startsWith('..'+path.sep) || relative==='..' || path.isAbsolute(relative)) throw new Error('Chemin hors du coffre.');
      }
      if (!stat && !final && create) await fs.mkdir(current).catch(error=>{if(error.code!=='EEXIST') throw error;});
    }
    return current;
  }

  async dailySettings() {
    try {
      const dir = path.join(this.root,'.obsidian');
      const file = path.join(dir,'daily-notes.json');
      if (!(await fs.lstat(dir)).isDirectory() || !(await fs.lstat(file)).isFile()) return {};
      const {folder,format} = JSON.parse(await fs.readFile(file,'utf8'));
      return { folder: typeof folder==='string' ? folder : '', format: typeof format==='string' ? format : '' };
    } catch { return {}; }
  }

  async snapshot(knownRevision) {
    const notes = [];
    const warnings = [];
    const latest = new Map();
    const walk = async (dir, folder = '') => {
      for (const entry of await fs.readdir(dir,{withFileTypes:true})) {
        if (entry.name.startsWith('.') || entry.isSymbolicLink()) continue;
        const rel = folder+entry.name;
        const abs = path.join(dir,entry.name);
        if (entry.isDirectory()) {
          await walk(abs,rel+'/').catch(error=>warnings.push(rel+' — '+error.code));
          continue;
        }
        if (!entry.isFile() || !/\.md$/i.test(rel)) continue;
        try {
          const stat = await fs.lstat(abs);
          if (!stat.isFile() || stat.size > 4_000_000) throw new Error('fichier ignoré (4 Mo maximum)');
          const signature = [stat.mtimeMs,stat.ctimeMs,stat.size,stat.ino].join(':');
          const cached = this.cache.get(rel);
          let note = cached?.note;
          if (!cached || cached.signature!==signature) {
            const handle = await fs.open(abs, constants.O_RDONLY | (constants.O_NOFOLLOW || 0));
            const raw = await handle.readFile().finally(()=>handle.close());
            note = {path:rel,text:previewText(raw),rev:revision(raw),created:(this.demo ? demoCreated.get(rel) : null) ?? (stat.birthtimeMs>0 ? stat.birthtimeMs : stat.mtimeMs),modified:stat.mtimeMs};
          }
          latest.set(rel,{signature,note});
          notes.push(note);
        } catch (error) {
          if (!isMissing(error)) warnings.push(rel+' — '+(error.code || error.message));
        }
      }
    };
    await walk(this.root);
    this.cache = latest;
    notes.sort((a,b)=>a.path.localeCompare(b.path,'fr'));
    const daily=await this.dailySettings();
    const hash=createHash('sha256').update(this.root).update(JSON.stringify([daily,warnings]));
    for (const note of notes) hash.update(JSON.stringify([note.path,note.rev,note.modified,note.created]));
    const snapshotRevision=hash.digest('hex');
    if(snapshotRevision===knownRevision) return null;
    return this.latestSnapshot={ name:path.basename(this.root), key:this.root, notes, warnings, daily, revision:snapshotRevision };
  }

  save(relative,text,expected) {
    return this.serial(async()=>{
      if (typeof text!=='string' || Buffer.byteLength(text)>4_000_000) throw new Error('Une note doit peser moins de 4 Mo.');
      const file = await this.securePath(relative,true);
      const read = () => fs.readFile(file).catch(error=>{ if (!isMissing(error)) throw error; return null; });
      const old = await read();
      const raw = editorBytes(old,text);
      const conflict = () => Object.assign(new Error('Le fichier a changé sur le disque.'),{ code:'ASTERELLE_CONFLICT' });
      try {
        if ((old ? revision(old) : null)!==expected) throw conflict();
        if (old?.equals(raw)) return { rev:revision(old) };
        if (expected===null) {
          const temp = path.join(path.dirname(file),'.asterelle-'+randomUUID()+'.tmp');
          try {
            await atomicWrite(temp,raw);
            await this.securePath(relative);
            await fs.link(temp,file).catch(error=>{ if(error.code==='EEXIST') throw conflict(); throw error; });
          } finally {
            await fs.rm(temp,{force:true}).catch(()=>{});
          }
        } else {
          await atomicWrite(file,raw,async()=>{
            await this.securePath(relative);
            const current = await read();
            if (!current || revision(current)!==expected) throw conflict();
          });
        }
        this.cache.delete(relative);
        return {rev:revision(raw)};
      } catch (error) {
        if (error.code!=='ASTERELLE_CONFLICT') throw error;
        return {conflict:true,backup:await this.recover(raw)};
      }
    });
  }
  async recover(raw) {
    await fs.mkdir(this.recovery,{recursive:true});
    const backup = path.join(this.recovery,randomUUID()+'.md');
    await atomicWrite(backup,raw);
    return backup;
  }

  async checked(relative,expected) {
    const file=await this.securePath(relative);
    const raw=await fs.readFile(file);
    if(revision(raw)!==expected) throw new Error('Le fichier a changé sur le disque. Réessayez après sa mise à jour.');
    return {file,raw};
  }

  relocate(relative,next,expected) {
    return this.serial(async()=>{
      if(relative.normalize('NFC').toLowerCase()===next.normalize('NFC').toLowerCase()) {
        throw new Error('Choisissez un nouveau chemin. Pour modifier uniquement la casse, utilisez un nom intermédiaire.');
      }
      const {file,raw}=await this.checked(relative,expected);
      const target=await this.securePath(next,true);
      const temp=path.join(path.dirname(target),'.asterelle-'+randomUUID()+'.tmp');
      const backup=await this.recover(raw);
      try {
        await atomicWrite(temp,raw);
        await fs.link(temp,target).catch(error=>{
          if(error.code==='EEXIST') throw new Error('Une note occupe déjà ce chemin.');
          throw error;
        });
        await this.checked(relative,expected);
        await fs.unlink(file);
      } catch(error) {
        throw new Error(error.message+' Copie conservée : '+backup);
      } finally {
        await fs.rm(temp,{force:true}).catch(()=>{});
      }
      this.cache.delete(relative);
      return {backup};
    });
  }

  trash(relative,expected,sendToTrash) {
    return this.serial(async()=>{
      const {file,raw}=await this.checked(relative,expected);
      const backup=await this.recover(raw);
      await this.checked(relative,expected);
      await sendToTrash(file);
      this.cache.delete(relative);
      return {backup};
    });
  }

  trashProject(relative,expected,sendToTrash) {
    return this.serial(async()=>{
      const {file}=await this.checked(relative,expected);
      const folder=path.dirname(file);
      await sendToTrash(folder);
      const prefix=relative.slice(0,relative.lastIndexOf('/')+1);
      for(const saved of this.cache.keys()) if(saved.startsWith(prefix)) this.cache.delete(saved);
    });
  }

  trashFile(relative,sendToTrash) {
    return this.serial(async()=>{
      const file=await this.securePath(relative,false,false);
      await sendToTrash(file);
      this.cache.delete(relative);
    });
  }

}

export async function makeBundledVault(folder,recovery,notes,markerName) {
  await fs.mkdir(folder,{recursive:true});
  const vault = await Vault.open(folder,recovery);
  const marker = path.join(folder,markerName);
  if (await fs.stat(marker).catch(()=>null)) return vault;
  for (const note of notes) {
    const file = await vault.securePath(note.path,true);
    await fs.writeFile(file,note.text,{flag:'wx'}).then(()=>fs.utimes(file,new Date(note.created),new Date(note.modified))).catch(error=>{if(error.code!=='EEXIST') throw error;});
  }
  await atomicWrite(marker,'1');
  return vault;
}

export async function makeDemo(folder,recovery) {
  const vault=await makeBundledVault(folder,recovery,demoNotes,'.asterelle-demo');
  vault.demo=true;
  return vault;
}
