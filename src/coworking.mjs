import { AgentActivity,phaseLabels } from '../desktop/agent-state.mjs';
import { beginOfficeTrace, officeFrame, traceSnapshot } from './cowork-trace.mjs';
import { CoworkRoutineStudio, routineMarkup } from './cowork-routine-studio.mjs';
import floorPlan from './coworking-assets/grand-bureau.webp';
import { floorWidth, floorHeight, OfficeCamera, officeControls } from './cowork-office.mjs';
import { escapeHtml } from './model.mjs';
import { icon } from './icons.mjs';
import { store } from './storage.mjs';
import { durationLabel, groupAgentEvents, observedPeriods, toolLabels } from './cowork-insights.mjs';
import './coworking.css';

const e=escapeHtml;
const entrance={point:[720,901],approach:[[503,523],[503,845],[720,845]]};
const work=[
  [240,389,144],[550,389,442],[849,389,747],[345,389,443],
  [650,389,748],[950,389,1054],[249,224,145],[351,224,442],
  [552,224,442],[651,224,748],[845,224,748],[947,224,1055],
].map(([x,y,aisle])=>({point:[x,y],approach:y<300?[[aisle,523],[aisle,189],[x,189]]:[[x,523]]}));
const lounge=[
  [1124,821],[1159,804],[1212,792],[1309,819],
  [1251,771],[1354,819],[1399,859],[1278,870],
  [1145,879],[1218,901],[1310,911],[1397,916],
].map(([x,y])=>({point:[x,y],approach:[[943,523],[943,784],[1088,784],[1088,y]]}));
const meeting=[
  [1244,260],[1304,259],[1368,259],[1414,247],
  [1187,237],[1198,270],[1234,167],[1294,162],
  [1360,166],[1424,186],[1450,220],[1450,251],
].map(([x,y])=>({point:[x,y],approach:[[1062,523],[1062,253],[1163,254],[1163,y]]}));
const sharedActivities=new Set(['Délégation à un sous-agent','Message à un agent','Présentation du plan']);
const peoplePerRoom=work.length;
const clock=new Intl.DateTimeFormat('fr',{hour:'2-digit',minute:'2-digit',second:'2-digit'});
const activePhase=new Set(['working','tool','permission']);
const roleNames={Explore:'Exploration',Plan:'Planification','general-purpose':'Généraliste'};
const agentLabel=({name,kind,slot})=>kind==='lead'?name:(Object.hasOwn(roleNames,name)?roleNames[name]:name)+' · '+String(slot).padStart(2,'0');
const preset={state:'off',canConnect:false,terminal:'Terminal',command:'',sessions:[]};
const missions={
  build:{name:'Construire',roles:['Explorer les fichiers concernés','Proposer la plus petite modification utile','Vérifier le résultat avec un test ciblé']},
  game:{name:'Prototyper un jeu',roles:['Décrire ce que fait le joueur','Préparer une première version jouable','Jouer le prototype et relever les difficultés']},
  roblox:{name:'Construire dans Roblox',roles:['Préparer les scripts Luau dans le dossier du jeu','Indiquer où placer chaque script dans Roblox Studio','Proposer un test de la place et relever les résultats']},
  video:{name:'Préparer un montage',roles:['Relire la liste de plans et leur durée cible','Repérer les passages à vérifier à partir des notes','Proposer l’ordre des chapitres et signaler les médias manquants']},
  study:{name:'Préparer un cours',roles:['Résumer les notions à partir des sources du projet','Créer des exercices ou des cartes de révision','Vérifier les réponses et signaler les points à revoir']},
  art:{name:'Avancer un dessin',roles:['Définir la composition et la palette','Préparer un croquis ou des fichiers de référence','Indiquer les étapes pour terminer le dessin']},
  business:{name:'Développer une idée',roles:['Lister les besoins et les hypothèses','Estimer les coûts à partir des données disponibles','Préparer le prochain test et ses critères de réussite']},
  planning:{name:'Organiser le travail',roles:['Identifier les tâches et leurs dépendances','Proposer des priorités et un planning réaliste','Indiquer les décisions encore ouvertes']},
  review:{name:'Relire un projet',roles:['Examiner la structure sans la modifier','Repérer les défauts et les tests manquants','Synthétiser les résultats et les prochaines étapes']},
};
const modes={levels:'game',roblox:'roblox',montage:'video',study:'study',homework:'study',drawing:'art',business:'business',budget:'business',agenda:'planning',journal:'planning'};
const maxTemplates=24;
const templatesKey='coworking-mission-templates';
const officesKey='coworking-office-names';
const validTemplate=item=>item && typeof item.id==='string' && item.id.startsWith('custom-') &&
  typeof item.name==='string' && item.name.length>0 && item.name.length<=60 &&
  typeof item.goal==='string' && item.goal.length<=1800 && Array.isArray(item.roles) &&
  item.roles.length>0 && item.roles.length<=5 && item.roles.every(role=>typeof role==='string' && role.length>0 && role.length<=180);
const activityFilters={
  all:{label:'Toute l’activité',kinds:[]},
  tools:{label:'Outils',kinds:['PreToolUse','PostToolUse','PostToolUseFailure']},
  read:{label:'Lectures et recherches',group:'read'},
  write:{label:'Modifications de fichiers',group:'write'},
  terminal:{label:'Terminal',group:'terminal'},
  web:{label:'Web',group:'web'},
  other:{label:'Autres outils',group:'other'},
  requests:{label:'Autorisations',kinds:['PermissionRequest']},
  agents:{label:'Sessions et sous-agents',kinds:['SessionStart','SessionEnd','SubagentStart','SubagentStop','Stop','StopFailure']},
};
const demoActors={research:'Éclaireur',build:'Maquette',check:'Vérification'};

function action(id,label,symbol='',kind='button') {
  return '<button type="button" class="'+kind+'" data-agent-action="'+id+'">'+(symbol?icon(symbol):'')+e(label)+'</button>';
}

function sessionLabel(session,sessions) {
  return session.project+(sessions.some(other=>other.id!==session.id&&other.project===session.project)?' · '+session.id.slice(-7):'');
}

function setMarkup(target,html) {
  if(target.dataset.rendered===html) return;
  const focused=target.contains(document.activeElement) ? document.activeElement?.dataset.agentId : null;
  target.dataset.rendered=html;
  target.innerHTML=html;
  if(focused) [...target.querySelectorAll('[data-agent-id]')].find(item=>item.dataset.agentId===focused)?.focus({preventScroll:true});
}
function pointFor(agent) {
  const seat=agent.slot%peoplePerRoom;
  if(['done','ready','ended'].includes(agent.phase)) return lounge[seat];
  if(agent.phase==='tool' && sharedActivities.has(agent.detail)) return meeting[seat];
  return work[seat];
}
const xPercent = x => x*100/floorWidth;
const yPercent = y => y*100/floorHeight;
const transformPoint = ([x,y])=>({left:xPercent(x)+'%',top:yPercent(y)+'%'});

function walkPoints(from,to) {
  if(from===to) return [];
  return [from.point,...from.approach.toReversed(),...to.approach,to.point]
    .filter(([x,y],i,list)=>!i||x!==list[i-1][0]||y!==list[i-1][1]);
}

export class Coworking {
  constructor({root,bridge,notify,isVisible,quiet,show,close,createDesk,missionContext,routineContext,saveRoutine}) {
    Object.assign(this,{root,bridge,notify,isVisible,quiet,show,close,missionContext});
    this.live={...preset,canConnect:!!bridge.connectAgents};
    this.mode='live';
    this.room=0;
    this.agentId=null;
    this.sessionId=null;
    this.selection=null;
    this.eventFilter='all';
    this.groupEvents=store.read('coworking-group-events',true)===true;
    this.folded=store.read('coworking-plan-folded',false)===true;
    this.compareIds=[];
    this.routines=new CoworkRoutineStudio(this,routineContext,saveRoutine);
    const offices=store.read(officesKey,[]);
    this.offices=new Map((Array.isArray(offices)?offices:[]).filter(pair=>Array.isArray(pair)&&pair.length===2&&
      typeof pair[0]==='string'&&typeof pair[1]==='string'&&pair[1].length<=50).slice(0,128));
    const stored=store.read(templatesKey,[]);
    this.customMissions=new Map((Array.isArray(stored)?stored.filter(validTemplate).slice(0,maxTemplates):[]).map(item=>[item.id,item]));
    const saved=store.read('coworking-mission-preset','build');
    this.missionPreset=this.mission(saved)?saved:'build';
    this.missionGoal=this.customMissions.get(this.missionPreset)?.goal||'';
    this.scope={view:'home',projectPath:'',notePath:''};
    this.editingTemplate=null;
    this.characters=new Map();
    this.desk=createDesk(id=>{
      if(this.mode!=='live') return;
      this.sessionId=id;
      if(this.isVisible()) this.update();
    });
    this.desk.onState=()=>this.updateOverview(this.currentSession(),this.snapshot.state);
    bridge.onAgents?.(snapshot=>{
      this.live=snapshot;
      if(this.capture) {
        const session=snapshot.sessions.find(row=>row.id===this.capture.session);
        if(session&&(!officeFrame(this.capture,session)||session.closed)) this.finishCapture();
      }
      if(this.isVisible() && this.mode==='live') this.update();
    });
  }

  mount() {
    this.root.classList.add('coworking-view');
    this.root.classList.toggle('quiet',this.quiet());
    const mission='<details class="cowork-mission"><summary>Préparer une mission</summary><div class="cowork-mission-content">'+
      '<label class="field">Équipe<select id="cowork-mission-preset"></select></label><ul id="cowork-mission-roles"></ul>'+
      '<div class="field-line cowork-template-actions">'+action('new-template','Nouveau modèle','plus')+
      '<span id="cowork-template-edit"></span></div><div id="cowork-template-editor"></div>'+
      '<div class="field-line"><div class="field"><label for="cowork-mission-space">Espace</label><select id="cowork-mission-space"></select></div>'+
      '<div class="field"><label for="cowork-mission-project">Projet</label><select id="cowork-mission-project"></select></div></div><p class="cowork-note" id="cowork-mission-context" hidden></p>'+
      '<label class="field">Objectif<textarea id="cowork-mission-goal" rows="3" maxlength="1800" placeholder="Par exemple, tester la première mécanique de mon jeu.">'+e(this.missionGoal)+'</textarea></label>'+
      '<div class="field-line">'+(this.desk.enabled?action('desk-mission','Préparer dans Claude Code','sparkles','button primary'):'')+action('copy-mission','Copier la mission','copy','button')+
      '<p class="cowork-note" id="cowork-mission-status" role="status">Colle la mission dans le terminal Claude Code de ton projet.</p></div></div></details>';
    this.root.innerHTML='<header class="cowork-heading workspace-hero" data-surface="coworking"><div><h1>Coworking</h1><p>Les missions et l’activité de ton équipe.</p></div>'+
      '<div class="segmented cowork-mode" aria-label="Source de l’activité">'+action('live','En direct','bolt','')+
      action('demo','Démonstration','play','')+'</div></header>'+
      '<div class="cowork-link" id="cowork-link" aria-label="Liaison Claude Code"></div>'+
      '<div id="cowork-requests"></div><div class="cowork-layout"><section class="cowork-office" aria-label="Plan du coworking"><div class="cowork-toolbar"><div id="cowork-session"></div><div id="cowork-room"></div>'+
      action('new-mission','Donner une mission','sparkles','button ghost')+
      '<button class="text-button" type="button" data-agent-action="fold" aria-controls="cowork-floor"></button></div>'+
      '<div class="cowork-office-label" id="cowork-office-label"></div><div id="cowork-minimap"></div>'+
      '<div class="cowork-stage" id="cowork-stage">'+officeControls()+
      '<div class="cowork-selection" id="cowork-selected" hidden><div><strong></strong><span></span></div>'+
      action('go-activity','Voir l’activité','arrow','cowork-zone')+'</div>'+
      '<div class="cowork-floor" id="cowork-floor" role="region" aria-label="Plan interactif du bureau" aria-describedby="cowork-camera-help" tabindex="0">'+
      '<div class="cowork-scene-field"><div class="cowork-scene"><img class="cowork-plan" src="'+e(floorPlan)+
      '" alt="Un atelier avec trois îlots de bureaux, une salle de réunion, un studio, un jardin d’hiver, un accueil et un salon" width="'+floorWidth+'" height="'+floorHeight+'" draggable="false">'+
      '<div class="cowork-characters" id="cowork-characters"></div></div></div></div>'+
      '<p class="cowork-camera-help" id="cowork-camera-help">Zoome avec + ou −, puis glisse ou utilise les flèches pour te déplacer.</p></div>'+
      '<div class="cowork-empty" id="cowork-empty"></div>'+
      '<div class="cowork-legend" id="cowork-legend"></div><section class="cowork-team"><div class="cowork-panel-heading"><h2>Équipe</h2><span id="cowork-count"></span></div><div id="cowork-roster" class="cowork-roster"></div></section></section>'+
      '<div class="cowork-workbench"><div class="cowork-overview" id="cowork-overview" aria-label="Suivi de la mission"></div>'+mission+'</div>'+
      '<aside class="cowork-side" aria-label="Commandes et activité"><div id="cowork-desk"></div>'+
      '<section class="cowork-activity cowork-log"><div class="cowork-panel-heading"><h2 id="cowork-activity-heading" tabindex="-1">Activité</h2><div id="cowork-reset"></div></div>'+
      '<label class="cowork-filter">Filtrer l’activité<select id="cowork-filter">'+Object.entries(activityFilters).map(([id,filter])=>
        '<option value="'+id+'" '+(id===this.eventFilter?'selected':'')+'>'+filter.label+'</option>'
      ).join('')+'</select></label><label class="cowork-group"><input id="cowork-group-events" type="checkbox"'+
      (this.groupEvents?' checked':'')+'> Regrouper les répétitions</label>'+
      '<details class="cowork-observation" id="cowork-observation" hidden><summary>États et durées de l’agent</summary>'+
      '<div id="cowork-observation-content"></div></details><div id="cowork-events"></div></section></aside></div>'+
      '<details class="cowork-comparison" id="cowork-comparison" hidden><summary>Comparer deux sessions</summary>'+
      '<div id="cowork-comparison-select"></div><div id="cowork-comparison-content"></div></details>'+
      '<details class="cowork-comparison" id="cowork-replays"><summary>Relecture des déplacements</summary><div id="cowork-replay-tools"></div></details>'+
      routineMarkup;
    this.characters.clear();
    this.camera=new OfficeCamera(this.root.querySelector('#cowork-stage'));
    this.root.querySelector('.cowork-layout').addEventListener('keydown',event=>this.navigate(event));
    this.desk.mount(this.root.querySelector('#cowork-desk'));
    this.updateMission();
    this.updateMissionContext();
    this.update();
    this.resumeDemo();
    if(this.bridge.agents) void this.bridge.agents().then(snapshot=>{
      this.live=snapshot;
      if(this.isVisible() && this.mode==='live') this.update();
    }).catch(error=>this.notify(error.message));
  }

  reduceMotion(value) {
    this.root.classList.toggle('quiet',value);
    if(value) for(const avatar of this.characters.values()) avatar.walk?.cancel();
  }

  navigate(event) {
    const motions={ArrowUp:-1,ArrowLeft:-1,ArrowDown:1,ArrowRight:1};
    const from=event.target;
    for(const selector of ['.cowork-map-room','.cowork-avatar','.cowork-person','.cowork-events li']) {
      if(!from.matches(selector)) continue;
      if(!Object.hasOwn(motions,event.key)&&event.key!=='Home'&&event.key!=='End') return;
      const nodes=[...this.root.querySelectorAll(selector)];
      const index=nodes.indexOf(from);
      if(index<0||nodes.length<2) return;
      event.preventDefault();
      const next=event.key==='Home'?0:event.key==='End'?nodes.length-1:(index+motions[event.key]+nodes.length)%nodes.length;
      nodes[next].focus();
      return;
    }
  }

  unmount() {
    this.camera.destroy();
    this.desk.unmount();
    this.missionGoal=this.root.querySelector('#cowork-mission-goal')?.value ?? this.missionGoal;
    this.editingTemplate=null;
    if(this.animation) clearInterval(this.animation);
    clearTimeout(this.playTimer);
    this.playback=null;
    this.animation=null;
    this.root.classList.remove('coworking-view','quiet');
    this.characters.clear();
  }

  get snapshot() {
    if(this.playback) return traceSnapshot(this.playback.trace,this.playback.index);
    return this.mode==='demo' ? {state:'demo',sessions:this.demo?.snapshot() || []} : this.live;
  }

  currentSession() {
    const {sessions}=this.snapshot;
    return sessions.find(item=>item.id===this.sessionId) || sessions[0];
  }

  updateOverview(session,mode) {
    const target=this.root.querySelector('#cowork-overview');
    if(!target) return;
    const agents=session?.agents??[];
    const running=agents.filter(agent=>agent.phase==='working'||agent.phase==='tool');
    const desk=mode!=='demo'&&mode!=='review'&&session?.id===this.desk.state.sessionId?this.desk.state:null;
    const waiting=desk?.requests.length||agents.filter(agent=>agent.phase==='permission').length;
    const answer=desk?.messages.findLast(message=>message.role!=='user')?.text;
    const ended=agents.filter(agent=>agent.phase==='done').length;
    const activity=running.length?running.map(agent=>agent.detail||agentLabel(agent)).slice(0,2).join(' · '):
      desk?.state==='working'?'Claude traite la mission.':session?.closed?'La session est close.':'Aucun travail actif dans cette session.';
    setMarkup(target,
      '<section><h2>En cours</h2><p>'+e(activity)+'</p>'+action('new-mission','Nouvelle mission','sparkles','button primary')+'</section>'+
      '<section><h2>À toi de jouer</h2><p>'+(waiting?waiting+' autorisation'+(waiting===1?' attendue':'s attendues'):'Aucune décision en attente.')+'</p>'+
      (waiting?action('show-requests','Répondre aux demandes','arrow'):'')+'</section>'+
      '<section><h2>Résultats</h2><p>'+e(answer?answer.trim().replace(/\s+/g,' ').slice(0,135)+(answer.length>135?'…':''):
        ended?ended+' agent'+(ended===1?' a terminé.':'s ont terminé.'):'Les résultats apparaissent après une mission.')+'</p>'+
      (answer?action('read-result','Lire la dernière réponse','file'):'')+'</section>');
  }

  update() {
    const select=selector=>this.root.querySelector(selector);
    if(!select('#cowork-link')) return;
    const {state,canConnect,terminal,command,sessions}=this.snapshot;
    const session=this.currentSession();
    this.updateOverview(session,state);
    select('#cowork-desk').hidden=this.mode==='demo'||!this.desk.enabled||!!this.playback;
    const roster=session?.agents || [];
    if(this.selection!==session?.id) {
      this.selection=session?.id;
      this.room=0;
      this.agentId=null;
    }
    const rooms=Math.max(1,Math.ceil(((roster.at(-1)?.slot??0)+1)/peoplePerRoom));
    this.room=Math.min(this.room,rooms-1);
    const actors=roster.filter(agent=>Math.floor(agent.slot/peoplePerRoom)===this.room);
    const chosen=roster.find(agent=>agent.id===this.agentId);
    if(!chosen) this.agentId=null;
    const selected=select('#cowork-selected');
    selected.hidden=!chosen;
    if(chosen) {
      selected.querySelector('strong').textContent=agentLabel(chosen);
      selected.querySelector('span').textContent=phaseLabels[chosen.phase]+' · '+chosen.detail;
    }

    for(const mode of ['live','demo']) select('[data-agent-action="'+mode+'"]').setAttribute('aria-pressed',String(this.mode===mode));
    let link='';
    if(state==='review') {
      link='<span class="cowork-state-tag simulated">Relecture de la session</span>'+action('review-close','Quitter la relecture','','button ghost');
    } else if(state==='demo') {
      link='<span class="cowork-state-tag simulated"><i></i> Démonstration simulée</span><span class="cowork-spacer"></span>'+
        action('replay','Rejouer','play','button ghost');
    } else if(state==='listening') {
      const received=sessions.some(item=>!item.closed);
      link='<span class="cowork-state-tag online"><i></i> Écoute locale active</span><p>'+(
        received?'Session Claude Code détectée.':'Prêt à suivre une session Claude Code.'
      )+'</p>'+(this.desk.enabled?action('pilot','Piloter Claude Code','sparkles','button primary'):'')+'<details class="cowork-command"><summary>Suivre un terminal existant</summary>'+
        '<div class="cowork-command-box"><p>Dans '+e(terminal)+', ouvre ton projet et colle cette commande.</p><code>'+e(command)+'</code>'+
        action('copy','Copier la commande','copy')+'</div></details>'+action('stop','Arrêter l’écoute','','button ghost');
    } else {
      link='<span class="cowork-state-tag"><i></i> '+(state==='error'?'Liaison indisponible':'Claude Code non relié')+'</span>'+
        '<p>'+(!canConnect?'Connecte ton compte depuis l’application Windows.':'Installe Claude Code ou connecte ton compte depuis l’app.')+'</p>'+
        (this.desk.enabled?action('setup','Configurer Claude Code','sparkles','button primary'):'')+
        (canConnect?'<details class="cowork-command"><summary>Suivre un terminal existant</summary><div class="cowork-command-box">'+
          action('connect',state==='error'?'Relancer la liaison':'Relier Claude Code','link','button ghost')+'</div></details>':action('demo','Voir la démonstration','play','button primary'));
    }
    const preserved=select('#cowork-link details')?.open;
    setMarkup(select('#cowork-link'),link);
    if(preserved && select('#cowork-link details')) select('#cowork-link details').open=true;

    const sessionMenu=sessions.length ?
      '<label class="cowork-session-label"><span>Session</span><select id="cowork-session-select" aria-label="Session Claude Code">'+sessions.map(item=>
        '<option value="'+e(item.id)+'" '+(item.id===session.id?'selected':'')+'>'+e(sessionLabel(item,sessions))+(item.closed?' · fermée':'')+'</option>').join('')+'</select></label>' :
      '<span class="cowork-toolbar-label">'+icon('box')+' Plan des bureaux</span>';
    setMarkup(select('#cowork-session'),sessionMenu);
    setMarkup(select('#cowork-room'),rooms>1?'<label class="cowork-session-label"><span>Salle</span><select id="cowork-room-select" aria-label="Salle du coworking">'+
      Array.from({length:rooms},(_,i)=>'<option value="'+i+'" '+(i===this.room?'selected':'')+'>'+e(this.roomName(session,i))+'</option>').join('')+'</select></label>':'');
    const fold=select('[data-agent-action="fold"]');
    fold.textContent=this.folded?'Déplier le plan':'Replier le plan';
    fold.setAttribute('aria-expanded',String(!this.folded));
    select('#cowork-floor').hidden=this.folded;
    select('#cowork-stage').hidden=this.folded;
    setMarkup(select('#cowork-office-label'),session?'<strong>'+e(session.project)+' · '+e(this.roomName(session,this.room))+
      '</strong>'+action('office','Nommer le bureau','','text-button'):'');
    setMarkup(select('#cowork-minimap'),rooms>1?this.minimap(session,roster,rooms):'');
    const empty=select('#cowork-empty');
    empty.hidden=actors.length>0;
    setMarkup(empty,state==='listening'?'<strong>En attente d’une session</strong><span>Copiez la commande, puis lancez-la dans votre projet.</span>':
      '<strong>L’atelier est prêt</strong><span>Les personnages prennent place lorsqu’un agent démarre.</span>');
    this.positionCharacters(actors);

    const requests=state==='review'?[]:roster.filter(agent=>agent.phase==='permission');
    setMarkup(select('#cowork-requests'), requests.length ? '<div class="cowork-request"><div><strong>'+
      (requests.length===1?'Un agent attend une autorisation':requests.length+' agents attendent une autorisation')+'</strong><p>'+
      (state==='demo'?'Exemple dans la démonstration.':session?.id===this.desk.state.sessionId?'Réponds dans le panneau Claude Code.':'Réponds dans le terminal Claude Code.')+'</p></div>'+
      '<button class="button ghost" type="button" data-agent-action="show-requests">Voir les demandes</button></div>' : '');
    const active=roster.filter(agent=>activePhase.has(agent.phase)).length;
    const done=roster.filter(agent=>agent.phase==='done').length;
    select('#cowork-count').textContent=String(roster.length);
    setMarkup(select('#cowork-legend'),'<div>'+[['tool','En activité'],['permission','Autorisation'],['done','Terminé']].map(([color,label])=>
      '<span><i class="cowork-dot phase-'+color+' state-mark" data-mark="'+(color==='permission'?'wait':color==='done'?'done':'work')+'" aria-hidden="true"></i>'+label+'</span>').join('')+'</div><span class="cowork-total">'+active+' en activité · '+done+' terminé'+(done>1?'s':'')+'</span>');
    setMarkup(select('#cowork-roster'),roster.map(agent=>{
      const room=Math.floor(agent.slot/peoplePerRoom);
      return '<button type="button" data-agent-action="select" data-agent-id="'+e(agent.id)+'" aria-pressed="'+(agent.id===this.agentId)+'" class="cowork-person">'+
        '<span class="cowork-mini" aria-hidden="true" style="--sprite-row:'+((agent.slot%8)*100/7)+'%"></span><span class="cowork-person-text"><strong>'+e(agentLabel(agent))+
        '</strong><small>'+e(agent.kind==='lead'?'Session principale':agent.detail)+(rooms>1?' · '+e(this.roomName(session,room)):'')+'</small></span><i class="cowork-dot phase-'+agent.phase+'" title="'+e(phaseLabels[agent.phase])+'"></i></button>';
    }).join('') || '<p class="cowork-note">Les agents apparaissent ici dès le premier événement.</p>');
    setMarkup(select('#cowork-reset'),chosen?action('clear','Toute l’équipe','','text-button'):'');
    this.updateObservation(chosen);
    this.updateComparison(sessions);
    const filter=activityFilters[this.eventFilter];
    const history=this.groupEvents?session?.eventGroups:session?.events;
    const events=(history||[]).filter(event=>
      (!chosen || event.agentId===chosen.id) &&
      (filter.group?event.toolGroup===filter.group:!filter.kinds.length||filter.kinds.includes(event.kind))
    );
    const visible=(this.groupEvents?groupAgentEvents(events):events).slice(0,18);
    setMarkup(select('#cowork-events'),(chosen?'<p class="cowork-note selected-event">Activité de '+e(chosen.name)+'</p>':'')+(visible.length?
      action('focus-events','Parcourir les événements','','text-button')+'<ol class="cowork-events" aria-label="Événements de la session">'+visible.map(event=>
      '<li tabindex="-1"><i class="cowork-dot phase-'+event.phase+'"></i><div><strong>'+e(event.name)+'</strong><span>'+e(event.detail)+'</span>'+
      (event.count>1?'<small>'+event.count+' occurrences · '+clock.format(event.firstAt)+'–'+clock.format(event.at)+'</small>':'')+
      '</div><time>'+clock.format(event.at)+'</time></li>').join('')+'</ol>':
      '<p class="cowork-note">'+(session?.events.length?'Aucun événement pour ce filtre.':'Les démarrages, outils et fins de travail s’affichent ici.')+'</p>'));
    this.updateReplay(session);
    this.routines.update();
  }

  traceKey() {return 'coworking-reviews:'+JSON.stringify(this.missionContext().vault||'demo');}

  traces() {
    const entries=store.read(this.traceKey(),[]);
    return Array.isArray(entries)?entries.filter(row=>row?.version===1&&row.frames?.length>1&&row.frames.length<=380):[];
  }

  updateReplay(session) {
    const target=this.root.querySelector('#cowork-replay-tools');
    if(!target) return;
    const archives=this.traces(),play=this.playback;
    if(play) {
      const current=play.trace.frames[play.index];
      setMarkup(target,'<div class="field-line">'+action('review-play',play.running?'Mettre en pause la relecture':'Lire la relecture','play')+
        action('review-next','Avancer d’un état','','button')+
        '<label class="field">Position de la relecture<input type="range" min="0" max="'+(play.trace.frames.length-1)+
        '" value="'+play.index+'" id="cowork-replay-position"></label></div><p class="small-copy" role="status">État '+
        (play.index+1)+' sur '+play.trace.frames.length+' · '+durationLabel(current.at)+'</p>');
      return;
    }
    const tap=this.capture?'<p class="small-copy" role="status">Enregistrement des états · '+this.capture.frames.length+'</p>'+
      action('review-stop-record','Arrêter et conserver la relecture'):
      (this.mode==='live'&&session&&!session.closed?action('review-record','Enregistrer les déplacements de cette session','play'):'');
    const listing=archives.map(trace=>'<li><span>'+e(trace.project)+' · '+trace.frames.length+' états</span>'+
      '<button class="text-button" type="button" data-agent-action="review-open" data-agent-id="'+e(trace.id)+'">Revoir '+e(trace.project)+'</button></li>').join('');
    setMarkup(target,'<p class="small-copy">Enregistre les états des personnages sur cet appareil.</p>'+tap+
      (listing?'<ul class="claude-inbox-list">'+listing+'</ul>':''));
  }

  finishCapture() {
    const trace=this.capture,key=this.captureKey;
    this.capture=null;
    this.captureKey=null;
    if(trace?.frames.length<2) {this.notify('La session ne contient pas encore deux états distincts.');return;}
    if(!trace) return;
    try {
      const entries=store.read(key,[]);
      store.write(key,[trace,...(Array.isArray(entries)?entries:[])].slice(0,4));
      this.notify('Relecture enregistrée sur cet appareil.');
    } catch {this.notify('L’espace local est insuffisant pour garder la relecture.');}
  }

  closeReplay() {
    clearTimeout(this.playTimer);
    if(this.playback) this.sessionId=this.playback.previous;
    this.playback=null;
  }

  scheduleReplay() {
    clearTimeout(this.playTimer);
    const play=this.playback;
    if(!play?.running||!this.isVisible()) return;
    if(play.index>=play.trace.frames.length-1) {play.running=false;this.update();return;}
    const delay=play.trace.frames[play.index+1].at-play.trace.frames[play.index].at;
    this.playTimer=setTimeout(()=>{
      if(this.playback!==play||!play.running) return;
      play.index++;
      this.update();
      this.scheduleReplay();
    },Math.max(240,Math.min(1650,delay)));
  }

  roomKey(project,index){return JSON.stringify([project,index]);}

  roomName(session,index) {
    return this.offices.get(this.roomKey(session?.projectId||session?.id,index))||'Salle '+(index+1);
  }

  minimap(session,roster,rooms) {
    return '<div class="cowork-minimap" role="group" aria-label="Mini-plan des salles">'+Array.from({length:rooms},(_,index)=>{
      const actors=roster.filter(agent=>Math.floor(agent.slot/peoplePerRoom)===index);
      const name=this.roomName(session,index);
      const count=actors.length+' agent'+(actors.length===1?'':'s');
      const markers=actors.map(agent=>{
        const [x,y]=pointFor(agent).point;
        return '<i class="cowork-dot phase-'+agent.phase+'" style="left:'+xPercent(x)+'%;top:'+yPercent(y)+'%"></i>';
      }).join('');
      return '<button class="cowork-map-room" type="button" data-agent-action="room" data-agent-id="'+index+'" aria-pressed="'+
        (this.room===index)+'" aria-label="'+e(name+' · '+count)+'"><span class="cowork-map-thumb"><img src="'+e(floorPlan)+
        '" alt="" width="'+floorWidth+'" height="'+floorHeight+'">'+markers+'</span><span>'+e(name)+'</span><small>'+count+'</small></button>';
    }).join('')+'</div>';
  }

  updateObservation(agent) {
    const details=this.root.querySelector('#cowork-observation');
    const content=this.root.querySelector('#cowork-observation-content');
    details.hidden=!agent;
    if(!agent){details.open=false;setMarkup(content,'');return;}
    const periods=observedPeriods(agent).map(period=>'<div><dt>'+period.label+'</dt><dd>'+durationLabel(period.value)+'</dd></div>').join('');
    const timeline=(agent.timeline||[]).map(change=>'<li><time datetime="'+new Date(change.at).toISOString()+'">'+
      clock.format(change.at)+'</time><span><strong>'+e(phaseLabels[change.phase])+'</strong> · '+e(change.detail)+'</span></li>').join('');
    setMarkup(content,'<dl class="cowork-periods">'+periods+'</dl><p class="cowork-note">Durées jusqu’au dernier événement reçu.</p>'+
      '<ol class="cowork-timeline" aria-label="Frise des changements d’état">'+timeline+'</ol>');
  }

  updateComparison(sessions) {
    const details=this.root.querySelector('#cowork-comparison');
    const controls=this.root.querySelector('#cowork-comparison-select');
    const content=this.root.querySelector('#cowork-comparison-content');
    details.hidden=sessions.length<2;
    if(details.hidden){setMarkup(controls,'');setMarkup(content,'');return;}
    const left=sessions.find(session=>session.id===this.compareIds[0])||sessions[0];
    const right=sessions.find(session=>session.id===this.compareIds[1]&&session.id!==left.id)||
      sessions.find(session=>session.id!==left.id);
    this.compareIds=[left.id,right.id];
    const field=(index,label,other)=>'<label class="field">'+label+'<select id="cowork-compare-'+index+'" aria-label="'+label+'">'+
      sessions.filter(session=>session.id!==other.id).map(session=>'<option value="'+e(session.id)+'"'+
        (session.id===this.compareIds[index]?' selected':'')+'>'+e(sessionLabel(session,sessions))+'</option>').join('')+'</select></label>';
    const focused=controls.contains(document.activeElement)?document.activeElement.id:'';
    setMarkup(controls,'<div class="field-line">'+field(0,'Première session',right)+field(1,'Deuxième session',left)+'</div>');
    if(focused) this.root.querySelector('#'+focused)?.focus({preventScroll:true});
    const card=session=>'<section aria-label="'+e('Session '+sessionLabel(session,sessions))+'"><h3>'+e(sessionLabel(session,sessions))+'</h3><ul>'+
      session.agents.map(agent=>'<li><strong>'+e(agentLabel(agent))+'</strong><small>'+
        e((agent.tools||[]).map(tool=>toolLabels[tool]).filter(Boolean).join(' · ')||'Aucun outil signalé')+
        '</small></li>').join('')+'</ul></section>';
    setMarkup(content,'<div class="cowork-compare-cards">'+card(left)+card(right)+'</div>');
  }

  editOffice() {
    const session=this.currentSession();
    if(!session) return;
    this.officeTarget={project:session.projectId||session.id,room:this.room};
    this.show('cowork-office','Nommer le bureau','<form data-form="cowork-office"><p>'+e(session.project)+'</p>'+
      '<label class="field">Nom du bureau<input name="name" maxlength="50" required value="'+
      e(this.roomName(session,this.room))+'"></label><div class="dialog-actions"><button type="submit" class="button primary">'+
      'Enregistrer le nom</button></div></form>');
  }

  saveOffice(form) {
    const target=this.officeTarget;
    const session=this.currentSession();
    if(!target||target.project!==(session?.projectId||session?.id)||target.room!==this.room) throw new Error('Choisis de nouveau le bureau.');
    const name=String(form.get('name')||'').trim();
    if(!name||name.length>50) throw new Error('Choisis un nom de bureau de 50 caractères maximum.');
    const key=this.roomKey(target.project,target.room);
    this.offices.delete(key);
    this.offices.set(key,name);
    if(this.offices.size>128) this.offices.delete(this.offices.keys().next().value);
    store.write(officesKey,[...this.offices]);
    this.close();
    this.update();
  }

  positionCharacters(actors) {
    const layer=this.root.querySelector('#cowork-characters');
    const visible=new Set(actors.map(agent=>agent.id));
    for(const [id,avatar] of this.characters) {
      if(!visible.has(id)) {avatar.element.remove();this.characters.delete(id);}
    }
    for(const agent of actors) {
      let avatar=this.characters.get(agent.id);
      if(!avatar) {
        const element=document.createElement('button');
        element.type='button';
        element.className='cowork-avatar';
        element.dataset.agentAction='select';
        element.dataset.agentId=agent.id;
        element.innerHTML='<span class="cowork-sprite" aria-hidden="true"></span><span class="cowork-avatar-label"></span>';
        layer.append(element);
        avatar={element,position:entrance};
        this.characters.set(agent.id,avatar);
      }
      const {element}=avatar;
      element.dataset.phase=agent.phase;
      element.style.setProperty('--sprite-row',((agent.slot%8)*100/7)+'%');
      element.querySelector('.cowork-avatar-label').textContent=agentLabel(agent);
      element.setAttribute('aria-label',agentLabel(agent)+' · '+phaseLabels[agent.phase]+' · '+agent.detail);
      element.setAttribute('aria-pressed',String(agent.id===this.agentId));
      const next=pointFor(agent);
      const points=walkPoints(avatar.position,next);
      if(points.length) {
        avatar.walk?.cancel();
        Object.assign(element.style,transformPoint(next.point));
        if(!this.quiet() && !window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
          const distance=points.reduce((length,[x,y],i)=>i?length+Math.hypot(x-points[i-1][0],y-points[i-1][1]):0,0);
          avatar.walk=element.animate(points.map(transformPoint),{duration:Math.min(2450,400+distance*.7),easing:'ease-in-out'});
        }
        avatar.position=next;
      }
    }
  }

  async action(name,agentId) {
    try {
      if (name==='connect') {
        this.live=await this.bridge.connectAgents();
        if(this.live.state==='listening') this.notify('Liaison prête. Lancez Claude Code depuis votre projet.');
        else this.notify('La liaison locale n’a pas pu démarrer.');
      } else if(name==='setup') {
        this.desk.focusSetup();
        return;
      } else if(name==='new-mission') {
        this.prepareMission();
        return;
      } else if(name==='read-result') {
        this.desk.focus();
        const answer=this.root.querySelector('#claude-log .claude-message[data-role="assistant"]:last-of-type');
        if(answer) {answer.tabIndex=-1;answer.focus();answer.scrollIntoView({block:'center'});}
        return;
      } else if(name==='pilot') {
        this.desk.focus();
        return;
      } else if (name==='stop') {
        this.live=await this.bridge.stopAgents();
      } else if(name==='copy') {
        await this.bridge.copyAgentCommand();
        this.notify('Commande copiée. Collez-la dans votre terminal de projet.');
      } else if(name==='copy-mission'||name==='desk-mission') {
        const field=this.root.querySelector('#cowork-mission-goal');
        const goal=field.value.trim();
        if(!goal) {field.focus();this.notify('Décris d’abord l’objectif de la mission.');return;}
        const roles=this.mission(this.missionPreset).roles.map(role=>'- '+role).join('\n');
        const {vault,spaces,projects}=this.missionContext();
        const project=projects.find(item=>item.path===this.scope.projectPath);
        if(this.scope.projectPath&&!project) {this.notify('Ce projet a changé. Sélectionne à nouveau un dossier de travail.');return;}
        const space=spaces.find(([id])=>id===this.scope.view)?.[1][0];
        const context=[space&&'Espace Asterelle : '+space,project&&'Projet : '+project.title+' ('+project.label+')',
          project&&'Fichier principal : '+project.title+'.md',this.scope.notePath&&'Note dans le coffre : '+this.scope.notePath].filter(Boolean).join('\n');
        const text=context+'\nObjectif : '+goal+'\n\nÉtapes de travail :\n'+roles+
          '\n\nFais un point sur les résultats, les fichiers concernés et les décisions qui me reviennent.';
        if(name==='desk-mission') {
          this.mode='live';
          this.update();
          this.desk.focus(text,vault?{vault,projectPath:project?.path||''}:null);
          return;
        }
        if(this.bridge.copyAgentMission) await this.bridge.copyAgentMission(text);
        else await navigator.clipboard.writeText(text);
        this.root.querySelector('#cowork-mission-status')?.replaceChildren('Mission copiée. Colle-la dans le terminal Claude Code de ton projet.');
      } else if(name==='focus-events') {
        this.root.querySelector('.cowork-events li')?.focus();
        return;
      } else if(name==='new-template' || name==='edit-template') {
        this.editTemplate(name==='new-template'?null:this.missionPreset);
      } else if(name==='cancel-template') {
        this.closeTemplate();
      } else if(name==='delete-template') {
        this.deleteTemplate();
      } else if(name==='fold') {
        this.folded=!this.folded;
        store.write('coworking-plan-folded',this.folded);
      } else if(name==='office') {
        this.editOffice();
      } else if(name==='room') {
        this.room=Number(agentId);
        this.agentId=null;
      } else if(name==='select') {
        const agent=this.currentSession()?.agents.find(item=>item.id===agentId);
        if(agent) {
          this.agentId=this.agentId===agent.id?null:agent.id;
          this.room=Math.floor(agent.slot/peoplePerRoom);
          if(this.agentId&&this.camera.level>0) this.camera.center(pointFor(agent).point);
        }
      } else if(name==='go-activity') {
        if(document.fullscreenElement?.id==='cowork-stage') await document.exitFullscreen();
        const heading=this.root.querySelector('#cowork-activity-heading');
        heading.focus({preventScroll:true});
        heading.scrollIntoView({block:'nearest'});
        return;
      } else if(name==='show-requests') {
        if(this.currentSession()?.id===this.desk.state.sessionId&&this.desk.state.requests.length) { this.desk.focusPermission();return; }
        this.agentId=null;
        this.eventFilter='requests';
        const filter=this.root.querySelector('#cowork-filter');
        filter.value=this.eventFilter;
        filter.focus();
      } else if(name==='clear') this.agentId=null;
      else if(name==='review-record') {
        const session=this.currentSession();
        if(this.mode==='live'&&session&&!session.closed&&!this.playback&&!this.capture) {
          this.capture=beginOfficeTrace(session);
          this.captureKey=this.traceKey();
        }
      } else if(name==='review-stop-record') this.finishCapture();
      else if(name==='review-open') {
        const trace=this.traces().find(row=>row.id===agentId);
        if(trace) this.playback={trace,index:0,running:false,previous:this.sessionId};
      } else if(name==='review-close') this.closeReplay();
      else if(name==='review-next'&&this.playback) {
        this.playback.running=false;
        this.playback.index=Math.min(this.playback.index+1,this.playback.trace.frames.length-1);
        this.scheduleReplay();
      } else if(name==='review-play'&&this.playback) {
        const play=this.playback;
        play.running=!play.running;
        if(play.running&&play.index===play.trace.frames.length-1) play.index=0;
        this.scheduleReplay();
      }
      else if(name==='live') {
        this.closeReplay();
        clearInterval(this.animation);
        this.animation=null;
        this.mode='live';
        this.sessionId=null;
      } else if(name==='demo'||name==='replay') {
        this.closeReplay();
        this.mode='demo';
        this.sessionId=null;
        this.startDemo();
      }
      if(this.isVisible()) this.update();
    } catch (error) { this.notify(error.message); }
  }

  change(target) {
    if(target.id==='cowork-session-select') this.sessionId=target.value;
    else if(target.id==='cowork-replay-position'&&this.playback) {
      this.playback.index=Number(target.value);this.playback.running=false;this.scheduleReplay();
    }
    else if(target.id==='cowork-room-select') {this.room=+target.value;this.agentId=null;}
    else if(target.id==='cowork-group-events') {
      this.groupEvents=target.checked;
      store.write('coworking-group-events',this.groupEvents);
    }
    else if(target.id==='cowork-compare-0'||target.id==='cowork-compare-1') this.compareIds[Number(target.id.at(-1))]=target.value;
    else if(target.id==='cowork-filter' && Object.hasOwn(activityFilters,target.value)) this.eventFilter=target.value;
    else if(target.id==='cowork-mission-space'||target.id==='cowork-mission-project') {
      const field=target.id==='cowork-mission-space'?'view':'projectPath';
      this.setMissionScope({...this.scope,[field]:target.value,notePath:''});
      return;
    }
    else if(target.id==='cowork-mission-preset' && this.mission(target.value)) {
      this.missionPreset=target.value;
      store.write('coworking-mission-preset',this.missionPreset);
      const saved=this.customMissions.get(this.missionPreset);
      if(saved) this.root.querySelector('#cowork-mission-goal').value=saved.goal;
      this.closeTemplate(false);
      this.updateMission();
      return;
    }
    else return;
    this.update();
  }

  updateMission() {
    const option=([id,mission])=>'<option value="'+e(id)+'" '+(id===this.missionPreset?'selected':'')+'>'+e(mission.name)+'</option>';
    this.root.querySelector('#cowork-mission-preset').innerHTML=Object.entries(missions).map(option).join('')+
      (this.customMissions.size?'<optgroup label="Mes modèles">'+[...this.customMissions].map(option).join('')+'</optgroup>':'');
    this.root.querySelector('#cowork-mission-roles').innerHTML=this.mission(this.missionPreset).roles.map(role=>'<li>'+e(role)+'</li>').join('');
    this.root.querySelector('#cowork-template-edit').innerHTML=this.customMissions.has(this.missionPreset)?
      action('edit-template','Modifier le modèle','','button ghost'):'';
  }

  mission(id) {
    return this.customMissions.get(id) || (Object.hasOwn(missions,id)?missions[id]:null);
  }

  updateMissionContext() {
    const {spaces,projects}=this.missionContext();
    const field=(id,items,value)=>{
      const select=this.root.querySelector(id);
      select.innerHTML=items.map(([id,label])=>'<option value="'+e(id)+'">'+e(label)+'</option>').join('');
      select.value=value;
    };
    field('#cowork-mission-space',spaces.map(([id,[label]])=>[id,label]),this.scope.view);
    field('#cowork-mission-project',[['','Coffre entier'],...projects.map(project=>[project.path,project.title+' · '+project.label])],this.scope.projectPath);
    const note=this.root.querySelector('#cowork-mission-context');
    note.textContent=this.scope.notePath?'Note : '+this.scope.notePath:'';
    note.hidden=!this.scope.notePath;
  }

  setMissionScope(scope) {
    this.scope=scope;
    const project=this.missionContext().projects.find(item=>item.path===scope.projectPath);
    if(!this.customMissions.has(this.missionPreset)) {
      this.missionPreset=modes[scope.view]||(Object.hasOwn(missions,project?.type)?project.type:'build');
    }
    this.closeTemplate(false);
    this.updateMission();
    this.updateMissionContext();
  }

  prepareMission(scope) {
    if(scope) this.setMissionScope(scope);
    this.root.querySelector('.cowork-mission').open=true;
    this.root.querySelector('#cowork-mission-goal').focus();
  }

  editTemplate(id) {
    const saved=this.customMissions.get(id);
    if(!saved && this.customMissions.size>=maxTemplates) {
      this.notify('Tu as '+maxTemplates+' modèles. Modifie un modèle existant pour en réutiliser un.');
      return;
    }
    this.editingTemplate=saved?.id||null;
    const goal=saved?.goal??this.root.querySelector('#cowork-mission-goal').value;
    const roles=(saved??this.mission(this.missionPreset)).roles.join('\n');
    const target=this.root.querySelector('#cowork-template-editor');
    target.innerHTML='<form class="cowork-template-form" data-form="mission-template"><h2>'+(saved?'Modifier le modèle':'Nouveau modèle')+'</h2>'+
      '<label class="field">Nom du modèle<input name="name" maxlength="60" required value="'+e(saved?.name||'')+'"></label>'+
      '<label class="field">Rôles, un par ligne<textarea name="roles" maxlength="904" rows="4" required>'+e(roles)+'</textarea></label>'+
      '<label class="field">Objectif par défaut (facultatif)<textarea name="goal" maxlength="1800" rows="2">'+e(goal)+'</textarea></label>'+
      '<div class="field-line"><button class="button primary" type="submit">Enregistrer le modèle</button>'+
      action('cancel-template','Annuler','','button ghost')+(saved?action('delete-template','Supprimer le modèle','','text-button'):'')+'</div></form>';
    target.querySelector('[name="name"]').focus();
  }

  closeTemplate(focus=true) {
    this.editingTemplate=null;
    this.root.querySelector('#cowork-template-editor').replaceChildren();
    if(focus) this.root.querySelector('#cowork-mission-preset').focus({preventScroll:true});
  }

  saveTemplate(form) {
    const id=this.editingTemplate||'custom-'+crypto.randomUUID();
    const name=String(form.get('name')||'').trim();
    const goal=String(form.get('goal')||'').trim();
    const roles=String(form.get('roles')||'').split(/\r?\n/).map(role=>role.trim()).filter(Boolean);
    const item={id,name,goal,roles};
    if(!validTemplate(item)) throw new Error('Choisis un nom et ajoute de un à cinq rôles de 180 caractères maximum.');
    const entries=new Map(this.customMissions).set(id,item);
    if(entries.size>maxTemplates) throw new Error('Tu as déjà '+maxTemplates+' modèles.');
    store.write(templatesKey,[...entries.values()]);
    this.customMissions=entries;
    this.missionPreset=id;
    store.write('coworking-mission-preset',id);
    this.root.querySelector('#cowork-mission-goal').value=goal;
    this.updateMission();
    this.closeTemplate();
    this.notify('Modèle de mission enregistré.');
  }

  deleteTemplate() {
    const saved=this.customMissions.get(this.editingTemplate);
    if(!saved || !window.confirm('Supprimer le modèle « '+saved.name+' » ?')) return;
    const entries=new Map(this.customMissions);
    entries.delete(saved.id);
    store.write(templatesKey,[...entries.values()]);
    this.customMissions=entries;
    this.missionPreset='build';
    store.write('coworking-mission-preset','build');
    this.updateMission();
    this.closeTemplate();
    this.notify('Modèle supprimé.');
  }

  startDemo() {
    clearInterval(this.animation);
    this.animation=null;
    this.demo=new AgentActivity();
    this.demoTick('SessionStart');
    this.demoTick('UserPromptSubmit');
    this.demoTick('PreToolUse',undefined,'Agent');
    this.demoTick('SubagentStart','research');
    this.demoTick('PreToolUse','research','Grep');
    this.demoTick('SubagentStart','build');
    this.demoTick('PreToolUse','build','Edit');
    this.demoTick('SubagentStart','check');
    this.demoTick('PermissionRequest','check','Bash');
    this.demoSteps=[
      ['PostToolUse','research','Grep'],['PreToolUse','research','Read'],['PostToolUse','build','Edit'],
      ['PreToolUse','check','Bash'],['SubagentStop','research'],['PostToolUse','check','Bash'],
      ['SubagentStop','build'],['SubagentStop','check'],['PostToolUse',undefined,'Agent'],['Stop'],
    ];
    this.resumeDemo();
  }

  demoTick(hook_event_name,agent_id,tool_name) {
    this.demo.accept({
      session_id:'exemple-coworking',cwd:'Atelier / Projet Lucioles',hook_event_name,agent_id,agent_type:demoActors[agent_id],tool_name,
    });
  }

  resumeDemo() {
    if(this.mode!=='demo'||!this.demoSteps?.length||this.animation) return;
    this.animation=setInterval(()=>{
      if(!this.isVisible() || this.mode!=='demo') return;
      this.demoTick(...this.demoSteps.shift());
      this.update();
      if(!this.demoSteps.length){clearInterval(this.animation);this.animation=null;}
    },2900);
  }
}
