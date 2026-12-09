import { createHash,randomBytes,randomUUID } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { atomicWrite } from './vault.mjs';
import { maxLuauSource,robloxModuleName,robloxPlaceId,robloxVersionName } from './roblox-project.mjs';

const liveFor=14_000;
const routes=new Set(['/asterelle/v1/ping','/asterelle/v1/take','/asterelle/v1/result']);
const uuid=value=>typeof value==='string'&&/^[a-f0-9-]{36}$/i.test(value);
const scopeId=({root,path,place})=>createHash('sha256').update(JSON.stringify([root,path,place])).digest('hex');
const safeText=(value,limit)=>typeof value==='string'?value.replace(/[\p{Cc}\p{Cf}]/gu,' ').trim().slice(0,limit):'';
const auditKinds=new Set(['terrain','spawn','objects','legibility','rendering']);
const bounded=value=>typeof value==='number'&&Number.isFinite(value)&&Math.abs(value)<1e10?value:null;

function mapReport(payload,job,now) {
  const placeVersion=bounded(payload?.placeVersion);
  const rows=payload?.findings;
  const emptyTable=rows&&typeof rows==='object'&&Object.keys(rows).length===0;
  if(placeVersion===null||placeVersion<0||!Number.isInteger(placeVersion)||!Array.isArray(rows)&&!emptyTable) {
    throw new Error('Résultat du contrôle de la carte illisible.');
  }
  const origin=point=>Array.isArray(point)&&point.length===3&&point.every(value=>bounded(value)!==null)?point:null;
  const findings=(emptyTable?[]:rows).slice(0,18).filter(row=>auditKinds.has(row?.kind)).map(row=>({
    kind:row.kind,object:safeText(row.object,120),message:safeText(row.message,175),position:origin(row.position),
  }));
  const stats=Object.fromEntries(['objects','spawns','unanchored','triangles','calls','frameMs'].map(key=>[key,bounded(payload.stats?.[key])]));
  return {id:job.id,title:job.title,module:job.module,at:now,placeVersion,findings,stats,viewport:origin(payload.viewport),partial:payload.partial===true};
}

function scenarioReport(payload,job,at) {
  const {placeVersion,mode,checks:rawChecks,console:messages,consoleReady,commands,playerCount,platform}=payload??{};
  const checks=job.checks.length===0&&rawChecks&&typeof rawChecks==='object'&&Object.keys(rawChecks).length===0?[]:rawChecks;
  if(!Number.isSafeInteger(placeVersion)||placeVersion<0||!['edit','play'].includes(mode)||
    !Array.isArray(checks)||checks.length!==job.checks.length||checks.some(row=>typeof row?.found!=='boolean')) {
    throw new Error('Résultat du scénario Studio illisible.');
  }
  const steps=job.checks.map((check,index)=>({...check,found:checks[index].found,passed:checks[index].found!==check.absent}));
  let gameplay;
  if(job.replay) {
    if(mode!=='play'||!Number.isInteger(playerCount)||playerCount<job.replay.players||playerCount>100||platform!==job.replay.platform||
      !Array.isArray(commands)||commands.length!==job.replay.commands.length||commands.some(row=>typeof row?.passed!=='boolean')) {
      throw new Error('Résultat des commandes du joueur illisible.');
    }
    gameplay={platform,playerCount,steps:job.replay.commands.map((command,index)=>({...command,passed:commands[index].passed,
      detail:safeText(commands[index].detail,180)}))};
  }
  const logs=(Array.isArray(messages)?messages:[]).slice(0,12).filter(row=>['warning','error'].includes(row?.level))
    .map(row=>({level:row.level,text:safeText(row.text,260)})).filter(row=>row.text);
  return {id:job.id,scenario:job.scenario,title:job.title,at,placeVersion,mode,steps,
    passed:steps.every(step=>step.passed)&&(!gameplay||gameplay.steps.every(step=>step.passed)),consoleReady:consoleReady===true,logs,
    ...(gameplay&&{gameplay})};
}

export async function compileLuau(source) {
  const {LuauState}=await import('luau-web');
  const engine=await LuauState.createAsync();
  try {engine.loadstring(source,'=Asterelle',true);}
  finally {engine.destroy();}
}

export class RobloxBridge {
  constructor(historyFile,changed,{compile=compileLuau,now=Date.now}={}) {
    Object.assign(this,{historyFile,changed,compile,now});
    this.links=new Map();
    this.byToken=new Map();
    this.writes=Promise.resolve();
  }

  history() {
    this.loading??=readFile(this.historyFile,'utf8').then(json=>{
      const history=JSON.parse(json);
      if(!history||typeof history!=='object'||Array.isArray(history)) throw new Error('Le suivi des versions Studio est illisible.');
      return history;
    }).catch(error=>{if(error.code==='ENOENT') return {};throw error;});
    return this.loading;
  }

  async snapshot(scope) {
    const id=scopeId(scope);
    const history=await this.history();
    const last=history[id]||null;
    const audit=history[id+'-audit']||null;
    const scenario=history[id+'-scenario']||null;
    const scenarioHistory=Array.isArray(history[id+'-scenario-runs'])?history[id+'-scenario-runs']:(scenario?[scenario]:[]);
    const link=this.links.get(id);
    if(!link) return {state:'off',last,audit,scenario,scenarioHistory};
    return {state:link.client&&this.now()-link.seen<=liveFor?'paired':'waiting',code:this.server.address().port+'.'+link.token,
      studio:link.client?{place:link.place,universe:link.universe,name:link.name}:null,
      pending:link.pending?{id:link.pending.id,title:link.pending.title,kind:link.pending.kind,taken:!!link.pending.taken}:null,
      auditReady:link.auditReady===true,scenarioReady:link.scenarioReady===true,replayReady:link.replayReady===true,error:link.error,last,audit,scenario,scenarioHistory};
  }

  async getServer() {
    if(this.server) return this.server;
    this.startup??=new Promise((resolve,reject)=>{
      const server=createServer({maxHeaderSize:4096,requestTimeout:4500,headersTimeout:3000},(request,response)=>{
        void this.receive(request,response).catch(()=>this.respond(response,500,{error:'La liaison Asterelle n’a pas pu enregistrer ce résultat.'}));
      });
      server.maxConnections=24;
      server.setTimeout(5000,socket=>socket.destroy());
      server.once('error',reject);
      server.listen(0,'127.0.0.1',()=>{
        server.off('error',reject);
        this.server=server;
        this.check=setInterval(()=>{
          for(const link of this.links.values()) if(link.client&&this.now()-link.seen>liveFor&&!link.expired) {
            link.expired=true;this.changed(link.scope);
          }
        },3000);
        this.check.unref();
        resolve(server);
      });
    }).finally(()=>{this.startup=null;});
    return this.startup;
  }

  async start(scope) {
    if(robloxPlaceId(scope.place)!==scope.place) throw new Error('L’identifiant de la place de test est invalide.');
    await this.history();
    const id=scopeId(scope);
    await this.getServer();
    if(!this.links.has(id)) {
      if(this.links.size>=24) throw new Error('Déconnecte une place de test avant d’en relier une autre.');
      const token=randomBytes(32).toString('hex');
      const link={scope,token,error:'',seen:0,client:null,pending:null};
      this.links.set(id,link);
      this.byToken.set(token,link);
    }
    return this.snapshot(scope);
  }

  stop(scope) {
    const id=scopeId(scope);
    const link=this.links.get(id);
    if(link) {this.byToken.delete(link.token);this.links.delete(id);}
    this.changed(scope);
    return this.snapshot(scope);
  }

  stopVault(root) {
    for(const {scope} of this.links.values()) if(scope.root===root) void this.stop(scope).catch(()=>{});
  }

  stopProject(root,path) {
    for(const {scope} of this.links.values()) if(scope.root===root&&scope.path===path) this.stop(scope);
  }

  async prepare(scope,{title,module,source}={}) {
    if(!robloxVersionName(title)||!robloxModuleName(module)||typeof source!=='string'||!source.trim()||source.length>maxLuauSource) {
      throw new Error('Vérifie le nom de version, le nom du module et le code Luau.');
    }
    const id=scopeId(scope);
    const link=this.links.get(id);
    if(!link?.client||this.now()-link.seen>liveFor) throw new Error('Relie d’abord la place de test depuis Studio.');
    if(link.checking||link.pending) throw new Error('Applique ou retire la version déjà en attente dans Studio.');
    link.checking=true;
    try {
      await this.compile(source);
      if(this.links.get(id)!==link) throw new Error('La liaison a changé. Relie de nouveau la place de test.');
      link.pending={id:randomUUID(),title:title.trim(),module,source,taken:false};
      link.error='';
    } catch(error) {
      link.error='Vérification Luau : '+String(error?.message||error).slice(0,500);
    } finally { link.checking=false; }
    this.changed(scope);
    return this.snapshot(scope);
  }

  async prepareAudit(scope,title) {
    if(!robloxVersionName(title)) throw new Error('Donne un nom à la carte ou à la zone à vérifier.');
    const id=scopeId(scope);
    const history=await this.history();
    const link=this.links.get(id);
    if(!link?.client||this.now()-link.seen>liveFor) throw new Error('Relie d’abord la place de test depuis Studio.');
    if(!link.auditReady) throw new Error('Mets à jour le plugin Asterelle dans Studio pour vérifier la carte.');
    if(link.checking||link.pending) throw new Error('Termine ou retire le travail déjà en attente dans Studio.');
    link.pending={id:randomUUID(),kind:'audit',title:title.trim(),module:history[id]?.title||'',taken:false};
    link.error='';
    this.changed(scope);
    return this.snapshot(scope);
  }

  async prepareScenario(scope,scenario) {
    if(!scenario||!scenario.studio?.length&&!scenario.replay?.commands.length) throw new Error('Ajoute des vérifications ou des commandes dans le carnet de scénarios.');
    const link=this.links.get(scopeId(scope));
    if(!link?.client||this.now()-link.seen>liveFor) throw new Error('Relie d’abord la place de test depuis Studio.');
    if(!link.scenarioReady) throw new Error('Mets à jour le plugin Asterelle dans Studio pour lancer le scénario.');
    if(scenario.replay&&!link.replayReady) throw new Error('Mets à jour le plugin Asterelle pour rejouer les commandes du joueur.');
    if(link.checking||link.pending) throw new Error('Termine ou retire le travail déjà en attente dans Studio.');
    link.pending={id:randomUUID(),kind:'scenario',title:scenario.name,scenario:scenario.id,
      checks:scenario.studio||[],replay:scenario.replay,taken:false};
    link.error='';
    this.changed(scope);
    return this.snapshot(scope);
  }

  withdraw(scope) {
    const link=this.links.get(scopeId(scope));
    if(!link?.pending) return this.snapshot(scope);
    if(link.pending.taken) throw new Error('Studio a déjà commencé ce travail. Attends son résultat.');
    link.pending=null;
    this.changed(scope);
    return this.snapshot(scope);
  }

  respond(response,status,body) {
    if(response.destroyed||response.headersSent) return;
    response.writeHead(status,{'Content-Type':'application/json; charset=utf-8','Cache-Control':'no-store','Connection':'close'}).end(JSON.stringify(body));
  }

  async receive(request,response) {
    const answer=(status,body)=>this.respond(response,status,body);
    const token=request.headers['x-asterelle-link'];
    const link=typeof token==='string'&&this.byToken.get(token);
    if(!link||request.headers.origin||request.method!=='POST'||!routes.has(request.url)) {
      request.resume();answer(404,{error:'Liaison introuvable. Recopie le code de la place.'});return;
    }
    let body;
    try {
      let bytes=0;
      const chunks=[];
      for await(const chunk of request) {
        bytes+=chunk.length;
        if(bytes>26_000) {answer(413,{error:'Signal Studio trop volumineux.'});return;}
        chunks.push(chunk);
      }
      body=JSON.parse(Buffer.concat(chunks).toString('utf8'));
    } catch {answer(400,{error:'Signal Studio illisible.'});return;}
    if(this.byToken.get(token)!==link) {answer(409,{error:'La liaison a été fermée.'});return;}
    if(body?.place!==link.scope.place||!uuid(body?.client)||robloxPlaceId(body?.universe)!==body?.universe) {
      answer(409,{error:'Cette place ne correspond pas à la place de test configurée dans Asterelle.'});return;
    }
    if(request.url==='/asterelle/v1/ping') {
      if(link.client&&link.client!==body.client) {
        answer(409,{error:'Un autre Studio utilise ce code. Redémarre la liaison pour changer de fenêtre.'});return;
      }
      const auditReady=body.audit===true;
      const scenarioReady=body.scenario===true;
      const replayReady=body.replay===true;
      const notify=!link.client||link.expired||link.auditReady!==auditReady||link.scenarioReady!==scenarioReady||link.replayReady!==replayReady;
      Object.assign(link,{client:body.client,place:body.place,universe:body.universe,name:safeText(body.name,90),seen:this.now(),expired:false,auditReady,scenarioReady,replayReady});
      if(notify) this.changed(link.scope);
      answer(200,{pending:link.pending?{id:link.pending.id,title:link.pending.title,kind:link.pending.kind}:null});return;
    }
    const activeScenarioResult=request.url==='/asterelle/v1/result'&&link.pending?.kind==='scenario'&&link.pending.taken;
    if(link.client!==body.client||!activeScenarioResult&&this.now()-link.seen>liveFor) {
      answer(409,{error:'Teste la liaison avec cette fenêtre de Studio avant de poursuivre.'});return;
    }
    const prepared=link.pending;
    if(request.url==='/asterelle/v1/result'&&link.receipt?.id===body.id&&link.receipt.ok===body.ok) {answer(200,{ok:true});return;}
    if(!prepared||prepared.id!==body.id) {answer(409,{error:'Cette version a changé dans l’atelier. Actualise la liaison.'});return;}
    if(request.url==='/asterelle/v1/take') {
      prepared.taken=true;
      link.seen=this.now();
      this.changed(link.scope);
      const {id,title,module,source,kind,checks,replay}=prepared;
      answer(200,{id,title,module,source,kind,checks,replay});return;
    }
    if(!prepared.taken||typeof body.ok!=='boolean') {answer(409,{error:'Aucun envoi correspondant pour ce résultat.'});return;}
    if(prepared.result&&prepared.result.ok!==body.ok) {answer(409,{error:'Un autre résultat a déjà été reçu pour cette version.'});return;}
    if(!prepared.result) {
      const ok=body.ok;
      const error=ok?'':safeText(body.error,500)||'Studio a refusé la version.';
      const key=scopeId(link.scope);
      const recordKey=['audit','scenario'].includes(prepared.kind)?key+'-'+prepared.kind:key;
      let value;
      if(ok) {
        try {
          value=prepared.kind==='audit'?mapReport(body.report,prepared,this.now()):
            prepared.kind==='scenario'?scenarioReport(body.report,prepared,this.now()):
            {id:prepared.id,title:prepared.title,module:prepared.module,at:this.now()};
        } catch(error) {answer(400,{error:error.message});return;}
      }
      const commit=(async()=>{
        if(ok) await this.record(recordKey,value,prepared.kind==='scenario');
        link.receipt={id:prepared.id,ok};
        link.seen=this.now();
        link.expired=false;
        link.error=error;
        if(link.pending===prepared) link.pending=null;
        this.changed(link.scope);
      })().catch(error=>{prepared.result=null;throw error;});
      prepared.result={ok,commit};
    }
    await prepared.result.commit;
    answer(200,{ok:true});
  }

  record(id,value,keepHistory=false) {
    const run=this.writes.then(async()=>{
      const history=await this.history();
      const next={...history,[id]:value};
      if(keepHistory) {
        const key=id+'-runs';
        const older=Array.isArray(history[key])?history[key]:(history[id]?[history[id]]:[]);
        next[key]=[value,...older.filter(run=>run?.id!==value.id)].slice(0,16);
      }
      await atomicWrite(this.historyFile,JSON.stringify(next));
      Object.assign(history,next);
    });
    this.writes=run.catch(()=>{});
    return run;
  }

  shutdown() {
    clearInterval(this.check);
    this.links.clear();this.byToken.clear();
    this.server?.close();this.server?.closeAllConnections();this.server=null;
  }
}
