import '@fontsource-variable/jetbrains-mono';
import './style.css';
import './atelier.css';
import './refinement.css';
import './refinement-shell.css';
import './refinement-surfaces.css';
import './galaxy-atlas.css';
import './desktop-title.css';
import { collections, palettes } from './atlas.mjs';
import { GalaxyAtlas } from './galaxy-atlas.mjs';
import { MusicDock } from './music-dock.mjs';
import { icon, populate } from './icons.mjs';
import { brokenNoteLinks,dayKey,dayPath,escapeHtml,folderOf,fromDay,getJournal,indexNotes,linksIn,markdown,relatedNotes,shiftDay,titleOf,unlinkedMentions,writeJournal } from './model.mjs';
import { browserBridge,store } from './storage.mjs';
import { demoNotes } from '../desktop/demo.mjs';
import courseLibrary from '../desktop/smartuniv.json' with {type:'json'};
import {courseCards,reviewCourse} from './course-cards.mjs';
import { Assistant, serviceNames } from './assistant.mjs';
import { agendaView,itemsFor,journalView,newPocket } from './productivity.mjs';
import { renderVideo } from './video.mjs';
import { Coworking } from './coworking.mjs';
import { ClaudePanel } from './claude-panel.mjs';
import { projectShelves, spaces, workshopView } from './workshop.mjs';
import { addProjectTask, projectArt, projectContaining, projectFromPath, projectPage, projectStyle, projectTemplates } from './projects.mjs';
import { tasksIn } from './tasks.mjs';
import { calendarFile } from './calendar.mjs';
import { eventsBetween } from './calendar-series.mjs';
import { CalendarStudio } from './calendar-studio.mjs';
import { InboxRules, defaultInbox, inboxFolder } from './inbox-rules.mjs';
import { portfolioPath, writePortfolio } from './portfolio.mjs';
import { PortfolioStudio } from './portfolio-studio.mjs';
import { LayoutStudio } from './layout-studio.mjs';
import { designPath, writeDesign as writeLayout } from './layout-design.mjs';
import { NoteOrganizer, notesByFilter, twoHop } from './note-organizer.mjs';
import { rememberVersions } from './note-versions.mjs';
import { VaultTablesStudio } from './vault-tables-studio.mjs';
import { TeamStudio } from './team-studio.mjs';
import { teamPath, writeTeam } from './team-space.mjs';
import { TeamSharingStudio } from './team-sharing-studio.mjs';
import { PersonalLife } from './personal-life.mjs';
import { BackupStudio } from './backup-studio.mjs';
import { PersonalProgress } from './personal-progress.mjs';
import { LanguagePacks } from './language-packs.mjs';
import { CalendarLinkStudio } from './calendar-link-studio.mjs';
import { LevelStudio } from './level-studio.mjs';
import { levelNote, makeLevel, makeStarterLevel, readLevel, writeLevel, minDimension, maxDimension } from './levels.mjs';
import { webGame, windowsGameZip } from './level-export.mjs';
import { StudyStudio } from './study-studio.mjs';
import { newDeck, readDeck, studyPath, writeDeck } from './study.mjs';
import { DrawingStudio } from './drawing-studio.mjs';
import { drawingNote, makeDrawing, maxCanvas, minCanvas, readDrawing, writeDrawing } from './drawing.mjs';
import { BusinessStudio } from './business-studio.mjs';
import { bookPath, readBook, writeBook } from './business.mjs';
import { BudgetStudio } from './budget-studio.mjs';
import { budgetPath, readBudget, writeBudget } from './budget.mjs';
import { SearchPalette } from './search-palette.mjs';
import { HomeworkStudio } from './homework-studio.mjs';
import { homeworkPath, readHomework, writeHomework } from './homework.mjs';
import { TaskPlanner } from './task-planner.mjs';
import { TaskBoard } from './task-board.mjs';
import { RobloxStudio } from './roblox-studio.mjs';
import { defaultRoblox, readRoblox, robloxPath, robloxPlaceId, robloxSlot, writeRoblox } from '../desktop/roblox-project.mjs';
import { Preferences } from './preferences.mjs';
import { NoteReader, visionFilters } from './note-reading.mjs';
import { ManuscriptStudio } from './manuscript-studio.mjs';
import { offlineReference } from './reference-capture.mjs';
import { ReferenceStudio } from './reference-studio.mjs';
import { UpdateGuide } from './update-guide.mjs';
import { GameAssetStudio } from './game-asset-studio.mjs';
import { gameAssetsPath, readAssets, writeAssets } from './game-assets.mjs';
import { GameGuide, gameGuidePath, gameGuideStarter } from './game-guide.mjs';
import { GameTestStudio } from './game-test-studio.mjs';
import { gameTestsPath, readTests, writeTests } from './game-tests.mjs';
import { GameScreenStudio } from './game-screen-studio.mjs';
import { gameScreenPath, writeScreens } from './game-screens.mjs';
import { GameDesignStudio } from './game-design-studio.mjs';
import { gameDesignPath, writeDesign } from './game-design.mjs';
import { GameReleaseStudio } from './game-release-studio.mjs';
import { gameReleasePath, writeRelease } from './game-release.mjs';
import { GameStoryStudio } from './game-story-studio.mjs';
import { gameStoryPath, writeStory } from './game-story.mjs';
import { GameProgressionStudio } from './game-progression-studio.mjs';
import { gameProgressionPath, writeProgression } from './game-progression.mjs';
import { GameVersions } from './game-versions.mjs';
import { GameSceneStudio } from './game-scene-studio.mjs';
import { readScene, scenePath, writeScene } from './game-scene.mjs';
import { ForecastStudio } from './forecast-studio.mjs';
import { forecastPath, writeForecast } from './forecasts.mjs';
import { StockStudio } from './stock-studio.mjs';
import { inventoryPath, writeInventory } from './inventory.mjs';
import { MontageStudio } from './montage-studio.mjs';
import { montagePath, writeMontage } from './montage.mjs';
import { captureExcerpt } from './tasks.mjs';
import { version } from '../package.json';
import './workspace-design.css';

const $=(selector,root=document)=>root.querySelector(selector);
const e=escapeHtml;
const native=!!window.asterelle;
const bridge=window.asterelle || browserBridge();
if(bridge.integratedTitle) {
  document.documentElement.dataset.desktopTitle='true';
  $('#desktop-titlebar').hidden=false;
}
const modal=$('#modal');
const content=$('#content-view');
const music=new MusicDock($('#music-dock'),$('[data-action=music]'),store,
  link=>bridge.openAssetLink?bridge.openAssetLink(link):window.open(link,'_blank','noopener,noreferrer'));
const locale=new Intl.NumberFormat('fr');
const foldForDisplay=value=>value.normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
const noteScopes={all:'Tous les dossiers',isolated:'Notes isolées',broken:'Liens à réparer',recent:'Cette semaine'};
const themePref=store.read('theme','Spectrum');
const homeArtLabels={original:'Originale',play:'Améthyste',study:'Jade',make:'Cuivre',plan:'Nuit bleue'};
const homeArt=()=>{
  const saved=store.read('home-art','original');
  return Object.hasOwn(homeArtLabels,saved)?saved:'original';
};
const state={
  view:'home', mode:'galaxy', theme:Object.hasOwn(palettes,themePref)?themePref:'Spectrum',power:store.read('power',false),
  vault:null,index:indexNotes([]),notes:[],groups:[],night:newPocket(),settings:{tokens:[],shortcut:'',secure:false},
  atlasLocal:null,
  projectShelf:'all',noteFilter:'',noteScope:'all',linkedNotes:new Set(),brokenNotes:new Set(),
  drafts:new Map(), expanded:new Set(), journalEdits:{}, project:'', activeProject:'', robloxSlot:'', selected:null, editor:false, filter:'', busy:false,
};
const viewContext={
  home:['Atelier','home'],atlas:['Atlas','orbit'],notes:['Notes','file'],journal:['Journal','book'],
  agenda:['Agenda','calendar'],assistant:['Assistant','sparkles'],coworking:['Coworking','agents'],
  project:['Projet','folder'],levels:['Atelier 2D','play'],study:['Révisions','book'],drawing:['Dessin','panel'],
  business:['Cahier de tests','target'],budget:['Budget','file'],homework:['Devoirs','book'],
  layout:['Mise en page','panel'],
  roblox:['Roblox Studio','play'],
  scene3d:['Scène 3D','box'],
  forecast:['Prévisions','target'],
  taskboard:['Tableau des tâches','check'],
  stock:['Stocks','box'],
  assets:['Ressources du jeu','box'],
  guide:['Guide du jeu','book'],
  tests:['Essais du jeu','check'],
  screens:['Interfaces du jeu','panel'],
  design:['Conception du jeu','target'],
  release:['Sortie du jeu','box'],
  story:['Récit du jeu','book'],
  progression:['Progression du jeu','target'],
  versions:['Versions du projet','clock'],
  montage:['Montage','play'],
};
const workspaceViews=new Set(['home','notes','atlas','agenda','journal','assistant','coworking']);
let atlas;
let atlasMount;
const pendingComets=[];
function signalAtlas(path) {
  if(atlas?.mode==='galaxy') atlas.comet(path);
  else if(pendingComets.length<3&&!pendingComets.includes(path)) pendingComets.push(path);
}
let toastTimer;
let exportJob;
let inboxTime=0;
let refreshing=null,refreshAgain=false;
let audio;
let projectDirections;
const noteReader=new NoteReader();

const button=(action,label,symbol='',kind='button',attributes='')=>'<button type="button" class="'+kind+'" data-action="'+action+'" '+attributes+'>'+(symbol?icon(symbol):'')+e(label)+'</button>';
const groupColor=index=>palettes[state.theme][index%palettes[state.theme].length];
const noteByPath=path=>state.notes.find(note=>note.path===path);
const draftKey=key=>'drafts:'+key;
const boxText=()=>state.vault?.demo?'Markdown local · démo':'Markdown local';
function toast(message) {
  const box=$('#toast');
  box.textContent=message;
  box.hidden=false;
  clearTimeout(toastTimer);
  toastTimer=setTimeout(()=>{box.hidden=true;},3900);
}
function report(error) {
  toast(error?.message || String(error));
  if(preferences.values.sound&&!preferences.quiet) void playAlert();
}
async function playAlert() {
  try {
    audio??=new AudioContext();
    if(audio.state==='suspended') await audio.resume();
    const now=audio.currentTime,signal=audio.createOscillator(),gain=audio.createGain();
    signal.frequency.value=preferences.tone;
    gain.gain.setValueAtTime(.034,now);
    gain.gain.exponentialRampToValueAtTime(.001,now+.22);
    signal.connect(gain).connect(audio.destination);
    signal.start(now);signal.stop(now+.23);
    signal.addEventListener('ended',()=>{signal.disconnect();gain.disconnect();},{once:true});
  } catch { /* retour visuel conservé */ }
}
const say=(message='')=>{ $('#status-message').textContent=message; };
const textBytes = value=>new TextEncoder().encode(value);

function noteRow(note) {
  return '<button class="note-row" data-note="'+e(note.path)+'" title="'+e(note.path)+'" aria-current="'+(state.selected===note.path)+'">'+icon('file')+'<span class="ellipsis">'+e(titleOf(note.path))+'</span></button>';
}

function sidebar() {
  $('#vault-name').textContent=state.vault?.name||'Démonstration';
  const vault=$('#vault-name').textContent;
  $('#toolbar-vault').textContent=vault;
  $('.toolbar-vault').setAttribute('aria-label','Changer de coffre · '+vault);
  $('#vault-meta').textContent=boxText();
  $('#capture-key').textContent=(state.settings.shortcut || (native?'':'Ctrl+Alt+N')).replace('CommandOrControl','Ctrl').replaceAll('+',' ');
  $('#capture-key').hidden=!$('#capture-key').textContent;
  $('#folders').innerHTML=state.groups.map(({name,index,notes})=>{
    const expanded=state.expanded.has(name);
    return '<button class="folder-row '+(expanded?'expanded':'')+'" style="--group:'+groupColor(index)+'" data-action="folder" data-value="'+e(name)+'" aria-expanded="'+expanded+'">'+
      '<span class="chev">'+icon('chevron')+'</span><span class="f-icon">'+icon('folder')+'</span><span class="ellipsis">'+e(name)+'</span><span class="quantity">'+notes.length+'</span></button>'+
      (expanded?'<div class="folder-children">'+notes.map(noteRow).join('')+'</div>':'');
  }).join('') || '<p class="small-copy">Aucun dossier.</p>';
  const list=[...state.notes].sort((a,b)=>b.modified-a.modified || a.path.localeCompare(b.path,'fr'));
  $('#recent').innerHTML=list.slice(0,5).map(noteRow).join('') || '<p class="small-copy">Aucune note récente.</p>';
}

function showLibrary(open) {
  $('.shell').classList.toggle('library-open',open);
  $('.sidebar').hidden=!open;
  $('.library-toggle').setAttribute('aria-expanded',String(open));
  if(atlas?.active) atlas.resize();
}

function showPanels(panels) {
  const available=state.view==='atlas'||state.view==='notes'&&!!noteByPath(state.selected);
  const open=available&&(panels.inspector??innerWidth>790);
  const button=$('.inspector-toggle');
  button.hidden=!available;
  button.setAttribute('aria-expanded',String(open));
  $('#inspector').hidden=!open;
  $('#workspace').classList.toggle('no-inspector',!open);
  showLibrary(panels.library??(state.view==='notes'&&innerWidth>=1170));
}

function rightPanel() {
  const target=$('#inspector');
  if(state.view==='atlas') {
    const revisit=rediscoverCandidate();
    const network=state.atlasHighlight;
    const local=state.atlasLocal;
    const visible=local?new Set(atlasNotes().map(note=>note.path)):null;
    const groups=visible?state.groups.map(group=>({...group,notes:group.notes.filter(note=>visible.has(note.path))})).filter(group=>group.notes.length):state.groups;
    const localControls=state.atlasSelection||local?'<div class="field-line atlas-local-controls" role="group" aria-label="Voisinage de la note">'+
      [0,1,2].map(depth=>button('atlas-local',depth===0?'Tout l’Atlas':depth===1?'À 1 lien':'À 2 liens','','button ghost',
        'data-value="'+depth+'" aria-pressed="'+(depth===(local?.depth||0))+'"')).join('')+'</div>':'';
    target.innerHTML='<div class="overline">DANS CET ATLAS</div><h2>Constellations</h2>'+
      (local?'<p>Autour de '+e(titleOf(local.path))+' · '+visible.size+' notes</p>':
        state.atlasMap?'<p>'+e(state.atlasMap.name)+' · '+atlasNotes().length+' notes</p>'+button('atlas-clear-map','Afficher tout l’atlas','orbit'):'<p>Un dossier par constellation. Une étoile par note.</p>')+
      (state.atlasSelection&&noteByPath(state.atlasSelection)?atlasPreview(noteByPath(state.atlasSelection)):'')+
      localControls+
      button('notes-organizer-global','Cartes filtrées et outils des notes','book')+
      (network?'<section class="inspector-section"><h3>Voisins de '+e(titleOf(network.keys().next().value))+'</h3>'+ 
        [1,2].map(distance=>'<h4>'+distance+(distance===1?' lien':' liens')+'</h4>'+[...network].filter(([,depth])=>depth===distance).map(([path])=>
          '<button class="link-row" type="button" data-note="'+e(path)+'">'+e(titleOf(path))+'</button>').join('')).join('')+
        button('atlas-clear-network','Quitter la mise en évidence','close')+'</section>':'')+
      '<div class="legend">'+groups.map(({name,notes,index})=>'<button class="legend-row" style="--group:'+groupColor(index)+'" data-action="filter" data-value="'+e(name)+'" aria-pressed="'+(state.filter===name)+'"><span class="color-dot"></span><span class="ellipsis">'+e(name)+'</span><span class="quantity">'+notes.length+'</span></button>').join('')+'</div>'+
      (revisit?'<section class="inspector-section"><div class="overline">'+icon('clock')+' À REDÉCOUVRIR</div><button class="revisit-card" data-note="'+e(revisit.path)+'"><span class="mini">'+icon('sparkles')+' Note à revisiter</span><strong>'+e(titleOf(revisit.path))+'</strong><small>'+e(folderOf(revisit.path))+' · Markdown</small></button>'+
      button('surprise','Une autre note','shuffle','text-button right-action')+'</section>':'');
    return;
  }
  if(state.view==='notes') {
    const note=noteByPath(state.selected);
    if(!note){target.innerHTML='';return;}
    const backlinks=state.index.incoming.get(note.path)||[];
    const outgoing=(state.index.links.get(note.path)||[]).filter(link=>link.to);
    const mentions=unlinkedMentions({...note,text:state.drafts.get(note.path)?.text??note.text},state.notes,state.index.resolve);
    const link=(note,label)=>'<button class="link-row" data-note="'+e(note.path)+'">'+icon('link')+'<span class="ellipsis">'+e(label||titleOf(note.path))+'</span></button>';
    target.innerHTML='<div class="overline">AUTOUR DE CETTE NOTE</div><h2>Connexions</h2><section class="inspector-section"><div class="overline">LIENS ENTRANTS · '+backlinks.length+'</div>'+
      (backlinks.map(note=>link(note)).join('')||'<p>Aucun lien entrant.</p>')+'</section><section class="inspector-section"><div class="overline">LIENS SORTANTS · '+outgoing.length+'</div>'+
      (outgoing.map(item=>link(item.to,item.label)).join('')||'<p>Aucun lien résolu.</p>')+'</section><section class="inspector-section"><div class="overline">MENTIONS SANS LIEN</div>'+
      (mentions.map(item=>'<div class="field-line"><span class="small-copy ellipsis">'+e(item.label)+'</span>'+button('link-mention','Lier','link','text-button','data-value="'+e(item.path)+'"')+'</div>').join('')||'<p>Aucune mention à lier.</p>')+'</section>';
  }
}

const atlasProjections={galaxy:'Galaxie',space:'Univers',brain:'Cerveau'};
const atlasDate=new Intl.DateTimeFormat('fr',{day:'numeric',month:'short',year:'numeric'});
const atlasExcerpt=note=>note.text.split('\n').map(line=>line.replace(/^[\s#>*-]+/,'')).filter(line=>line&&line!==titleOf(note.path)).slice(0,2).join(' ').slice(0,190);
function atlasPreview(note) {
  return '<section class="atlas-note-preview"><h3>'+e(titleOf(note.path))+'</h3><p>'+e(atlasExcerpt(note)||folderOf(note.path))+'</p>'+
    '<button type="button" class="button" data-note="'+e(note.path)+'">'+icon('file')+' Ouvrir</button></section>';
}
function atlasHover(row,hit) {
  const panel=$('#atlas-hover');panel.hidden=!row;
  if(!row)return;
  const date=row.note.modified>0?atlasDate.format(row.note.modified):'';
  panel.innerHTML='<strong>'+e(row.title)+'</strong><div class="atlas-meta">'+e(row.group.name)+(date?' · '+e(date):'')+' · '+row.linked.size+' liens</div><p>'+e(atlasExcerpt(row.note))+'</p>';
  const inner=$('#map');
  panel.style.transform='translate('+Math.max(4,Math.min(inner.clientWidth-panel.offsetWidth-7,hit.x+10))+'px,'+
    Math.max(75,Math.min(inner.clientHeight-panel.offsetHeight-44,hit.y+14))+'px)';
}
function atlasLabels() {
  $('#projection-label').textContent='PROJECTION '+atlasProjections[state.mode].toUpperCase();
  for(const mode of Object.keys(atlasProjections)) $('[data-action='+mode+']').setAttribute('aria-pressed',String(state.mode===mode));
  const selected=noteByPath(state.atlasSelection);
  $('#atlas-breadcrumb').textContent=[atlasProjections[state.mode],selected&&folderOf(selected.path)||state.filter,selected&&titleOf(selected.path)].filter(Boolean).join(' / ');
  const notes=atlas?.model?.records.length??state.notes.length;
  const links=atlas?.model?.edges.length??state.index.edges.length;
  const groups=atlas?.model?.groups.length??state.groups.length;
  $('#map-count').innerHTML='<strong>'+locale.format(notes)+'</strong> notes &nbsp;·&nbsp; <strong>'+locale.format(links)+'</strong> liens &nbsp;·&nbsp; <strong>'+locale.format(groups)+'</strong> dossiers';
  const activity=state.notes.filter(note=>note.modified>Date.now()-86_400_000).length;
  $('#atlas-activity').textContent='Coffre local'+(activity?' · '+activity+' aujourd’hui':'');
  const empty=$('#map-empty');
  empty.hidden=!!atlas&&notes>0;
  empty.textContent=atlas?'Créez ou ouvrez une note pour peupler l’atlas.':atlasMount?'Ouverture de l’Atlas…':'La carte est indisponible. Retrouve tes notes depuis le coffre.';
}

function noteShelves() {
  const cards=state.groups.map(group=>{
    const {name,index}=group;
    const matching=notesInScope(group);
    if(!matching.length) return '';
    const all=matching.length>8?button('note-folder-open','Voir les '+matching.length+' notes','arrow','text-button',
      'data-value="'+e(name)+'" aria-label="'+e('Voir les '+matching.length+' notes de '+name)+'"'):'';
    return '<section class="note-folder" style="--folder-color:'+groupColor(index)+'"><header><span>'+icon('folder')+'</span><h2>'+e(name)+'</h2><small>'+
      matching.length+'</small></header>'+matching.slice(0,8).map(noteRow).join('')+all+'</section>';
  }).join('');
  return cards||(state.noteScope!=='all'?'<div class="workspace-empty" role="status"><h2>Aucune note dans cette vue</h2>'+
    button('note-scope','Revenir à tous les dossiers','arrow','button','data-value="all"')+'</div>':state.noteFilter.trim()?'<div class="workspace-empty" role="status"><h2>Aucun résultat dans les titres</h2><p>La recherche globale parcourt aussi le texte des notes.</p>'+
    button('search','Rechercher dans le coffre','search')+'</div>':'<div class="workspace-empty"><h2>Ton coffre est prêt</h2><p>Crée une note ou ouvre les cours pour commencer.</p>'+
    button('new','Créer une note','plus','button primary')+'</div>');
}

function notesInScope({name,notes}) {
  const query=foldForDisplay(state.noteFilter.trim());
  const recent=Date.now()-7*86_400_000;
  const entire=!query||foldForDisplay(name).includes(query);
  return notes.filter(note=>{
    if(state.noteScope==='broken'&&!state.brokenNotes.has(note.path)) return false;
    if(state.noteScope==='isolated'&&state.linkedNotes.has(note.path)) return false;
    if(state.noteScope==='recent'&&!(note.modified>=recent)) return false;
    return entire||foldForDisplay(titleOf(note.path)).includes(query);
  });
}

function notePage() {
  const existing=noteByPath(state.selected);
  const note=existing || (state.selected && state.drafts.has(state.selected) ? {path:state.selected,text:''} : null);
  const courseMenu=state.vault?.courses?
    button('courses','Sommaire des cours','book','button ghost')+button('course-return','Revenir à mon coffre','arrow','button ghost'):
    button('courses','Cours','book','button ghost');
  if(!note) return '<div class="notes-workspace"><header class="note-index-head workspace-hero" data-surface="notes"><div><p class="workspace-eyebrow">'+
    e(state.vault?.name||'Coffre Markdown')+'</p><h1>Notes</h1><p>'+locale.format(state.notes.length)+' notes · '+locale.format(state.groups.length)+' dossiers</p></div>'+
    '<div class="field-line">'+courseMenu+button('new','Nouvelle note','plus','button primary note-create-compact')+'</div></header>'+
    '<div class="notes-commandbar"><label class="notes-filter">'+icon('search')+'<input type="search" id="notes-title-filter" maxlength="160" value="'+
    e(state.noteFilter)+'" aria-label="Filtrer les titres et les dossiers" placeholder="Filtrer les titres et les dossiers…"></label>'+
    '<details class="notes-utilities"><summary>Outils de la bibliothèque</summary><div class="field-line">'+
    button('reference-capture','Garder un article','link','button ghost')+button('reference-library','Documents de référence','book','button ghost')+
    button('notes-organizer-global','Outils des notes','settings','button ghost')+button('vault-tables','Tables de données','panel','button ghost')+
    '</div></details></div><div class="notes-view-lenses" role="group" aria-label="Vues de la bibliothèque">'+Object.entries(noteScopes).map(([id,label])=>
      '<button class="text-button" type="button" data-action="note-scope" data-value="'+id+'" aria-pressed="'+(state.noteScope===id)+'">'+label+'</button>').join('')+
    '</div><div class="note-index" id="notes-shelves">'+noteShelves()+'</div></div>';
  const draft=state.drafts.get(note.path);
  const title=e(titleOf(note.path));
  const body=draft?.text??note.text;
  const support=existing&&bridge.noteSupport&&body.includes('<!-- support-crea -->');
  const revision=state.vault?.courses&&(note.path.endsWith(' · Révisions.md')?note:noteByPath(note.path.replace(/\.md$/,' · Révisions.md')));
  const review=revision&&courseCards(revision.text).length?
    button('course-review','Réviser ce cours','brain','button primary','data-value="'+e(revision.path)+'"'):'';
  const related=state.editor?[]:relatedNotes(body===note.text?note:{...note,text:body},state.notes);
  const project=projectContaining(note.path);
  const projectLink=project && noteByPath(project.path) ?
    button('open-project','Revenir au projet','folder','text-button note-project-link','data-value="'+e(project.path)+'"') : '';
  let warning='';
  if (draft?.conflict) warning='<div class="note-warning">Le fichier a changé sur le disque. Votre brouillon est conservé.'+(draft.backup?' Copie : '+e(draft.backup):'')+
    '<div class="field-line">'+button('recover-copy','Enregistrer sous une autre note','plus')+button('show-disk','Afficher la version du disque','file')+'</div></div>';
  return '<div class="note-paper">'+projectLink+'<header class="note-header"><span class="note-folder-mark">'+icon('file')+'</span><div class="breadcrumb">'+icon('folder')+' '+e(folderOf(note.path))+'</div><h1>'+title+'</h1><div class="note-toolbar">'+
    (state.vault?.courses?courseMenu+review:'')+
    button('edit',state.editor?'Aperçu':'Modifier','file',state.editor?'button ghost':'button primary')+
    (existing?button('note-link','Lier une note','link','button ghost')+button('note-atlas','Voir dans l’Atlas','orbit','button ghost'):'')+
    (draft?.manual||state.editor&&preferences.values.keepDraft?button('save-note','Enregistrer dans le coffre','check','button primary'):'')+
    button('new','Nouvelle note','plus','button note-create-compact')+
    (!state.editor?'<details class="notes-utilities note-reading-tools"><summary>Outils de lecture</summary><div class="field-line">'+
      (existing?button('manuscript','Atelier du manuscrit','book','button ghost'):'')+
      button('reference-capture','Garder un article','link','button ghost')+
      button('reference-library','Documents de référence','book','button ghost')+
      (existing?button('notes-organizer','Outils de cette note','settings','button ghost'):'')+
      '</div></details>':'')+
    (existing?button('task-selection','Créer une tâche depuis le texte','plus','button ghost'):'')+
    (existing&&note.path.startsWith('Boîte de réception/Capture ')?button('capture-action','Transformer en action','bolt','button ghost'):'')+
    (native&&existing?button('manage','Gérer','settings','button ghost'):'')+
    (existing?button('ask-trash','Mettre à la corbeille','trash','button ghost'):'')+'</div></header>'+
    warning+(state.editor?'<label class="field">Texte Markdown<textarea class="editor" id="editor" spellcheck="true" aria-label="Texte Markdown">'+e(body)+'</textarea></label>':
    '<article class="card note-body">'+(support?button('note-support','Ouvrir le support illustré','file'):'')+
    (markdown(body,(text,wiki)=>state.index.resolve(text,note.path,wiki),{title:titleOf(note.path)})||'<p class="muted">Note vide.</p>')+'</article>')+
    (related.length?'<details class="note-related"><summary>Notes sur le même sujet</summary>'+related.map(note=>
      '<button class="result-row" type="button" data-note="'+e(note.path)+'">'+icon('file')+'<span><strong>'+e(titleOf(note.path))+
      '</strong><small>'+e(folderOf(note.path))+'</small></span></button>').join('')+'</details>':'')+'</div>';
}

const railTabs=$('.station-rail .tabs');
function positionRailIndicator() {
  const active=$('[aria-current=page]',railTabs);
  railTabs.toggleAttribute('data-indicator',!!active);
  railTabs.style.setProperty('--rail-visible',active?'1':'0');
  if(!active) return;
  for(const [name,value] of Object.entries({x:active.offsetLeft,y:active.offsetTop,width:active.offsetWidth,height:active.offsetHeight})) {
    railTabs.style.setProperty('--rail-'+name,value+'px');
  }
}
new ResizeObserver(positionRailIndicator).observe(railTabs);

function render() {
  if(state.view!=='notes'||state.editor||!state.selected) noteReader.closeFocus();
  const home=state.view==='home';
  const project=state.view==='project';
  const studio=state.view==='levels';
  const study=state.view==='study';
  const drawing=state.view==='drawing';
  const layout=state.view==='layout';
  const business=state.view==='business';
  const budget=state.view==='budget';
  const homework=state.view==='homework';
  $('#app').dataset.view=state.view;
  const [label,symbol]=viewContext[state.view];
  $('#space-title').textContent=preferences.getTitle(state.view)||label;
  const projectLink=$('.top-project-link');
  const owner=!workspaceViews.has(state.view)&&!project?projectFromPath(state.activeProject):null;
  projectLink.hidden=!owner;
  if(owner) {
    projectLink.dataset.value=owner.path;
    projectLink.querySelector('span').textContent=owner.title;
    projectLink.setAttribute('aria-label','Revenir au projet '+owner.title);
  }
  $('#desktop-context').textContent=$('#space-title').textContent;
  preferences.apply();
  $('#space-symbol').innerHTML=icon(symbol);
  $('#atlas-view').hidden=state.view!=='atlas';
  content.hidden=state.view==='atlas';
  if(state.view==='atlas'&&!atlas) queueAtlasMount();
  for(const tab of railTabs.querySelectorAll('[data-view]')) {
    if(tab.dataset.view===state.view) tab.setAttribute('aria-current','page'); else tab.removeAttribute('aria-current');
  }
  positionRailIndicator();
  if(atlas) {
    atlas.active=state.view==='atlas';
    if(atlas.active) atlas.resize(); else $('#status-fps').textContent='';
  }
  if(home) {
    const expanded=$('.workshop-more')?.open;
    const lastProject=search.recentPaths().map(path=>projectFromPath(path)||projectContaining(path)).find(project=>project&&noteByPath(project.path));
    const missing=state.vault?.unavailableRoot;
    const notice=missing?'<section class="workbench-start missing-vault" role="status"><h2>Dossier de notes indisponible</h2>'+
      '<p>La démonstration est ouverte. Retrouve ton dossier de notes pour reprendre ton travail.</p><p><code>'+e(missing)+'</code></p>'+
      button('choose','Ouvrir mon dossier','folder','button primary')+'</section>':'';
    const recent=recentWork();
    const resume=recent&&(recent.view==='notes'?titleOf(recent.selected):viewContext[recent.view][0]);
    content.innerHTML=notice+workshopView(taskNotes(),eventsBetween(itemsFor(state.vault?.key),dayKey(),dayKey()),state.index.edges,lastProject,
      {shelf:state.projectShelf,resume,art:homeArt()});
    if(expanded && $('.workshop-more')) $('.workshop-more').open=true;
  }
  if(project) {
    const expanded=$('#project-finished')?.open;
    const toolsOpen=$('.project-more-tools',content)?.open;
    const focused=content.contains(document.activeElement)?document.activeElement?.dataset:null;
    const active=projectFromPath(state.activeProject);
    const excluded=active?.type==='video'?new Set([montagePath(active)]):active&&['game','roblox'].includes(active.type)?projectToolNotes(active):new Set();
    if(active) excluded.add(forecastPath(active));
    if(active?.type==='business') excluded.add(inventoryPath(active));
    if(active?.type==='art') excluded.add(designPath(active));
    if(active?.type==='planning') excluded.add(portfolioPath(active));
    content.innerHTML=projectPage(active,state.notes,state.drafts,{...projectFocus(),brief:preferences.values.detail==='brief',excluded,recent:search.recentPaths()});
    if(toolsOpen&&$('.project-more-tools',content)) $('.project-more-tools',content).open=true;
    const finished=$('#project-finished');
    if(expanded && finished) finished.open=true;
    if(focused?.task!==undefined){
      const task=[...content.querySelectorAll('[data-task]')].find(node=>node.dataset.task===focused.task && node.dataset.taskPath===focused.taskPath);
      if(task && !task.closest('details:not([open])')) task.focus({preventScroll:true});
      else $('[data-action="project-task"]',content)?.focus({preventScroll:true});
    }
  }
  if(studio) {
    const active=projectFromPath(state.activeProject);
    if(active && noteByPath(active.path)) {
      const levels=state.notes.filter(note=>levelNote(active,note)).map(note=>{
        const draft=state.drafts.get(note.path);
        const text=draft?.text??note.text;
        return {path:note.path,title:titleOf(note.path),text,conflict:!!draft?.conflict,level:readLevel(text)};
      });
      levelStudio.render(active,levels);
    } else content.innerHTML=projectPage(null,[],state.drafts);
  }
  if(study) {
    const active=projectFromPath(state.activeProject);
    if(active && noteByPath(active.path)) {
      const path=studyPath(active);
      const note=noteByPath(path),draft=state.drafts.get(path);
      const text=draft?.text??note?.text??'# Cartes de révision\n';
      const deck=note||draft?readDeck(text):newDeck();
      studyStudio.render(active,{path,text,deck,rev:note?.rev??null,conflict:!!draft});
    } else content.innerHTML=projectPage(null,[],state.drafts);
  }
  if(drawing) {
    const active=projectFromPath(state.activeProject);
    if(active && noteByPath(active.path)) {
      const drawings=state.notes.filter(note=>drawingNote(active,note)).map(note=>{
        const draft=state.drafts.get(note.path);
        const text=draft?.text??note.text;
        return {path:note.path,title:titleOf(note.path),text,conflict:!!draft?.conflict,drawing:readDrawing(text)};
      });
      drawingStudio.render(active,drawings);
    } else content.innerHTML=projectPage(null,[],state.drafts);
  }
  if(layout) {
    const active=projectFromPath(state.activeProject);
    if(active?.type==='art'&&noteByPath(active.path)) {
      const path=designPath(active),note=noteByPath(path),draft=state.drafts.get(path);
      layoutStudio.render(active,{path,key:state.vault?.key,rev:note?.rev??null,text:draft?.text??note?.text??'# Mise en page\n',blocked:!!draft});
    } else content.innerHTML=projectPage(null,[],state.drafts);
  }
  if(business) {
    const active=projectFromPath(state.activeProject);
    if(active && noteByPath(active.path)) {
      const path=bookPath(active);
      const note=noteByPath(path),draft=state.drafts.get(path);
      const text=draft?.text??note?.text??'# Cahier de tests\n';
      const references=state.notes.filter(note=>note.path.startsWith(active.folder+'/')&&note.path!==path&&note.path.length<=240)
        .map(note=>[note.path,titleOf(note.path)]);
      businessStudio.render(active,{path,key:state.vault.key,text,book:readBook(text),rev:note?.rev??null,blocked:!!draft},references);
    } else content.innerHTML=projectPage(null,[],state.drafts);
  }
  if(budget) {
    const active=projectFromPath(state.activeProject);
    if(active && noteByPath(active.path)) {
      const path=budgetPath(active);
      const note=noteByPath(path),draft=state.drafts.get(path);
      const text=draft?.text??note?.text??'# Budget\n';
      budgetStudio.render(active,{path,key:state.vault.key,text,budget:readBudget(text),rev:note?.rev??null,blocked:!!draft});
    } else content.innerHTML=projectPage(null,[],state.drafts);
  }
  if(homework) {
    const active=projectFromPath(state.activeProject);
    if(active && noteByPath(active.path)) {
      const path=homeworkPath(active);
      const note=noteByPath(path),draft=state.drafts.get(path);
      const text=draft?.text??note?.text??'# Devoirs\n';
      homeworkStudio.render(active,{path,key:state.vault.key,text,book:readHomework(text),rev:note?.rev??null,blocked:!!draft});
    } else content.innerHTML=projectPage(null,[],state.drafts);
  }
  if(state.view==='roblox') {
    const active=projectFromPath(state.activeProject);
    if(active?.type==='roblox' && noteByPath(active.path)) {
      const places=studioPlaces(active);
      if(!places.some(place=>place.slot===state.robloxSlot)) state.robloxSlot='';
      const slot=state.robloxSlot;
      const path=robloxPath(active,slot);
      const note=noteByPath(path),draft=state.drafts.get(path);
      const text=draft?.text??note?.text??'# Studio Roblox\n';
      let scenarios=[],scenariosError='';
      try {scenarios=readTests(noteByPath(gameTestsPath(active))?.text||'').scenarios.filter(row=>row.studio.length||row.replay);}
      catch(error) {scenariosError=error.message;}
      robloxStudio.render(active,{path,key:state.vault.key,text,slot,rev:note?.rev??null,blocked:!!draft},places,{scenarios,scenariosError});
    } else content.innerHTML=projectPage(null,[],state.drafts);
  }
  if(Object.hasOwn(gameDocuments,state.view)) renderGameDocument(gameDocuments[state.view]);
  if(state.view==='montage') {
    const active=projectFromPath(state.activeProject);
    if(active?.type==='video'&&noteByPath(active.path)) {
      const path=montagePath(active),note=noteByPath(path),draft=state.drafts.get(path);
      montageStudio.render(active,{path,key:state.vault.key,text:draft?.text??note?.text??'# Montage\n',rev:note?.rev??null,blocked:!!draft});
    } else content.innerHTML=projectPage(null,[],state.drafts);
  }
  if(state.view==='versions') {
    const project=projectFromPath(state.activeProject);
    if(project&&noteByPath(project.path)&&['game','roblox'].includes(project.type)) gameVersions.render(project,state.vault.key);
    else content.innerHTML=projectPage(null,[],state.drafts);
  }
  if(state.view==='taskboard') {
    const active=projectFromPath(state.activeProject);
    if(active&&noteByPath(active.path)) taskBoard.render(active,state.vault.key,taskNotes());
    else content.innerHTML=projectPage(null,[],state.drafts);
  }
  if(state.view==='atlas'){ atlasLabels(); rightPanel(); }
  if(state.view==='notes'){
    content.innerHTML=notePage();
    const editor=$('#editor');
    if(editor) editor.value=state.drafts.get(state.selected)?.text ?? noteByPath(state.selected)?.text ?? '';
    else noteReader.mount($('.note-body',content),JSON.stringify([state.vault?.key,state.selected]),preferences.values);
    rightPanel();
  }
  if(state.view==='journal') {
    content.innerHTML=journalView(state.notes,state.vault?.daily,state.night,state.journalEdits);
    const record={...getJournal(noteByPath(dayPath(state.night.journalDate,state.vault?.daily))?.text),...state.journalEdits[state.night.journalDate]};
    for (const field of content.querySelectorAll('textarea[name]')) field.value=record[field.name]||'';
  }
  if(state.view==='agenda') content.innerHTML=agendaView(taskNotes(),state.vault?.key,state.night,state.project,taskPlanner,preferences.values.day);
  if(state.view==='assistant'){content.innerHTML=assistant.page();assistant.bind();}
  if(state.view==='coworking' && !content.classList.contains('coworking-view')) coworking.mount();
}

function openReferenceCapture() {
  const key=state.vault?.key;
  if(!key) {toast('Le coffre est en cours de chargement.');return;}
  show('reference-article','Garder un article','<form data-offline-reference class="section-stack">'+
    '<label class="field">Titre de l’article<input name="title" maxlength="130" required></label>'+
    '<label class="field">Lien de la page<input name="source" type="url" required placeholder="https://…"></label>'+
    '<label class="field">Fichier HTML, Markdown ou texte<input name="file" type="file" accept=".html,.htm,.md,.txt"></label>'+
    '<label class="field">Ou colle le texte de l’article<textarea name="body" rows="5" maxlength="400000"></textarea></label>'+
    '<p class="small-copy" role="status"></p><div class="dialog-actions"><button class="button primary" type="submit">Garder dans mes références</button></div></form>');
  const form=modal.querySelector('[data-offline-reference]');
  form.addEventListener('submit',async event=>{
    event.preventDefault();
    const control=event.submitter;
    if(control.disabled) return;
    control.disabled=true;
    try {
      const {title,source,file,body}=Object.fromEntries(new FormData(form));
      if(file.size>480_000) throw new Error('Choisis un fichier de moins de 480 Ko.');
      const text=offlineReference({title,source,body:file.size?await file.text():body,html:file.size>0&&/\.html?$/i.test(file.name),day:dayKey()});
      if(!form.isConnected||key!==state.vault?.key) throw new Error('Le coffre actif a changé.');
      const base=title.trim().replace(/[<>:"|?*\\/\p{Cc}]/gu,'-').replace(/^[.]+|[. ]+$/g,'')||'Article';
      let path='Références/'+base+'.md';
      if(noteByPath(path)) path='Références/'+base+' - '+crypto.randomUUID().slice(0,6)+'.md';
      await saveNew(path,text);
      if(form.isConnected) {close();openNote(path);}
    } catch(error) {form.querySelector('[role=status]').textContent=error.message;}
    finally {control.disabled=false;}
  });
}

function rememberView(replace=false) {
  const entry={
    view:state.view, vault:state.vault?.key??null,
    selected:state.selected, activeProject:state.activeProject, robloxSlot:state.robloxSlot,
    agenda:state.view==='agenda'?{day:state.night.agendaDate,month:state.night.month,project:state.project}:null,
  };
  if(replace) history.replaceState({asterelleView:entry},'');
  else if(JSON.stringify(entry)!==JSON.stringify(history.state?.asterelleView)) history.pushState({asterelleView:entry},'');
  if(entry.vault&&(entry.view==='notes'&&entry.selected||!workspaceViews.has(entry.view)&&entry.activeProject)) {
    try {store.write('recent-work:'+entry.vault,entry);} catch { /* The vault is still available when local storage is full. */ }
  }
}

function recentWork() {
  const key=state.vault?.key;
  const entry=key?store.read('recent-work:'+key,null):null;
  if(!entry||entry.vault!==key||!Object.hasOwn(viewContext,entry.view)) return null;
  if(entry.view==='notes') return typeof entry.selected==='string'&&noteByPath(entry.selected)?entry:null;
  return !workspaceViews.has(entry.view)&&typeof entry.activeProject==='string'&&noteByPath(entry.activeProject)?entry:null;
}

function restoreView(event) {
  const entry=event.state?.asterelleView;
  if(!entry||!Object.hasOwn(viewContext,entry.view)) return;
  const sameVault=entry.vault===state.vault?.key;
  close();
  state.selected=sameVault&&(noteByPath(entry.selected)||state.drafts.has(entry.selected))?entry.selected:null;
  state.editor=false;
  state.activeProject=sameVault&&noteByPath(entry.activeProject)?entry.activeProject:'';
  state.robloxSlot=state.activeProject?entry.robloxSlot:'';
  if(entry.agenda) {
    state.night.agendaDate=entry.agenda.day;
    state.night.month=entry.agenda.month;
    state.project=sameVault?entry.agenda.project:'';
  }
  sidebar();
  const view=workspaceViews.has(entry.view)||state.activeProject?entry.view:'home';
  setView(view,false);
}

function setView(view,remember=true) {
  if(!Object.hasOwn(viewContext,view)) return;
  if(state.view==='atlas'&&view!=='atlas') unmountAtlas();
  if(state.view==='coworking' && view!=='coworking') coworking.unmount();
  if(state.view==='montage' && view!=='montage') montageStudio.unmount();
  if(state.view==='scene3d' && view!=='scene3d') gameSceneStudio.unmount();
  if(state.view==='levels' && view!=='levels') levelStudio.unmount();
  if(state.view==='study' && view!=='study') studyStudio.unmount();
  if(state.view==='taskboard' && view!=='taskboard') taskBoard.unmount();
  if(state.view==='assistant' && view!=='assistant') assistant.micStop(false);
  if(view==='journal') syncMood();
  state.view=view;
  render();
  if(view!=='atlas') content.scrollTop=0;
  if(remember) rememberView();
}

let viewTransition;
function navigate(view) {
  if(preferences.reduced||view===state.view||view==='atlas'||state.view==='atlas') {setView(view);return;}
  if(document.startViewTransition&&!native) {
    viewTransition?.skipTransition();
    viewTransition=document.startViewTransition(()=>setView(view));
    return;
  }
  setView(view);
  content.animate([{opacity:.63},{opacity:1}],{duration:200,easing:'ease-out'});
}

function openProject(path) {
  if(!projectFromPath(path) || !noteByPath(path)) {toast('Ce projet n’est plus disponible.');return;}
  search.opened(path);
  if(state.activeProject!==path) state.robloxSlot='';
  state.activeProject=path;
  setView('project');
}

function prepareClaudeMission() {
  if(modal.open) close();
  signalAtlas(state.atlasSelection);
  if(state.view==='coworking') {coworking.prepareMission();return;}
  const view=state.view;
  const note=view==='notes'&&noteByPath(state.selected);
  const project=note?projectContaining(note.path):workspaceViews.has(view)?null:projectFromPath(state.activeProject);
  setView('coworking');
  coworking.prepareMission({view,projectPath:noteByPath(project?.path)?project.path:'',notePath:note?.path||''});
}

function openNote(path,edit=false) {
  if(!noteByPath(path)) {toast('La note n’est plus disponible.');return;}
  search.opened(path);
  state.selected=path;
  state.editor=edit;
  sidebar();
  setView('notes');
  if(edit) $('#editor')?.focus();
}

function showNoteInAtlas(path) {
  if(!noteByPath(path)) return;
  state.atlasMap=null;state.atlasHighlight=null;state.atlasLocal=null;state.filter='';
  state.atlasSelection=path;
  configureAtlas(true);setView('atlas');
  if(atlas) chooseAtlasNote(path,true);
  $('#map').focus({preventScroll:true});
}

function linkCurrentNote() {
  const path=state.selected,key=state.vault?.key;
  if(!noteByPath(path)) return;
  search.open({title:'Lier une note',exclude:path,onPick:async target=>{
    const note=noteByPath(path);
    if(!note||state.vault?.key!==key||!noteByPath(target)) return;
    close();
    const draft=state.drafts.get(path);
    if(draft?.conflict) {toast('Résous le conflit de la note avant d’y ajouter un lien.');return;}
    const text=draft?.text??note.text;
    if(linksIn({...note,text},state.index.resolve).some(link=>link.to?.path===target)) {toast('Cette note est déjà liée.');return;}
    const encoded='/'+target.split('/').map(encodeURIComponent).join('/');
    const title=titleOf(target).replace(/[\[\]|]/g,'');
    const newline=text.includes('\r\n')?'\r\n':'\n';
    const separation=text.endsWith(newline+newline)?'':text.endsWith(newline)?newline:newline+newline;
    const updated=text+(text?separation:'')+'[['+encoded+'|'+title+']]'+newline;
    stage(path,updated,!!draft?.manual||state.editor&&preferences.values.keepDraft);
    if(state.editor) render();
    try {await flush(path);if(!state.drafts.get(path)?.conflict) toast('Lien ajouté.');}
    catch(error) {report(error);}
  }});
}

function rebuild(snapshot,{initial=false}={}) {
  if(!snapshot) return;
  const previous=state.vault;
  const different=previous?.key!==snapshot.key;
  const before=state.notes;
  const changed=different || snapshot.notes.length!==before.length || snapshot.notes.some((note,i)=>note.path!==before[i]?.path || note.rev!==before[i]?.rev || note.modified!==before[i]?.modified);
  const signature=JSON.stringify(snapshot.daily);
  const changedSettings=signature!==JSON.stringify(previous?.daily);
  state.vault=snapshot;
  if(different) {
    state.drafts=new Map(Object.entries(store.read(draftKey(snapshot.key),{})));
    state.expanded.clear();
    state.filter='';
    state.noteFilter='';
    state.noteScope='all';
    state.projectShelf='all';
    state.atlasMap=null;state.atlasHighlight=null;state.atlasLocal=null;
    state.atlasSelection=null;
    state.selected=null;
    state.editor=false;
    state.journalEdits={};
    state.project='';
    state.activeProject='';
    state.robloxSlot='';
    assistant.choices.notes.clear();
  }
  if(!changed&&!changedSettings&&!initial) return;
  if(!different&&changed) {
    const next=new Map(snapshot.notes.map(note=>[note.path,note]));
    void rememberVersions(previous.key,before.filter(note=>next.has(note.path)&&next.get(note.path).text!==note.text)).catch(()=>{});
  }
  state.notes=snapshot.notes;
  const deleted=state.selected && !noteByPath(state.selected);
  if(deleted && !state.drafts.has(state.selected)) {state.selected=null;state.editor=false;}
  if(state.atlasLocal&&!noteByPath(state.atlasLocal.path)) state.atlasLocal=null;
  for (const [path,draft] of state.drafts) {
    if (draft.rev!==(noteByPath(path)?.rev??null) && !draft.inFlight) draft.conflict=true;
  }
  state.index=indexNotes(state.notes,snapshot.graph);
  state.linkedNotes=new Set(state.index.edges.flat());
  state.brokenNotes=new Set(brokenNoteLinks(state.index).map(row=>row.path));
  $('#app').dataset.graphEngine=state.index.engine??'javascript';
  search.refresh();
  state.groups=collections(state.notes);
  configureAtlas(different);
  if(!different&&changed) {
    const revisions=new Map(before.map(note=>[note.path,note.rev]));
    const modified=snapshot.notes.find(note=>revisions.get(note.path)!==note.rev);
    if(modified) signalAtlas(modified.path);
  }
  sidebar();
  if(snapshot.warnings?.length) say(snapshot.warnings[0]+(snapshot.warnings.length>1?' …':''));
  if(state.view==='notes' && $('#editor')===document.activeElement && !state.drafts.get(state.selected)?.conflict && !different) rightPanel();
  else {
    if(state.view==='journal' && !state.journalEdits[state.night.journalDate]) syncMood();
    render();
  }
  if(different&&!state.recovering) for(const [path,draft] of state.drafts) if(!draft.conflict) schedule(path,true);
}

function persistDrafts() {
  if(!state.vault) return;
  const entries=[...state.drafts].map(([path,{text,rev,conflict,backup,manual}])=>[path,{text,rev,conflict,backup,manual}]);
  try { store.write(draftKey(state.vault.key),Object.fromEntries(entries)); }
  catch { say('Le stockage des brouillons est plein. Exportez votre texte avant de fermer.'); }
}

function schedule(path,immediate=false) {
  const draft=state.drafts.get(path);
  if(!draft||draft.inFlight||draft.conflict||draft.manual) return;
  clearTimeout(draft.timer);
  draft.timer=setTimeout(()=>{void flush(path).catch(report);},immediate?0:450);
}

function stage(path,text,manual=false) {
  const current=noteByPath(path);
  const draft=state.drafts.get(path)||{rev:current?.rev??null};
  draft.text=text;
  if(manual) {draft.manual=true;clearTimeout(draft.timer);}
  state.drafts.set(path,draft);
  persistDrafts();
  say(draft.conflict?'Brouillon en conflit avec le disque':draft.manual?'Brouillon conservé dans Asterelle':'Enregistrement…');
  schedule(path);
}

async function flush(path,commit=false) {
  const draft=state.drafts.get(path);
  if(!draft||draft.inFlight||draft.conflict||draft.manual&&!commit) return;
  clearTimeout(draft.timer);
  draft.inFlight=true;
  const snapshot=draft.text, key=state.vault.key;
  try {
    const result=await bridge.save(key,path,snapshot,draft.rev);
    if(state.vault.key!==key) return;
    if(result.conflict) {
      draft.conflict=true; draft.backup=result.backup;
      say('Conflit de fichier · brouillon conservé');
      await readVault();
      if(state.selected===path || state.view==='drawing') render();
      toast('Une note a changé sur le disque. Votre brouillon a été conservé.');
    } else {
      draft.rev=result.rev;
      if(draft.text===snapshot) state.drafts.delete(path);
      say(preferences.values.feedback&&!preferences.quiet?'Enregistré':'');
      await readVault();
    }
  } finally {
    draft.inFlight=false;
    if(state.vault.key===key) persistDrafts();
  }
  if(draft.text!==snapshot&&!draft.conflict && state.vault.key===key) schedule(path,true);
}

async function readVault() {
  if(state.busy) return;
  if(refreshing) {
    refreshAgain=true;
    return refreshing;
  }
  refreshing=(async()=>{
    do {
      refreshAgain=false;
      const key=state.vault?.key;
      const snapshot=await bridge.read(state.vault?.revision);
      if(!state.busy&&key===state.vault?.key) rebuild(snapshot);
    } while(refreshAgain&&!state.busy);
  })().finally(()=>{refreshing=null;});
  return refreshing;
}

async function saveNew(path,text,rev=null) {
  if(!state.vault) throw new Error('Le coffre est en cours de chargement.');
  const result=await bridge.save(state.vault.key,path,text,rev);
  if(result.conflict) throw new Error('Le fichier existe déjà ou a changé. Copie récupérable : '+result.backup);
  await readVault();
}

async function switchVault(command) {
  if(state.busy) return;
  await Promise.all([...state.drafts.keys()].map(path=>flush(path).catch(report)));
  state.busy=true;
  try {
    const result=await bridge[command]();
    if(result) {
      close();
      rebuild({...result,demo:result.demo??command==='demo'});
      if(command==='courses') {
        if(noteByPath(courseLibrary.index)) openNote(courseLibrary.index);
        else setView('notes',false);
      } else setView(command==='returnCourses'?'notes':state.view==='home'?'home':'atlas',false);
      rememberView(true);
    }
  } finally {state.busy=false;}
}

function setTheme() {
  document.documentElement.dataset.theme=state.theme;
  configureAtlas();
  sidebar(); rightPanel();
}

function atlasNotes() {
  const local=state.atlasLocal;
  if(local&&noteByPath(local.path)) {
    if(local.index!==state.index) {
      local.network=twoHop(state.index,local.path);
      local.index=state.index;
    }
    return state.notes.filter(note=>local.network.get(note.path)<=local.depth);
  }
  return state.atlasMap?notesByFilter(state.notes,state.atlasMap):state.notes;
}
function atlasExtras() {
  const sessions=state.atlasAgents??coworking.snapshot.sessions;
  return {rediscover:rediscoverCandidate()?.path,groupColors:new Map(state.groups.map(({name,index})=>[name,groupColor(index)])),
    projects:state.notes.map(note=>projectFromPath(note.path)).filter(Boolean),
    agents:sessions.filter(session=>!session.closed).flatMap(session=>session.agents||[])};
}
function configureAtlas(reset=false) {
  if(!atlas) return;
  if(reset) {atlas.reset();atlas.limit=undefined;}
  atlas.configure(atlasNotes(),state.index,state.theme,atlasExtras());
  if(state.atlasSelection&&!atlas.model.byPath.has(state.atlasSelection)) state.atlasSelection=null;
  atlas.filter=state.filter;atlas.selected=state.atlasSelection;atlas.highlight=state.atlasHighlight;atlas.dirty=true;
}

function mountAtlas(flat=false) {
  const events={select:path=>chooseAtlasNote(path),open:openNote,hover:atlasHover,filter:name=>actions.filter(name),
    rendererLost:()=>{
      if(state.view!=='atlas'||!atlas?.renderer) return;
      const {rotation,pan,zoom,limit,focused,flight}=atlas;
      const keyboardFocus=document.activeElement===atlas.canvas;
      atlas.dispose();replaceAtlasCanvas();atlas=null;
      mountAtlas(true);
      if(!atlas) return;
      atlas.rotation=rotation;atlas.pan.copy(pan);atlas.zoom=zoom;
      atlas.setTimeline(limit);
      if(flight&&focused) atlas.focus(focused.note.path);
      else {
        atlas.focused=atlas.model.byPath.get(focused?.note.path)||null;
        atlas.flight=null;
      }
      if(keyboardFocus) atlas.canvas.focus({preventScroll:true});
      atlasLabels();
    },
    rate:rate=>$('#status-fps').textContent=rate?rate+' i/s':'',timeline:(value,note)=>{
      const control=$('#atlas-time');control.max=String(atlas?.model?.records.length??value);control.value=String(value);
      const date=note?.created>0?atlasDate.format(note.created):'';
      $('#atlas-time-label').textContent=date||'Avant les notes';
      control.setAttribute('aria-valuetext',locale.format(value)+(value===1?' note':' notes')+(date?' · '+date:''));
      $('#atlas-time-empty').hidden=!!value||!atlas?.model?.records.length;
    },introFinished:()=>{
      atlas?.comet();
      for(const path of pendingComets.splice(0,2)) atlas?.comet(path);
    }};
  try {atlas=new GalaxyAtlas($('#map'),$('#map-labels'),events,{flat});}
  catch {try {atlas=new GalaxyAtlas(replaceAtlasCanvas(),$('#map-labels'),events,{flat:true});} catch {return;}}
  atlas.setPower(state.power);atlas.reduceMotion(preferences.reduced);atlas.setMode(state.mode);
  atlas.setTitles(!!state.atlasTitlesHidden);
  configureAtlas();
  if(state.atlasCinema) atlas.setCinema(true);
  else if(!flat) atlas.play();
  if(state.atlasSelection) atlas.focus(state.atlasSelection);
}

function queueAtlasMount() {
  if(atlasMount) return;
  $('#map').setAttribute('aria-busy','true');
  atlasMount=requestAnimationFrame(()=>{
    atlasMount=requestAnimationFrame(()=>{
      atlasMount=0;
      if(state.view==='atlas'&&!atlas) mountAtlas();
      $('#map').removeAttribute('aria-busy');
      atlasLabels();
    });
  });
}

function replaceAtlasCanvas() {
  const old=$('#map'),fresh=old.cloneNode(false);
  const focused=document.activeElement===old;
  for(const name of ['renderer','gpu','quality','frameMs']) delete fresh.dataset[name];
  fresh.removeAttribute('style');fresh.removeAttribute('title');
  old.replaceWith(fresh);
  if(focused) fresh.focus({preventScroll:true});
  return fresh;
}

function unmountAtlas() {
  cancelAnimationFrame(atlasMount);
  atlasMount=0;
  $('#map').removeAttribute('aria-busy');
  if(state.atlasCinema) toggleCinema(false);
  atlas?.dispose();if(atlas) replaceAtlasCanvas();
  atlas=null;
}

function chooseAtlasNote(path,focus=false,keyboard=false) {
  if(!atlas?.model?.byPath.has(path)) {
    if(!noteByPath(path)) return;
    state.atlasMap=null;state.atlasLocal=null;state.filter='';configureAtlas();
  }
  if(focus&&state.filter&&atlas.model.byPath.get(path)?.group.name!==state.filter) {
    state.filter='';atlas.filter='';atlas.tree=null;
  }
  if(!focus&&atlas.focused?.note.path!==path) {
    atlas.focused=null;atlas.flight=null;
  }
  if(!keyboard) atlas.keyboard=null;
  state.atlasSelection=path;
  atlas.selected=path;atlas.dirty=true;
  if(focus) atlas.focus(path);
  if(!keyboard&&$('#inspector').hidden) preferences.setPanel('inspector',true);
  atlasLabels();rightPanel();
}

function resetAtlasFocus() {
  state.atlasSelection=null;
  if(atlas) {atlas.selected=null;atlas.reset();}
  atlasLabels();rightPanel();
}

function toggleCinema(value=!state.atlasCinema) {
  if(value) music.hide(false);
  state.atlasCinema=value;
  $('#app').dataset.cinema=String(value);
  $('[data-action=atlas-cinema]').setAttribute('aria-pressed',String(value));
  $('#atlas-exit-cinema').hidden=!value;
  for(const selector of ['.station-rail','.topbar','.atlas-head','.map-top','.map-bottom','.map-footer','#inspector']) $(selector).inert=value;
  atlas?.setCinema(value);
  (value?$('#atlas-exit-cinema'):$('[data-action=atlas-cinema]')).focus();
}

function rediscoverCandidate(random=false) {
  const notes=[...state.notes].filter(note=>note.path!==state.selected).sort((a,b)=>a.modified-b.modified);
  return random ? notes[Math.floor(Math.random()*Math.max(1,Math.ceil(notes.length*.38)))] : notes[0];
}

function setMode(mode) {
  state.mode=mode;
  atlas?.setMode(mode);
  atlasLabels();
}

function show(name,title,body,wantsFocus=true) {
  modal.dataset.mode=name;
  modal.innerHTML='<button class="dialog-close icon-button" data-action="close" type="button" aria-label="Fermer">'+icon('close')+'</button><h2 id="modal-title">'+e(title)+'</h2>'+body;
  if(!modal.open) modal.showModal();
  if(wantsFocus) modal.querySelector('[autofocus], input:not([type=hidden]), textarea')?.focus();
}

function close() {
  if(modal.open) modal.close();
  if(exportJob) exportJob.abort();
}

function searchCommands(query,commandsOnly=false) {
  const commands=[
    ['new','Nouvelle note','écrire créer document page'],
    ['new-project','Nouveau projet','démarrer un jeu Roblox dessin révision activité'],
    ['capture','Capture rapide','noter idée pense-bête mémo inbox'],
    ['courses','Ouvrir les cours','études cartes apprendre BUT MMI'],
    ['music','Musique','écouter playlist Spotify Deezer Apple Music'],
    ['surprise','Redécouvrir une note','hasard aléatoire souvenir'],
    ['replay','Rejouer la croissance','animation historique évolution'],
    ['settings','Réglages','paramètres configurer options'],
    ['preferences','Personnaliser Asterelle','thème couleurs police contraste accessibilité disposition'],
    ['export','Exporter la carte','enregistrer vidéo télécharger rendu atlas'],
    ['beta-report','Préparer un retour de test','signaler bug anomalie problème'],
    ['vault-menu','Ouvrir un coffre','changer dossier bibliothèque Markdown'],
    ['check-links','Vérifier les liens','trouver références cassées'],
  ];
  const rows=[];
  const normalize=value=>value.normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
  const needle=normalize(query.trim());
  const terms=needle.split(/\s+/).filter(Boolean);
  for(const view of ['home',...preferences.values.order]) {
    const title=view==='home'?'Mon atelier':preferences.getTitle(view);
    if(normalize(title+' '+(spaces[view]||'')).includes(needle)) rows.push({title,action:'open-space',value:view,symbol:'arrow',snippet:'Espace'});
  }
  for(const [action,title,aliases] of commands) {
    const words=normalize(title+' '+aliases);
    if(terms.every(term=>words.includes(term))) rows.push({title,action,symbol:'bolt',snippet:'Commande'});
  }
  if(needle&&!commandsOnly) {
    const events=itemsFor(state.vault?.key).filter(row=>normalize(row.title).includes(needle)).slice(0,8);
    for(const event of events) rows.push({title:event.title,action:'search-event',value:event.day,snippet:event.day,symbol:'calendar'});
  }
  return rows;
}

function checkLinks() {
  const issues=brokenNoteLinks(state.index);
  const content=issues.length?'<ul class="search-link-list">'+issues.map(({path,targets})=>
    '<li><button type="button" class="text-button" data-note="'+e(path)+'">'+icon('file')+' '+e(path)+'</button><ul>'+
    targets.map(target=>'<li>'+e(target)+'</li>').join('')+'</ul></li>').join('')+'</ul>':
    '<p>Aucun lien vers une note introuvable dans ce coffre.</p>';
  show('check-links','Liens de notes à vérifier',content+button('search','Rechercher','search'));
}

function newNote(recovery=false) {
  const selected=noteByPath(state.selected), folder=selected?folderOf(selected.path):'';
  const original=state.selected ? titleOf(state.selected) : '';
  const recoveryName=(folder&&folder!=='Racine'?folder+'/':'')+original+' (récupération '+Date.now()+')';
  show('new',recovery?'Récupérer le brouillon':'Nouvelle note','<form data-form="'+(recovery?'recover':'new')+'"><label class="field">Nom ou chemin du fichier<input name="path" maxlength="200" required placeholder="Dossier/Titre" value="'+(recovery?e(recoveryName):'')+'"></label><p class="small-copy">Le dossier est créé au besoin. Le fichier est enregistré en Markdown.</p><div class="dialog-actions"><button class="button primary" type="submit">Créer la note</button></div></form>');
}

function capture() {
  show('capture','Capture rapide','<form data-form="capture"><label class="field">Votre idée<textarea rows="5" name="text" required autofocus placeholder="Écrivez ici…"></textarea></label><p class="small-copy" role="status" data-inbox-destination></p><div class="dialog-actions">'+
    button('capture-rules','Règles de tri','settings')+'<button type="submit" class="button primary">'+icon('bolt')+' Capturer</button></div></form>');
  const form=modal.querySelector('[data-form=capture]');
  const update=()=>form.querySelector('[data-inbox-destination]').textContent='Destination · '+inboxFolder(inboxRules.read(state.vault?.key),form.elements.text.value);
  form.elements.text.addEventListener('input',update);update();
}

function chooseSpaces() {
  const groups=[
    ['Connaissances',{notes:'Fichiers et cours',atlas:'Carte des liens'}],
    ['Organisation',{agenda:'Rendez-vous et tâches',journal:'Notes du jour'}],
    ['Collaboration',{coworking:'Missions et agents',assistant:'Conversation et sources'}],
  ];
  const sections=groups.map(([group,items])=>'<section class="space-group"><h3>'+group+'</h3><div class="space-grid">'+
    preferences.values.order.filter(id=>Object.hasOwn(items,id)).map(id=>{
      const label=preferences.getTitle(id);
      return '<div class="space-tile" data-space-query="'+e(label+' '+items[id])+'">'+
        '<button type="button" data-view="'+id+'" class="space-open"><span class="space-tile-icon">'+icon(viewContext[id][1])+'</span><span><strong>'+e(label)+
        '</strong><small>'+items[id]+'</small></span>'+icon('arrow')+'</button>'+
        '<label class="space-pin" title="Épingler '+e(label)+'"><input type="checkbox" data-pin-space="'+id+'" '+
        (preferences.values.pins.includes(id)?'checked':'')+' aria-label="Épingler '+e(label)+'">'+icon('pin')+'</label></div>';
    }).join('')+'</div></section>').join('');
  show('spaces','Espaces','<label class="field space-filter">Rechercher un espace<input type="search" maxlength="80" autocomplete="off"></label>'+
    '<div class="space-directory">'+sections+'</div><p class="muted" id="space-empty" role="status" hidden>Aucun espace trouvé.</p>');
  const field=$('.space-filter input',modal);
  field.addEventListener('input',()=>{
    const value=foldForDisplay(field.value.trim());
    for(const tile of modal.querySelectorAll('.space-tile')) tile.hidden=!foldForDisplay(tile.dataset.spaceQuery).includes(value);
    for(const group of modal.querySelectorAll('.space-group')) group.hidden=!group.querySelector('.space-tile:not([hidden])');
    $('#space-empty',modal).hidden=!!$('.space-tile:not([hidden])',modal);
  });
}

function workspaceMenu() {
  show('workspace-menu','Actions de l’atelier','<div class="workspace-action-grid">'+
    button('capture','Capture rapide','bolt')+button('new','Nouvelle note','file')+button('new-project','Nouveau projet','plus')+
    button('vault-menu','Choisir le coffre','box')+button('show-vault-browser','Afficher le coffre','panel')+
    button('claude-mission','Préparer une mission','agents')+button('export','Exporter l’Atlas','download')+
    button('settings','Réglages','settings')+button('getting-started','Premiers pas','help')+'</div>',false);
}

function showGettingStarted() {
  show('getting-started','Premiers pas','<div class="field-line">'+button('update-guide','Revoir le guide pas à pas','book','button primary')+
    button('keyboard-help','Navigation au clavier','panel')+'</div><div class="first-steps">'+
    '<section><h3>Créer quelque chose</h3><p>Choisis un type de projet. Tes tâches, tes notes et les outils adaptés sont regroupés au même endroit.</p>'+button('new-project','Nouveau projet','plus','button primary')+'</section>'+
    '<section><h3>Noter une idée</h3><p>Écris ta note. Tu peux la retrouver depuis Notes ou Rechercher.</p>'+button('new','Nouvelle note','file')+'</section>'+
    '<section><h3>Demander de l’aide à Claude Code</h3><p>Dans le Coworking, ouvre la configuration pour connecter ton propre compte Claude Code.</p>'+button('claude-mission','Préparer une mission','sparkles','button','aria-label="Préparer une mission Claude Code"')+'</section>'+
    '<section><h3>Retirer un projet ou un fichier</h3><p>Dans un projet, ouvre Fichiers pour trouver la corbeille. Dans une note, utilise Mettre à la corbeille.</p>'+
    (bridge.trashEntries?button('demo-trash','Corbeille de la démo','trash','button','aria-label="Ouvrir la corbeille de la démo"'):'<p>Récupère les éléments depuis la corbeille Windows.</p>')+'</section></div>'+
    (native?'<div class="field-line">'+button('open-folder','Afficher mes fichiers Markdown','folder','button','data-value="vault"')+
      button('recovery-mode','Retrouver un brouillon','clock')+button('backup-studio','Sauvegardes chiffrées','box')+'</div>':''),false);
}

function showRecovery(unexpected=false) {
  state.recovering=false;
  const drafts=[...state.drafts];
  show('recovery-mode','Récupérer le travail en cours','<div class="section-stack">'+
    (unexpected?'<p>Asterelle a détecté une fermeture imprévue. Ouvre un brouillon pour reprendre ton travail.</p>':'')+
    (drafts.length?'<ul class="notes-version-list">'+drafts.map(([path,draft])=>'<li><strong>'+e(titleOf(path))+'</strong>'+ 
      '<small>'+e(folderOf(path))+(draft.conflict?' · Fichier modifié sur le disque':' · Brouillon conservé')+'</small>'+ 
      button('recover-draft','Reprendre le brouillon','file','button','data-value="'+e(path)+'"')+'</li>').join('')+'</ul>':
      '<p>Aucun brouillon en attente dans ce coffre.</p>')+
    (native?button('open-folder','Ouvrir les copies de récupération','folder','button','data-value="recover"'):'')+'</div>',false);
}

function showKeyboardHelp() {
  show('keyboard-help','Navigation au clavier','<div class="section-stack"><ul class="notes-version-list">'+
    '<li><kbd>Tab</kbd> et <kbd>Maj Tab</kbd> · Passer entre les commandes.</li><li><kbd>Entrée</kbd> ou <kbd>Espace</kbd> · Activer la commande.</li>'+ 
    '<li><kbd>F6</kbd> et <kbd>Maj F6</kbd> · Passer entre la navigation, la barre du haut et le contenu.</li>'+ 
    '<li><kbd>Ctrl K</kbd> · Rechercher une note ou une commande.</li>'+ 
    '<li><kbd>Ctrl Alt N</kbd> · Capturer une idée.</li><li><kbd>Échap</kbd> · Fermer la fenêtre active.</li></ul></div>',false);
}

function focusNextArea(back) {
  const targets=['.station-rail','.topbar','#workspace','.sidebar','#inspector'].flatMap(selector=>{
    const area=$(selector);
    if(!area||area.hidden||!area.getClientRects().length) return [];
    const target=[...area.querySelectorAll('button:not(:disabled),a[href],input:not(:disabled),select:not(:disabled),[tabindex="0"]')]
      .find(node=>node.getClientRects().length&&!node.closest('[hidden],[inert]')&&(selector!=='#workspace'||!node.closest('#inspector')));
    return target?[{area,target}]:[];
  });
  if(!targets.length) return;
  const current=targets.findLastIndex(({area})=>area.contains(document.activeElement));
  const index=current<0?(back?targets.length-1:0):(current+(back?-1:1)+targets.length)%targets.length;
  targets[index].target.focus({preventScroll:true});
}

const hiddenField=(name,value)=>'<input type="hidden" name="'+name+'" value="'+e(value??'')+'">';

function confirmTrash(type,path,rev,project='') {
  const label=type==='trash-project'?'Mettre le projet à la corbeille':'Mettre à la corbeille';
  const name=type==='trash-project'?projectFromPath(path).title:path.split('/').at(-1);
  const copy=type==='trash-project'?'Le projet « '+name+' » et tout son dossier iront dans la corbeille.':'Le fichier « '+name+' » ira dans la corbeille.';
  const restore=native?'Tu pourras le retrouver dans la corbeille Windows.':'Tu pourras le restaurer depuis Premiers pas.';
  show('trash',label,'<p>'+e(copy)+'</p><p>'+e(restore)+'</p><form data-form="'+type+'">'+
    hiddenField('key',state.vault?.key)+hiddenField('path',path)+hiddenField('rev',rev)+hiddenField('project',project)+
    '<div class="dialog-actions">'+button('close','Annuler')+'<button type="submit" class="button primary">Confirmer</button></div></form>');
}

async function showProjectFiles() {
  const project=projectFromPath(state.activeProject);
  if(!project||!noteByPath(project.path)) throw new Error('Ouvre d’abord un projet.');
  const key=state.vault.key;
  const files=bridge.projectFiles?await bridge.projectFiles(key,project.path):state.notes.filter(note=>note.path.startsWith(project.folder+'/'));
  if(state.vault?.key!==key||state.activeProject!==project.path||state.view!=='project') return;
  const rows=files.filter(file=>file.path!==project.path).map(({path})=>{
    const note=noteByPath(path);
    const title=e(path.slice(project.folder.length+1));
    return '<li><span>'+icon('file')+title+'</span>'+(note?'<button type="button" class="text-button" data-note="'+e(path)+'">Ouvrir</button>':'')+
      button('ask-trash-file','Corbeille','trash','text-button','data-value="'+e(path)+'" aria-label="Mettre '+title+' à la corbeille"')+'</li>';
  }).join('');
  show('project-files','Fichiers du projet','<p>'+e(project.title)+'</p>'+(rows?'<ul class="project-file-list">'+rows+'</ul>':'<p>Aucun fichier ajouté au projet.</p>')+
    '<div class="dialog-actions">'+button('ask-trash-project','Mettre le projet à la corbeille','trash','button ghost')+'</div>',false);
}

function showDemoTrash() {
  const entries=bridge.trashEntries?.()||[];
  show('demo-trash','Corbeille de la démo',entries.length?'<ul class="project-file-list">'+entries.map(item=>
    '<li><span>'+e(item.label)+'</span>'+button('restore-demo-trash','Restaurer','arrow','button ghost','data-value="'+e(item.id)+'"')+'</li>').join('')+'</ul>':'<p>La corbeille est vide.</p>',false);
}

async function moveToTrash(form,node) {
  const {key,path,rev,project}=Object.fromEntries(form);
  const wholeProject=node.dataset.form==='trash-project';
  const projectFile=node.dataset.form==='trash-project-file';
  if(key!==state.vault?.key) throw new Error('Le dossier actif a changé.');
  const prefix=path.slice(0,path.lastIndexOf('/')+1);
  if([...state.drafts.keys()].some(draft=>draft===path||wholeProject&&draft.startsWith(prefix))) {
    throw new Error('Enregistre tes modifications avant de déplacer cet élément.');
  }
  const submit=node.querySelector('button[type=submit]');
  if(submit.disabled) return;
  submit.disabled=true;
  try {
    if(wholeProject) await bridge.trashProject(key,path,rev);
    else if(projectFile&&bridge.trashProjectFile) await bridge.trashProjectFile(key,project,path,rev||null);
    else await bridge.trash(key,path,rev);
    if(state.vault?.key!==key) return;
    await readVault();
    if(!node.isConnected) return;
    close();
    if(wholeProject) {
      if(state.activeProject===path) {state.activeProject='';state.robloxSlot='';}
      setView('home');
    } else if(projectFile) await showProjectFiles();
    else setView('notes');
    toast(wholeProject?'Projet mis à la corbeille.':'Fichier mis à la corbeille.');
  } finally {submit.disabled=false;}
}

function newProject(preferred) {
  const selected=Object.hasOwn(projectTemplates,preferred)?preferred:'game';
  const options=Object.entries(projectTemplates).map(([key,template])=>{
    const [symbol,tone]=projectStyle[key];
    return '<label class="project-template" data-tone="'+tone+'"><input type="radio" name="template" value="'+key+'"'+
      (key===selected?' checked':'')+'><span><i class="template-art" data-art="'+projectArt(key)+'" aria-hidden="true"></i>'+icon(symbol)+'<strong>'+e(template.name)+'</strong></span></label>';
  }).join('');
  show('project','Nouveau projet','<p>Donne un nom à ton projet, puis choisis les outils dont tu as besoin.</p><form data-form="project">'+
    '<label class="field">Nom du projet<input name="title" maxlength="100" required placeholder="Mon projet"></label>'+
    '<fieldset class="project-templates"><legend>Que veux-tu créer ?</legend><div>'+options+'</div></fieldset>'+
    '<div class="dialog-actions"><button class="button primary" type="submit">Créer mon projet</button></div></form>');
}

function newLevel() {
  const dimensions=(name,label,value)=>'<label class="field">'+label+'<input type="number" name="'+name+'" value="'+value+'"'+
    ' min="'+minDimension+'" max="'+maxDimension+'" step="1" required></label>';
  show('level','Nouveau niveau','<form data-form="level"><label class="field">Nom du niveau<input name="title" maxlength="100" required></label>'+
    '<label class="field">Point de départ<select name="layout"><option value="empty">Terrain libre</option><option value="starter">Parcours des cristaux</option></select></label>'+
    '<div class="field-line">'+dimensions('width','Largeur',18)+dimensions('height','Hauteur',12)+'</div>'+
    '<div class="dialog-actions"><button class="button primary" type="submit">Créer le niveau</button></div></form>');
}

function newDrawing() {
  const number=(name,label,value,min,max)=>'<label class="field">'+label+'<input type="number" name="'+name+'" value="'+value+'"'+
    ' min="'+min+'" max="'+max+'" step="1" required></label>';
  show('drawing','Nouvelle toile','<form data-form="drawing"><label class="field">Nom de la toile<input name="title" maxlength="100" required></label>'+
    '<div class="field-line">'+number('width','Largeur (px)',900,minCanvas,maxCanvas)+number('height','Hauteur (px)',600,minCanvas,maxCanvas)+'</div>'+
    number('dpi','Résolution (ppp)',96,1,1200)+'<div class="dialog-actions"><button class="button primary" type="submit">Créer la toile</button></div></form>');
}
function studioPlaces(project) {
  const slots=['',...state.notes.map(note=>robloxSlot(project,note.path)).filter(Boolean)].sort((a,b)=>a.localeCompare(b,'fr'));
  return slots.map(slot=>{
    const note=noteByPath(robloxPath(project,slot));
    try {
      const entry=readRoblox(note?.text||'');
      return {slot,place:slot||entry.place,label:note?entry.label:'Place de test principale'};
    } catch {return {slot,place:null,label:slot||'Place de test principale'};}
  });
}

function betaReport() {
  show('beta-report','Préparer un retour de test','<p>Enregistre un fichier à transmettre à la personne qui organise le test.</p>'+
    '<form data-form="beta-report" class="section-stack">'+
    '<label class="field">Ce qui s’est passé<textarea name="actual" rows="4" maxlength="4000" required></textarea></label>'+
    '<label class="field">Résultat attendu<textarea name="expected" rows="2" maxlength="2400"></textarea></label>'+
    '<label class="field">Étapes pour le reproduire<textarea name="steps" rows="3" maxlength="4000"></textarea></label>'+
    '<div class="dialog-actions"><button class="button primary" type="submit">'+icon('download')+' Exporter le retour</button></div></form>');
}

async function settings() {
  state.settings=await bridge.settings();
  const {tokens,secure,shortcut}=state.settings;
  show('settings','Réglages','<div class="settings-board"><section class="settings-group"><h3>Apparence</h3><div class="field-line">'+
    button('preferences','Personnaliser Asterelle','settings','button primary')+button('language-packs','Langue de l’interface','book')+'</div>'+
    '<div class="field-line"><label class="field">Mode<select id="appearance"><option value="day"'+(document.documentElement.dataset.appearance==='day'?' selected':'')+'>Atelier clair</option><option value="night"'+(document.documentElement.dataset.appearance==='night'?' selected':'')+'>Atelier de nuit</option></select></label><label class="field">Palette<select id="theme">'+Object.keys(palettes).map(theme=>'<option '+(state.theme===theme?'selected':'')+'>'+theme+'</option>').join('')+'</select></label>'+
    '<label class="field">Illustration d’accueil<select id="home-art">'+Object.entries(homeArtLabels).map(([id,label])=>
      '<option value="'+id+'"'+(id===homeArt()?' selected':'')+'>'+label+'</option>').join('')+'</select></label></div></section>'+
    '<section class="settings-group"><h3>Utilisation</h3><label><input id="low-power" type="checkbox" '+(state.power?'checked':'')+'> Économie d’énergie</label>'+
    (native?'<form data-form="shortcut"><label class="field">Raccourci global de capture<input name="shortcut" value="'+e(shortcut)+'" placeholder="CommandOrControl+Alt+N"></label><button class="button" type="submit">Enregistrer le raccourci</button></form>':'')+
    '<div class="field-line">'+button('full','Plein écran','panel')+button('beta-report','Préparer un retour de test','file')+'</div></section>'+
    '<section class="settings-group"><h3>Accès aux services</h3><p class="small-copy">'+(secure?'Le coffre du système chiffre les clés enregistrées.':'Le stockage sécurisé des clés est indisponible dans cet environnement.')+'</p>'+
    (secure?'<form data-form="secret"><label class="field">Service<select name="provider">'+Object.entries(serviceNames).filter(([id])=>id!=='ollama').map(([id,label])=>'<option value="'+id+'">'+label+(tokens.includes(id)?' ✓':'')+'</option>').join('')+'</select></label><label class="field">Clé API ou jeton d’accès<input type="password" name="key" autocomplete="off" placeholder="Laissez vide pour retirer la clé"></label><div class="dialog-actions"><button class="button" type="submit">Enregistrer l’accès</button></div></form>':'')+'</section>'+
    '<section class="settings-group"><h3>Données et récupération</h3>'+
    '<div class="field-line">'+button('export-data','Exporter les données locales','download')+(native?button('open-folder','Dossier de récupération','folder','button','data-value="recover"'):'')+'</div>'+
    '<div class="field-line">'+button('recovery-mode','Récupérer le travail en cours','clock')+
    (native?button('backup-studio','Sauvegardes chiffrées','box'):'')+'</div>'+
    ([...state.drafts].some(([,draft])=>draft.conflict)?'<div class="inspector-section"><div class="overline">BROUILLONS EN CONFLIT</div>'+[...state.drafts].filter(([,draft])=>draft.conflict).map(([path])=>button('recover-draft',path,'file','link-row','data-value="'+e(path)+'"')).join('')+'</div>':'')+'</section></div>',false);
}

function exportDialog() {
  show('export','Exporter la carte','<p>Exporte le rendu de l’Atlas Galaxie à 60 images/s au format WebM.</p><form data-form="video"><div class="field-line"><label class="field">Format<select name="format"><option>16:9</option><option>1:1</option><option>9:16</option></select></label><label class="field">Scène<select name="scene"><option value="galaxy">Galaxie en orbite</option><option value="space">Univers en orbite</option><option value="brain">Cerveau en orbite</option><option value="morph">Univers vers cerveau</option><option value="growth">Chronologie</option></select></label></div><div class="field-line"><label class="field">Durée<select name="seconds"><option value="3">3 secondes</option><option value="6">6 secondes</option><option value="10">10 secondes</option></select></label><label class="field">Source<select name="source"><option value="current">Coffre actuel</option><option value="demo">Démonstration</option></select></label></div><progress id="video-progress" aria-label="Progression du rendu vidéo" value="0" max="1" hidden></progress><p id="video-status" class="small-copy" role="status"></p><div class="dialog-actions"><button class="button primary" type="submit">'+icon('download')+' Rendre la vidéo</button></div></form>');
}
function mapDetail() {
  if(!atlas?.active) throw new Error('Ouvre l’atlas pour examiner une zone de la carte.');
  const image=atlas.captureViewport();
  const slider=(key,label,min,max,value)=>'<label class="field">'+e(label)+'<input type="range" min="'+min+'" max="'+max+
    '" value="'+value+'" data-map-detail="'+key+'"></label>';
  show('map-detail','Loupe de l’atlas',button('atlas-find','Trouver et centrer une note','target')+'<div class="map-detail-frame"><img src="'+e(image)+'" alt="Zone agrandie de la carte des notes"></div>'+
    '<div class="map-detail-controls">'+slider('x','Position horizontale',0,100,50)+slider('y','Position verticale',0,100,50)+
    slider('zoom','Grossissement (%)',125,350,175)+'</div>',false);
  const preview=modal.querySelector('.map-detail-frame img');
  function update() {
    const [x,y,zoom]=[...modal.querySelectorAll('[data-map-detail]')].map(field=>Number(field.value));
    preview.style.transformOrigin=x+'% '+y+'%';
    preview.style.transform='scale('+zoom/100+')';
  }
  modal.querySelector('.map-detail-controls').addEventListener('input',update);
  update();
  modal.querySelector('[data-map-detail=x]').focus();
}

function syncMood() {
  const date=state.night.journalDate;
  const current=getJournal(noteByPath(dayPath(date,state.vault?.daily))?.text);
  state.night.mood=state.journalEdits[date]?.mood ?? current.mood ?? 0;
}
function patchJournal(id,value) {
  const day=state.night.journalDate;
  state.journalEdits[day] ??= {};
  state.journalEdits[day][id]=value;
}
function deleteEvent(key,id) {
  store.write('events:'+key,itemsFor(key).filter(item=>item.id!==id));
  render();
}
function focusKey() {return 'concentration:'+JSON.stringify([state.vault?.key,state.activeProject]);}
function projectFocus() {
  const value=store.read(focusKey(),{});
  return {focus:value?.focus===true,index:Number.isInteger(value?.index)?Math.max(0,value.index):0};
}

function openProjectDirections() {
  const project=projectFromPath(state.activeProject);
  const note=noteByPath(project?.path);
  if(!project||!note) return;
  projectDirections={key:state.vault.key,path:project.path,rev:note.rev};
  show('project-directions','Découper une consigne','<form data-form="project-directions" class="section-stack">'+
    '<label class="field">Consigne à découper<textarea name="text" rows="6" required maxlength="2500"></textarea></label>'+
    '<div class="dialog-actions"><button type="submit" class="button primary">Relire les étapes</button></div></form>');
}
async function toggleTask(path,line) {
  const note=noteByPath(path);
  if(!note) return;
  if(state.view==='project' && state.drafts.get(path)?.conflict) throw new Error('Résous le brouillon de cette note avant de modifier ses tâches.');
  const text=(state.drafts.get(path)?.text??note.text).split('\n');
  if(!/^\s*(?:[-*+]|\d+\.) +\[[ xX]\]/.test(text[line]||'')) return;
  text[line]=text[line].replace(/\[([ xX])\]/,(_,value)=>value===' '?'[x]':'[ ]');
  stage(path,text.join('\n'));
  await flush(path);
  if(state.view==='notes'&&!state.drafts.has(path)) render();
}

function taskNotes() {
  return state.notes.map(note=>{
    const draft=state.drafts.get(note.path);
    return draft?{...note,text:draft.text}:note;
  });
}

function taskFromSelection() {
  const editor=$('#editor',content);
  const selection=window.getSelection();
  const article=$('.note-body',content);
  const excerpt=editor?editor.value.slice(editor.selectionStart,editor.selectionEnd):
    article&&selection?.anchorNode&&selection.focusNode&&article.contains(selection.anchorNode)&&article.contains(selection.focusNode)?
      selection.toString():'';
  if(!excerpt.trim()){toast('Sélectionne le passage à l’origine de la tâche.');return;}
  taskPlanner.openCreate(state.selected,excerpt);
}

const actions={
  music:()=>music.toggle(),
  'desktop-menu':()=>bridge.openWindowMenu?.().catch(report),
  'getting-started':showGettingStarted,
  'update-guide':()=>updateGuide.open(),
  'backup-studio':()=>backupStudio.open(),
  'recovery-mode':()=>showRecovery(),
  'keyboard-help':()=>showKeyboardHelp(),
  'demo-trash':showDemoTrash,
  'restore-demo-trash':async id=>{bridge.restoreTrash(id);await readVault();showDemoTrash();toast('Élément restauré.');},
  'project-files':showProjectFiles,
  'ask-trash-project':()=>{
    const project=projectFromPath(state.activeProject);
    const note=project&&noteByPath(project.path);
    if(!note) throw new Error('Ce projet n’est plus disponible.');
    confirmTrash('trash-project',note.path,note.rev);
  },
  'ask-trash-file':path=>confirmTrash('trash-project-file',path,noteByPath(path)?.rev,state.activeProject),
  'toggle-sidebar':()=>preferences.setPanel('library',$('.sidebar').hidden),
  'toggle-inspector':()=>preferences.setPanel('inspector',$('#inspector').hidden),
  'note-index':()=>{state.selected=null;state.editor=false;sidebar();setView('notes');},
  'note-scope':id=>{
    if(!Object.hasOwn(noteScopes,id)) return;
    state.noteScope=id;
    for(const choice of content.querySelectorAll('.notes-view-lenses button')) choice.setAttribute('aria-pressed',String(choice.dataset.value===id));
    const shelves=$('#notes-shelves',content);
    if(shelves) shelves.innerHTML=noteShelves();
    content.querySelector('.notes-view-lenses [aria-pressed=true]')?.focus();
  },
  'note-folder-open':name=>{
    const group=state.groups.find(row=>row.name===name);
    if(!group) return;
    if(state.noteScope!=='all'||state.noteFilter.trim()) {
      show('note-scope-result',name,'<div class="note-scope-result">'+notesInScope(group).map(noteRow).join('')+'</div>');
      return;
    }
    state.expanded.add(name);
    sidebar();
    preferences.setPanel('library',true);
    [...$('#folders').querySelectorAll('.folder-row')].find(row=>row.dataset.value===name)?.focus();
  },
  'save-note':async()=>{
    const path=state.selected;
    if(!path) return;
    if(state.drafts.get(path)?.conflict) throw new Error('Résous le conflit de la note avant de l’enregistrer.');
    await flush(path,true);
    if(state.view==='notes'&&state.selected===path&&!state.editor) render();
  },
  'today-agenda':()=>{state.night.agendaDate=dayKey();state.night.month=state.night.agendaDate.slice(0,7);state.project='';setView('agenda');},
  close, search:()=>search.open(), 'check-links':checkLinks, new:()=>newNote(), capture, settings, export:exportDialog,
  'beta-report':betaReport,
  preferences:()=>preferences.open(),
  'skip-workspace':()=>$('#workspace').focus(),
  'map-detail':mapDetail,
  'atlas-find':()=>search.open({title:'Trouver une étoile',onPick:path=>{close();chooseAtlasNote(path,true);$('#map').focus();}}),
  'note-atlas':()=>showNoteInAtlas(state.selected),
  'note-link':linkCurrentNote,
  'atlas-cinema':()=>toggleCinema(),
  'atlas-titles':()=>{
    state.atlasTitlesHidden=!state.atlasTitlesHidden;
    atlas?.setTitles(state.atlasTitlesHidden);
    const toggle=$('[data-action=atlas-titles]');
    toggle.setAttribute('aria-pressed',String(state.atlasTitlesHidden));
    toggle.innerHTML=(state.atlasTitlesHidden?'Afficher':'Masquer')+' les titres <kbd>T</kbd>';
  },
  spaces:chooseSpaces, 'open-space':setView, 'workspace-menu':workspaceMenu, 'new-project':newProject,
  'show-vault-browser':()=>{close();preferences.setPanel('library',true);$('.vault-select').focus();},
  'project-shelf':value=>{
    if(!Object.hasOwn(projectShelves,value)) return;
    state.projectShelf=value;
    render();
    $('[data-action=project-shelf][data-value="'+value+'"]')?.focus({preventScroll:true});
  },
  'resume-work':()=>{
    const entry=recentWork();
    if(!entry) return;
    restoreView({state:{asterelleView:entry}});
    rememberView();
  },
  'open-project':openProject,
  'project-levels':()=>{if(projectFromPath(state.activeProject)?.type==='game') setView('levels');},
  'project-engine':async()=>{
    const project=projectFromPath(state.activeProject),vault=state.vault?.key;
    if(project?.type!=='game') return;
    const {EngineProjectStudio}=await import('./engine-project.mjs');
    if(state.activeProject!==project.path||state.vault?.key!==vault) return;
    new EngineProjectStudio({modal,show,bridge,get(active) {
      if(state.vault?.key!==vault||!noteByPath(active.path)) throw new Error('Le projet actif a changé.');
      const levels=state.notes.filter(note=>levelNote(active,note)).map(note=>{
        const draft=state.drafts.get(note.path);
        return {title:titleOf(note.path),level:readLevel(draft?.text??note.text)};
      }).filter(record=>record.level);
      const path=scenePath(active),note=noteByPath(path);
      const candidate=note&&readScene(state.drafts.get(path)?.text??note.text);
      return {vault,levels,scene:candidate&&(candidate.objects.length||candidate.terrain)?candidate:null};
    }}).open(project);
  },
  'project-roblox':()=>{if(projectFromPath(state.activeProject)?.type==='roblox') setView('roblox');},
  'project-scene3d':()=>{if(['game','roblox'].includes(projectFromPath(state.activeProject)?.type)) setView('scene3d');},
  'project-forecast':()=>{if(projectFromPath(state.activeProject)) setView('forecast');},
  'project-portfolio':()=>{
    const project=projectFromPath(state.activeProject);
    if(project?.type==='planning') portfolioStudio.open(project);
  },
  'project-layout':()=>{if(projectFromPath(state.activeProject)?.type==='art') setView('layout');},
  'project-team':()=>{
    const project=projectFromPath(state.activeProject);
    if(project) teamStudio.open(project);
  },
  'project-share':()=>{
    const project=projectFromPath(state.activeProject);
    if(project) return teamSharingStudio.manage(project);
  },
  'team-join':()=>teamSharingStudio.join(),
  'personal-life':()=>personalLife.open(),
  'personal-progress':()=>personalProgress.open(),
  'language-packs':()=>languagePacks.open(),
  'project-taskboard':()=>{if(projectFromPath(state.activeProject)) setView('taskboard');},
  'project-stock':()=>{if(projectFromPath(state.activeProject)?.type==='business') setView('stock');},
  'roblox-place':slot=>{state.robloxSlot=slot;render();rememberView();},
  'roblox-new-place':()=>{
    const project=projectFromPath(state.activeProject);
    if(project?.type!=='roblox') return;
    show('roblox-new-place','Ajouter une place de test','<form data-form="roblox-place" class="section-stack">'+
      '<label class="field">Nom affiché<input name="label" maxlength="72" required></label>'+
      '<label class="field">Lien ou identifiant Roblox<input name="place" maxlength="230" required></label>'+
      '<div class="dialog-actions"><button type="submit" class="button primary">Ajouter la place</button></div></form>');
  },
  'project-assets':()=>{if(['game','roblox'].includes(projectFromPath(state.activeProject)?.type)) setView('assets');},
  'project-guide':()=>{if(['game','roblox'].includes(projectFromPath(state.activeProject)?.type)) setView('guide');},
  'project-tests':()=>{if(['game','roblox'].includes(projectFromPath(state.activeProject)?.type)) setView('tests');},
  'project-scenarios':()=>{if(['game','roblox'].includes(projectFromPath(state.activeProject)?.type)) {setView('tests');gameTestStudio.openTab('scenarios');}},
  'project-assistant':()=>{
    const project=projectFromPath(state.activeProject);
    if(project&&!assistant.job) {assistant.switchConversation(project.path);setView('assistant');}
  },
  manuscript:()=>manuscript.open(),
  'reference-capture':openReferenceCapture,
  'notes-organizer':()=>noteOrganizer.open(state.selected),
  'notes-organizer-global':()=>noteOrganizer.open(),
  'vault-tables':()=>vaultTables.open(),
  'atlas-clear-map':()=>{state.atlasMap=null;configureAtlas();rightPanel();},
  'atlas-local':value=>{
    const depth=Number(value),path=state.atlasLocal?.path??state.atlasSelection;
    if(![0,1,2].includes(depth)||!path) return;
    state.atlasLocal=depth?{path,depth}:null;
    state.atlasMap=null;state.atlasHighlight=null;state.filter='';
    configureAtlas();atlasLabels();rightPanel();
    $('#inspector [data-action=atlas-local][data-value="'+depth+'"]')?.focus({preventScroll:true});
  },
  'atlas-clear-network':()=>{state.atlasHighlight=null;if(atlas){atlas.highlight=null;atlas.graphState=null;atlas.dirty=true;}rightPanel();},
  'reference-library':()=>referenceStudio.open(),
  'project-activity':()=>{if(['game','roblox'].includes(projectFromPath(state.activeProject)?.type)) {setView('tests');gameTestStudio.openTab('activity');}},
  'project-montage':()=>{if(projectFromPath(state.activeProject)?.type==='video') setView('montage');},
  'project-screens':()=>{if(['game','roblox'].includes(projectFromPath(state.activeProject)?.type)) setView('screens');},
  'project-design':()=>{if(['game','roblox'].includes(projectFromPath(state.activeProject)?.type)) setView('design');},
  'project-release':()=>{if(['game','roblox'].includes(projectFromPath(state.activeProject)?.type)) setView('release');},
  'project-story':()=>{if(['game','roblox'].includes(projectFromPath(state.activeProject)?.type)) setView('story');},
  'project-progression':()=>{if(['game','roblox'].includes(projectFromPath(state.activeProject)?.type)) setView('progression');},
  'project-versions':()=>{if(['game','roblox'].includes(projectFromPath(state.activeProject)?.type)) setView('versions');},
  'project-study':()=>{if(projectFromPath(state.activeProject)?.type==='study') setView('study');},
  'project-homework':()=>{if(projectFromPath(state.activeProject)?.type==='study') setView('homework');},
  'project-drawing':()=>{if(projectFromPath(state.activeProject)?.type==='art') setView('drawing');},
  'project-business':()=>{if(projectFromPath(state.activeProject)?.type==='business') setView('business');},
  'project-budget':()=>{if(projectFromPath(state.activeProject)) setView('budget');},
  'new-level':newLevel,
  'new-drawing':newDrawing,
  'project-task':()=>taskPlanner.openCreate(state.activeProject),
  'project-directions':openProjectDirections,
  'project-focus':()=>{
    const current=projectFocus();
    store.write(focusKey(),{focus:!current.focus,index:0});
    render();
    $('[data-action="project-focus"]',content)?.focus({preventScroll:true});
  },
  'project-focus-step':value=>{
    const index=Number(value);
    if(!Number.isInteger(index)||index<0||!projectFocus().focus) return;
    store.write(focusKey(),{focus:true,index});
    render();
    $('[aria-label="À faire"] .tick',content)?.focus({preventScroll:true});
  },
  'project-detail':()=>{
    preferences.set('detail',preferences.values.detail==='brief'?'full':'brief');
    render();
    $('[data-action="project-detail"]',content)?.focus({preventScroll:true});
  },
  'task-selection':taskFromSelection,
  'capture-action':()=>{
    const note=noteByPath(state.selected);
    if(!note || !note.path.startsWith('Boîte de réception/Capture ')) return;
    const source=state.drafts.get(note.path)?.text??note.text;
    taskPlanner.openCreate(note.path,captureExcerpt(source));
  },
  'project-note':()=>show('project-note','Ajouter une note au projet','<form data-form="project-note">'+
    '<label class="field">Nom de la note<input name="title" maxlength="100" required></label>'+
    '<div class="dialog-actions"><button class="button primary" type="submit">Créer la note</button></div></form>'),
  'project-agenda':()=>{
    const project=projectFromPath(state.activeProject);
    if(!project) return;
    state.project=project.folder;
    setView('agenda');
  },
  'project-mission':prepareClaudeMission,
  'claude-mission':prepareClaudeMission,
  'vault-menu':()=>show('vault','Dossiers de notes','<div class="dialog-body"><p>Les notes et projets sont dans le dossier actif. Les réglages de l’app sont dans les données d’Asterelle.</p>'+button('choose','Ouvrir un dossier Markdown','folder')+button('courses',courseLibrary.name,'book')+button('demo','Démonstration','orbit')+(native?button('open-folder','Afficher le dossier actif','folder','button','data-value="vault"')+
    button('separate-vault','Ouvrir un autre coffre dans une nouvelle fenêtre','panel')+button('sync-vault','Relire le dossier depuis le disque','clock')+
    button('open-folder','Ouvrir les données d’Asterelle','folder','button','data-value="profile"'):'')+'</div>'),
  choose:()=>switchVault('choose'), demo:()=>switchVault('demo'),
  courses:()=>{
    if(!state.vault?.courses) return switchVault('courses');
    close();
    openNote(courseLibrary.index);
  },
  'course-return':()=>switchVault('returnCourses'),
  'course-review':path=>{const note=noteByPath(path);if(note&&state.vault?.courses) reviewCourse({note,show,modal,close,notify:toast});},
  'course-reminder':async path=>{
    const scheduledFor=state.night.agendaDate;
    if(!state.vault?.courses) await switchVault('courses');
    const note=state.vault?.courses&&noteByPath(path);
    if(!note) return toast('Ce cours n’est plus disponible.');
    openNote(path);
    reviewCourse({note,show,modal,close,notify:toast,scheduledFor});
  },
  'note-support':()=>bridge.noteSupport(state.vault.key,state.selected),
  folder:name=>{if(state.expanded.has(name))state.expanded.delete(name);else state.expanded.add(name);sidebar();[...document.querySelectorAll('.folder-row')].find(row=>row.dataset.value===name)?.focus();},
  filter:name=>{
    const origin=document.activeElement;
    state.filter=state.filter===name?'':name;
    if(atlas) {
      atlas.filter=state.filter;atlas.dirty=true;atlas.tree=null;atlas.leaveHover();
      const selection=atlas.model.byPath.get(state.atlasSelection);
      if(state.filter&&selection&&selection.group.name!==state.filter) {
        state.atlasSelection=null;atlas.selected=null;atlas.reset();
      }
    }
    atlasLabels();rightPanel();
    if(origin?.classList.contains('legend-row')) [...document.querySelectorAll('.legend-row')].find(row=>row.dataset.value===name)?.focus();
  },
  galaxy:()=>setMode('galaxy'),space:()=>setMode('space'),brain:()=>setMode('brain'),
  'zoom-out':()=>atlas?.magnify(1/1.26),'zoom-in':()=>atlas?.magnify(1.26),reset:resetAtlasFocus,
  replay:()=>{setView('atlas');atlas?.play();toast('Chronologie en cours');},
  surprise:()=>{const note=rediscoverCandidate(true);if(note) openNote(note.path);else toast('Aucune autre note à redécouvrir.');},
  edit:()=>{state.editor=!state.editor;render();if(state.editor)$('#editor')?.focus();},
  'link-mention':async value=>{
    const note=noteByPath(state.selected);
    if(!note) return;
    const source={...note,text:state.drafts.get(note.path)?.text??note.text};
    const item=unlinkedMentions(source,state.notes,state.index.resolve).find(item=>item.path===value);
    if(!item) return;
    stage(note.path,source.text.slice(0,item.start)+'[['+item.label+']]'+source.text.slice(item.start+item.length));
    await flush(note.path); render();
  },
  'recover-copy':()=>newNote(true),
  manage:()=>{
    const note=noteByPath(state.selected);
    if(!note || state.drafts.has(note.path)) {toast('Enregistrez ou récupérez le brouillon avant de gérer le fichier.');return;}
    show('manage','Gérer la note','<p>Les liens existants conservent leur texte. Une copie est conservée à chaque opération.</p><form data-form="move"><label class="field">Nouveau chemin<input name="path" maxlength="240" required value="'+e(note.path)+'"></label><div class="dialog-actions"><button type="submit" class="button primary">Déplacer ou renommer</button>'+button('ask-trash','Mettre à la corbeille')+'</div></form>');
  },
  'ask-trash':()=>{
    const note=noteByPath(state.selected);
    if(!note) throw new Error('Cette note n’est plus disponible.');
    confirmTrash(projectFromPath(note.path)?'trash-project':'trash',note.path,note.rev);
  },
  'recover-draft':path=>{close();state.selected=path;state.editor=true;setView('notes');},
  'open-folder':which=>bridge.folder?.(which),
  'separate-vault':async()=>{if(await bridge.separateVault?.()) toast('Un autre coffre s’ouvre dans une nouvelle fenêtre.');},
  'sync-vault':async()=>{
    await readVault();
    const conflicts=[...state.drafts.values()].filter(draft=>draft.conflict).length;
    if(conflicts) showRecovery();else {close();toast('Dossier actualisé depuis le disque.');}
  },

  'show-disk':()=>{
    const draft=state.drafts.get(state.selected);
    const note=noteByPath(state.selected);
    show('disk','Version sur le disque','<textarea class="control" readonly rows="10" aria-label="Version sur le disque">'+e(note?.text||'Fichier absent')+'</textarea><div class="dialog-actions">'+
      button('export-draft','Exporter le brouillon','download')+(draft?button('forget-draft','Utiliser la version du disque','check'):'')+'</div>');
  },
  'forget-draft':()=>{state.drafts.delete(state.selected);if(!noteByPath(state.selected))state.selected=null;persistDrafts();close();render();},
  'export-draft':()=>bridge.exportFile('md',titleOf(state.selected)+' – brouillon.md',textBytes(state.drafts.get(state.selected)?.text||'')),
  'journal-shift':value=>{state.night.journalDate=shiftDay(state.night.journalDate,Number(value));syncMood();render();},
  'journal-date':value=>{state.night.journalDate=value;syncMood();render();},
  'journal-phase':value=>{state.night.phase=value;render();},
  mood:value=>{
    state.night.mood=+value;patchJournal('mood',+value);
    document.querySelectorAll('[data-action=mood]').forEach(button=>button.setAttribute('aria-pressed',String(+button.dataset.value===+value)));
  },
  'agenda-date':value=>{state.night.agendaDate=value;render();},
  'agenda-open-day':value=>{
    if(!/^\d{4}-\d{2}-\d{2}$/.test(value)) return;
    state.night.agendaDate=value;state.night.month=value.slice(0,7);state.project='';setView('agenda');
  },
  'today-plan':()=>{actions['today-agenda']();calendarStudio.add();},
  'event-advanced':()=>calendarStudio.add(),
  'capture-rules':()=>inboxRules.open(),
  'event-exception':value=>calendarStudio.exception(value),
  'agenda-week':()=>calendarStudio.timetable(),
  'calendar-import':()=>calendarStudio.importer(),
  'calendar-link':()=>calendarLinkStudio.open(),
  'agenda-shift':value=>{
    state.night.agendaDate=shiftDay(state.night.agendaDate,Number(value));
    state.night.month=state.night.agendaDate.slice(0,7);
    render();
  },
  'toggle-simple-agenda':()=>{preferences.values.day=false;preferences.save();render();},
  'search-event':value=>{state.night.agendaDate=value;state.night.month=value.slice(0,7);setView('agenda');},
  'export-calendar':async()=>{
    const events=itemsFor(state.vault?.key);
    if(!events.length) {toast('Ajoute un rendez-vous avant d’exporter l’agenda.');return;}
    if(await bridge.exportFile('ics','Rendez-vous Asterelle.ics',textBytes(calendarFile(events)))) toast('Rendez-vous exportés.');
  },
  'month-shift':value=>{const target=fromDay(state.night.month+'-01');target.setMonth(target.getMonth()+Number(value));state.night.month=dayKey(target).slice(0,7);state.night.agendaDate=state.night.month+'-01';render();},
  'event-delete':value=>{
    const key=state.vault?.key;
    if(value.includes('|')) {calendarStudio.exception(value,true);return;}
    const event=itemsFor(key).find(item=>item.id===value);
    if(!key||!event) return;
    if(preferences.values.confirmDelete) {
      show('event-delete','Supprimer le rendez-vous','<p>'+e(event.title)+'</p><form data-form="event-delete">'+
        '<input type="hidden" name="id" value="'+e(value)+'"><input type="hidden" name="vault" value="'+e(key)+'">'+
        '<div class="dialog-actions">'+button('close','Annuler')+'<button class="button primary" type="submit">Supprimer le rendez-vous</button></div></form>');
    } else deleteEvent(key,value);
  },
  full:async()=>{close();if(document.fullscreenElement) await document.exitFullscreen();else await document.documentElement.requestFullscreen();},
  'export-data':async()=>{
    const data={vault:state.vault?.name,notes:state.notes.map(({path,text})=>({path,text})),drafts:[...state.drafts].map(([path,draft])=>({path,text:draft.text})),events:itemsFor(state.vault?.key),conversation:assistant.history,facts:assistant.facts};
    if(await bridge.exportFile('json','Sauvegarde Asterelle.json',textBytes(JSON.stringify(data,null,2)))) toast('Sauvegarde exportée.');
  },
};

const forms={
  'project-directions'(form) {
    if(!projectDirections||projectDirections.key!==state.vault?.key||projectDirections.path!==state.activeProject) {
      throw new Error('Choisis le projet où ajouter les étapes.');
    }
    const input=String(form.get('text')).trim();
    const lines=input.split(/\r?\n/).flatMap(line=>line.replace(/^\s*(?:[-*•]|\d+[.)])\s+/,'').split(/(?<=[.!?;])\s+(?=[\p{Lu}])/u))
      .map(line=>line.replace(/^\s*(?:veuillez|il faut|merci de)\s+/i,'').replace(/\s+/g,' ').trim()).filter(Boolean);
    if(!lines.length||lines.length>18||lines.some(line=>line.length>230)) throw new Error('Prépare jusqu’à 18 étapes de 230 caractères chacune.');
    show('project-directions-review','Relire les étapes','<form data-form="project-directions-save" class="section-stack">'+
      '<details><summary>Consigne d’origine</summary><p class="game-test-multiline">'+e(input)+'</p></details>'+
      lines.map((line,i)=>'<label class="field">Étape '+(i+1)+'<input name="step" maxlength="230" required value="'+e(line)+'"></label>').join('')+
      '<div class="dialog-actions"><button type="submit" class="button primary">Ajouter les étapes aux tâches</button></div></form>');
  },
  async 'project-directions-save'(form,node) {
    const source=projectDirections;
    const note=noteByPath(source?.path);
    if(!source||source.key!==state.vault?.key||source.path!==state.activeProject||source.rev!==note?.rev||state.drafts.has(source.path)) {
      throw new Error('La fiche du projet a changé. Relis la consigne dans le projet à jour.');
    }
    const steps=form.getAll('step').map(value=>String(value).trim()).filter(Boolean);
    if(!steps.length||steps.length>18) return;
    const submit=node.querySelector('button[type=submit]');
    if(submit.disabled) return;
    submit.disabled=true;
    try {
      const text=steps.slice().reverse().reduce((current,step)=>addProjectTask(current,step),note.text);
      await saveNew(note.path,text,note.rev);
      projectDirections=null;
      if(node.isConnected) close();
      toast('Étapes ajoutées au projet.');
    } finally {submit.disabled=false;}
  },
  async 'roblox-place'(form,node) {
    const project=projectFromPath(state.activeProject);
    if(project?.type!=='roblox'||!noteByPath(project.path)) throw new Error('Ouvre le projet Roblox à utiliser.');
    const place=robloxPlaceId(form.get('place'));
    if(!place||place==='0') throw new Error('Indique le lien ou l’identifiant d’une place Roblox existante.');
    const places=studioPlaces(project);
    if(places.length>=16) throw new Error('Ce projet contient déjà 16 places de test.');
    if(places.some(entry=>entry.place===place||entry.slot===place)) throw new Error('Cette place est déjà dans le projet.');
    const submit=node.querySelector('button[type=submit]');
    if(submit.disabled) return;
    submit.disabled=true;
    try {
      const fields={...defaultRoblox(),place,label:form.get('label')};
      await saveNew(robloxPath(project,place),writeRoblox('# '+fields.label.trim()+'\n',fields));
      if(state.activeProject===project.path&&state.view==='roblox') {state.robloxSlot=place;close();render();}
    } finally {submit.disabled=false;}
  },
  'event-delete'(form) {
    const key=form.get('vault');
    if(key!==state.vault?.key) throw new Error('Le coffre de ce rendez-vous a changé.');
    deleteEvent(key,form.get('id'));
    close();
  },
  async new(form) {
    const path=normalizeName(form.get('path'));
    await saveNew(path,'# '+titleOf(path)+'\n\n');
    close();openNote(path,true);
  },
  async project(form,node) {
    const title=String(form.get('title')).trim();
    const choice=form.get('template');
    if(!title || /[\\/]/.test(title) || title==='.' || title==='..') throw new Error('Choisis un nom de projet sans barre oblique.');
    if(!Object.hasOwn(projectTemplates,choice)) throw new Error('Choisis un modèle de projet.');
    const template=projectTemplates[choice];
    const path=normalizeName('Projets/'+template.path+'/'+title+'/'+title+'.md');
    const submit=node.querySelector('button[type=submit]');
    if(submit.disabled) return;
    submit.disabled=true;
    try {
      if(noteByPath(path)) throw new Error('Il y a déjà un projet de ce nom dans ce modèle.');
      await saveNew(path,'# '+title+'\n\n'+template.body+'\n');
      close();
      openProject(path);
    } finally {submit.disabled=false;}
  },
  async level(form,node) {
    const project=projectFromPath(state.activeProject);
    const title=String(form.get('title')||'').trim();
    if(project?.type!=='game' || !noteByPath(project.path)) throw new Error('Ouvre un projet de jeu.');
    if(!title || /[\\/]/.test(title)) throw new Error('Choisis un nom sans barre oblique.');
    const path=normalizeName(project.folder+'/Niveaux/'+title);
    if(noteByPath(path)) throw new Error('Ce nom est déjà utilisé dans les niveaux.');
    const create=form.get('layout')==='starter'?makeStarterLevel:makeLevel;
    const level=create(Number(form.get('width')),Number(form.get('height')),crypto.randomUUID());
    const submit=node.querySelector('button[type=submit]');
    if(submit.disabled) return;
    submit.disabled=true;
    try {
      await saveNew(path,writeLevel('# '+titleOf(path)+'\n',level));
      close();
      if(state.view==='levels') levelStudio.select(path);
    } finally {submit.disabled=false;}
  },
  async drawing(form,node) {
    const project=projectFromPath(state.activeProject);
    const title=String(form.get('title')||'').trim();
    if(project?.type!=='art' || !noteByPath(project.path)) throw new Error('Ouvre un projet de dessin.');
    if(!title || /[\\/]/.test(title)) throw new Error('Choisis un nom sans barre oblique.');
    const path=normalizeName(project.folder+'/Toiles/'+title);
    if(noteByPath(path)) throw new Error('Ce nom est déjà utilisé dans les toiles.');
    const drawing=makeDrawing(Number(form.get('width')),Number(form.get('height')),Number(form.get('dpi')));
    const submit=node.querySelector('button[type=submit]');
    if(submit.disabled) return;
    submit.disabled=true;
    try {
      await saveNew(path,writeDrawing('# '+titleOf(path)+'\n',drawing));
      close();
      if(state.view==='drawing' && state.activeProject===project.path) drawingStudio.select(path);
    } finally {submit.disabled=false;}
  },
  async 'project-note'(form,node) {
    const project=projectFromPath(state.activeProject);
    const title=String(form.get('title')||'').trim();
    if(!project || !noteByPath(project.path)) throw new Error('Ce projet n’est plus disponible.');
    if(!title || /[\\/]/.test(title)) throw new Error('Choisis un nom de note sans barre oblique.');
    const path=normalizeName(project.folder+'/'+title);
    const submit=node.querySelector('button[type=submit]');
    if(submit.disabled) return;
    submit.disabled=true;
    try {
      if(noteByPath(path)) throw new Error('Une note porte déjà ce nom dans le projet.');
      await saveNew(path,'# '+titleOf(path)+'\n\n');
      close();
      openNote(path,true);
    } finally {submit.disabled=false;}
  },
  async 'beta-report'(form,node) {
    const actual=String(form.get('actual')||'').trim();
    if(!actual) throw new Error('Décris ce qui s’est passé.');
    const expected=String(form.get('expected')||'').trim();
    const steps=String(form.get('steps')||'').trim();
    const date=new Date();
    const view=spaces[state.view] || {project:'Projet',levels:'Atelier 2D',study:'Révisions',drawing:'Dessin',business:'Cahier de tests',budget:'Budget',homework:'Devoirs'}[state.view] || 'Mon atelier';
    let reportText='# Retour de test Asterelle\n\n- Version : '+version+'\n- Date : '+date.toISOString()+
      '\n- Environnement : '+(native?'Application de bureau':'Navigateur')+'\n- Écran : '+view+
      '\n\n## Ce qui s’est passé\n\n'+actual+'\n';
    if(expected) reportText+='\n## Résultat attendu\n\n'+expected+'\n';
    if(steps) reportText+='\n## Étapes pour le reproduire\n\n'+steps+'\n';
    const submit=node.querySelector('button[type=submit]');
    if(submit.disabled) return;
    submit.disabled=true;
    try {
      if(await bridge.exportFile('md','Retour Asterelle '+dayKey(date)+'.md',textBytes(reportText))) {
        close();
        toast('Retour de test exporté.');
      }
    } finally {submit.disabled=false;}
  },
  async recover(form) {
    const old=state.selected;
    const path=normalizeName(form.get('path'));
    const draft=state.drafts.get(old);
    if(!draft) throw new Error('Aucun brouillon à récupérer.');
    await saveNew(path,draft.text);
    state.drafts.delete(old); persistDrafts(); close();openNote(path);
  },
  async capture(form) {
    const text=String(form.get('text')).trim();
    if(!text) throw new Error('Écrivez une idée avant de la capturer.');
    const stamp=Math.max(Date.now(),inboxTime+1);
    inboxTime=stamp;
    const folder=inboxFolder(inboxRules.read(state.vault?.key),text);
    const path=folder+'/Capture '+new Date(stamp).toISOString().replace(/[:.]/g,'-')+'.md';
    await saveNew(path,'# Capture rapide\n\n'+text+'\n');
    close();toast(folder===defaultInbox?'Idée ajoutée à la boîte de réception.':'Capture rangée dans '+folder+'.');
  },
  async move(form) {
    const note=noteByPath(state.selected);
    if(!note || state.drafts.has(note.path)) throw new Error('La note a changé.');
    const next=normalizeName(form.get('path'));
    await bridge.move(state.vault.key,note.path,next,note.rev);
    await readVault(); close(); openNote(next); toast('Note déplacée. Une copie a été conservée.');
  },
  trash:moveToTrash,
  'trash-project':moveToTrash,
  'trash-project-file':moveToTrash,
  async shortcut(form) {
    await bridge.shortcut(String(form.get('shortcut')).trim());
    state.settings=await bridge.settings();sidebar();toast('Raccourci enregistré.');
  },
  async secret(form,node) {
    await bridge.secret(String(form.get('provider')),String(form.get('key')));
    node.reset();await settings();toast('Accès mis à jour.');
    if(state.view==='assistant') render();
  },
  async journal(form) {
    const date=state.night.journalDate;
    const path=dayPath(date,state.vault?.daily);
    const note=noteByPath(path);
    if(state.drafts.has(path)) throw new Error('Résolvez le brouillon de la note du jour avant cet enregistrement.');
    const current=note?.text??'# '+date+'\n';
    const record={...getJournal(current),...state.journalEdits[date],...Object.fromEntries(form),mood:state.night.mood};
    await saveNew(path,writeJournal(current,record),note?.rev??null);
    delete state.journalEdits[date];
    toast('Journal enregistré dans la note du jour.');
    render();
  },
  event(form) {
    const title=String(form.get('title')).trim();
    if(!title) return;
    const key=state.vault?.key;
    store.write('events:'+key,[...itemsFor(key),{id:crypto.randomUUID(),title,time:String(form.get('time')),day:state.night.agendaDate}]);render();
  },
  async video(form,node) {
    if(exportJob) return;
    const controller=new AbortController();
    exportJob=controller;
    const progress=$('#video-progress');
    const status=$('#video-status');
    progress.value=0;
    progress.hidden=false;
    status.textContent='Rendu en cours · 0 %';
    let spoken=0;
    node.querySelector('[type=submit]').disabled=true;
    const wasActive=atlas?.active;
    if(atlas) atlas.active=false;
    try {
      const demo=form.get('source')==='demo';
      const transfer=await renderVideo({notes:demo?demoNotes:atlasNotes(),palette:state.theme,extras:demo?undefined:atlasExtras(),
        flat:!!atlas?.context,format:form.get('format'),scene:form.get('scene'),seconds:Number(form.get('seconds')),signal:controller.signal,progress:(frame,total)=>{
        progress.value=frame/total;
        const percent=Math.floor(frame/total*100);
        if(percent>=spoken+10&&percent<100) {spoken=percent;status.textContent='Rendu en cours · '+percent+' %';}
      }});
      status.textContent='Rendu terminé. Choisis où enregistrer la vidéo.';
      if(await bridge.exportFile('webm','Asterelle '+String(form.get('format')).replace(':','x')+'.webm',transfer)) {toast('Vidéo exportée.');close();}
    } catch (error) {if(!controller.signal.aborted) throw error;}
    finally {exportJob=null;if(atlas)atlas.active=state.view==='atlas'&&wasActive!==false;node.querySelector('[type=submit]').disabled=false;}
  },
};

function normalizeName(value) {
  const name=String(value).trim().replaceAll('\\','/');
  if(!name||name.split('/').some(part=>!part || part.startsWith('.') || /[<>:"|?*\p{Cc}]/u.test(part)||/[ .]$/.test(part))) throw new Error('Nom ou chemin de note invalide.');
  return /\.md$/i.test(name)?name:name+'.md';
}

function saveClaudeResult(text) {
  const key=state.vault?.key;
  if(!key) return;
  const projects=state.notes.map(note=>projectFromPath(note.path)).filter(Boolean);
  const options=projects.map(project=>'<option value="'+e(project.path)+'"'+(project.path===state.activeProject?' selected':'')+'>'+e(project.title)+'</option>');
  show('claude-result','Garder la réponse de Claude','<form class="section-stack" id="claude-result-form">'+
    '<label class="field">Destination<select name="project"><option value="">Boîte de réception</option>'+options.join('')+'</select></label>'+
    '<label class="field">Titre de la note<input name="title" maxlength="90" required value="Réponse Claude Code '+dayKey()+'"></label>'+
    '<label class="field">Réponse à garder<textarea name="reply" rows="8" maxlength="120000" required>'+e(text)+'</textarea></label>'+
    '<div class="dialog-actions"><button class="button primary" type="submit">Enregistrer la note</button></div></form>');
  const form=$('#claude-result-form',modal);
  form.addEventListener('submit',async event=>{
    event.preventDefault();
    const data=new FormData(form), submit=form.querySelector('button');
    if(submit.disabled) return;
    submit.disabled=true;
    try {
      if(key!==state.vault?.key) throw new Error('Le coffre actif a changé.');
      const selected=data.get('project'), project=selected?projectFromPath(selected):null;
      if(selected&&(!project||!noteByPath(project.path))) throw new Error('Le projet choisi n’est plus disponible.');
      const filename=normalizeName(data.get('title'));
      if(filename.includes('/')) throw new Error('Saisis un titre sans barre oblique.');
      const path=(project?.folder??'Boîte de réception')+'/'+filename;
      const reply=String(data.get('reply')).trim();
      if(!reply) throw new Error('Ajoute le texte à garder.');
      await saveNew(path,'# '+titleOf(path)+'\n\n'+reply+'\n');
      close();
      openNote(path);
      toast('Réponse enregistrée dans le coffre.');
    } catch(error) {toast(error.message);}
    finally {submit.disabled=false;}
  });
}

const preferences=new Preferences({store,modal,show,bridge,
  labels:Object.fromEntries(Object.entries(viewContext).map(([key,[label]])=>[key,label])),
  nav:[...document.querySelectorAll('.tabs [data-view]')].map(tab=>tab.dataset.view).filter(view=>view!=='home'),
  getView:()=>state.view,globalShortcut:()=>state.settings.shortcut,refresh:render,notify:toast,playSound:playAlert,
  applyVisual(reduced,appearance,theme,panels) {
    if(document.documentElement.dataset.appearance!==appearance) {
      document.documentElement.dataset.appearance=appearance;
      store.write('appearance',appearance);
    }
    if(state.theme!==theme) {
      state.theme=theme;
      store.write('theme',theme);
      setTheme();
    }
    if(atlas) atlas.reduceMotion(reduced);
    if(state.view==='coworking') coworking.reduceMotion(state.power||reduced);
    showPanels(panels);
  },
});
const coworking=new Coworking({root:content,bridge,show,close,notify:toast,isVisible:()=>state.view==='coworking',quiet:()=>state.power||preferences.reduced,
  createDesk:onSession=>new ClaudePanel(bridge,toast,onSession,saveClaudeResult),
  missionContext:()=>({vault:state.vault?.key,spaces:Object.entries(viewContext).filter(([id])=>id!=='coworking'),
    projects:state.notes.map(note=>projectFromPath(note.path)).filter(Boolean)}),
  routineContext(path) {
    const project=projectFromPath(path),note=noteByPath(path);
    if(!project||!note) return null;
    return {key:state.vault?.key,path,rev:note.rev,text:note.text,title:project.title,day:dayKey(),
      tasks:tasksIn(taskNotes().filter(candidate=>candidate.path.startsWith(project.folder+'/')))};
  },
  async saveRoutine(context,text) {
    const note=noteByPath(context.path);
    if(context.key!==state.vault?.key||note?.rev!==context.rev||state.drafts.has(context.path)) {
      throw new Error('Le projet a changé. Relance la simulation avant d’appliquer les actions.');
    }
    if(textBytes(text).byteLength>4_000_000) throw new Error('La note du projet atteint sa taille maximale.');
    await saveNew(context.path,text,context.rev);
  },
});
const assistant=new Assistant({bridge,toast,refresh:()=>{if(state.view==='assistant')render();},notes:()=>state.notes,
  projects:()=>state.notes.map(note=>projectFromPath(note.path)).filter(Boolean),vault:()=>state.vault?.key,
  settings:()=>state.settings,root:content});
const manuscript=new ManuscriptStudio({modal,show,bridge,
  get() {
    const note=state.selected&&noteByPath(state.selected);
    if(!note||state.drafts.has(note.path)) return null;
    return {...note,key:state.vault?.key};
  },
  async save(source,text) {
    const note=noteByPath(source.path);
    if(!note||source.key!==state.vault?.key||note.rev!==source.rev||state.drafts.has(source.path)) {
      throw new Error('La note a changé. Rouvre le manuscrit.');
    }
    if(textBytes(text).byteLength>4_000_000) throw new Error('La note a atteint la taille maximale du coffre.');
    await saveNew(note.path,text,source.rev);
  },
});
const referenceStudio=new ReferenceStudio({modal,show,vault:()=>state.vault?.key,async saveNote(record,page,text) {
  if(record.vault!==state.vault?.key) throw new Error('Le document appartient à un autre coffre.');
  const name=record.title.replace(/[<>:"|?*\\/\p{Cc}]/gu,'-').replace(/^[.]+|[. ]+$/g,'')||'Document';
  let path='Références/'+name+' - page '+page+'.md';
  if(noteByPath(path)) path='Références/'+name+' - page '+page+' - '+crypto.randomUUID().slice(0,6)+'.md';
  await saveNew(path,'# '+record.title+' · page '+page+'\n\n'+text+'\n');
  close();openNote(path);
}});
const levelStudio=new LevelStudio({root:content,modal,show,close,notify:toast,checkpointScope:()=>state.vault.key,
  save(path,original,level) {
    const note=noteByPath(path);
    const draft=state.drafts.get(path);
    if(draft?.conflict || (draft?.text??note?.text)!==original) throw new Error('Le fichier du niveau a changé. Recharge la version à jour.');
    const updated=writeLevel(original,level);
    if(textBytes(updated).byteLength>4_000_000) throw new Error('Le niveau dépasse 4 Mo. Réduis le poids de la feuille de sprites ou de la police.');
    stage(path,updated);
    return updated;
  },
  async exportGame(title,records,activeId,windows=false) {
    const name=title.replace(/[<>:"|?*\\/\p{Cc}]/gu,'-');
    const exported=windows?await bridge.exportFile('zip',name+' - Windows.zip',await windowsGameZip(title,records,activeId)):
      await bridge.exportFile('html',name+'.html',textBytes(webGame(title,records,activeId)));
    if(exported) toast(windows?'Dossier de jeu Windows exporté.':'Jeu exporté.');
  },
});
const studyStudio=new StudyStudio({root:content,show,close,notify:toast,
  async save(source,deck) {
    const note=noteByPath(source.path);
    if(state.drafts.has(source.path) || (note?.rev??null)!==source.rev) throw new Error('Le paquet de cartes a changé.');
    await saveNew(source.path,writeDeck(source.text,deck),source.rev);
  },
  async exportReport(title,text) {
    if(await bridge.exportFile('md','Bilan de révision — '+title+'.md',textBytes(text))) toast('Bilan exporté.');
  },
});
const drawingStudio=new DrawingStudio({root:content,show,close,notify:toast,
  save(path,original,drawing) {
    const note=noteByPath(path),draft=state.drafts.get(path);
    if(!note || draft?.conflict || (draft?.text??note.text)!==original) throw new Error('Le fichier de la toile a changé. Recharge la version à jour.');
    const updated=writeDrawing(original,drawing);
    if(textBytes(updated).byteLength>4_000_000) throw new Error('Cette toile a atteint la taille maximale du coffre.');
    stage(path,updated);
    return updated;
  },
  async exportImage(title,bytes) {
    const name=title.replace(/[<>:"|?*\\/\p{Cc}]/gu,'-');
    const saved=await bridge.exportFile('png',name+'.png',bytes);
    if(saved) toast('PNG exporté.');
    return saved;
  },
  async exportAsset(kind,title,bytes) {
    const name=title.replace(/[<>:"|?*\\/\p{Cc}]/gu,'-');
    const saved=await bridge.exportFile(kind,name+'.'+kind,bytes);
    if(saved) toast('Fichier exporté.');
    return saved;
  },
});
const businessStudio=new BusinessStudio({root:content,show,close,
  async save(source,book) {
    const note=noteByPath(source.path);
    if(source.key!==state.vault.key||state.drafts.has(source.path)||(note?.rev??null)!==source.rev) {
      throw new Error('Le cahier de tests a changé.');
    }
    const updated=writeBook(source.text,book);
    if(textBytes(updated).byteLength>4_000_000) throw new Error('Ce cahier a atteint la taille maximale du coffre.');
    await saveNew(source.path,updated,source.rev);
  },
  async exportReport(title,text) {
    const saved=await bridge.exportFile('md','Bilan d’exploration — '+title+'.md',textBytes(text));
    if(saved) toast('Bilan d’exploration exporté.');
    return saved;
  },
});
const budgetStudio=new BudgetStudio({root:content,show,close,
  exportReport:(title,text)=>bridge.exportFile('md',title.replace(/[<>:"|?*\\/\p{Cc}]/gu,'-')+'.md',textBytes(text)),
  openLink:link=>{
    if(new URL(link).protocol!=='https:') throw new Error('Choisis un lien HTTPS.');
    if(bridge.openAssetLink) return bridge.openAssetLink(link);
    window.open(link,'_blank','noopener,noreferrer');
  },
  async save(source,budget) {
    const note=noteByPath(source.path);
    if(source.key!==state.vault.key||state.drafts.has(source.path)||(note?.rev??null)!==source.rev) {
      throw new Error('Le budget a changé dans le coffre.');
    }
    const updated=writeBudget(source.text,budget);
    if(textBytes(updated).byteLength>4_000_000) throw new Error('Ce budget a atteint la taille maximale du coffre.');
    await saveNew(source.path,updated,source.rev);
  },
});
const homeworkStudio=new HomeworkStudio({root:content,show,close,notify:toast,notes:()=>state.notes,
  async save(source,book) {
    const note=noteByPath(source.path);
    if(source.key!==state.vault.key||state.drafts.has(source.path)||(note?.rev??null)!==source.rev) {
      throw new Error('Le cahier de devoirs a changé dans le coffre.');
    }
    const updated=writeHomework(source.text,book);
    if(textBytes(updated).byteLength>4_000_000) throw new Error('Ce cahier a atteint la taille maximale du coffre.');
    await saveNew(source.path,updated,source.rev);
  },
});
const robloxStudio=new RobloxStudio({root:content,bridge,notify:toast,async save(entry,fields) {
  const {source}=entry;
  const note=noteByPath(source.path);
  if(source.key!==state.vault?.key||state.drafts.has(source.path)||(note?.rev??null)!==source.rev) {
    throw new Error('La note Studio a changé dans le coffre.');
  }
  if(studioPlaces(entry.project).some(place=>place.slot!==source.slot&&(place.place===fields.place||place.slot===fields.place))) {
    throw new Error('Cette place existe déjà dans le projet.');
  }
  const text=writeRoblox(source.text,fields);
  await saveNew(source.path,text,source.rev);
  const updated=noteByPath(source.path);
  return {...source,text:updated?.text??text,rev:updated?.rev??null};
}});
const saveGameDocument=writer=>async(source,record)=>{
  const note=noteByPath(source.path);
  if(source.key!==state.vault?.key||state.drafts.has(source.path)||(note?.rev??null)!==source.rev) {
    throw new Error('La note du projet a changé dans le dossier.');
  }
  const text=writer(source.text,record);
  if(textBytes(text).byteLength>4_000_000) throw new Error('Cette note a atteint la taille maximale du coffre.');
  await saveNew(source.path,text,source.rev);
};
const toolsForGame={root:content,modal,bridge,show,close,notify:toast};
const montageStudio=new MontageStudio({...toolsForGame,save:saveGameDocument(writeMontage)});
const gameAssetStudio=new GameAssetStudio({...toolsForGame,save:saveGameDocument(writeAssets)});
const gameGuide=new GameGuide({...toolsForGame,save:saveGameDocument((original,text)=>text)});
const gameTestStudio=new GameTestStudio({...toolsForGame,save:saveGameDocument(writeTests)});
const gameScreenStudio=new GameScreenStudio({...toolsForGame,save:saveGameDocument(writeScreens)});
const gameDesignStudio=new GameDesignStudio({...toolsForGame,save:saveGameDocument(writeDesign),
  openLink:link=>bridge.openAssetLink?bridge.openAssetLink(link):window.open(link,'_blank','noopener,noreferrer'),
});
const gameReleaseStudio=new GameReleaseStudio({...toolsForGame,save:saveGameDocument(writeRelease),
  openLink:link=>bridge.openAssetLink?bridge.openAssetLink(link):window.open(link,'_blank','noopener,noreferrer'),
});
const gameStoryStudio=new GameStoryStudio({...toolsForGame,save:saveGameDocument(writeStory)});
const gameProgressionStudio=new GameProgressionStudio({...toolsForGame,save:saveGameDocument(writeProgression)});
const gameVersions=new GameVersions({...toolsForGame,refresh:readVault,hasDraft:path=>state.drafts.has(path)});
const gameSceneStudio=new GameSceneStudio({...toolsForGame,save:saveGameDocument(writeScene)});
const forecastStudio=new ForecastStudio({...toolsForGame,save:saveGameDocument(writeForecast)});
const stockStudio=new StockStudio({...toolsForGame,save:saveGameDocument(writeInventory)});
const gameDocuments={
  stock:{path:inventoryPath,studio:stockStudio,types:['business']},
  forecast:{path:forecastPath,studio:forecastStudio,types:Object.keys(projectTemplates)},
  scene3d:{path:scenePath,studio:gameSceneStudio},
  assets:{path:gameAssetsPath,studio:gameAssetStudio},
  guide:{path:gameGuidePath,studio:gameGuide,starter:gameGuideStarter,data:guideNotes},
  tests:{path:gameTestsPath,studio:gameTestStudio},
  screens:{path:gameScreenPath,studio:gameScreenStudio},
  design:{path:gameDesignPath,studio:gameDesignStudio},
  release:{path:gameReleasePath,studio:gameReleaseStudio,data:releaseAssets},
  story:{path:gameStoryPath,studio:gameStoryStudio},
  progression:{path:gameProgressionPath,studio:gameProgressionStudio},
};
function renderGameDocument({path:location,studio,starter,data,types=['game','roblox']}) {
  const project=projectFromPath(state.activeProject);
  if(!project||!noteByPath(project.path)||!types.includes(project.type)) {
    content.innerHTML=projectPage(null,[],state.drafts);
    return;
  }
  const path=location(project),note=noteByPath(path),draft=state.drafts.get(path);
  const text=draft?.text??note?.text??(starter?starter(project):'# '+titleOf(path)+'\n');
  studio.render(project,{path,key:state.vault.key,text,rev:note?.rev??null,blocked:!!draft},data?.(project));
}
function projectToolNotes(project) {
  const managed=Object.values(gameDocuments).map(entry=>entry.path(project));
  const studio=project.type==='roblox'?state.notes.filter(note=>robloxSlot(project,note.path)!==null).map(note=>note.path):[];
  return new Set([...managed,...studio]);
}
function guideNotes(project) {
  const generated=projectToolNotes(project);
  return taskNotes().filter(candidate=>candidate.path.startsWith(project.folder+'/')&&!generated.has(candidate.path))
    .map(candidate=>({...candidate,title:titleOf(candidate.path)}));
}
function releaseAssets(project) {
  const note=noteByPath(gameAssetsPath(project));
  if(!note) return {items:[]};
  try {
    return {items:readAssets(note.text).items};
  } catch(error) {return {items:[],error:error.message};}
}
async function saveTaskNote(source,updated) {
    const note=noteByPath(source.path),draft=state.drafts.get(source.path);
    if(!note||source.key!==state.vault?.key||draft?.conflict||(draft?.text??note.text)!==source.text) {
      throw new Error('La note a changé dans le coffre. Rouvre la tâche.');
    }
    if(updated===source.text&&!draft) return;
    if(textBytes(updated).byteLength>4_000_000) throw new Error('Cette note a atteint la taille maximale du coffre.');
    if(draft?.inFlight) throw new Error('La note est en cours d’enregistrement. Réessaie dans un instant.');
    if(draft) {
      stage(source.path,updated);
      await flush(source.path);
      if(draft.conflict) throw new Error('La note a changé dans le coffre.');
    } else await saveNew(source.path,updated,note.rev);
}
const taskBoard=new TaskBoard({root:content,notify:toast,save:saveTaskNote});
const taskPlanner=new TaskPlanner({
  show,close,notify:toast,getVault:()=>state.vault,getNotes:taskNotes,getFolder:()=>state.project,
  setFolder:folder=>{state.project=folder;},agendaDay:()=>state.night.agendaDate,makeTask:addProjectTask,saveTask:saveTaskNote,
  getEvents:day=>eventsBetween(itemsFor(state.vault?.key),day,day),
  addEvent:event=>store.write('events:'+state.vault.key,[...itemsFor(state.vault.key),event]),
  revealDay:day=>{state.night.agendaDate=day;state.night.month=day.slice(0,7);setView('agenda');},
  refresh:render,
  afterTask(path,created) {
    if(state.view==='project'&&state.activeProject===path) $('[data-action="project-task"]',content)?.focus();
    if(created&&state.view==='notes'&&state.selected===path) toast('Action ajoutée à la note.');
  },
});
const search=new SearchPalette({modal,show,getVault:()=>state.vault,getNotes:()=>state.notes,nativeSearch:bridge.searchNotes,supplemental:searchCommands,notify:toast});
document.addEventListener('mousedown',event=>{
  if(event.target.closest('button[data-action="task-selection"]')) event.preventDefault();
});
document.addEventListener('click',event=>{
  const node=event.target.closest('button');
  if(!node) return;
  const {view,note,action,value,task,taskPath,assistant:ai,agentAction,agentId,planner}=node.dataset;
  if(agentAction){void coworking.action(agentAction,agentId);return;}
  if(planner){void Promise.resolve().then(()=>taskPlanner.act(planner,node)).catch(report);return;}
  if(view){if(modal.open) close();navigate(view);return;}
  if(note){
    close();openNote(note);
    if(node.dataset.noteBlock) {
      const block=document.getElementById('note-block-'+node.dataset.noteBlock);
      if(block) {block.focus({preventScroll:true});block.scrollIntoView({block:'center'});}
    }
    return;
  }
  if(task!==undefined){void toggleTask(taskPath||state.selected,+task).catch(report);return;}
  if(ai){void Promise.resolve().then(()=>assistant.action(ai,value,settings)).catch(report);return;}
  if(action&&Object.hasOwn(actions,action)) {
    if(modal.dataset.mode==='search'&&modal.open&&node.closest('[data-search-note],#search-results')) close();
    void Promise.resolve().then(()=>actions[action](value)).catch(report);
  }
});
document.addEventListener('submit',event=>{
  const node=event.target;
  const type=node.dataset.form;
  if(!type) return;
  event.preventDefault();
  if(type==='atlas-assistant') {
    const prompt=String(new FormData(node).get('prompt')||'').trim();
    if(!prompt) return;
    node.reset();
    if(event.submitter?.value==='claude') {
      const note=state.atlasSelection;
      pendingComets.push(note);if(pendingComets.length>3) pendingComets.shift();
      setView('coworking');coworking.prepareMission({view:'atlas',projectPath:projectContaining(note||'')?.path||'',notePath:note||''});
      $('#cowork-mission-goal').value=prompt;
      $('#cowork-mission-goal').dispatchEvent(new Event('input',{bubbles:true}));
    } else {
      setView('assistant');assistant.prompt=prompt;
      const field=$('#ai-prompt');field.value=prompt;field.focus();
    }
    return;
  }
  const task=['chat','fact','assistant-case','assistant-audit'].includes(type)?()=>assistant.submit(node):
    ['study-card','study-intervals','study-import','study-catch-up','study-exam'].includes(type)?()=>studyStudio.saveForm(type,new FormData(node)):
    ['drawing-label','drawing-export'].includes(type)?()=>drawingStudio.saveForm(type,new FormData(node)):
    type==='business-form'?()=>businessStudio.submit(new FormData(node),node):
    type==='budget-form'?()=>budgetStudio.submit(new FormData(node),node):
    type==='homework-form'?()=>homeworkStudio.submit(new FormData(node),node):
    ['planner-task','planner-slot'].includes(type)?()=>taskPlanner.submit(type,new FormData(node),node):
    type==='cowork-office'?()=>coworking.saveOffice(new FormData(node)):
    type==='mission-template'?()=>coworking.saveTemplate(new FormData(node)):()=>forms[type](new FormData(node),node);
  void Promise.resolve().then(task).catch(report);
});
document.addEventListener('input',event=>{
  const target=event.target;
  if(target.id==='notes-title-filter') {
    state.noteFilter=target.value;
    $('#notes-shelves').innerHTML=noteShelves();
  }
  if(target.id==='editor') stage(state.selected,target.value,preferences.values.keepDraft);
  if(state.view==='journal'&&target.tagName==='TEXTAREA'&&target.name) patchJournal(target.name,target.value);
  if(state.view==='assistant')assistant.input(target);
});
document.addEventListener('change',event=>{
  const target=event.target;
  if(target.id==='theme') preferences.set('palette',target.value);
  if(target.id==='appearance') preferences.set('appearance',target.value);
  if(target.id==='home-art'&&Object.hasOwn(homeArtLabels,target.value)) {
    store.write('home-art',target.value);
    const art=$('.workshop-art',content);
    if(art) art.dataset.art=target.value;
  }
  if(target.id==='low-power'){state.power=target.checked;store.write('power',state.power);atlas?.setPower(state.power);preferences.apply();}
  if(target.id==='project-filter'){state.project=target.value;render();$('#project-filter')?.focus({preventScroll:true});}
  if(state.view==='agenda'&&target.id.startsWith('planner-filter-')) taskPlanner.filterChanged(target);
  if(target.id==='study-kind') studyStudio.changeKind(target);
  const pin=target.dataset.pinSpace;
  if(pin) preferences.setPin(pin,target.checked);
  if(state.view==='assistant')assistant.change(target);
  if(state.view==='coworking')coworking.change(target);
});
$('#atlas-time').addEventListener('input',event=>{
  if(!atlas) return;
  const limit=Number(event.target.value);
  atlas.setTimeline(limit);
  if(atlas.model.byPath.get(state.atlasSelection)?.rank>=limit) resetAtlasFocus();
});
content.addEventListener('pointermove',event=>{
  if(state.view!=='home'||preferences.reduced||event.pointerType!=='mouse') return;
  const entry=event.target.closest('.studio-project,.workshop-hero');
  if(!entry) return;
  const rect=entry.getBoundingClientRect();
  const x=(event.clientX-rect.left)/rect.width-.5;
  const y=(event.clientY-rect.top)/rect.height-.5;
  entry.style.setProperty('--tilt-x',(-y*4)+'deg');
  entry.style.setProperty('--tilt-y',(x*4)+'deg');
  entry.style.setProperty('--art-x',(x*13)+'px');
  entry.style.setProperty('--art-y',(y*13)+'px');
});
content.addEventListener('pointerout',event=>{
  const entry=event.target.closest?.('.studio-project,.workshop-hero');
  if(!entry||entry.contains(event.relatedTarget)) return;
  for(const property of ['--tilt-x','--tilt-y','--art-x','--art-y']) entry.style.removeProperty(property);
});

document.addEventListener('keydown',event=>{
  const editing=event.target.matches?.('input,textarea,select,[contenteditable=true]');
  const command=event.ctrlKey||event.metaKey;
  if(command&&event.key.toLowerCase()==='k') {event.preventDefault();search.open();return;}
  if(command&&event.altKey&&event.key.toLowerCase()==='n'){event.preventDefault();capture();return;}
  if(modal.open)return;
  if(state.view==='atlas'&&event.key==='Escape'&&(state.atlasCinema||state.atlasSelection)) {
    event.preventDefault();
    if(state.atlasCinema) toggleCinema(false);else resetAtlasFocus();
    return;
  }
  if(event.key==='F6') {event.preventDefault();focusNextArea(event.shiftKey);return;}
  if(event.key==='Escape'&&$('#app').classList.contains('reading-focus')) {event.preventDefault();noteReader.closeFocus();return;}
  if(command&&event.key.toLowerCase()==='s'&&state.view==='notes'&&state.selected) {
    event.preventDefault();
    void actions['save-note']().catch(report);
    return;
  }
  const shortcut=editing?'':preferences.shortcut(event);
  if(shortcut){event.preventDefault();void Promise.resolve().then(()=>actions[shortcut]()).catch(report);return;}
  if(event.key==='Escape'&&!$('.sidebar').hidden){preferences.setPanel('library',false);$('.library-toggle').focus();return;}
  if(editing||command||event.altKey)return;
  if(state.view==='atlas') {
    const key=event.key.toLowerCase();
    if(['1','2','3'].includes(key)) {event.preventDefault();setMode(['galaxy','space','brain'][Number(key)-1]);return;}
    if(key==='t'||key==='c') {event.preventDefault();actions[key==='t'?'atlas-titles':'atlas-cinema']();return;}
    if(key==='g') {event.preventDefault();actions.replay();return;}
    if(key==='f'&&state.atlasSelection) {event.preventDefault();atlas?.focus(state.atlasSelection);return;}
    if(event.target.id==='map'&&['ArrowUp','ArrowDown','ArrowLeft','ArrowRight'].includes(event.key)) {
      event.preventDefault();
      const path=atlas?.adjacent(state.atlasSelection,event.key==='ArrowLeft'||event.key==='ArrowUp'?-1:1);
      if(path) chooseAtlasNote(path,false,true);
      return;
    }
    if(event.target.id==='map'&&key==='enter'&&state.atlasSelection) {event.preventDefault();openNote(state.atlasSelection);return;}
  }
  if(event.code==='Space'&&state.view==='atlas'&&!event.target.closest?.('button')){event.preventDefault();setMode(state.mode==='space'?'brain':'space');}
});
modal.addEventListener('cancel',()=>exportJob?.abort());
const updateGuide=new UpdateGuide({modal,show,close,storage:store});
modal.addEventListener('guide-action',event=>{
  if(Object.hasOwn(actions,event.detail)) void Promise.resolve().then(()=>actions[event.detail]()).catch(report);
});
const backupStudio=new BackupStudio({modal,show,bridge});
const languagePacks=new LanguagePacks({modal,show,store,exportFile:(name,text)=>bridge.exportFile('json',name+'.json',textBytes(text))});
const personalProgress=new PersonalProgress({modal,show,store,context:()=>state.vault?.key,measures:()=>({
  notes:state.notes.length,projects:state.notes.filter(note=>projectFromPath(note.path)).length,tasks:tasksIn(taskNotes()).filter(task=>task.done).length,
})});
const personalLife=new PersonalLife({modal,show,getNote:noteByPath,notes:()=>state.notes,vault:()=>state.vault?.key,
  async save(path,text,rev) {
    if(state.drafts.has(path)||(noteByPath(path)?.rev??null)!==rev) throw new Error('Le carnet de vie quotidienne a changé.');
    await saveNew(path,text,rev);
  },
});
const teamSharingStudio=new TeamSharingStudio({modal,show,close,bridge,vault:()=>state.vault?.key,notify:toast});
const teamStudio=new TeamStudio({modal,show,notes:project=>state.notes.filter(note=>note.path.startsWith(project.folder+'/')&&note.path!==teamPath(project)),
  source:project=>{
    const path=teamPath(project),note=noteByPath(path),draft=state.drafts.get(path);
    return {path,key:state.vault?.key,rev:note?.rev??null,text:draft?.text??note?.text??'# Travail d’équipe\n',blocked:!!draft};
  },
  async save(source,book) {
    if(source.key!==state.vault?.key||state.drafts.has(source.path)||(noteByPath(source.path)?.rev??null)!==source.rev)
      throw new Error('Le carnet d’équipe a changé.');
    await saveNew(source.path,writeTeam(source.text,book),source.rev);
  },
});
const vaultTables=new VaultTablesStudio({modal,show,context:()=>state.vault?.key,getNote:noteByPath,
  async save(path,text,rev) {
    if(state.drafts.has(path)||(noteByPath(path)?.rev??null)!==rev) throw new Error('La note des tables a changé.');
    if(textBytes(text).byteLength>4_000_000) throw new Error('La note des tables dépasse 4 Mo.');
    await saveNew(path,text,rev);
  },
  exportForm:(title,text)=>bridge.exportFile('html','Formulaire '+title.replace(/[<>:"|?*\\/\p{Cc}]/gu,'-')+'.html',textBytes(text)),
});
const noteOrganizer=new NoteOrganizer({modal,show,close,store,context:()=>state.vault?.key,getNote:noteByPath,getNotes:()=>state.notes,getIndex:()=>state.index,
  copy:text=>navigator.clipboard.writeText(text),
  async save(path,text,rev) {
    if(state.drafts.has(path)||(noteByPath(path)?.rev??null)!==rev) throw new Error('Enregistre le brouillon ou rouvre la version à jour de la note.');
    await saveNew(path,text,rev);
  },
  focusGraph(path,network) {state.atlasSelection=path;state.atlasHighlight=network;state.atlasLocal=null;state.filter='';state.atlasMap=null;configureAtlas();setView('atlas');},
  openMap(map) {state.atlasMap=map;state.atlasHighlight=null;state.atlasLocal=null;state.filter='';configureAtlas();setView('atlas');},
});
const layoutStudio=new LayoutStudio({root:content,modal,show,close,notify:toast,
  async save(source,book) {
    const current=noteByPath(source.path);
    if(source.key!==state.vault?.key||state.drafts.has(source.path)||(current?.rev??null)!==source.rev) throw new Error('La mise en page a changé.');
    const text=writeLayout(source.text,book);
    if(textBytes(text).byteLength>4_000_000) throw new Error('Allège les images pour garder le document sous 4 Mo.');
    await saveNew(source.path,text,source.rev);
  },
  exportAsset:(kind,title,bytes)=>bridge.exportFile(kind,title.replace(/[<>:"|?*\\/\p{Cc}]/gu,'-')+'.'+kind,bytes),
});
const inboxRules=new InboxRules({modal,show,context:()=>state.vault?.key,folders:()=>state.notes.map(note=>
  note.path.slice(0,note.path.lastIndexOf('/')>=0?note.path.lastIndexOf('/'):0)).filter(Boolean),
  read:key=>store.read('inbox-rules:'+key,[]),write:(key,rules)=>store.write('inbox-rules:'+key,rules)});
const calendarStudio=new CalendarStudio({modal,show,close,context:()=>({key:state.vault?.key,day:state.night.agendaDate}),
  events:itemsFor,write:(key,rows)=>store.write('events:'+key,rows),changed:render,
  selectDay:date=>{state.night.agendaDate=date;state.night.month=date.slice(0,7);render();}});
const calendarLinkStudio=new CalendarLinkStudio({bridge,modal,show,context:()=>({key:state.vault?.key,day:state.night.agendaDate}),
  events:itemsFor,write:(key,rows)=>store.write('events:'+key,rows),changed:render});
const portfolioStudio=new PortfolioStudio({modal,show,close,choices:()=>state.notes.map(note=>projectFromPath(note.path)).filter(Boolean),
  source:project=>{
    const path=portfolioPath(project),note=noteByPath(path),draft=state.drafts.get(path);
    return {path,key:state.vault?.key,rev:note?.rev??null,text:draft?.text??note?.text??'# Portefeuille de projets\n',blocked:!!draft};
  },
  async save(source,book) {
    if(source.key!==state.vault?.key||state.drafts.has(source.path)||(noteByPath(source.path)?.rev??null)!==source.rev)
      throw new Error('Le portefeuille a changé.');
    await saveNew(source.path,writePortfolio(source.text,book),source.rev);
  },
  async apply(source,path,name,text) {
    const project=projectFromPath(path);
    if(source.key!==state.vault?.key||!project||!noteByPath(path)) throw new Error('Le projet destinataire n’est plus disponible.');
    const suffix=name.replace(/[<>:"|?*\\/\p{Cc}]/gu,'-').replace(/^[.]+|[. ]+$/g,'')||'Modèle';
    const target=project.folder+'/Rôles du projet - '+suffix+'.md';
    if(noteByPath(target)) throw new Error('Ce modèle est déjà dans ce projet.');
    await saveNew(target,text);
  },
});

function openPublicDemo() {
  if(native) return;
  const entry=new URLSearchParams(location.search).get('essai');
  switch(entry) {
    case 'atlas':
      setView('atlas',false);
      break;
    case 'notes':
      state.selected=noteByPath('Études/Optique.md')?.path??null;
      setView('notes',false);
      break;
    case 'coworking':
      setView('coworking',false);
      void coworking.action('demo');
      break;
    case 'roblox':
      setView('home',false);
      newProject('roblox');
      break;
    case 'musique':
      setView('home',false);
      music.toggle();
      break;
  }
}

bridge.onCapture?.(capture);
bridge.onVisibility?.(visible=>{if(atlas)atlas.visible=visible;});
bridge.onAgents?.(snapshot=>{state.atlasAgents=snapshot.sessions;});
populate();
languagePacks.start(document.body);
window.addEventListener('popstate',restoreView);
document.body.insertAdjacentHTML('beforeend',visionFilters);
$('#app-version').textContent='v'+version;
document.documentElement.dataset.appearance=store.read('appearance','day')==='night'?'night':'day';
setTheme();
render();
rememberView(true);
void Promise.all([bridge.read(),bridge.settings(),bridge.recoveryStatus?.()]).then(([snapshot,settings,recovery])=>{
  state.settings=settings;
  state.recovering=!!recovery?.crashed;
  rebuild(snapshot,{initial:true});
  if(state.view==='home'&&preferences.values.start!=='home') setView(preferences.values.start,false);
  openPublicDemo();
  rememberView(true);
  if(state.recovering&&state.drafts.size) showRecovery(true);
  else {
    state.recovering=false;
    if(native) updateGuide.firstLaunch();
  }
}).catch(report).finally(()=>{
  const overlay=$('#start-overlay');
  overlay.dataset.ready='';
  overlay.addEventListener('transitionend',()=>overlay.remove(),{once:true});
  setTimeout(()=>overlay.remove(),620);
});
if(native) {
  const refresh=()=>{if(state.vault&&!document.hidden) void readVault().catch(report);};
  bridge.onVaultChange?.(root=>{if(root===state.vault?.key) refresh();});
  setInterval(refresh,30_000);
  window.addEventListener('focus',refresh);
  document.addEventListener('visibilitychange',refresh);
}
window.addEventListener('resize',()=>showPanels(preferences.values.panels[state.view]));
