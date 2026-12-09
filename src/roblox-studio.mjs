import pluginSource from '../desktop/asterelle-studio.luau?raw';
import { defaultRoblox,maxLuauSource,readRoblox,scenarioCapturePath,validateRoblox } from '../desktop/roblox-project.mjs';
import { escapeHtml as e } from './model.mjs';
import { icon } from './icons.mjs';
import { replayActions, replayPlatforms } from './game-tests.mjs';
import './roblox-studio.css';

const documentation={plugin:['Plugins dans Roblox Studio','https://create.roblox.com/docs/studio/plugins'],
  setup:['Installer Roblox Studio','https://create.roblox.com/docs/studio/setup']};
const time=new Intl.DateTimeFormat('fr',{dateStyle:'short',timeStyle:'short'});
const locale=new Intl.NumberFormat('fr',{maximumFractionDigits:1});
const categories={terrain:'Terrain',spawn:'Départs',objects:'Objets',legibility:'Lisibilité',rendering:'Fluidité'};
const pluginModel='<?xml version="1.0" encoding="utf-8"?>\n<roblox version="4"><External>null</External><External>nil</External><Item class="Script" referent="RBX0"><Properties><string name="Name">Asterelle Studio</string><bool name="Disabled">false</bool><ProtectedString name="Source">'+e(pluginSource)+'</ProtectedString></Properties></Item></roblox>\n';
const invoke=(action,label,symbol='',kind='button')=>'<button type="button" class="'+kind+'" data-studio-action="'+action+'">'+(symbol?icon(symbol):'')+e(label)+'</button>';

export class RobloxStudio {
  constructor({root,bridge,save,notify}) {
    Object.assign(this,{root,bridge,save,notify});
    this.drafts=new Map();
    this.appliedActions=new Set();
    bridge.onStudio?.(scope=>{
      const entry=this.open;
      if(entry?.key!==scope.root||entry.project.path!==scope.path||!entry.panel.isConnected) return;
      if(entry.place===scope.place) void this.refresh();
      void this.refreshPlaces(entry);
    });
  }

  render(project,source,places,{scenarios,scenariosError}) {
    const id=JSON.stringify([source.key,project.path,source.slot]);
    if(this.current(id)&&this.open.source.rev===source.rev&&this.open.source.blocked===source.blocked) {
      this.open.places=places;
      this.showPlaces(this.open);
      this.showScenarioOptions(this.open,scenarios,scenariosError);
      return;
    }
    if(this.current(id)&&this.drafts.has(id)) {
      this.open.form.dataset.conflict='true';
      this.open.panel.querySelector('#studio-document-status').textContent='La note Studio a changé sur le disque. Ton texte reste affiché. Recharge l’atelier après avoir copié ton brouillon.';
      return;
    }
    let data;
    try {data=readRoblox(source.text);} catch(error) {
      this.root.innerHTML='<section class="roblox-studio"><button class="text-button project-back" data-action="open-project" data-value="'+e(project.path)+'">'+icon('chevron')+' Revenir au projet</button>'+
        '<h1>Roblox Studio</h1><nav class="roblox-places" aria-label="Places de test du projet"></nav>'+
        '<p role="alert">'+e(error.message)+'</p><button class="button" data-note="'+e(source.path)+'">Ouvrir la note Studio</button></section>';
      const panel=this.root.querySelector('.roblox-studio');
      this.open={id,project,source,panel,key:source.key,places,placeStates:new Map()};
      this.showPlaces(this.open);
      void this.refreshPlaces(this.open);
      return;
    }
    const saved=this.drafts.get(id);
    const fields=saved?.fields??data;
    const secondary=!!source.slot;
    const native=!!this.bridge.studioStart;
    const guide=Object.entries(documentation).map(([id,[label,url]])=>native?
      invoke('help-'+id,label,'','text-button'):
      '<a href="'+url+'" target="_blank" rel="noopener noreferrer">'+label+'</a>').join(' · ');
    this.root.innerHTML='<section class="roblox-studio"><button class="text-button project-back" data-action="open-project" data-value="'+e(project.path)+'">'+icon('chevron')+' Revenir au projet</button>'+
      '<header class="roblox-heading"><span>'+icon('play')+'</span><div><h1>Roblox Studio</h1><p>'+e(project.title)+'</p></div></header>'+
      '<section class="workbench-start" aria-labelledby="roblox-workflow"><h2 id="roblox-workflow">Tester dans Roblox Studio</h2>'+
      '<ol class="studio-progress" aria-label="Étapes de liaison"><li>1. Relier la place</li><li>2. Préparer une version</li><li>3. Tester dans Studio</li></ol>'+
      '<p id="roblox-next-step"></p>'+
      '<div class="field-line">'+invoke('plugin','Enregistrer le plugin Roblox','download')+
      invoke('focus-place','Aller à la place de test','arrow','button ghost')+'</div></section>'+
      '<div class="field-line"><button class="button ghost" data-action="project-scenarios">'+icon('check')+' Scénarios de test</button>'+
      '<button class="button ghost" data-action="project-scene3d">'+icon('box')+' Ouvrir la scène 3D</button>'+
      '<button class="button ghost" data-action="project-activity">'+icon('target')+' Suivi des joueurs</button></div>'+
      '<nav class="roblox-places" aria-label="Places de test du projet"></nav>'+
      '<form class="roblox-layout"><section class="card roblox-workbench" aria-labelledby="studio-module-title">'+
      '<div class="roblox-card-head"><div><h2 id="studio-module-title">Module de test</h2><p>Prépare un ModuleScript pour cette place.</p></div>'+invoke('save','Enregistrer le brouillon','check','button ghost')+'</div>'+
      '<div class="field-line"><label class="field">Nom du module<input name="module" maxlength="48" required value="'+e(fields.module)+'"></label>'+
      '<label class="field">Nom de la version<input name="title" maxlength="72" placeholder="Ex. Premier parcours" value="'+e(saved?.title||'')+'"></label></div>'+
      '<label class="field">Code Luau<textarea class="roblox-source" name="source" spellcheck="false" maxlength="'+maxLuauSource+'" rows="12" required>'+e(fields.source)+'</textarea></label>'+
      '<div class="field-line"><button class="button primary" type="submit" '+(native?'':'disabled')+'>'+icon('arrow')+' Vérifier et préparer la version</button></div>'+
      '<p id="studio-document-status" role="status" class="small-copy"></p></section>'+
      '<aside class="roblox-side"><section class="card section-stack" aria-labelledby="studio-place-title">'+
      '<div><h2 id="studio-place-title">Place de test</h2><p class="small-copy">Choisis une place que tu peux éditer dans Studio.</p></div>'+
      '<label class="field">Nom de la place<input name="label" maxlength="72" value="'+e(fields.label)+'" required></label>'+
      (secondary?'<p class="small-copy">Identifiant Roblox · '+e(source.slot)+'</p>':
        '<label class="field">Type de place<select name="kind"><option value="local"'+(fields.place==='0'?' selected':'')+'>Place locale</option><option value="linked"'+(fields.place!=='0'?' selected':'')+'>Place Roblox existante</option></select></label>'+
        '<label class="field" id="studio-place-field"'+(fields.place==='0'?' hidden':'')+'>Lien ou identifiant Roblox<input name="place" maxlength="230" value="'+e(fields.place==='0'?'':fields.place)+'" placeholder="Lien vers la place de test"></label>')+
      '<div id="studio-link-status" role="status"></div><div id="studio-link-actions" class="field-line"></div></section>'+
      '<details class="card roblox-guide"'+(!source.rev?' open':'')+'><summary>Installer et relier Studio</summary><ol>'+ 
      '<li>Dans Roblox Studio, ouvre une place de test existante ou crée un modèle Baseplate puis enregistre-le sur ton ordinateur.</li>'+
      '<li>Enregistre le plugin depuis cet écran. Place le fichier dans le dossier des plugins locaux de Studio, puis relance Studio.</li>'+
      '<li>Démarre la liaison ici, puis colle le code dans <strong>Plugins → Asterelle</strong> dans Studio. Accepte l’accès à l’adresse locale lorsque Studio le demande.</li>'+
      '<li>Prépare une version ici puis ouvre <strong>Appliquer une version</strong> dans Studio. Le module apparaît dans <strong>ServerStorage → Asterelle_Test</strong>.</li></ol>'+
      '<p class="small-copy">'+guide+'</p></details>'+
      '<section class="card section-stack" aria-label="Versions de test"><h2>Versions de test</h2><div id="studio-versions" role="status"></div></section></aside></form>'+
      '<section class="card section-stack roblox-audit" aria-labelledby="scenario-heading"><h2 id="scenario-heading">Rejouer un scénario</h2>'+
      '<div class="field-line"><label class="field">Scénario à rejouer<select id="studio-scenario" aria-describedby="studio-scenario-help"></select></label>'+
      invoke('scenario','Envoyer à Studio','play','button primary')+
      '<button class="button ghost" type="button" data-action="project-scenarios">Ouvrir le carnet</button></div>'+
      '<p id="studio-scenario-help" class="small-copy"></p><div id="studio-scenario-result" aria-live="polite"></div></section>'+
      '<section class="card section-stack roblox-audit" aria-labelledby="audit-heading"><h2 id="audit-heading">Contrôle de la carte</h2>'+
      '<div class="field-line"><label class="field">Carte ou zone à vérifier<input id="studio-audit-title" maxlength="72" placeholder="Ex. Zone de départ"></label>'+
      invoke('audit','Préparer le contrôle','target')+'</div><p id="studio-audit-help" class="small-copy"></p><div id="studio-audit-result" role="status"></div></section></section>';
    const panel=this.root.querySelector('.roblox-studio');
    const form=panel.querySelector('form');
    this.open={id,project,source,form,panel,key:source.key,place:source.slot||data.place,disk:data,places,placeStates:new Map()};
    if(saved&&saved.rev!==source.rev) form.dataset.conflict='true';
    if(source.blocked||form.dataset.conflict==='true') panel.querySelector('#studio-document-status').textContent='La note Studio a changé. Vérifie ton brouillon avant de le remplacer.';
    this.snapshot=null;
    form.addEventListener('input',event=>{
      if(event.target.name==='kind') panel.querySelector('#studio-place-field').hidden=form.elements.kind.value==='local';
      this.remember(this.open);
    });
    form.addEventListener('submit',event=>{event.preventDefault();void this.action('prepare');});
    panel.addEventListener('click',event=>{
      const button=event.target.closest('[data-studio-action]');
      if(button) void this.action(button.dataset.studioAction);
    });
    panel.querySelector('#studio-scenario').addEventListener('change',()=>this.scenarioStatus(this.open,this.snapshot||{}));
    this.showScenarioOptions(this.open,scenarios,scenariosError);
    this.update();
    this.showPlaces(this.open);
    void this.refresh();
    void this.refreshPlaces(this.open);
  }

  current(id) { return this.open?.id===id&&this.open.panel.isConnected; }

  fields(entry) {
    const fields=new FormData(entry.form);
    return {place:entry.source.slot||(fields.get('kind')==='local'?'0':fields.get('place')),label:fields.get('label'),module:fields.get('module'),source:fields.get('source')};
  }

  showPlaces(entry) {
    const nav=entry.panel.querySelector('.roblox-places');
    const key=JSON.stringify(entry.places);
    if(nav.dataset.places===key) return;
    nav.dataset.places=key;
    nav.innerHTML=entry.places.map(place=>'<button type="button" class="button" data-action="roblox-place" data-value="'+e(place.slot)+'" aria-pressed="'+
      (place.slot===entry.source.slot)+'"><span>'+e(place.label)+'</span><small data-place-status></small></button>').join('')+
      '<button type="button" class="button" data-action="roblox-new-place">'+icon('plus')+' Ajouter une place</button>';
  }

  async refreshPlaces(entry) {
    if(!this.bridge.studioState||!entry?.panel.isConnected) return;
    const stamp=Symbol();
    entry.placeRequest=stamp;
    const results=await Promise.allSettled(entry.places.map(async place=>{
      if(place.place===null) return [place.slot,null];
      return [place.slot,await this.bridge.studioState(entry.key,entry.project.path,place.place)];
    }));
    if(this.open!==entry||entry.placeRequest!==stamp||!entry.panel.isConnected) return;
    for(const result of results) if(result.status==='fulfilled') {
      const [slot,status]=result.value;
      entry.placeStates.set(slot,status);
    }
    for(const node of entry.panel.querySelectorAll('.roblox-places [data-place-status]')) {
      const status=entry.placeStates.get(node.closest('button').dataset.value);
      node.textContent=status?.pending?(status.pending.taken?'Studio travaille':'En attente dans Studio'):
        status?.state==='paired'?'Studio relié':status?.state==='waiting'?'Liaison en attente':'';
    }
  }

  remember(entry) {
    this.drafts.delete(entry.id);
    this.drafts.set(entry.id,{fields:this.fields(entry),title:entry.form.elements.title.value,rev:entry.source.rev});
  }

  args(entry) { return [entry.key,entry.project.path,entry.place]; }

  showScenarioOptions(entry,scenarios,error) {
    const select=entry.panel.querySelector('#studio-scenario');
    if(!select) return;
    const options=JSON.stringify(scenarios.map(row=>[row.id,row.name,!!row.replay]));
    if(select.dataset.options!==options) {
      select.dataset.options=options;
      const selected=select.value;
      select.innerHTML=scenarios.length?scenarios.map(row=>'<option value="'+e(row.id)+'"'+(row.replay?' data-replay':'')+'>'+e(row.name)+'</option>').join(''):
        '<option value="">Aucun scénario prêt</option>';
      if(scenarios.some(row=>row.id===selected)) select.value=selected;
    }
    select.disabled=!scenarios.length;
    entry.scenariosError=error;
    this.scenarioStatus(entry,this.snapshot||{});
  }

  scenarioStatus(entry,{state,scenarioReady,replayReady,pending}) {
    const select=entry.panel.querySelector('#studio-scenario');
    const hasScenario=!select.disabled;
    const usesReplay=select.selectedOptions[0]?.hasAttribute('data-replay');
    entry.panel.querySelector('[data-studio-action=scenario]').disabled=!hasScenario||!scenarioReady||state!=='paired'||!!pending||usesReplay&&!replayReady;
    entry.panel.querySelector('#studio-scenario-help').textContent=entry.scenariosError||
      (!hasScenario?'Dans le carnet, ajoute des vérifications ou des commandes du joueur.':
        !this.bridge.studioScenario?'Utilise l’application de bureau pour envoyer ce scénario.':
        state!=='paired'?'Relie la place de test dans Studio.':
        !scenarioReady?'Installe la dernière version du plugin Asterelle dans Studio.':
        usesReplay&&!replayReady?'Mets à jour le plugin Asterelle pour rejouer les commandes du joueur.':
        pending?.kind==='scenario'?(pending.taken?'Studio exécute les vérifications.':'Dans le plugin Asterelle, clique sur « Lancer ce scénario ».'):
        usesReplay?'Démarre le mode de jeu prévu dans Studio et relie sa fenêtre, puis lance le scénario depuis le plugin.':
        'Sélectionne un scénario pour la place ouverte. Dans Studio, tu peux lancer les vérifications en édition ou pendant un test.');
  }

  async refresh() {
    const entry=this.open;
    if(!entry?.panel.isConnected||!this.bridge.studioState) return;
    const request=Symbol();
    entry.stateRequest=request;
    try {
      const snapshot=await this.bridge.studioState(...this.args(entry));
      if(this.open===entry&&entry.panel.isConnected&&entry.stateRequest===request) {this.snapshot=snapshot;this.update();}
    } catch(error) {if(entry.panel.isConnected) this.notify(error.message);}
  }

  update() {
    const entry=this.open;
    if(!entry?.panel.isConnected) return;
    const display=entry.panel.querySelector('#studio-link-status');
    const actions=entry.panel.querySelector('#studio-link-actions');
    const versions=entry.panel.querySelector('#studio-versions');
    const {state='off',code,studio,pending,last,error,audit,auditReady,scenario}=this.snapshot||{};
    const info=state==='paired'?'Studio relié · '+(studio?.name||entry.disk.label):state==='waiting'?'En attente de la place de test':'Liaison locale arrêtée';
    const stage=state!=='paired'?0:pending||last?2:1;
    for(const [index,step] of [...entry.panel.querySelectorAll('.studio-progress li')].entries()) {
      if(index===stage) step.setAttribute('aria-current','step');
      else step.removeAttribute('aria-current');
    }
    entry.panel.querySelector('#roblox-next-step').textContent=!this.bridge.studioStart?'Ouvre ce projet dans l’application Windows pour relier Roblox Studio.':
      state==='waiting'?'Dans Roblox Studio, ouvre Plugins → Asterelle et colle le code de liaison affiché plus bas.':
      stage===0?'Ouvre une place de test dans Studio, puis démarre la liaison dans le bloc Place de test.':
      stage===1?'Nomme ta version puis clique sur Vérifier et préparer la version.':
      pending?'Passe dans le plugin Asterelle pour terminer l’action en attente.':'Ouvre le carnet de scénarios pour tester la place reliée.';
    entry.form.querySelector('[type=submit]').disabled=state!=='paired'||!!pending;
    display.innerHTML='<p class="roblox-state" data-state="'+state+'">'+e(this.bridge.studioStart?info:'La liaison est disponible dans l’application de bureau.')+'</p>'+
      (code?'<code class="roblox-code">'+e(code)+'</code>':'');
    actions.innerHTML=this.bridge.studioStart?(code?invoke('copy','Copier le code','copy')+invoke('stop','Déconnecter','','button ghost'):
      invoke('start','Démarrer la liaison','link','button primary')):'';
    const status=pending?.kind==='scenario'?(pending.taken?'Studio rejoue « '+pending.title+' »…':'À lancer dans Studio · '+pending.title):
      pending?.kind==='audit'?(pending.taken?'Studio vérifie « '+pending.title+' »…':'À vérifier dans Studio · '+pending.title):
      pending?(pending.taken?'Studio applique « '+pending.title+' »…':'À appliquer dans Studio · '+pending.title):'';
    versions.innerHTML=(pending?'<p>'+e(status)+'</p>'+(!pending.taken?invoke('withdraw',pending.kind==='scenario'?'Retirer le scénario':pending.kind==='audit'?'Retirer le contrôle':'Retirer la version','','text-button'):''):'')+
      (last?'<p><strong>Dernière version appliquée</strong><br>'+e(last.title)+' · '+e(time.format(last.at))+'</p>':'<p class="small-copy">Aucune version appliquée à cette place.</p>')+
      (error?'<p class="roblox-error">'+e(error)+'</p>':'');
    entry.panel.querySelector('[data-studio-action=audit]').disabled=state!=='paired'||!auditReady||!!pending;
    entry.panel.querySelector('#studio-audit-help').textContent=state==='paired'&&auditReady?
      'Place la caméra sur la zone voulue dans Studio puis clique sur « Vérifier cette carte » dans le plugin.':
      'Relie la place de test avec le plugin Asterelle pour lire les résultats ici.';
    this.auditReport(entry,audit);
    this.scenarioStatus(entry,this.snapshot||{});
    this.scenarioReport(entry,scenario,this.snapshot?.scenarioHistory??[]);
  }

  scenarioReport(entry,report,history) {
    const target=entry.panel.querySelector('#studio-scenario-result');
    if(target.dataset.report===(report?.id||'')) return;
    target.dataset.report=report?.id||'';
    if(!report) {
      target.innerHTML='<p class="small-copy">Aucun scénario exécuté pour cette place.</p>';
      return;
    }
    const passages=history.filter(row=>row.scenario===report.scenario).slice(0,8);
    const steps=run=>[...run.steps,...(run.gameplay?.steps??[])];
    const shape=run=>JSON.stringify([run.mode,run.gameplay?.platform,run.gameplay?.playerCount,steps(run).map(({passed,found,detail,...spec})=>spec)]);
    const signature=shape(report);
    const previous=passages.find(row=>row.id!==report.id&&shape(row)===signature);
    const changes=previous?steps(report).map((current,index)=>({current,before:steps(previous)[index]})).filter(({current,before})=>current.passed!==before.passed):[];
    const runHistory=passages.length>1?'<details><summary>Passages précédents ('+(passages.length-1)+')</summary>'+
      (previous?'<p class="small-copy">Comparaison avec la place v'+previous.placeVersion+' · '+e(time.format(previous.at))+'</p>'+
        (changes.length?'<ul class="roblox-findings">'+changes.map(({current})=>'<li>'+e(current.path?.join('/')||replayActions[current.action]||'Commande')+
          ' · '+(current.passed?'Corrigé':'Nouvel échec')+'</li>').join('')+'</ul>':'<p>Aucun changement dans les vérifications comparables.</p>'):
        '<p>Les conditions d’essai ont changé depuis les passages précédents.</p>')+
      '<ol class="roblox-findings">'+passages.filter(row=>row.id!==report.id).map(row=>'<li>Place v'+row.placeVersion+' · '+e(time.format(row.at))+' · '+
        (row.passed?'Réussi':'À corriger')+'</li>').join('')+'</ol></details>':'';
    target.innerHTML='<div class="roblox-audit-head"><div><h3>'+e(report.title)+' · '+(report.passed?'Réussi':'À corriger')+'</h3>'+
      '<p class="small-copy">'+e((report.mode==='play'?'Pendant un test':'En édition')+' · Place Roblox v'+report.placeVersion+' · '+time.format(report.at))+'</p></div>'+
      invoke('scenario-export','Exporter le résultat','download')+'</div>'+
      '<ol class="roblox-findings">'+report.steps.map(step=>'<li><strong>'+e(step.path.join('/'))+'</strong><p>'+
        (step.passed?'Réussi':'À corriger')+' · '+(step.found?'Objet trouvé':'Objet absent')+' · '+(step.absent?'Attendu absent':'Attendu présent')+'</p></li>').join('')+'</ol>'+
      (report.gameplay?'<h4>Commandes du joueur</h4><p class="small-copy">'+e(replayPlatforms[report.gameplay.platform])+' · '+
        report.gameplay.playerCount+' joueur'+(report.gameplay.playerCount===1?'':'s')+'</p><ol class="roblox-findings">'+report.gameplay.steps.map(step=>
          '<li><strong>'+e([replayActions[step.action],step.path?.join('/')].filter(Boolean).join(' · '))+'</strong><p>'+
          (step.passed?'Réussi':'À corriger')+' · '+(step.player?'Joueur '+step.player:'Tous les joueurs')+
          (step.detail?' · '+e(step.detail):'')+'</p></li>').join('')+'</ol>':'')+
      '<details><summary>Console du scénario</summary>'+
      (report.logs.length?'<ul class="roblox-findings">'+report.logs.map(row=>'<li><strong>'+(row.level==='error'?'Erreur':'Avertissement')+
        '</strong><p>'+e(row.text)+'</p></li>').join('')+'</ul>':'<p class="small-copy">'+
        (report.consoleReady?'Aucune erreur ni aucun avertissement pendant les vérifications.':'La console était inaccessible dans cette fenêtre de Studio.')+'</p>')+'</details>'+
      runHistory+'<div class="roblox-capture"></div>';
    void this.scenarioCapture(entry,report);
  }

  async scenarioCapture(entry,report) {
    if(!this.bridge.studioScenarioCapture||!this.bridge.assetPreview) return;
    const target=entry.panel.querySelector('.roblox-capture');
    entry.capturePath='';
    const path=scenarioCapturePath(entry.project.folder,report.id);
    const image=await this.bridge.assetPreview(entry.key,entry.project.path,path).catch(()=>null);
    if(this.open!==entry||!target.isConnected||this.snapshot?.scenario?.id!==report.id) return;
    if(image) entry.capturePath=path;
    target.innerHTML=(image?'<details><summary>Capture du scénario</summary><img loading="lazy" alt="Capture jointe au résultat du scénario" src="data:image/png;base64,'+
      image.bytes.toBase64()+'"></details>':'')+invoke('scenario-capture',image?'Remplacer la capture PNG':'Joindre une capture PNG','paperclip','button ghost');
  }

  auditReport(entry,audit) {
    const target=entry.panel.querySelector('#studio-audit-result');
    if(target.dataset.report===(audit?.id||'')) return;
    target.dataset.report=audit?.id||'';
    if(!audit) {target.innerHTML='<p class="small-copy">Aucun contrôle enregistré pour cette place.</p>';return;}
    const {stats}=audit;
    const number=value=>value===null?'Indisponible':locale.format(value);
    const coordinates=point=>point?point.map(number).join(' · '):'';
    target.innerHTML='<div class="roblox-audit-head"><div><h3>'+e(audit.title)+'</h3><p class="small-copy">'+
      e('Place Roblox v'+audit.placeVersion+(audit.module?' · '+audit.module:'')+' · '+time.format(audit.at))+'</p></div>'+
      invoke('audit-export','Exporter le rapport','download')+'</div>'+
      '<dl class="roblox-metrics">'+[['Objets',stats.objects],['Départs actifs',stats.spawns],['Pièces non ancrées',stats.unanchored],
        ['Triangles visibles',stats.triangles],['Appels de rendu',stats.calls],['Temps d’image (ms)',stats.frameMs]]
        .map(([label,value])=>'<div><dt>'+e(label)+'</dt><dd>'+e(number(value))+'</dd></div>').join('')+'</dl>'+
      (audit.viewport?'<p class="small-copy">Caméra dans Studio · '+e(coordinates(audit.viewport))+'</p>':'')+
      (audit.partial?'<p class="small-copy">La carte dépasse le nombre d’objets examinés par contrôle.</p>':'')+
      (audit.findings.length?'<ul class="roblox-findings">'+audit.findings.map(row=>'<li><strong>'+e(categories[row.kind]+' · '+row.object)+'</strong><p>'+
        e(row.message)+'</p>'+(row.position?'<small>Position · '+e(coordinates(row.position))+'</small>':'')+'</li>').join('')+'</ul>':
        '<p>Aucun problème repéré par les contrôles de cette carte.</p>');
  }

  async action(action) {
    const entry=this.open;
    if(!entry?.panel.isConnected||this.appliedActions.has(entry.id)) return;
    if(action==='focus-place') {
      entry.form.elements.label.focus();
      return;
    }
    if(action.startsWith('help-')) {
      try {await this.bridge.studioHelp(action.slice(5));} catch(error) {this.notify(error.message);}
      return;
    }
    if(action==='plugin') {
      try {await this.bridge.exportFile('rbxmx','Asterelle-Studio.rbxmx',new TextEncoder().encode(pluginModel));}
      catch(error) {this.notify(error.message);}
      return;
    }
    this.appliedActions.add(entry.id);
    const inputs=[...entry.form.querySelectorAll('input,textarea,select')];
    let locked=false;
    try {
      if(action==='copy') {
        await this.bridge.studioCopy(...this.args(entry));
        this.notify('Code copié pour Roblox Studio.');
      } else if(action==='scenario') {
        const selected=entry.panel.querySelector('#studio-scenario').value;
        if(!selected) throw new Error('Choisis un scénario à rejouer.');
        await this.bridge.studioScenario(...this.args(entry),selected);
        await this.refresh();
      } else if(action==='scenario-export') {
        if(this.snapshot?.scenario) {
          const file={place:entry.place,result:this.snapshot.scenario,...(entry.capturePath?{capture:entry.capturePath}:{})};
          if(await this.bridge.exportFile('json','Scénario Roblox.json',new TextEncoder().encode(JSON.stringify(file,null,2)))) this.notify('Résultat du scénario exporté.');
        }
      } else if(action==='scenario-capture') {
        const report=this.snapshot?.scenario;
        if(report&&await this.bridge.studioScenarioCapture(...this.args(entry),report.id)&&this.open===entry&&entry.panel.isConnected) {
          await this.scenarioCapture(entry,report);
          this.notify('Capture enregistrée dans le projet.');
        }
      } else if(action==='audit'||action==='audit-export') {
        if(action==='audit') {
          const title=entry.panel.querySelector('#studio-audit-title');
          if(!title.value.trim()) {title.focus();throw new Error('Donne un nom à la carte ou à la zone à vérifier.');}
          await this.bridge.studioAudit(...this.args(entry),title.value.trim());
          await this.refresh();
        } else if(this.snapshot?.audit) {
          const file={place:entry.place,result:this.snapshot.audit};
          if(await this.bridge.exportFile('json','Contrôle de la carte Roblox.json',new TextEncoder().encode(JSON.stringify(file,null,2)))) this.notify('Rapport exporté.');
        }
      } else if(action==='stop'||action==='withdraw') {
        await this.bridge[action==='stop'?'studioStop':'studioWithdraw'](...this.args(entry));
        if(this.open===entry) {await this.refresh();await this.refreshPlaces(entry);}
      } else {
        if(entry.source.blocked||entry.form.dataset.conflict==='true') throw new Error('Résous le conflit de la note Studio avant de poursuivre.');
        const fields=validateRoblox(this.fields(entry));
        const title=entry.form.elements.title.value.trim();
        if(action==='prepare'&&!title) {entry.form.elements.title.focus();throw new Error('Donne un nom à cette version de test.');}
        if(action==='prepare'&&fields.place!==entry.place) throw new Error('Démarre la liaison avec la nouvelle place avant de préparer une version.');
        if(action==='prepare'&&this.snapshot?.state!=='paired') throw new Error('Relie la place ouverte dans Studio avant de préparer une version.');
        locked=true;
        for(const input of inputs) input.disabled=true;
        if(fields.place!==entry.place&&this.bridge.studioStop) await this.bridge.studioStop(...this.args(entry));
        this.drafts.delete(entry.id);
        try {entry.source=await this.save(entry,fields);}
        catch(error) {
          this.drafts.set(entry.id,{fields,title,rev:entry.source.rev});
          throw error;
        }
        if(!this.current(entry.id)) return;
        this.open.place=fields.place;
        this.open.disk=fields;
        if(title) this.open.form.elements.title.value=title;
        if(action==='start') await this.bridge.studioStart(...this.args(this.open));
        if(action==='prepare') await this.bridge.studioPrepare(...this.args(this.open),title);
        if(!this.current(entry.id)) return;
        this.open.panel.querySelector('#studio-document-status').textContent=action==='save'?'Brouillon enregistré dans le coffre.':'';
        await this.refresh();
        await this.refreshPlaces(this.open);
      }
    } catch(error) {if(this.current(entry.id))this.notify(error.message);}
    finally {
      if(locked) for(const input of inputs) input.disabled=false;
      this.appliedActions.delete(entry.id);
    }
  }
}
