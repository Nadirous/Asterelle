import { escapeHtml as e } from './model.mjs';
import { icon } from './icons.mjs';
import { store } from './storage.mjs';
import { claudeProfiles, defaultClaudeOptions, validClaudeOptions } from '../desktop/claude-options.mjs';
import './claude-panel.css';

const labels={ready:'Prêt',starting:'Ouverture de la session…',working:'Claude travaille',stopping:'Interruption…',error:'À vérifier'};
const initial={revision:-1,state:'ready',folder:'',project:'',sessionId:'',messages:[],requests:[],error:''};
const setupLabels={unknown:'Vérifie si Claude Code est prêt sur cet ordinateur.',checking:'Recherche de Claude Code…',
  missing:'Installe Claude Code pour connecter ton propre compte.',installing:'Installation de Claude Code en cours…',
  'signed-out':'Connecte ton propre compte Claude dans ton navigateur.',connecting:'Termine la connexion dans ton navigateur.',
  ready:'Compte Claude Code connecté.',error:'Vérifie l’installation de Claude Code.'};
const usd=new Intl.NumberFormat('fr',{style:'currency',currency:'USD',maximumFractionDigits:4});

export class ClaudePanel {
  constructor(bridge,notify,onSession,saveResult) {
    this.bridge=bridge;
    this.notify=notify;
    this.onSession=onSession;
    this.saveResult=saveResult;
    this.state=initial;
    this.draft='';
    const saved=store.read('claude-options',null);
    this.options=validClaudeOptions(saved)?saved:defaultClaudeOptions;
    this.enabled=!!bridge.claudeState;
    this.connection={state:'unknown'};
    const inbox=store.read('claude-inbox',[]);
    this.inbox=(Array.isArray(inbox)?inbox:[]).filter(row=>typeof row?.id==='string'&&typeof row.text==='string'&&row.text.length<=11900&&
      ['draft','confirm','sent'].includes(row.stage)).slice(-40);
    bridge.onClaude?.(snapshot=>this.accept(snapshot));
    bridge.onClaudeConnection?.(snapshot=>this.acceptConnection(snapshot));
  }

  accept(snapshot) {
    if(!snapshot||snapshot.revision<this.state.revision) return;
    const changed=snapshot.sessionId&&snapshot.sessionId!==this.state.sessionId;
    this.state=snapshot;
    if(changed&&this.root?.isConnected&&this.open!==false) this.root.querySelector('details').open=true;
    this.render();
    if(changed) this.onSession(snapshot.sessionId);
    this.onState?.();
  }

  mount(root) {
    this.root=root;
    if(!this.enabled) return;
    root.innerHTML='<details class="claude-desk"><summary><span class="claude-mark">'+icon('sparkles')+'</span><span>Claude Code<small>Piloter une session</small></span><i class="claude-dot" aria-hidden="true"></i>'+icon('chevron')+'</summary>'+
      '<div class="claude-body"><section class="claude-connect" aria-label="Connexion de Claude Code"><p id="claude-connect-status" class="claude-status" role="status"></p>'+
      '<div class="claude-actions"><button class="button primary" type="button" data-control="install" hidden>Installer Claude Code</button>'+
      '<button class="button primary" type="button" data-control="login" hidden>Connecter mon compte</button>'+
      '<button class="button primary" type="button" data-control="loginOpen" hidden>Ouvrir la connexion</button>'+
      '<button class="button ghost" type="button" data-control="loginCancel" hidden>Annuler la connexion</button></div>'+
      '<details id="claude-code-fallback" hidden><summary>Claude m’affiche un code</summary><form id="claude-code-form"><label for="claude-login-code">Code affiché par Claude</label>'+
      '<input class="control" id="claude-login-code" type="password" autocomplete="off" required maxlength="2048">'+
      '<button class="button ghost" type="submit">Valider le code</button></form></details>'+
      '<details id="claude-setup-help"><summary>Une autre installation ou besoin d’aide ?</summary><div class="claude-actions">'+
      '<button class="text-button" type="button" data-control="pick">Choisir le fichier Claude Code</button>'+
      '<button class="text-button" type="button" data-control="check">Vérifier l’installation</button>'+
      '<button class="text-button" type="button" data-control="help">Voir l’aide officielle</button></div></details></section>'+
      '<div class="claude-project"><div><strong id="claude-project"></strong><small id="claude-folder"></small></div>'+
      '<button class="button ghost" type="button" data-control="folder">Choisir un dossier</button></div>'+
      '<button class="button ghost" type="button" data-control="workspace" hidden>Utiliser le dossier Asterelle</button>'+
      '<button class="text-button" type="button" data-control="subfolders" hidden>Choisir un sous-dossier</button>'+
      '<div class="field-line" id="claude-subfolders" hidden><label class="field">Sous-dossier de travail<select id="claude-subfolder" aria-label="Sous-dossier de travail"></select></label>'+
      '<button class="button ghost" type="button" data-control="subfolder">Utiliser ce sous-dossier</button></div>'+
      '<div id="claude-status" class="claude-status" role="status"></div><div id="claude-requests"></div>'+
      '<details class="claude-inbox"><summary>Demandes par agent</summary><div class="field-line">'+
      '<label class="field">Agent concerné<input name="inbox-agent" value="Claude Code" maxlength="60"></label>'+
      '<button class="button ghost" type="button" data-control="inbox-save">Garder la demande en préparation</button></div>'+
      '<div id="claude-inbox"></div></details>'+
      '<div id="claude-log" class="claude-log" role="region" aria-label="Conversation Claude Code" tabindex="0" hidden></div>'+
      '<button class="text-button" type="button" data-control="save-result" hidden>Garder la dernière réponse dans une note</button>'+
      '<form class="claude-form"><fieldset class="claude-options"><legend>Limites de la session</legend>'+
      '<div class="claude-mode"><label for="claude-profile">Mode</label><select id="claude-profile" name="profile">'+Object.entries(claudeProfiles).map(([id,{label}])=>'<option value="'+id+'">'+e(label)+'</option>').join('')+'</select></div>'+
      '<label>Budget estimé (USD) <input name="budget" type="number" min="0.05" max="10" step="0.05" required></label>'+
      '<label class="claude-team"><input name="team" type="checkbox"> Autoriser les sous-agents</label></fieldset>'+
      '<p class="claude-status" id="claude-cost" role="status" hidden></p>'+
      '<label for="claude-prompt">Ta consigne</label><textarea id="claude-prompt" name="prompt" maxlength="12000" rows="3" required placeholder="Ex. Relis le projet et propose la prochaine étape."></textarea>'+
      '<div class="claude-actions"><button class="button primary" type="submit">'+icon('arrow')+' Envoyer</button>'+
      '<button class="button ghost" type="button" data-control="interrupt" hidden>Interrompre</button>'+
      '<button class="text-button" type="button" data-control="close" hidden>Fermer la session</button></div></form></div></details>';
    root.querySelector('#claude-prompt').value=this.draft;
    const {profile,budget,team}=this.state.options||this.options;
    root.querySelector('[name=profile]').value=profile;
    root.querySelector('[name=budget]').value=budget;
    root.querySelector('[name=team]').checked=team;
    root.querySelector('details').open=this.open||!!this.state.sessionId;
    root.addEventListener('click',event=>{
      const button=event.target.closest('button[data-control]');
      if(button) void this.action(button);
    });
    root.querySelector('.claude-form').addEventListener('submit',event=>{
      event.preventDefault();
      void this.send();
    });
    root.querySelector('#claude-code-form').addEventListener('submit',event=>{
      event.preventDefault();
      const field=root.querySelector('#claude-login-code');
      const code=field.value;
      field.value='';
      void this.bridge.claudeLoginCode(code).catch(error=>this.notify(error.message));
    });
    root.querySelector('textarea').addEventListener('keydown',event=>{
      if(event.key==='Enter'&&(event.ctrlKey||event.metaKey)&&!event.isComposing) {
        event.preventDefault();
        root.querySelector('.claude-form').requestSubmit();
      }
    });
    this.render();
    void this.bridge.claudeState().then(snapshot=>this.accept(snapshot)).catch(error=>this.notify(error.message));
    void this.bridge.claudeConnection?.().then(snapshot=>this.acceptConnection(snapshot)).catch(error=>this.notify(error.message));
  }

  unmount() {
    if(!this.enabled||!this.root?.isConnected) return;
    this.draft=this.root.querySelector('#claude-prompt').value;
    this.open=this.root.querySelector('details').open;
    this.root=null;
  }

  focus(text,scope=null) {
    if(!this.root||!this.enabled) return;
    this.root.querySelector('details').open=true;
    if(text) {
      const field=this.root.querySelector('textarea');
      field.value=text;
      field.setSelectionRange(0,0);
      field.scrollTop=0;
      this.pendingScope=scope;
      this.subfolders=null;
    }
    this.render();
    this.root.querySelector(this.pendingScope?'[data-control=workspace]':this.state.folder?'textarea':'[data-control=folder]').focus();
  }

  focusPermission() {
    if(!this.root?.isConnected) return;
    this.root.querySelector('details').open=true;
    this.root.querySelector('[data-control=deny]')?.focus();
  }

  focusSetup() {
    this.focus();
    this.root?.querySelector('#claude-connect-status')?.scrollIntoView({block:'nearest'});
    const section=this.root?.querySelector('.claude-connect');
    section?.querySelector('button:not([hidden]):not([disabled])')?.focus();
  }

  acceptConnection(snapshot) {
    if(!snapshot||snapshot.revision<(this.connection.revision??-1)) return;
    this.connection=snapshot;
    this.render();
  }

  renderConnection(busy) {
    const {state,error,canInstall,canOpen,needsCode}=this.connection;
    const get=control=>this.root.querySelector('[data-control="'+control+'"]');
    const status=this.root.querySelector('#claude-connect-status');
    status.textContent=error||setupLabels[state];
    status.dataset.state=state;
    get('login').hidden=state!=='signed-out';
    get('install').hidden=state!=='missing'||!canInstall;
    get('loginOpen').hidden=state!=='connecting'||!canOpen;
    get('loginCancel').hidden=state!=='connecting';
    const fallback=this.root.querySelector('#claude-code-fallback');
    fallback.hidden=state!=='connecting'||!needsCode;
    if(fallback.hidden) fallback.querySelector('input').value='';
    for(const action of ['pick','check','install','login']) get(action).disabled=busy||this.settingUp||['checking','connecting','installing'].includes(state);
  }

  render() {
    const root=this.root;
    if(!root?.isConnected||!this.enabled) return;
    const {folder,project,sessionId,state,error,messages,requests,costUsd}=this.state;
    const busy=['starting','working','stopping'].includes(state);
    this.renderConnection(busy);
    const pick=root.querySelector('[data-control=folder]');
    pick.disabled=busy||this.picking;
    pick.textContent=folder?'Changer de dossier':'Choisir un dossier';
    const workspace=root.querySelector('[data-control=workspace]');
    workspace.hidden=!this.pendingScope;
    workspace.disabled=busy||this.picking;
    workspace.textContent=this.pendingScope?.projectPath?'Utiliser le dossier du projet':'Utiliser le coffre Markdown';
    const subfolders=root.querySelector('[data-control=subfolders]');
    subfolders.hidden=!this.pendingScope||!this.bridge.claudeSubfolders||!!this.subfolders?.length;
    subfolders.disabled=busy||this.picking;
    root.querySelector('#claude-subfolders').hidden=!this.pendingScope||!this.subfolders?.length;
    root.querySelector('[data-control=subfolder]').disabled=busy||this.picking;
    const folderMenu=root.querySelector('#claude-subfolder');
    const folderOptions=(this.subfolders||[]).map(path=>'<option value="'+e(path)+'">'+e(path)+'</option>').join('');
    if(folderMenu.dataset.options!==folderOptions) {folderMenu.dataset.options=folderOptions;folderMenu.innerHTML=folderOptions;}
    root.querySelector('#claude-project').textContent=project||'Dossier du projet';
    const path=root.querySelector('#claude-folder');
    path.textContent=folder;
    path.title=folder;
    root.querySelector('.claude-dot').dataset.state=requests.length?'permission':state;
    const status=root.querySelector('#claude-status');
    if(error) status.textContent=error;
    else if(requests.length) status.textContent='Une décision de ta part est attendue.';
    else if(this.pendingScope) status.textContent='Choisis le dossier où lancer cette mission.';
    else if(folder||busy) status.textContent=labels[state];
    else status.textContent='Choisis le dossier où Claude Code travaillera.';
    const log=root.querySelector('#claude-log');
    const html=messages.map(({role,text})=>'<article class="claude-message" data-role="'+(role==='user'?'user':'assistant')+'"><strong>'+
      (role==='user'?'Toi':'Claude')+'</strong><p>'+e(text)+'</p></article>').join('');
    log.hidden=!html;
    if(log.dataset.rendered!==html) {
      const atEnd=log.scrollHeight-log.scrollTop-log.clientHeight<48;
      log.dataset.rendered=html;
      log.innerHTML=html;
      if(atEnd) log.scrollTop=log.scrollHeight;
    }
    const permissions=root.querySelector('#claude-requests');
    const markup=requests.map(({id,tool,description,details})=>'<section class="claude-permission"><div><strong>'+e(tool)+'</strong><p>'+e(description)+'</p></div>'+
      '<details open><summary>Détails de l’action</summary><pre>'+e(details)+'</pre></details><div class="claude-actions">'+
      '<button type="button" class="button ghost" data-control="deny" data-id="'+e(id)+'">Refuser</button>'+
      '<button type="button" class="button primary" data-control="allow" data-id="'+e(id)+'">Autoriser une fois</button></div></section>').join('');
    if(permissions.dataset.rendered!==markup) {
      permissions.dataset.rendered=markup;
      permissions.innerHTML=markup;
      if(requests.length) root.querySelector('details').open=true;
    }
    const cost=root.querySelector('#claude-cost');
    cost.hidden=!Number.isFinite(costUsd);
    cost.textContent=cost.hidden?'':'Coût estimé de la session : '+usd.format(costUsd);
    root.querySelector('.claude-options').disabled=!!sessionId||busy||this.sending;
    root.querySelector('.claude-form [type=submit]').disabled=!folder||busy||this.sending||this.picking||!!this.pendingScope||
      ['missing','signed-out','connecting','installing'].includes(this.connection.state);
    const interrupt=root.querySelector('[data-control=interrupt]');
    interrupt.hidden=!busy;
    interrupt.disabled=state==='stopping';
    const close=root.querySelector('[data-control=close]');
    close.hidden=busy||(!sessionId&&!messages.length);
    root.querySelector('[data-control=save-result]').hidden=busy||!this.saveResult||!messages.some(row=>row.role==='assistant'&&row.text?.trim());
    this.paintInbox(busy);
  }

  paintInbox(busy) {
    const area=this.root.querySelector('#claude-inbox'),headings={draft:'En préparation',confirm:'À confirmer',sent:'Envoyées'};
    const html=this.inbox.length?Object.entries(headings).map(([stage,label])=>{
      const subset=this.inbox.filter(row=>row.stage===stage);
      if(!subset.length) return '';
      return '<h3>'+label+'</h3><ul class="claude-inbox-list">'+subset.map(row=>
        '<li><div><strong>'+e(row.agent||'Claude Code')+'</strong><p>'+e(row.text.slice(0,100))+'</p></div><div class="claude-actions">'+
        (stage==='sent'?'':'<button type="button" class="text-button" data-control="inbox-load" data-id="'+e(row.id)+'"'+(busy?' disabled':'')+
          '>Relire cette demande</button>')+
        '<button type="button" class="text-button" data-control="inbox-remove" data-id="'+e(row.id)+'">Retirer</button></div></li>').join('')+'</ul>';
    }).join(''):'<p class="small-copy">Écris une consigne puis garde-la ici avant de l’envoyer.</p>';
    if(area.dataset.markup!==html){area.dataset.markup=html;area.innerHTML=html;}
  }

  inboxAction(control,id) {
    const field=this.root.querySelector('#claude-prompt'),agent=this.root.querySelector('[name=inbox-agent]').value.trim()||'Claude Code';
    const entry=this.inbox.find(row=>row.id===id);
    if(control==='inbox-save') {
      const text=field.value.trim();
      if(!text||text.length>11900) throw new Error('Écris une consigne de 11 900 caractères maximum.');
      if(this.inbox.length>=40) throw new Error('La boîte contient déjà 40 demandes. Retire celles qui ne sont plus utiles.');
      this.inbox.push({id:crypto.randomUUID(),text,agent,stage:'draft',folder:this.state.folder});
      this.inboxId=null;
      this.notify('Demande gardée en préparation.');
    }
    if(control==='inbox-load'&&entry) {
      if(entry.folder&&this.state.folder&&entry.folder!==this.state.folder) throw new Error('Choisis le dossier de cette demande avant de la relire.');
      this.inboxId=entry.id;
      field.value=entry.text;
      entry.stage='confirm';field.focus();
    }
    if(control==='inbox-remove'&&entry) {
      this.inbox=this.inbox.filter(row=>row!==entry);
      if(this.inboxId===id) this.inboxId=null;
    }
    store.write('claude-inbox',this.inbox);
    this.render();
  }

  async action(button) {
    const {control,id}=button.dataset;
    try {
      if(control.startsWith('inbox-')) {this.inboxAction(control,id);return;}
      const connectionActions={pick:'claudePick',check:'claudeConnection',install:'claudeInstall',login:'claudeLogin',
        loginOpen:'claudeLoginOpen',loginCancel:'claudeLoginCancel',help:'claudeHelp'};
      if(Object.hasOwn(connectionActions,control)) {
        if(this.settingUp&&control!=='loginCancel') return;
        this.settingUp=true;
        this.render();
        try {this.acceptConnection(await this.bridge[connectionActions[control]]());}
        finally {this.settingUp=false;this.render();}
      } else if(control==='subfolders') {
        const scope=this.pendingScope;
        if(!scope||this.picking) return;
        this.picking=true;
        this.render();
        try {
          const folders=await this.bridge.claudeSubfolders(scope.vault,scope.projectPath);
          if(scope!==this.pendingScope||!this.root?.isConnected) return;
          this.subfolders=folders;
          if(!folders.length) this.notify('Aucun sous-dossier dans ce projet.');
          else {
            this.render();
            this.root.querySelector('#claude-subfolder').focus();
          }
        } finally {this.picking=false;this.render();}
      } else if(['folder','workspace','subfolder'].includes(control)) {
        if(this.picking) return;
        this.picking=true;
        this.render();
        try {
          const scope=this.pendingScope;
          const selected=control==='subfolder'?this.root.querySelector('#claude-subfolder').value:'';
          const snapshot=control==='folder'?await this.bridge.claudeFolder():
            scope?await this.bridge.claudeWorkspace(scope.vault,scope.projectPath,selected):null;
          if(snapshot&&scope===this.pendingScope) {this.pendingScope=null;this.subfolders=null;}
          this.accept(snapshot);
          if(snapshot) this.root?.querySelector('textarea')?.focus();
        } finally { this.picking=false;this.render(); }
      } else if(control==='interrupt') this.accept(await this.bridge.claudeInterrupt());
      else if(control==='close') this.accept(await this.bridge.claudeClose());
      else if(control==='save-result') {
        const reply=this.state.messages.findLast(row=>row.role==='assistant'&&row.text?.trim());
        if(reply&&!['starting','working','stopping'].includes(this.state.state)) this.saveResult?.(reply.text);
      }
      else this.accept(await this.bridge.claudeDecide(id,control==='allow'));
    } catch(error) { this.notify(error.message); }
  }

  async send() {
    const field=this.root?.querySelector('#claude-prompt');
    if(!field||this.sending||this.root.querySelector('.claude-form [type=submit]').disabled||!field.value.trim()) return;
    const text=field.value;
    const queued=this.inbox.find(row=>row.id===this.inboxId&&row.stage==='confirm');
    if(queued?.folder&&queued.folder!==this.state.folder) {this.notify('Choisis le dossier prévu pour cette demande.');return;}
    const fields=this.root.querySelector('.claude-form').elements;
    const options=this.state.options||{profile:fields.profile.value,budget:fields.budget.valueAsNumber,team:fields.team.checked};
    if(!validClaudeOptions(options)) {this.notify('Choisis un budget entre 0,05 et 10 USD.');return;}
    this.options=options;
    try {store.write('claude-options',options);} catch { /* La session conserve les réglages sélectionnés. */ }
    this.sending=true;
    this.render();
    try {
      const sent=queued&&queued.agent!=='Claude Code'?'Agent demandé · '+queued.agent+'\n\n'+text:text;
      this.accept(await this.bridge.claudeSend(sent,options));
      if(queued) {
        queued.text=text;queued.stage='sent';queued.folder=this.state.folder;
        this.inboxId=null;
        store.write('claude-inbox',this.inbox);
      }
      if(field.value===text) field.value='';
    } catch(error) { this.notify(error.message); }
    finally { this.sending=false;this.render(); }
  }
}
