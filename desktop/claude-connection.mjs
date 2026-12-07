import { execFile, spawn } from 'node:child_process';
import { constants } from 'node:fs';
import { access, realpath, stat } from 'node:fs/promises';
import { homedir } from 'node:os';
import { basename, delimiter, isAbsolute, join } from 'node:path';

const windows=process.platform==='win32';
const executableName=windows?'claude.exe':'claude';
const cliEnv=()=>({...process.env,CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC:'1'});

async function executableFile(candidate) {
  if(typeof candidate!=='string'||!isAbsolute(candidate)) return null;
  try {
    const file=await realpath(candidate);
    if(!(await stat(file)).isFile()) return null;
    await access(file,windows?constants.F_OK:constants.X_OK);
    return file;
  } catch {return null;}
}

export async function findClaude(preferred) {
  const local=process.env.LOCALAPPDATA;
  const folders=[join(homedir(),'.local','bin'),...(process.env.PATH||'').split(delimiter).filter(isAbsolute)];
  if(windows&&local&&isAbsolute(local)) folders.splice(1,0,join(local,'Microsoft','WinGet','Links'),join(local,'Microsoft','WindowsApps'));
  const candidates=[process.env.ASTERELLE_CLAUDE_BIN,preferred,...folders.map(folder=>join(folder,executableName))];
  for(const candidate of new Set(candidates)) {
    const file=await executableFile(candidate);
    if(file) return file;
  }
  throw new Error('Claude Code est introuvable. Ouvre la configuration de Claude Code dans le Coworking.');
}

function run(file,args,timeout) {
  return new Promise(resolve=>execFile(file,args,{timeout,windowsHide:true,cwd:homedir(),env:cliEnv(),maxBuffer:65536},
    (error,stdout)=>resolve({ok:!error,stdout})));
}

function authUrl(text) {
  for(const match of text.matchAll(/https:\/\/[^\s"<>]+/g)) {
    try {
      const url=new URL(match[0]);
      if(url.origin==='https://claude.ai'&&url.pathname==='/oauth/authorize'&&!url.username&&!url.password) return url.href;
    } catch { /* Attendre que le client ait imprimé le lien complet. */ }
  }
  return '';
}

export class ClaudeConnection {
  constructor({changed,openExternal,preferred}) {
    Object.assign(this,{changed,openExternal,preferred});
    this.state='unknown';
    this.error='';
    this.revision=0;
  }

  snapshot() {
    return {revision:this.revision,state:this.state,error:this.error,canInstall:windows,canOpen:!!this.login?.url,needsCode:!!this.login?.needsCode};
  }

  set(state,error='') {
    this.state=state;
    this.error=error;
    this.revision++;
    const snapshot=this.snapshot();
    this.changed(snapshot);
    return snapshot;
  }

  executable() {return findClaude(this.preferred());}

  async check() {
    if(this.login||this.state==='installing') return this.snapshot();
    if(this.checking) return this.checking;
    this.set('checking');
    this.checking=this.detect().finally(()=>{this.checking=null;});
    return this.checking;
  }

  async detect() {
    const file=await this.executable().catch(()=>null);
    if(!file) return this.set('missing');
    const {stdout}=await run(file,['auth','status','--json'],8000);
    let loggedIn;
    try {loggedIn=JSON.parse(stdout).loggedIn;} catch { /* Une ancienne version peut ne pas proposer cette commande. */ }
    if(typeof loggedIn!=='boolean') return this.set('error','Impossible de vérifier le compte. Mets Claude Code à jour ou choisis une autre installation.');
    return this.set(loggedIn?'ready':'signed-out');
  }

  async validate(file) {
    if(this.login||this.state==='installing') throw new Error('Attends la fin de la configuration en cours.');
    if(basename(file).toLowerCase()!==executableName) throw new Error('Sélectionne le fichier '+executableName+' de ton installation Claude Code.');
    const resolved=await executableFile(file);
    if(!resolved) throw new Error('Ce fichier Claude Code est introuvable.');
    const {ok,stdout}=await run(resolved,['--version'],8000);
    if(!ok||!/\d+\.\d+\.\d+.*Claude Code/i.test(stdout)) throw new Error('Asterelle n’a pas reconnu ce fichier comme une installation de Claude Code.');
    return file;
  }

  async install() {
    if(!windows||this.login||this.state==='installing'||this.checking) return this.snapshot();
    const local=process.env.LOCALAPPDATA;
    if(!local||!isAbsolute(local)) return this.set('missing','Ouvre les instructions officielles pour installer Claude Code.');
    this.set('installing');
    const winget=join(local,'Microsoft','WindowsApps','winget.exe');
    const result=await run(winget,['install','--exact','--id','Anthropic.ClaudeCode','--source','winget','--silent','--disable-interactivity'],240000);
    const next=await this.detect();
    if(next.state==='missing') return this.set('missing',result.ok?'Claude Code n’a pas encore été détecté. Clique sur Vérifier l’installation.':'L’installation Windows n’a pas abouti. Ouvre les instructions officielles ou choisis claude.exe si tu l’as déjà.');
    return next;
  }

  async start() {
    if(this.login||this.state==='installing'||this.checking) return this.snapshot();
    const session={url:'',needsCode:false};
    this.login=session;
    this.set('connecting');
    const file=await this.executable().catch(()=>null);
    if(this.login!==session) return this.snapshot();
    if(!file) {this.login=null;return this.set('missing');}
    const child=spawn(file,['auth','login','--claudeai'],{windowsHide:true,cwd:homedir(),env:cliEnv(),stdio:['pipe','pipe','pipe']});
    session.child=child;
    session.timer=setTimeout(()=>{
      if(this.login!==session) return;
      this.cancel(false);
      this.set('signed-out','La connexion a expiré. Tu peux la relancer.');
    },240000);
    let tail='';
    const output=chunk=>{
      if(this.login!==session) return;
      tail=(tail+chunk.toString('utf8')).slice(-16000);
      const url=session.url||authUrl(tail.slice(0,tail.lastIndexOf('\n')+1));
      const needsCode=session.needsCode||/paste code here/i.test(tail);
      if(url===session.url&&needsCode===session.needsCode) return;
      Object.assign(session,{url,needsCode});
      this.set('connecting');
    };
    child.stdout.on('data',output);
    child.stderr.on('data',output);
    child.stdin.on('error',()=>{});
    child.once('error',()=>void this.finish(session));
    child.once('close',()=>void this.finish(session));
    return this.snapshot();
  }

  async finish(session) {
    if(this.login!==session) return;
    clearTimeout(session.timer);
    this.login=null;
    const state=await this.check();
    if(state.state==='signed-out'&&!this.login) this.set('signed-out','Claude Code attend encore la connexion au compte. Tu peux réessayer.');
  }

  async openLogin() {
    if(this.login?.url) await this.openExternal(this.login.url);
  }

  submitCode(code) {
    const child=this.login?.child;
    if(!this.login?.needsCode||!child?.stdin.writable||typeof code!=='string'||!/^[A-Za-z0-9._~+%\/=\x23-]{1,2048}$/.test(code.trim())) {
      throw new Error('Copie le code affiché par Claude dans le navigateur.');
    }
    child.stdin.write(code.trim()+'\n');
  }

  cancel(announce=true) {
    const session=this.login;
    if(!session) return this.snapshot();
    this.login=null;
    clearTimeout(session.timer);
    session.child?.kill();
    return announce?this.set('signed-out'):this.snapshot();
  }
}
