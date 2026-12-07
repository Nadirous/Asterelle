import { createCipheriv, createDecipheriv, randomBytes, randomUUID } from 'node:crypto';
import { createServer } from 'node:http';
import { networkInterfaces } from 'node:os';
import { validatePath } from './vault.mjs';

const token=/^[a-f0-9-]{36}$/i;
const revision=/^[a-f0-9]{64}$/i;
const bodyLimit=5_800_000;
export const shareRoles={reader:'Lecture',editor:'Modification'};
const known=(value,key)=>Object.hasOwn(value,key);
const stamp=()=>Date.now();
const privateHost=value=>/^(?:127\.0\.0\.1|10\.\d{1,3}\.\d{1,3}\.\d{1,3}|192\.168\.\d{1,3}\.\d{1,3}|172\.(?:1[6-9]|2\d|3[01])\.\d{1,3}\.\d{1,3})$/.test(value);
const address=(host,port,id)=>'http://'+host+':'+port+'/asterelle-partage/'+id;

export function shareAddresses() {
  return [...new Set(['127.0.0.1',...Object.values(networkInterfaces()).flat().filter(row=>row?.family==='IPv4'&&privateHost(row.address)).map(row=>row.address)])];
}

function protect(key,value,context) {
  const nonce=randomBytes(12),cipher=createCipheriv('aes-256-gcm',key,nonce);
  cipher.setAAD(Buffer.from(context));
  const encrypted=Buffer.concat([cipher.update(JSON.stringify(value),'utf8'),cipher.final()]);
  return {n:nonce.toString('base64url'),t:cipher.getAuthTag().toString('base64url'),d:encrypted.toString('base64url')};
}

function reveal(key,box,context) {
  if(!box||typeof box.n!=='string'||typeof box.t!=='string'||typeof box.d!=='string'||box.n.length!==16||box.t.length!==22||
    box.d.length>bodyLimit) throw new Error('Données de partage invalides.');
  const nonce=Buffer.from(box.n,'base64url'),tag=Buffer.from(box.t,'base64url');
  const decipher=createDecipheriv('aes-256-gcm',key,nonce);
  decipher.setAAD(Buffer.from(context));decipher.setAuthTag(tag);
  return JSON.parse(Buffer.concat([decipher.update(Buffer.from(box.d,'base64url')),decipher.final()]).toString('utf8'));
}

async function jsonBody(request) {
  let length=0;
  const chunks=[];
  for await(const part of request) {
    length+=part.length;
    if(length>bodyLimit) throw new Error('Message trop volumineux.');
    chunks.push(part);
  }
  return JSON.parse(Buffer.concat(chunks).toString('utf8'));
}

const result=(response,code,document)=>{
  response.writeHead(code,{'Content-Type':'application/json; charset=utf-8','Cache-Control':'no-store','X-Content-Type-Options':'nosniff'});
  response.end(JSON.stringify(document));
};
const interval=60_000;

export class TeamSharing {
  constructor() {this.servers=new Map();this.invitations=new Map();this.guests=new Map();}

  async server(host) {
    if(!shareAddresses().includes(host)) throw new Error('Choisis une adresse privée de cet ordinateur.');
    if(this.servers.has(host)) return this.servers.get(host);
    const pending=new Promise((resolve,reject)=>{
      const server=createServer({requestTimeout:20_000,headersTimeout:10_000},(request,response)=>{
        void this.route(request,response).catch(()=>{if(!response.headersSent&&!response.destroyed) result(response,400,{error:'Message refusé.'});});
      });
      server.maxConnections=16;
      server.once('error',reject);server.listen(0,host,()=>resolve(server));
    });
    this.servers.set(host,pending);
    try {return await pending;} catch(error) {this.servers.delete(host);throw error;}
  }

  async invite(scope,{host,role,title,expires},accept=()=>true) {
    const now=stamp(),until=new Date(expires).getTime();
    if(!known(shareRoles,role)||!Number.isFinite(until)||until<=now||until-now>30*86400_000) throw new Error('Choisis un rôle et une fin dans les 30 prochains jours.');
    if(typeof title!=='string'||!title.trim()||title.length>110) throw new Error('Donne un nom à l’invitation.');
    for(const [id,entry] of this.invitations) if(entry.expires<now) this.invitations.delete(id);
    if(this.invitations.size>=35) throw new Error('Retire une invitation avant d’en créer une nouvelle.');
    const server=await this.server(host),id=randomUUID(),key=randomBytes(32);
    const entry={id,key,scope,expires:until,role,title:title.trim(),accept,requests:new Map()};
    entry.url=address(host,server.address().port,id);
    this.invitations.set(id,entry);
    const invitation={version:1,id,url:entry.url,expires:until,role,title:entry.title,key:key.toString('base64url')};
    return {invitation,summary:this.info(entry)};
  }

  info(entry) {return {id:entry.id,title:entry.title,role:entry.role,expires:entry.expires};}
  list(scope) {return [...this.invitations.values()].filter(entry=>entry.scope.folder===scope.folder&&entry.scope.target===scope.target).map(entry=>this.info(entry));}
  revoke(scope,id) {
    const entry=this.invitations.get(id);
    if(entry?.scope.target!==scope.target||entry.scope.folder!==scope.folder) return false;
    return this.invitations.delete(id);
  }

  async route(request,response) {
    const id=request.url?.match(/^\/asterelle-partage\/([a-f0-9-]{36})$/i)?.[1];
    if(request.method!=='POST'||!id||request.headers['content-type']!=='application/json') {result(response,404,{error:'Partage indisponible.'});return;}
    const entry=this.invitations.get(id);
    if(!entry||!entry.accept()) {result(response,404,{error:'Partage indisponible.'});return;}
    const box=await jsonBody(request);
    let command;
    try {command=reveal(entry.key,box,'ask:'+id);} catch {result(response,403,{error:'Accès refusé.'});return;}
    const now=stamp();
    if(!token.test(command?.request)||!Number.isFinite(command.time)||Math.abs(command.time-now)>5*interval) {result(response,403,{error:'Message périmé.'});return;}
    for(const [key,time] of entry.requests) if(time<now-10*interval) entry.requests.delete(key);
    if(entry.requests.has(command.request)||entry.requests.size>=300) {result(response,429,{error:'Message déjà reçu ou limite atteinte.'});return;}
    entry.requests.set(command.request,now);
    let data;
    try {
      if(entry.expires<=now) throw new Error('L’invitation a expiré.');
      data={ok:true,data:await this.command(entry,command)};
    } catch (error) {data={ok:false,error:String(error.message||'Action non disponible.').slice(0,320)};}
    result(response,200,protect(entry.key,data,'answer:'+id+':'+command.request));
  }

  async command(entry,command) {
    const {scope}=entry;
    const {target,folder}=scope;
    const snapshot=await target.snapshot();
    if(!entry.accept()) throw new Error('Partage indisponible.');
    const records=snapshot.notes.filter(note=>note.path.startsWith(folder+'/'));
    if(command.kind==='list') return {title:entry.title,role:entry.role,expires:entry.expires,notes:records.slice(0,300).map(note=>({path:note.path.slice(folder.length+1),rev:note.rev}))};
    if(!['read','save'].includes(command.kind)) throw new Error('Action non disponible.');
    const relative=validatePath(command.path);
    const path=folder+'/'+relative;
    const note=records.find(note=>note.path===path);
    if(!note) throw new Error('Cette note ne fait pas partie du partage.');
    if(command.kind==='read') return {path:relative,rev:note.rev,text:note.text};
    if(entry.role!=='editor') throw new Error('Cette invitation donne un accès en lecture.');
    if(typeof command.text!=='string'||Buffer.byteLength(command.text)>3_950_000||typeof command.rev!=='string'||!revision.test(command.rev)) throw new Error('La note est invalide ou trop volumineuse.');
    if(command.rev!==note.rev) throw new Error('La note a changé depuis son ouverture.');
    const saved=await target.save(path,command.text,command.rev);
    if(saved.conflict) throw new Error('La note a changé depuis son ouverture.');
    return {rev:saved.rev,path:relative,text:command.text};
  }

  async join(invite) {
    if(!invite||invite.version!==1||typeof invite.id!=='string'||!token.test(invite.id)||typeof invite.key!=='string'||! /^[a-zA-Z0-9_-]{43}$/.test(invite.key)||
      !Number.isFinite(invite.expires)||invite.expires<=stamp()) throw new Error('Ce fichier d’invitation est invalide ou expiré.');
    let url;
    try {url=new URL(invite.url);} catch {throw new Error('L’adresse du partage est invalide.');}
    if(url.protocol!=='http:'||!privateHost(url.hostname)||!url.port||url.username||url.password||url.search||url.hash||
      url.pathname!=='/asterelle-partage/'+invite.id) throw new Error('Choisis un partage sur le réseau privé.');
    const guest={id:invite.id,url:url.href,key:Buffer.from(invite.key,'base64url')};
    const list=await this.call(guest,'list',{});
    const handle=randomUUID();
    this.guests.set(handle,guest);
    return {handle,...list};
  }

  async remote(handle,kind,value={}) {
    const guest=this.guests.get(handle);
    if(!guest||!['list','read','save'].includes(kind)) throw new Error('Ouvre d’abord une invitation.');
    return this.call(guest,kind,value);
  }

  async call(guest,kind,value) {
    const request=randomUUID();
    const body=protect(guest.key,{kind,request,time:stamp(),path:value?.path,rev:value?.rev,text:value?.text},'ask:'+guest.id);
    const response=await fetch(guest.url,{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(body),
      redirect:'error',signal:AbortSignal.timeout(15_000)}).catch(()=>{throw new Error('L’ordinateur qui partage le dossier n’est pas joignable.');});
    if(!response.ok) throw new Error('Ce partage n’est plus disponible.');
    const message=reveal(guest.key,await response.json(),'answer:'+guest.id+':'+request);
    if(!message.ok) throw new Error(message.error);
    return message.data;
  }

  shutdown() {
    this.guests.clear();this.invitations.clear();
    for(const server of this.servers.values()) void server.then(value=>{value.closeAllConnections();value.close();}).catch(()=>{});
    this.servers.clear();
  }
}
