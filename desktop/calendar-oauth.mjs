import { createHash, randomBytes, timingSafeEqual } from 'node:crypto';
import { createServer } from 'node:http';

const consent='https://accounts.google.com/o/oauth2/v2/auth';
const endpoint='https://oauth2.googleapis.com/token';
const eventsApi='https://www.googleapis.com/calendar/v3/calendars/primary/events';
const scope='https://www.googleapis.com/auth/calendar.events.readonly';
const stamp=()=>Date.now();
const opaque=()=>randomBytes(32).toString('base64url');
const isoDay=/^\d{4}-\d{2}-\d{2}$/;
const same=(left,right)=>typeof left==='string'&&Buffer.byteLength(left)===Buffer.byteLength(right)&&timingSafeEqual(Buffer.from(left),Buffer.from(right));
const limit=value=>typeof value==='string'?value.slice(0,240):'';

export function desktopCalendarClient(source) {
  const configured=source?.installed;
  if(!configured||typeof configured.client_id!=='string'||!/^[-a-zA-Z0-9]+\.apps\.googleusercontent\.com$/.test(configured.client_id)||
    typeof configured.client_secret!=='string'||configured.client_secret.length<5||configured.client_secret.length>200) {
    throw new Error('Choisis le fichier OAuth JSON d’un client Google de type Application de bureau.');
  }
  return {clientId:configured.client_id,clientSecret:configured.client_secret};
}

export class CalendarOAuth {
  constructor({openExternal,readCredentials,saveCredentials,request=fetch}) {
    Object.assign(this,{openExternal,readCredentials,saveCredentials,request});
    this.pending=null;this.failure='';
  }

  status() {
    const stored=this.readCredentials();
    return {linked:!!stored?.refresh,authorized:!!stored?.refresh,connecting:!!this.pending,expires:stored?.expires||0,failure:this.failure};
  }

  async approve(config) {
    const client=desktopCalendarClient(config);
    if(this.pending) throw new Error('Une autorisation est déjà en cours.');
    const state=opaque(),verifier=opaque(),challenge=createHash('sha256').update(verifier).digest('base64url');
    const flow={client,state,verifier,server:null,timer:null,used:false};
    this.pending=flow;this.failure='';
    const server=flow.server=createServer((request,response)=>{
      void this.callback(flow,request,response).catch(error=>{
        this.failure=limit(error.message);if(!response.headersSent) {response.writeHead(400,{'Content-Type':'text/plain; charset=utf-8'});response.end('Autorisation Google Agenda interrompue.');}
        this.end(flow);
      });
    });
    try {
      await new Promise((resolve,reject)=>{server.once('error',reject);server.listen(0,'127.0.0.1',resolve);});
      flow.redirect='http://127.0.0.1:'+server.address().port+'/asterelle-agenda';
      flow.timer=setTimeout(()=>{if(this.pending===flow) {this.failure='L’autorisation a expiré.';this.end(flow);}},5*60_000);
      flow.timer.unref?.();
      const params={client_id:client.clientId,redirect_uri:flow.redirect,response_type:'code',scope,access_type:'offline',
        prompt:'consent',state,code_challenge:challenge,code_challenge_method:'S256'};
      await this.openExternal(consent+'?'+new URLSearchParams(params));
      return this.status();
    } catch(error) {this.end(flow);throw error;}
  }

  end(flow=this.pending) {
    if(!flow) return;
    clearTimeout(flow.timer);flow.server?.close();
    if(this.pending===flow) this.pending=null;
  }

  async callback(flow,request,response) {
    const url=new URL(request.url,'http://127.0.0.1');
    if(this.pending!==flow||flow.used||request.method!=='GET'||url.pathname!=='/asterelle-agenda'||!same(url.searchParams.get('state'),flow.state)) {
      response.writeHead(404,{'Content-Type':'text/plain'});response.end('Route inconnue.');return;
    }
    const code=url.searchParams.get('code');
    if(!code||code.length>1500) throw new Error('L’autorisation Google n’a pas été accordée.');
    flow.used=true;
    const result=await this.token({grant_type:'authorization_code',code,code_verifier:flow.verifier,redirect_uri:flow.redirect},flow.client);
    if(this.pending!==flow) throw new Error('Cette liaison a été annulée.');
    const refresh=result.refresh_token;
    if(typeof refresh!=='string'||!refresh) throw new Error('Google n’a pas fourni l’autorisation renouvelable.');
    await this.saveCredentials({...flow.client,refresh,access:result.access_token,expires:stamp()+1000*result.expires_in});
    response.writeHead(200,{'Content-Type':'text/plain; charset=utf-8','Cache-Control':'no-store','Content-Security-Policy':"default-src 'none'"});
    response.end('Google Agenda est relié. Tu peux revenir dans Asterelle.');
    this.end(flow);
  }

  async token(fields,client) {
    const response=await this.request(endpoint,{method:'POST',body:new URLSearchParams({...fields,client_id:client.clientId,client_secret:client.clientSecret}),
      headers:{'Content-Type':'application/x-www-form-urlencoded'},signal:AbortSignal.timeout(15_000),redirect:'error'});
    if(!response.ok) throw new Error('Google n’a pas renouvelé l’autorisation. Relie à nouveau ton compte.');
    const result=await response.json();
    if(typeof result.access_token!=='string'||!Number.isFinite(result.expires_in)||result.expires_in<=0) throw new Error('La réponse de Google Agenda est incomplète.');
    return result;
  }

  async refresh(entry) {
    if(this.renewal) return this.renewal;
    this.renewal=(async()=>{
      const result=await this.token({grant_type:'refresh_token',refresh_token:entry.refresh},entry);
      if(this.readCredentials()?.refresh!==entry.refresh) throw new Error('La liaison a changé.');
      const updated={...entry,access:result.access_token,refresh:result.refresh_token||entry.refresh,expires:stamp()+1000*result.expires_in};
      await this.saveCredentials(updated);
      return updated;
    })();
    try {return await this.renewal;} finally {this.renewal=null;}
  }

  async list(day) {
    let entry=this.readCredentials();
    if(!entry?.refresh) throw new Error('Relie Google Agenda avant de consulter les événements.');
    if(!isoDay.test(day)||!Number.isFinite(Date.parse(day+'T00:00:00Z'))) throw new Error('Choisis une date d’agenda.');
    if(!entry.access||entry.expires<stamp()+60_000) entry=await this.refresh(entry);
    const start=new Date(day+'T00:00:00Z'),end=new Date(start.getTime()+32*86400_000);
    const query=new URLSearchParams({timeMin:start.toISOString(),timeMax:end.toISOString(),singleEvents:'true',orderBy:'startTime',maxResults:'250'});
    const fetchEvents=access=>this.request(eventsApi+'?'+query,{headers:{Authorization:'Bearer '+access},signal:AbortSignal.timeout(15_000),redirect:'error'});
    let response=await fetchEvents(entry.access);
    if(response.status===401) {entry=await this.refresh(entry);response=await fetchEvents(entry.access);}
    if(!response.ok) throw new Error('Google Agenda ne répond pas pour cette période.');
    const data=await response.json();
    return (Array.isArray(data.items)?data.items:[]).slice(0,250).flatMap(row=>{
      if(row.status==='cancelled') return [];
      const title=limit(row.summary)||'Rendez-vous Google Agenda',uid='google:'+limit(row.id);
      if(isoDay.test(row.start?.date)) return [{day:row.start.date,time:'',title,uid,duration:0}];
      const begins=Date.parse(row.start?.dateTime),ends=Date.parse(row.end?.dateTime);
      if(!Number.isFinite(begins)) return [];
      const iso=new Date(begins).toISOString(),duration=Number.isFinite(ends)?Math.max(0,Math.min(1440,Math.round((ends-begins)/60_000))):0;
      return [{day:iso.slice(0,10),time:iso.slice(11,16),zone:'UTC',duration,title,uid,category:'Google Agenda'}];
    });
  }

  async disconnect() {this.end();this.failure='';await this.saveCredentials(null);}
}
