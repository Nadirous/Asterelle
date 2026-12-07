import { dayKey, escapeHtml as e, markdown } from './model.mjs';
import { icon } from './icons.mjs';
import { activityFeedback, activityFrom, actualVersion, feedbackThemes, groupFrom, maxReplayCommands, maxStudioChecks, planFrom, readTests, replayActions, replayPlatforms, reportFrom, reportTypes, scenarioFrom, scenarioResults, termFrom, termKey } from './game-tests.mjs';
import './game-test-studio.css';

const action=(id,label,value='',kind='button',symbol='')=>'<button type="button" class="'+kind+'" data-game-tests="'+id+'" data-value="'+e(value)+'">'+
  (symbol?icon(symbol):'')+e(label)+'</button>';
const input=(label,key,value='',options='')=>'<label class="field">'+e(label)+'<input name="'+key+'" value="'+e(value)+'" '+options+'></label>';
const textarea=(label,key,value='',options='')=>'<label class="field">'+e(label)+'<textarea name="'+key+'" rows="3" '+options+'>'+e(value)+'</textarea></label>';
const select=(label,key,values,current)=>'<label class="field">'+e(label)+'<select name="'+key+'" aria-label="'+e(label)+'">'+
  Object.entries(values).map(([id,title])=>'<option value="'+e(id)+'"'+(id===current?' selected':'')+'>'+e(title)+'</option>').join('')+'</select></label>';
const card=(title,body)=>'<section class="card section-stack"><h2>'+e(title)+'</h2>'+body+'</section>';
const studioCheck=({path=[],absent=false}={})=>'<div class="field-line game-test-check" data-studio-check>'+
  input('Objet à vérifier','studio-path',path.join('/'),'maxlength="238" placeholder="Décor/Porte"')+
  select('Résultat attendu dans Studio','studio-expect',{present:'Présent',absent:'Absent'},absent?'absent':'present')+
  action('remove-check','Retirer','','button ghost')+'</div>';
const replayCommand=({action:kind='walk',path=[],player=1,seconds=3}={})=>'<li class="game-replay-command" data-replay-command>'+
  '<div class="field-line">'+select('Commande du joueur','replay-action',replayActions,kind)+
  select('Joueur concerné','replay-player',{'0':'Tous','1':'Joueur 1','2':'Joueur 2','3':'Joueur 3','4':'Joueur 4'},String(player))+
  input('Temps maximum (s)','replay-time',seconds,'type="number" step=".25" min=".25" max="6" required')+'</div>'+
  '<div data-walk-target'+(kind==='walk'?'':' hidden')+'>'+input('Objet à rejoindre','replay-path',path.join('/'),'maxlength="238" placeholder="Décor/Arrivée"')+'</div>'+
  '<div class="field-line">'+action('earlier-command','Monter','','text-button')+action('later-command','Descendre','','text-button')+
  action('remove-command','Retirer la commande','','text-button')+'</div></li>';
const tabs={results:'Retours du jeu',scenarios:'Scénarios',activity:'Suivi des joueurs',sessions:'Groupes et versions',plan:'Durée et entretien',vocab:'Glossaire partagé'};
const interviewStarter='- À quel moment as-tu compris le but ?\n- Où as-tu hésité ou demandé de l’aide ?\n- Qu’est-ce qui t’a donné envie de continuer ?\n- Quel passage essaierais-tu de changer ?\n';
const nowLabel=value=>new Intl.DateTimeFormat('fr',{dateStyle:'short',timeStyle:'short'}).format(new Date(value));

function newCode(book) {
  const used=new Set(book.groups.map(group=>group.code));
  const alphabet='ABCDEFGHJKLMNPQRSTUVWXYZ23456789';
  for(let i=0;i<20;i++) {
    const code=[...crypto.getRandomValues(new Uint8Array(8))].map(byte=>alphabet[byte&31]).join('');
    if(!used.has(code)) return code;
  }
  throw new Error('Impossible de créer un code libre. Réessaie.');
}

export class GameTestStudio {
  constructor({root,modal,bridge,show,close,notify,save}) {
    Object.assign(this,{root,modal,bridge,show,close,notify,save});
    root.addEventListener('click',event=>this.click(event));
    modal.addEventListener('click',event=>this.click(event));
    root.addEventListener('input',event=>{
      if(!event.target.matches('.game-test-filters input,.game-test-filters select')) return;
      const values=new FormData(event.target.form);
      this.filter=Object.fromEntries(values);
      this.paint(this.scope);
    });
    root.addEventListener('submit',event=>{
      if(event.target.matches('.game-test-filters')) event.preventDefault();
    });
    modal.addEventListener('submit',event=>{
      if(!event.target.matches('[data-test-editor]')) return;
      event.preventDefault();
      void this.submit(event.target).catch(error=>this.notify(error.message));
    });
    modal.addEventListener('change',event=>{
      if(event.target.name==='replay-action') {
        event.target.closest('[data-replay-command]').querySelector('[data-walk-target]').hidden=event.target.value!=='walk';
      }
    });
  }

  current(scope) {return this.scope===scope&&scope?.panel.isConnected;}

  openTab(tab) {
    if(this.current(this.scope)&&Object.hasOwn(tabs,tab)) this.showTab(this.scope,tab);
  }
  render(project,source) {
    const id=JSON.stringify([source.key,project.path]);
    if(this.current(this.scope)&&this.scope.id===id&&this.scope.source.rev===source.rev&&this.scope.source.blocked===source.blocked) return;
    if(this.scope?.id!==id) {
      this.tab='results';
      this.filter={scene:'',type:'',group:''};
    }
    const back='<button class="text-button project-back" data-action="open-project" data-value="'+e(project.path)+'">'+icon('chevron')+' Revenir au projet</button>';
    let book;
    try {book=readTests(source.text);} catch(error) {
      this.root.innerHTML='<section class="game-tests">'+back+'<h1>Essais du jeu</h1><p role="alert">'+e(error.message)+'</p>'+
        '<button class="button" data-note="'+e(source.path)+'">Ouvrir la note</button></section>';
      return;
    }
    this.root.innerHTML='<section class="game-tests">'+back+'<header class="asset-header"><div><h1>Essais du jeu</h1><p>'+e(project.title)+'</p></div>'+
      action('report','Noter un retour','','button primary','plus')+'</header>'+
      (source.blocked?'<p role="alert">La note des essais contient un brouillon non enregistré.</p>':'')+
      '<nav class="game-test-nav" aria-label="Carnet des essais">'+Object.entries(tabs).map(([key,title])=>
        '<button type="button" class="button" aria-pressed="'+(key===this.tab)+'" data-game-tests="tab" data-value="'+key+'">'+title+'</button>').join('')+'</nav>'+
      '<div class="game-test-content"></div></section>';
    this.scope={id,source,book,project,panel:this.root.querySelector('.game-tests')};
    this.showTab(this.scope,this.tab);
  }

  showTab(scope,id) {
    this.tab=id;
    for(const tab of scope.panel.querySelectorAll('button[data-game-tests=tab]')) tab.setAttribute('aria-pressed',String(tab.dataset.value===id));
    const {book}=scope;
    const area=scope.panel.querySelector('.game-test-content');
    if(id==='results') {
      area.innerHTML='<form class="game-test-filters card">'+input('Filtrer par niveau ou mécanique','scene',this.filter.scene,'type="search" maxlength="100"')+
        select('Type de retour','type',{'':'Tous',...reportTypes},this.filter.type)+
        select('Groupe','group',{'':'Tous',...Object.fromEntries(book.groups.map(group=>[group.id,group.name]))},this.filter.group)+'</form>'+
        '<div class="game-test-results" aria-live="polite"></div>';
      this.paint(scope);
    }
    if(id==='scenarios') area.innerHTML=card('Scénarios de test',
      '<p class="small-copy">Suis les étapes pendant ta partie, puis note le résultat obtenu.</p>'+
      '<div class="field-line">'+action('scenario','Nouveau scénario','','button primary','plus')+
      (scope.project.type==='roblox'?'<button type="button" class="button ghost" data-action="project-roblox">Ouvrir l’atelier Roblox</button>':'')+'</div>'+
      (book.scenarios.length?'<ul class="game-test-list">'+book.scenarios.map(row=>
        '<li><div><strong>'+e(row.name)+'</strong><p class="small-copy">'+e([row.place,row.version,scenarioResults[row.result]].filter(Boolean).join(' · '))+'</p>'+
        '<details><summary>Étapes du test</summary><ol>'+row.steps.map(step=>'<li><label><input type="checkbox"> '+e(step)+'</label></li>').join('')+'</ol>'+
        '<p><strong>Résultat attendu</strong> '+e(row.expected)+'</p>'+(row.observed?'<p><strong>Résultat observé</strong> '+e(row.observed)+'</p>':'')+'</details>'+
        (row.studio.length?'<p class="small-copy">'+row.studio.length+' vérification'+(row.studio.length===1?'':'s')+' dans Studio</p>':'')+
        (row.replay?'<p class="small-copy">'+row.replay.commands.length+' commandes joueur · '+row.replay.players+' joueur'+
          (row.replay.players===1?'':'s')+' · '+e(replayPlatforms[row.replay.platform])+'</p>':'')+'</div>'+
        action('scenario','Modifier le scénario',row.id)+'</li>').join('')+'</ul>':'<p class="small-copy">Aucun scénario pour ce projet.</p>'));
    if(id==='activity') {
      const percent=new Intl.NumberFormat('fr',{style:'percent',maximumFractionDigits:1});
      const rows=[...book.activity].sort((a,b)=>a.version.localeCompare(b.version,'fr',{numeric:true})||b.date.localeCompare(a.date)||a.scene.localeCompare(b.scene,'fr'));
      area.innerHTML=card('Suivi des joueurs','<p class="small-copy">Reporte les chiffres disponibles pour une étape du jeu, par exemple depuis Roblox Analytics.</p>'+
        action('activity','Ajouter une mesure','','button primary','plus')+(rows.length?'<ul class="game-test-list">'+rows.map(row=>{
          const stopped=row.started-row.continued;
          const related=activityFeedback(row,book);
          return '<li><div><strong>'+e(row.scene)+'</strong><p class="small-copy">'+e(row.version+' · '+row.date+(row.source?' · '+row.source:''))+'</p>'+
            '<p>'+stopped+' sur '+row.started+' ont quitté l’étape · '+percent.format(stopped/row.started)+'</p>'+
            '<progress max="'+row.started+'" value="'+row.continued+'" aria-label="Joueurs qui ont continué"></progress>'+
            '<details><summary>Retours de cette version ('+related.length+')</summary>'+
            (related.length?'<ul>'+related.map(report=>'<li>'+e(reportTypes[report.type])+' · '+e(report.body)+'</li>').join('')+'</ul>':
              '<p class="small-copy">Aucun retour associé à cette étape et à cette version.</p>')+'</details></div>'+
            action('activity','Modifier la mesure',row.id)+'</li>';
        }).join('')+'</ul>':'<p class="small-copy">Aucune mesure enregistrée.</p>'));
    }
    if(id==='sessions') area.innerHTML=card('Groupes de test',action('group','Ajouter un groupe','','button primary','plus')+
      (book.groups.length?'<ul class="game-test-list">'+book.groups.map(group=>{
        const used=actualVersion(group,book.groups);
        const didUse=group.used?'Code relevé '+group.used+' · '+(used||'Version inconnue'):'Code utilisé à relever pendant le test';
        return '<li><div><strong>'+e(group.name)+'</strong><p>'+e(group.version)+' · <code>'+e(group.code)+'</code></p>'+
          '<p class="small-copy">'+e(didUse)+'</p>'+(group.used&&group.used!==group.code?'<p class="asset-warning">Le code relevé diffère du code attribué.</p>':'')+
          (group.notes?'<p>'+e(group.notes)+'</p>':'')+'</div>'+action('group','Modifier le groupe',group.id)+'</li>';
      }).join('')+'</ul>':'<p class="small-copy">Aucun groupe enregistré.</p>'));
    if(id==='plan') {
      const duration=book.plans.reduce((sum,row)=>sum+row.discover+row.practice+row.finish,0);
      area.innerHTML=card('Durée prévue par niveau',action('plan','Planifier un niveau','','button primary','plus')+
        (book.plans.length?'<p>Durée totale prévue · <strong>'+duration+' min</strong></p><ul class="game-test-list">'+book.plans.map(row=>
          '<li><div><strong>'+e(row.scene)+'</strong><p>Découverte '+row.discover+' min · Maîtrise '+row.practice+' min · Résolution '+row.finish+' min</p>'+
          (row.notes?'<p>'+e(row.notes)+'</p>':'')+'</div>'+action('plan','Modifier les durées',row.id)+'</li>').join('')+'</ul>':'') )+
        card('Guide d’entretien joueur','<div class="field-line">'+action('interview','Préparer les questions','','button','book')+
          (book.interview?action('export','Exporter les questions','','text-button','download'):'')+'</div>'+
          (book.interview?'<article class="note-body">'+markdown(book.interview)+'</article>':'<p class="small-copy">Prépare les questions à poser après la partie.</p>'));
    }
    if(id==='vocab') area.innerHTML=card('Termes communs',action('term','Ajouter un terme','','button primary','plus')+
      (book.terms.length?'<ul class="game-test-list">'+book.terms.map(term=>
        '<li><div><strong>'+e(term.title)+'</strong><p>'+e(term.definition)+'</p>'+
        (term.aliases.length?'<p class="small-copy">Variantes · '+e(term.aliases.join(', '))+'</p>':'')+'</div>'+action('term','Modifier le terme',term.id)+'</li>').join('')+'</ul>':
        '<p class="small-copy">Ajoute des termes communs pour rapprocher les mots des testeurs dans la synthèse.</p>'));
  }

  paint(scope) {
    const {book}=scope,{scene,type,group}=this.filter;
    const query=termKey(scene||'');
    const rows=book.reports.filter(row=>(!type||row.type===type)&&(!group||row.group===group)&&
      (!query||termKey(row.scene+' '+row.moment).includes(query)));
    const themes=feedbackThemes(book,rows);
    const notes=rows.map(row=>{
      const team=book.groups.find(group=>group.id===row.group);
      const version=row.version||team&&actualVersion(team,book.groups)||'';
      const details=[row.scene,row.moment,row.minute,version,team?.name,row.player,nowLabel(row.when)].filter(Boolean);
      return '<li><div><strong>'+e(reportTypes[row.type])+'</strong><p class="small-copy">'+e(details.join(' · '))+'</p><p>'+e(row.body)+'</p>'+
        (row.steps?'<details><summary>Étapes et résultat attendu</summary><p class="game-test-multiline">'+e(row.steps)+'</p><p>'+e(row.expected)+'</p></details>':'')+
        (row.tags.length?'<p class="small-copy">'+e(row.tags.join(', '))+'</p>':'')+'</div>'+action('report','Modifier le retour',row.id)+'</li>';
    });
    scope.panel.querySelector('.game-test-results').innerHTML=
      card('Observations et retours',notes.length?'<ul class="game-test-list">'+notes.join('')+'</ul>':'<p class="small-copy">Aucune observation pour ce filtre.</p>')+
      (themes.length?card('Synthèse des avis', '<ul class="game-test-themes">'+themes.map(theme=>'<li><strong>'+e(theme.title)+'</strong><span>'+
        theme.players+' testeur'+(theme.players===1?'':'s')+' · '+e(theme.scenes.join(', '))+'</span></li>').join('')+'</ul>'):'');
  }

  edit(scope,kind,id) {
    const {book}=scope;
    const items={report:book.reports,group:book.groups,term:book.terms,plan:book.plans,scenario:book.scenarios,activity:book.activity};
    const row=(items[kind]||[]).find(entry=>entry.id===id)||{};
    this.active={scope,kind,row};
    const limits='maxlength="120"';
    let body;
    if(kind==='report') body=
      select('Type de retour','type',reportTypes,row.type||'feedback')+
      '<div class="pref-pair">'+select('Groupe lié','group',{'':'Aucun',...Object.fromEntries(book.groups.map(group=>[group.id,group.name]))},row.group||'')+
      input('Version observée','version',row.version,'maxlength="72"')+
      input('Niveau ou scène','scene',row.scene,'required maxlength="100"')+input('Moment ou mécanique','moment',row.moment,limits)+
      input('Alias du testeur','player',row.player,'maxlength="80"')+
      input('Heure ou minute du test','minute',row.minute,'maxlength="8" placeholder="Ex. 12 min"')+'</div>'+
      textarea('Observation ou avis','body',row.body,'required maxlength="1600"')+
      textarea('Étapes pour reproduire le bug','steps',row.steps,'maxlength="1600"')+
      textarea('Résultat attendu','expected',row.expected,'maxlength="900"')+
      input('Thèmes séparés par des virgules','tags',row.tags?.join(', '),'maxlength="340"');
    if(kind==='group') body=input('Nom du groupe','name',row.name,'required maxlength="120"')+
      input('Version attribuée','version',row.version,'required maxlength="72"'+(row.id?' readonly':''))+
      '<div class="pref-pair">'+input('Code à donner au groupe','code',row.code||newCode(book),'required maxlength="12"'+(row.id?' readonly':''))+
      input('Code relevé pendant le test','used',row.used,'maxlength="12"')+'</div>'+
      textarea('Notes sur le groupe','notes',row.notes,'maxlength="500"');
    if(kind==='term') body=input('Terme commun','title',row.title,'required maxlength="50"')+
      input('Variantes séparées par des virgules','aliases',row.aliases?.join(', '),'maxlength="300"')+
      textarea('Définition','definition',row.definition,'required maxlength="380"');
    if(kind==='plan') body=input('Niveau ou scène','scene',row.scene,'required maxlength="100"')+
      '<div class="game-test-minutes">'+[['discover','Découverte'],['practice','Maîtrise'],['finish','Résolution']].map(([key,label])=>
        input(label+' (min)',key,row[key]??0,'type="number" min="0" max="360" step="1" required')).join('')+'</div>'+
      textarea('Notes de préparation','notes',row.notes,'maxlength="500"');
    if(kind==='interview') body=textarea('Questions à poser après la partie','interview',book.interview||interviewStarter,'maxlength="6000" required');
    if(kind==='scenario') body=input('Nom du scénario','name',row.name,'required maxlength="90"')+
      input('Place ou niveau','place',row.place,'required maxlength="90"')+input('Version testée','version',row.version,'maxlength="72"')+
      textarea('Une étape par ligne','steps',row.steps?.join('\n'),'required maxlength="4000"')+
      textarea('Résultat attendu','expected',row.expected,'required maxlength="900"')+
      select('État du test','result',scenarioResults,row.result||'pending')+
      textarea('Résultat observé','observed',row.observed,'maxlength="1600"')+
      (scope.project.type==='roblox'?'<details'+(row.studio?.length?' open':'')+'><summary>Vérifications automatiques dans Roblox Studio</summary>'+
        '<p class="small-copy">Repère l’objet sous Workspace dans l’Explorateur de Studio. S’il est rangé dans un dossier, écris par exemple <code>Décor/Porte</code>.</p>'+
        '<div class="section-stack" data-studio-checks>'+(row.studio?.length?row.studio.map(studioCheck).join(''):studioCheck())+'</div>'+
        '<button type="button" class="button ghost" data-game-tests="add-check"'+(row.studio?.length===maxStudioChecks?' disabled':'')+
        '>Ajouter une vérification</button></details>'+
        '<details'+(row.replay?' open':'')+'><summary>Rejouer les actions du joueur</summary>'+
        '<p class="small-copy">Lance un test dans Roblox Studio et relie cette fenêtre avant d’envoyer le scénario. Pour un essai à plusieurs, démarre le serveur de test et ses joueurs dans Studio.</p>'+
        '<div class="field-line">'+select('Mode de test','replay-platform',replayPlatforms,row.replay?.platform||'any')+
        input('Nombre de joueurs','replay-players',row.replay?.players??1,'type="number" min="1" max="4" step="1" required')+'</div>'+
        '<ol class="game-replay-list" data-replay-commands>'+((row.replay?.commands||[]).map(replayCommand).join(''))+'</ol>'+
        '<button type="button" class="button ghost" data-game-tests="add-command"'+(row.replay?.commands.length===maxReplayCommands?' disabled':'')+
        '>Ajouter une commande</button></details>':'');
    if(kind==='activity') body=input('Étape observée','scene',row.scene,'required maxlength="100" placeholder="Ex. Tutoriel"')+
      input('Version du jeu','version',row.version,'required maxlength="72"')+
      input('Date de mesure','date',row.date||dayKey(),'type="date" required')+
      '<div class="field-line">'+input('Joueurs arrivés','started',row.started??'','type="number" min="1" max="1000000000" step="1" required')+
      input('Joueurs qui ont continué','continued',row.continued??'','type="number" min="0" max="1000000000" step="1" required')+'</div>'+
      input('Source des chiffres','source',row.source,'maxlength="150" placeholder="Ex. Roblox Analytics"');
    const titles={report:'Fiche de retour',group:'Groupe de test',term:'Terme du glossaire',plan:'Durée d’un niveau',interview:'Questions d’entretien',scenario:'Scénario de test',activity:'Mesure de fréquentation'};
    this.show('game-test-editor',titles[kind],'<form class="section-stack" data-test-editor="'+kind+'">'+body+
      '<div class="dialog-actions"><button class="button primary" type="submit">Enregistrer</button></div></form>');
  }

  async submit(form) {
    const edit=this.active;
    if(!edit||!this.current(edit.scope)||edit.scope.source.blocked||this.saving) throw new Error('Rouvre cette fiche depuis le projet actif.');
    const {scope,kind,row}=edit;
    const fields={...Object.fromEntries(new FormData(form)),id:row.id||crypto.randomUUID(),when:row.when};
    if(kind==='scenario') fields.studio=[...form.querySelectorAll('[data-studio-check]')].map(check=>{
      const path=check.querySelector('input').value.trim();
      const absent=check.querySelector('select').value==='absent';
      return path?(absent?'- ':'+ ')+path:'';
    }).filter(Boolean).join('\n');
    const commands=form.querySelector('[data-replay-commands]');
    if(kind==='scenario'&&commands?.children.length) fields.replay={platform:fields['replay-platform'],players:fields['replay-players'],
      commands:[...commands.children].map(node=>{
        const get=name=>node.querySelector('[name=replay-'+name+']').value;
        return {action:get('action'),player:get('player'),seconds:get('time'),path:get('path')};
      })};
    const book={...scope.book};
    if(kind==='interview') book.interview=fields.interview.trim();
    else {
      const keys={report:'reports',group:'groups',term:'terms',plan:'plans',scenario:'scenarios',activity:'activity'};
      const key=keys[kind],entries=book[key];
      const saved={report:reportFrom,group:groupFrom,term:termFrom,plan:planFrom,scenario:scenarioFrom,activity:activityFrom}[kind](fields,book);
      if(!row.id&&entries.length>=400) throw new Error('Ce carnet contient déjà 400 fiches de ce type.');
      if(kind==='group'&&entries.some(item=>item.id!==row.id&&item.code===saved.code)) throw new Error('Ce code a déjà été donné à un autre groupe.');
      if(kind==='term'&&entries.some(item=>item.id!==row.id&&[item.title,...item.aliases].map(termKey)
        .some(word=>[saved.title,...saved.aliases].map(termKey).includes(word)))) throw new Error('Un terme ou synonyme est déjà dans le glossaire.');
      book[key]=row.id?entries.map(item=>item.id===row.id?saved:item):[...entries,saved];
    }
    this.saving=true;
    try {
      await this.save(scope.source,book);
      if(form.isConnected&&this.active===edit) this.close();
      this.notify('Carnet de test enregistré.');
    } finally {this.saving=false;}
  }

  click(event) {
    const button=event.target.closest('button[data-game-tests]');
    const scope=this.scope;
    if(!button||!this.current(scope)) return;
    const {gameTests:kind,value}=button.dataset;
    if(kind==='add-check'||kind==='remove-check') {
      const form=button.closest('[data-test-editor="scenario"]');
      if(!form||this.active?.scope!==scope) return;
      const checks=form.querySelector('[data-studio-checks]');
      const add=form.querySelector('[data-game-tests=add-check]');
      if(kind==='add-check'&&checks.children.length<maxStudioChecks) {
        checks.insertAdjacentHTML('beforeend',studioCheck());
        checks.lastElementChild.querySelector('input').focus();
      }
      if(kind==='remove-check') {
        button.closest('[data-studio-check]').remove();
        add.disabled=false;
        add.focus();
      }
      add.disabled=checks.children.length>=maxStudioChecks;
    } else if(['add-command','remove-command','earlier-command','later-command'].includes(kind)) {
      const form=button.closest('[data-test-editor="scenario"]');
      if(!form||this.active?.scope!==scope) return;
      const list=form.querySelector('[data-replay-commands]'),current=button.closest('[data-replay-command]');
      const add=form.querySelector('[data-game-tests=add-command]');
      if(kind==='add-command'&&list.children.length<maxReplayCommands) {
        list.insertAdjacentHTML('beforeend',replayCommand());
        list.lastElementChild.querySelector('select').focus();
      }
      if(kind==='remove-command') {current.remove();add.disabled=false;add.focus();}
      if(kind==='earlier-command'&&current.previousElementSibling) list.insertBefore(current,current.previousElementSibling);
      if(kind==='later-command'&&current.nextElementSibling) list.insertBefore(current.nextElementSibling,current);
      add.disabled=list.children.length>=maxReplayCommands;
    } else if(kind==='tab') this.showTab(scope,value);
    else if(kind==='export') {
      const text='# Questions pour les testeurs · '+scope.project.title+'\n\n'+scope.book.interview+'\n';
      void this.bridge.exportFile('md','Guide d’entretien joueur.md',new TextEncoder().encode(text))
        .then(saved=>{if(saved)this.notify('Questions exportées.');}).catch(error=>this.notify(error.message));
    } else {
      try {this.edit(scope,kind,value);} catch(error) {this.notify(error.message);}
    }
  }
}
