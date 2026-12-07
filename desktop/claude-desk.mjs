import { randomUUID } from 'node:crypto';
import { realpath, stat } from 'node:fs/promises';
import { basename } from 'node:path';
import { PassThrough } from 'node:stream';
import { query } from '@anthropic-ai/claude-agent-sdk';
import { claudeProfiles, defaultClaudeOptions, validClaudeOptions } from './claude-options.mjs';
import { findClaude } from './claude-connection.mjs';

const limit=48_000;
const deny=(message='Autorisation refusée dans Asterelle.')=>({behavior:'deny',message});

function outputError(problem) {
  const text=typeof problem==='string'?problem:String(problem?.message||'');
  if(/API[_ ]key|not logged in|authentication|oauth|unauthenticated|401|invalid bearer/i.test(text)) {
    return 'Connecte ton compte depuis le panneau Claude Code, puis renvoie ta consigne.';
  }
  if(/rate[_ -]limit|quota|too many requests|\b429\b/i.test(text)) return 'Claude Code indique que la limite d’utilisation est atteinte.';
  if(/connection|network|ECONN|ENOTFOUND|fetch|timed? out/i.test(text)) return 'Claude Code ne répond pas. Vérifie la connexion et réessaie.';
  return 'Claude Code a interrompu la session. Vérifie qu’il fonctionne dans ton terminal, puis réessaie.';
}

export class ClaudeDesk {
  constructor(monitor,changed,{openQuery=query,executable=findClaude}={}) {
    this.monitor=monitor;
    this.changed=changed;
    this.openQuery=openQuery;
    this.executable=executable;
    this.messages=[];
    this.requests=new Map();
    this.state='ready';
    this.error='';
    this.costUsd=null;
    this.revision=0;
  }

  snapshot() {
    return {revision:this.revision,folder:this.folder||'',project:this.folder?basename(this.folder):'',sessionId:this.run?.id||'',
      state:this.state,error:this.error,costUsd:this.costUsd,options:this.run?.options||null,messages:this.messages.map(message=>({...message})),
      requests:[...this.requests.values()].map(({id,tool,description,details})=>({id,tool,description,details}))};
  }

  signal() {
    this.revision++;
    if(this.notification) return;
    this.notification=setTimeout(()=>{
      this.notification=null;
      this.changed(this.snapshot());
    },55);
    this.notification.unref();
  }

  get busy() {return ['starting','working','stopping'].includes(this.state);}

  async choose(directory,isCurrent) {
    if(this.busy) throw new Error('Interromps la mission avant de changer de dossier.');
    const folder=await realpath(directory);
    if(!(await stat(folder)).isDirectory()) throw new Error('Choisis le dossier de ton projet.');
    if(isCurrent&&(!isCurrent()||folder!==directory)) throw new Error('Le coffre actif a changé.');
    if(this.busy) throw new Error('Une mission vient de démarrer.');
    if(folder!==this.folder) {
      this.close();
      this.folder=folder;
    }
    this.signal();
    return this.snapshot();
  }

  append(role,text) {
    const entry={id:randomUUID(),role,text:text.slice(0,limit)};
    this.messages.push(entry);
    if(this.messages.length>48) this.messages.shift();
    return entry;
  }

  async send(text,options=defaultClaudeOptions) {
    if(typeof text!=='string'||!text.trim()||text.length>12_000) throw new Error('Écris une consigne de 12 000 caractères maximum.');
    if(!this.folder) throw new Error('Choisis d’abord le dossier du projet.');
    if(this.busy) throw new Error('Attends la réponse de Claude Code ou interromps la mission.');
    if(!validClaudeOptions(options)) throw new Error('Choisis un budget entre 0,05 et 10 USD pour la session.');
    if(!this.run) this.costUsd=null;
    const run=this.run||{id:randomUUID(),input:new PassThrough({objectMode:true}),options:{...options}};
    this.run=run;
    this.error='';
    this.state=run.query?'working':'starting';
    const turn=this.append('user',text.trim());
    run.draft=null;
    run.replied=false;
    this.signal();
    if(!run.query) {
      try {
        const executable=await this.executable();
        if(this.run!==run) return this.snapshot();
        const status=await this.monitor.connect();
        if(this.run!==run) return this.snapshot();
        if(status.state!=='listening') throw new Error('La liaison avec le coworking est indisponible. Réessaie dans un instant.');
        const {model,maxTurns}=claudeProfiles[run.options.profile];
        run.query=this.openQuery({prompt:run.input,options:{
          cwd:this.folder,sessionId:run.id,pathToClaudeCodeExecutable:executable,
          model,maxTurns,maxBudgetUsd:run.options.budget,disallowedTools:run.options.team?[]:['Agent','Task','TeamCreate'],
          plugins:[{type:'local',path:this.monitor.plugin}],permissionMode:'default',
          systemPrompt:{type:'preset',preset:'claude_code'},includePartialMessages:true,persistSession:false,
          env:{...process.env,CLAUDE_CODE_DISABLE_BACKGROUND_TASKS:'1'},
          canUseTool:(tool,input,options)=>this.permission(run,tool,input,options),
        }});
        void this.read(run);
        this.state='working';
      } catch(error) {
        if(this.run!==run) return this.snapshot();
        this.messages=this.messages.filter(message=>message!==turn);
        this.finishRun(run,'error');
        this.error=error.message;
        this.signal();
        throw error;
      }
    }
    run.input.write({type:'user',session_id:run.id,message:{role:'user',content:turn.text},parent_tool_use_id:null});
    this.signal();
    return this.snapshot();
  }

  async read(run) {
    try {
      for await(const message of run.query) {
        if(this.run!==run) return;
        this.receive(run,message);
      }
      if(this.run===run) {
        const unexpected=this.state!=='ready'&&this.state!=='stopping';
        this.finishRun(run,unexpected?'error':'ready');
        if(unexpected) this.error=outputError();
      }
    } catch(error) {
      if(this.run!==run) return;
      const interrupted=this.state==='stopping';
      this.finishRun(run,interrupted?'ready':'error');
      if(!interrupted) this.error=outputError(error);
    } finally { this.signal(); }
  }

  receive(run,message) {
    if(message.type==='stream_event'&&!message.parent_tool_use_id) {
      const {event}=message;
      if(event.type==='message_start') run.draft=null;
      if(event.type==='content_block_delta'&&event.delta.type==='text_delta'&&event.delta.text) {
        if(!run.draft) run.draft=this.append('assistant','');
        run.draft.text=(run.draft.text+event.delta.text).slice(0,limit);
        run.replied=true;
      }
    } else if(message.type==='assistant'&&!message.parent_tool_use_id) {
      const value=message.message.content.filter(block=>block.type==='text').map(block=>block.text).join('\n\n');
      if(value) {
        if(run.draft) run.draft.text=value.slice(0,limit);
        else this.append('assistant',value);
        run.replied=true;
      }
      run.draft=null;
      if(message.error) this.error=outputError(message.error);
    } else if(message.type==='result') {
      clearTimeout(run.interruptTimer);
      if(Number.isFinite(message.total_cost_usd)) this.costUsd=message.total_cost_usd;
      this.denyAll('La mission est terminée.');
      if(this.state==='stopping') this.state='ready';
      else if(message.is_error) {
        if(message.subtype==='error_max_budget_usd') this.error='Budget estimé atteint. La session s’est arrêtée.';
        else if(message.subtype==='error_max_turns') this.error='Limite d’étapes atteinte. La session s’est arrêtée.';
        else this.error||=outputError([message.result,...(message.errors||[])].filter(Boolean).join(' '));
        this.finishRun(run,'error');
      } else {
        if(!run.replied&&message.result) this.append('assistant',message.result);
        this.state='ready';
      }
    } else return;
    this.signal();
  }

  permission(run,tool,input,{signal,blockedPath,description}={}) {
    if(this.run!==run||!this.busy||this.state==='stopping'||signal?.aborted) return deny('La mission est interrompue.');
    const details=JSON.stringify(blockedPath?{...input,blockedPath}:input,null,2);
    if(!details||details.length>120_000||this.requests.size>=12) return deny('La demande dépasse la capacité d’affichage d’Asterelle.');
    return new Promise(resolve=>{
      const id=randomUUID();
      const finish=value=>{
        this.requests.delete(id);
        signal?.removeEventListener('abort',cancel);
        resolve(value);
        this.signal();
      };
      const cancel=()=>finish(deny('Demande retirée par Claude Code.'));
      this.requests.set(id,{id,tool,description:description||'',details,finish,input});
      signal?.addEventListener('abort',cancel,{once:true});
      this.signal();
    });
  }

  decide(id,allow) {
    const request=this.requests.get(id);
    if(!request||typeof allow!=='boolean') throw new Error('Cette demande a déjà été traitée.');
    request.finish(allow?{behavior:'allow',updatedInput:request.input}:deny());
    return this.snapshot();
  }

  denyAll(message) {
    for(const request of this.requests.values()) request.finish(deny(message));
  }

  async interrupt() {
    const run=this.run;
    if(!run||!this.busy||this.state==='stopping') return this.snapshot();
    this.state='stopping';
    this.denyAll('Mission interrompue dans Asterelle.');
    this.signal();
    if(!run.query) this.finishRun(run,'ready');
    else {
      // Si le client local cesse de répondre, fermer le processus au lieu de laisser la mission tourner.
      run.interruptTimer=setTimeout(()=>{
        if(this.run===run&&this.state==='stopping') this.finishRun(run,'ready');
        this.signal();
      },5000);
      run.interruptTimer.unref();
      void Promise.resolve(run.query.interrupt()).catch(()=>{
        if(this.run===run&&this.state==='stopping') this.finishRun(run,'ready');
        this.signal();
      });
    }
    return this.snapshot();
  }

  finishRun(run,state) {
    this.run=null;
    clearTimeout(run.interruptTimer);
    this.denyAll('La session Claude Code est fermée.');
    run.input.end();
    run.query?.close();
    this.state=state;
  }

  close() {
    if(this.run) this.finishRun(this.run,'ready');
    this.messages=[];
    this.error='';
    this.costUsd=null;
    this.state='ready';
    this.signal();
    return this.snapshot();
  }
}
