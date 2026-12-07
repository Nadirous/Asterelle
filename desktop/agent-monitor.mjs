import { createServer } from 'node:http';
import { createHash,randomBytes,timingSafeEqual } from 'node:crypto';
import { mkdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { AgentActivity,monitoredEvents } from './agent-state.mjs';
import { atomicWrite } from './vault.mjs';

const route='/claude-code/events';
const payloadLimit=2_000_000;
const address='127.0.0.1';

export function observerHooks(port,token) {
  const descriptor={type:'http',url:'http://'+address+':'+port+route,timeout:2,headers:{Authorization:'Bearer '+token}};
  return {hooks:Object.fromEntries(monitoredEvents.map(event=>[event,[{hooks:[descriptor]}]]))};
}

export function startAgentReceiver({port=0,token,accept}) {
  const authorization=Buffer.from('Bearer '+token);
  const server=createServer({maxHeaderSize:8192,requestTimeout:3000,headersTimeout:3000,keepAliveTimeout:1200},(request,response)=>{
    const auth=Buffer.from(request.headers.authorization||'');
    const allowed=request.method==='POST' && request.url===route && !request.headers.origin &&
      auth.length===authorization.length && timingSafeEqual(auth,authorization);
    if (!allowed) {
      request.resume();
      response.writeHead(404,{'Connection':'close'}).end();
      return;
    }
    let bytes=0;
    let chunks=[];
    request.on('data',chunk=>{
      bytes+=chunk.length;
      if(bytes<=payloadLimit) chunks.push(chunk);
      else chunks=[];
    });
    request.on('error',()=>response.destroy());
    request.on('end',()=>{
      if (bytes<=payloadLimit) {
        try {
          const object=JSON.parse(Buffer.concat(chunks).toString('utf8'));
          accept(object);
        } catch { /* le flux d’observation ne rend aucun verdict à Claude Code */ }
      }
      response.writeHead(204).end();
    });
  });
  server.maxConnections=36;
  server.setTimeout(3000,socket=>socket.destroy());
  return new Promise((resolve,reject)=>{
    server.once('error',reject);
    server.listen(port,address,()=>{
      server.off('error',reject);
      resolve(server);
    });
  });
}

function commandFor(folder,platform) {
  // L'interface Windows affiche la variante PowerShell. L'autre variante cible POSIX.
  const quoted=platform==='win32' ? folder.replaceAll("'","''") : folder.replaceAll("'","'\\''");
  return "claude --plugin-dir '"+quoted+"'";
}

export class AgentMonitor {
  constructor(directory,changed) {
    this.directory=join(directory,'Coworking');
    this.configFile=join(this.directory,'liaison.json');
    this.plugin=join(this.directory,'asterelle-observer');
    this.activity=new AgentActivity();
    this.changed=changed;
    this.queue=Promise.resolve();
    this.state='off';
    this.config=null;
  }

  enqueue(callback) {
    const next=this.queue.then(callback);
    this.queue=next.catch(()=>{});
    return next;
  }

  snapshot() {
    return {
      state:this.state,
      canConnect:true,
      terminal:process.platform==='win32'?'PowerShell':'Terminal',
      command:this.state==='listening' ? commandFor(this.plugin,process.platform) : '',
      sessions:this.activity.snapshot(),
    };
  }

  signal() {
    if(this.notification) return;
    this.notification=setTimeout(()=>{
      this.notification=null;
      this.changed(this.snapshot());
    },60);
    this.notification.unref();
  }

  restore() {
    return this.enqueue(async()=>{
      try {
        const config=JSON.parse(await readFile(this.configFile,'utf8'));
        if(!config || !/^[a-f0-9]{64}$/.test(config.token) || !Number.isInteger(config.port) || config.port<1 || config.port>65535) return;
        this.config=config;
        if(config.enabled) await this.start(false);
      } catch(error) {
        if(error.code!=='ENOENT') {this.state='error';this.signal();}
      }
    });
  }

  connect() {
    return this.enqueue(async()=>{
      if(this.state==='listening') return this.snapshot();
      if(this.config?.enabled===false) this.activity=new AgentActivity();
      return this.start(true);
    });
  }

  async start(retry) {
    let candidate=this.config || {token:randomBytes(32).toString('hex'),port:0};
    const receive=event=>{
      let projectId='';
      if(typeof event?.cwd==='string'&&event.cwd) {
        const path=join(event.cwd,'.');
        projectId=createHash('sha256').update(process.platform==='win32'?path.toLowerCase():path).digest('hex');
      }
      if(this.activity.accept(event,Date.now(),projectId)) this.signal();
    };
    try {
      try {
        this.server=await startAgentReceiver({port:candidate.port,token:candidate.token,accept:receive});
      } catch (error) {
        if(!retry || error.code!=='EADDRINUSE') throw error;
        candidate={token:randomBytes(32).toString('hex'),port:0};
        this.server=await startAgentReceiver({port:0,token:candidate.token,accept:receive});
      }
      this.server.on('error',()=>{
        this.shutdown();
        this.state='error';
        this.signal();
      });
      const {port}=this.server.address();
      this.config={token:candidate.token,port,enabled:true};
      const meta=join(this.plugin,'.claude-plugin');
      const hooks=join(this.plugin,'hooks');
      await Promise.all([mkdir(meta,{recursive:true}),mkdir(hooks,{recursive:true})]);
      await Promise.all([
        atomicWrite(join(meta,'plugin.json'),JSON.stringify({
          name:'asterelle-observer',description:'Envoie à Asterelle les événements locaux du coworking.',version:'1.0.0',
        },null,2)),
        atomicWrite(join(hooks,'hooks.json'),JSON.stringify(observerHooks(port,candidate.token),null,2)),
      ]);
      await atomicWrite(this.configFile,JSON.stringify(this.config));
      this.state='listening';
    } catch {
      this.shutdown();
      this.state='error';
    }
    this.signal();
    return this.snapshot();
  }

  stop() {
    return this.enqueue(async()=>{
      if(this.config) {
        const disabled={...this.config,enabled:false};
        await atomicWrite(this.configFile,JSON.stringify(disabled));
        this.config=disabled;
      }
      this.shutdown();
      this.activity.closeActive();
      this.state='off';
      this.signal();
      return this.snapshot();
    });
  }

  shutdown() {
    if(this.notification) clearTimeout(this.notification);
    this.notification=null;
    this.server?.close();
    this.server?.closeAllConnections();
    this.server=null;
  }
}
