import { escapeHtml } from './model.mjs';
import { icon } from './icons.mjs';
import { layers, tiles, facings, hintLabels, position, blocked, moveIndex, beginJourney,
  advanceJourney, returnRun, directionForKey, drawLevel, runStatus, resolveExit,
  saveCheckpoint, restoreCheckpoint, tickRun, drawHUD, drawMinimap, drawScore, drawInventory, interactionPrompt, interactAt, jumpAt, jumpHeight,
  moveInventory, applyLevelFont } from './level-runtime.mjs';
import { brush, makeStamp, seedGround, segmentCells, levelPlayOptions, levelWarnings, stampLevel } from './levels.mjs';
import { LevelRoutes, routesMarkup } from './level-routes.mjs';
import { LevelLogicStudio, logicPanel } from './level-logic-studio.mjs';
import { LevelSpriteStudio, spritePanel } from './level-sprite-studio.mjs';
import { levelCamera } from './level-camera.mjs';
import { jumpFields, levelJump } from './level-jump.mjs';
import { platformDefaults, platformFields, platformLabels, platformRouteOpen } from './level-platforms.mjs';
import { levelEffects, particleTypes, transitionTypes } from './level-effects.mjs';
import { fontFromFile, levelFont } from './level-font.mjs';
import { LevelPeopleStudio, peoplePanel } from './level-people-studio.mjs';
import { beginRecording, compareReplayScores, openReplay, recordStep, replayStep } from './level-replay.mjs';
import { store } from './storage.mjs';
import './level-studio.css';

const e=escapeHtml;
const firstTile=layer=>layer==='walls'?'wall':Object.keys(tiles).find(id=>tiles[id].layer===layer);
const searchText=text=>text.normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
const choices=(values,selected)=>Object.entries(values).map(([id,label])=>
  '<option value="'+e(id)+'"'+(selected===id?' selected':'')+'>'+e(label)+'</option>').join('');
const levelButton=(action,label,symbol='',style='button')=>
  '<button class="'+style+'" type="button" data-level-action="'+action+'">'+(symbol?icon(symbol):'')+e(label)+'</button>';
const navigation={up:'Haut',left:'Gauche',down:'Bas',right:'Droite'};
const check=(name,label)=>'<label class="level-check"><input name="'+name+'" type="checkbox"> '+label+'</label>';
const value=(name,label,max)=>'<label class="field">'+label+'<input name="'+name+'" type="number" step="1" min="0" max="'+max+'"></label>';
const cameraFields={width:'Largeur du cadre',height:'Hauteur du cadre',left:'Limite gauche',right:'Limite droite',
  top:'Limite haute',bottom:'Limite basse',neutralWidth:'Largeur de la zone neutre',neutralHeight:'Hauteur de la zone neutre'};

export class LevelStudio {
  constructor({root,save,exportGame,notify,checkpointScope,modal,show,close}) {
    Object.assign(this,{root,save,exportGame,notify,checkpointScope,modal,show,close});
    this.records=[];
    this.path='';
    this.layer='ground';
    this.tile='grass';
    this.tool='brush';
    this.facing='down';
    this.showCollisions=false;
    this.cursor=0;
    this.journey=null;
    this.past=[];
    this.future=[];
    this.logicStudio=new LevelLogicStudio({root,modal,show,close,notify,
      context:()=>({record:this.record,index:this.cursor,playing:!!this.run}),save:level=>this.commit(level)});
    this.spriteStudio=new LevelSpriteStudio({root,modal,show,close,notify,
      context:()=>({record:this.record,playing:!!this.run}),save:level=>this.commit(level)});
    this.peopleStudio=new LevelPeopleStudio({root,modal,show,close,notify,
      context:()=>({record:this.record,index:this.cursor,playing:!!this.run}),save:level=>this.commit(level)});
  }

  get record() {return this.records.find(item=>item.path===this.path);}
  get run() {return this.journey?.run;}
  get level() {return this.stroke?.level || this.journey?.record.level || this.record?.level;}

  mount(project) {
    this.project=project;
    this.checkpointKey='checkpoint:'+JSON.stringify([this.checkpointScope(),project.path]);
    this.replayKey='replay:'+JSON.stringify([this.checkpointScope(),project.path]);
    this.stampKey='stamps:'+JSON.stringify([this.checkpointScope(),project.path]);
    this.stamps=store.read(this.stampKey,[]);
    if(!Array.isArray(this.stamps)) this.stamps=[];
    this.root.innerHTML='<div class="level-studio"><header class="level-header"><div>'+
      '<button class="text-button project-back" data-action="open-project" data-value="'+e(project.path)+'">'+icon('chevron')+' Revenir au projet</button>'+
      '<h1>Atelier 2D</h1><p>'+e(project.title)+'</p></div><div class="level-head-actions">'+
      '<button class="button primary" data-action="new-level">'+icon('plus')+' Nouveau niveau</button>'+
      levelButton('export','Exporter le jeu HTML','download')+levelButton('export-windows','ZIP jouable dans un navigateur','download')+'</div></header>'+
      '<div class="level-select"><label for="level-choice">Niveau</label><select class="control" id="level-choice"></select></div>'+
      '<p class="level-empty" id="level-empty"></p>'+
      '<div id="level-layout" class="level-layout"><aside class="level-controls" aria-label="Outils du niveau">'+
      '<label class="field">Calque<select id="level-layer">'+choices(layers,this.layer)+'</select></label>'+
      '<label class="field">Outil<select id="level-tool">'+choices({brush:'Pinceau',erase:'Gomme',segment:'Segment',cursor:'Sélection',stamp:'Tampon'},this.tool)+'</select></label>'+
      '<label class="field">Rechercher une tuile<input id="level-search" placeholder="Nom ou matériau"></label>'+
      '<div id="level-palette" class="level-palette" aria-label="Palette"></div>'+
      '<label class="field" id="level-facing-field">Orientation du départ<select id="level-facing">'+choices(facings,this.facing)+'</select></label>'+
      '<label class="level-check"><input type="checkbox" id="level-collisions"> Afficher les collisions</label>'+
      '<details class="level-seed"><summary>Tampons de motifs</summary><p class="small-copy">Choisis les deux coins d’un motif avec l’outil Sélection.</p>'+
      '<div class="field-line">'+levelButton('stamp-corner','Marquer le premier coin')+'</div>'+
      '<label class="field">Nom du motif<input id="stamp-name" maxlength="60"></label>'+
      levelButton('stamp-save','Enregistrer jusqu’au curseur')+
      '<label class="field">Motif à réutiliser<select id="stamp-choice"></select></label>'+levelButton('stamp-use','Utiliser le motif')+'</details>'+
      '<details class="level-seed"><summary>Générer un sol</summary>'+
      '<label class="field">Graine<input id="level-seed" maxlength="120" placeholder="ex. forêt du nord"></label>'+
      levelButton('generate','Générer le sol','','button')+'</details>'+
      '<details class="level-seed"><summary>Aides du joueur</summary><form id="level-hints">'+Object.entries(hintLabels).map(([key,label])=>
        '<label class="field">'+e(label)+'<input name="'+key+'" maxlength="140"></label>').join('')+
      '<button class="button" type="submit">Enregistrer les aides</button></form></details>'+
      '<details class="level-seed"><summary>Minicarte, temps et score</summary><form id="level-options">'+
      check('minimap','Afficher la minicarte')+check('fog','Masquer les zones inexplorées')+check('hud','Afficher le HUD')+
      check('clock','Voir le temps')+check('crystals','Voir les cristaux')+
      '<label class="field">Objectif à afficher<input name="objective" maxlength="140"></label>'+
      value('timer','Temps maximum (secondes)',3600)+value('crystal','Points par cristal',9999)+
      value('checkpoint','Points par repère',9999)+value('exit','Points pour la sortie',9999)+
      '<button class="button" type="submit">Enregistrer les réglages</button></form></details></aside>'+
      '<section class="level-work"><div class="level-toolbar">'+levelButton('undo','Annuler')+levelButton('redo','Rétablir')+
      levelButton('start','Tester depuis un départ','play','button primary')+levelButton('here','Tester ici','target')+
      levelButton('resume','Reprendre l’essai','play')+
      levelButton('edit-exit','Lier la sortie','link')+
      levelButton('stop','Revenir à l’éditeur')+levelButton('return','Revenir au repère')+
      levelButton('pause','Mettre en pause')+levelButton('replay','Rejouer les commandes','play')+'</div>'+
      '<div class="level-replay field-line" hidden><label class="field">Vitesse du rejeu<select id="level-replay-speed">'+
      '<option value="1">Normale</option><option value="0.5">Demi-vitesse</option><option value="0.25">Quart de vitesse</option></select></label>'+
      levelButton('replay-play','Lire les commandes','play')+levelButton('replay-step','Avancer d’une image')+
      levelButton('replay-restart','Revenir au début')+'<span id="level-replay-position" role="status"></span></div>'+
      '<p id="level-hud" class="level-hint" hidden></p>'+
      '<div class="level-frame"><canvas tabindex="0" role="application" aria-label="Carte du niveau" aria-describedby="level-help"></canvas></div>'+
      '<canvas class="level-minimap" id="level-minimap" role="img" aria-label="Minicarte du parcours" hidden></canvas>'+
      '<p id="level-score" class="small-copy" hidden></p>'+
      '<p class="level-hint" id="level-run-hint" role="status" hidden></p>'+
      '<p id="level-help" class="small-copy"></p><p id="level-status" role="status" aria-live="polite"></p>'+
      '<div class="level-directions" id="level-directions" aria-label="Déplacer le personnage">'+Object.entries(navigation).map(([id,label])=>
        levelButton('move-'+id,label)).join('')+levelButton('interact','Interagir','check')+levelButton('jump','Sauter')+'</div>'+
      '<p id="level-interaction" class="level-hint" hidden></p><div id="level-inventory" class="level-inventory" role="group" aria-label="Sac du personnage" hidden></div>'+
      '<details class="level-checks"><summary>Caméra du niveau</summary><p class="small-copy">Choisis quelle partie du niveau le joueur voit.</p>'+
      levelButton('camera','Régler le cadre et la zone neutre')+'</details>'+
      '<details class="level-checks"><summary>Saut du personnage</summary>'+levelButton('jump-options','Régler le saut')+'</details>'+
      '<details class="level-checks"><summary>Apparence du jeu</summary><div class="field-line">'+levelButton('effects','Régler les effets visuels')+
      levelButton('font','Importer la police du jeu')+'</div></details>'+
      '<details class="level-checks"><summary>Équilibrage du jeu</summary><p class="small-copy">Enregistre un essai du niveau pour comparer les points.</p>'+
      levelButton('balance','Comparer deux barèmes')+'</details>'+
      '<details class="level-checks" id="level-platforms"><summary>Plateformes mobiles</summary>'+
      '<p class="small-copy">Choisis deux cases alignées sur la carte avec l’outil Sélection.</p><div class="field-line">'+
      levelButton('platform-start','Marquer le départ de la plateforme')+levelButton('platform-end','Créer jusqu’au curseur')+
      '</div><div class="level-platform-list"></div></details>'+
      spritePanel+peoplePanel+logicPanel+routesMarkup+
      '<details class="level-checks"><summary>Vérifier le parcours <span id="level-warning-count"></span></summary><ul id="level-warnings"></ul></details></section></div></div>';
    this.shell=this.root.firstElementChild;
    this.element('.level-controls').before(this.element('.level-work'));
    this.canvas=this.shell.querySelector('canvas');
    this.routes=new LevelRoutes(this.element('#level-routes'),{
      open:(path,cell)=>{
        if(path!==this.path) this.select(path);
        this.cursor=cell;
        this.paint();
        this.routes.focus();
      },
      save:(cell,link)=>this.saveExit(cell,link),
    });
    this.shell.addEventListener('click',event=>{
      const button=event.target.closest('button[data-level-action]');
      if(button) void this.action(button.dataset.levelAction,button.dataset.tile??button.dataset.value,event).catch(error=>this.notify(error.message));
      const slot=event.target.closest('[data-inventory-slot]');
      if(slot&&!this.replay) this.swapSlot(Number(slot.dataset.inventorySlot));
    });
    this.shell.addEventListener('change',event=>{
      const target=event.target;
      if(target.id==='level-choice') this.select(target.value);
      if(target.id==='level-layer') {
        this.layer=target.value;
        this.tile=firstTile(this.layer);
        this.segmentStart=null;
        this.stampFrom=null;
        this.element('#level-search').value='';
        this.palette();
        this.paint();
      }
      if(target.id==='level-tool') {
        this.tool=target.value;
        this.segmentStart=null;
        this.palette();
        this.paint();
      }
      if(target.id==='level-facing') this.facing=target.value;
      if(target.id==='level-replay-speed'&&this.playingReplay) this.scheduleReplay();
      if(target.id==='level-collisions'){this.showCollisions=target.checked;this.paint();}
    });
    this.element('#level-search').addEventListener('input',()=>this.palette());
    this.element('#level-hints').addEventListener('submit',event=>{
      event.preventDefault();
      if(this.run||!this.record?.level) return;
      const hints=Object.fromEntries([...new FormData(event.target)].map(([key,value])=>[key,value.trim()]).filter(([,value])=>value));
      if(this.commit({...this.record.level,hints})) this.notify('Aides du joueur enregistrées.');
    });
    this.element('#level-options').addEventListener('submit',event=>{
      event.preventDefault();
      if(this.run||!this.record?.level) return;
      const fields=event.target.elements;
      const next=levelPlayOptions({minimap:{enabled:fields.minimap.checked,fog:fields.fog.checked},
        hud:{enabled:fields.hud.checked,clock:fields.clock.checked,crystals:fields.crystals.checked,objective:fields.objective.value},
        timer:fields.timer.value,score:{crystal:fields.crystal.value,checkpoint:fields.checkpoint.value,exit:fields.exit.value}});
      if(this.commit({...this.record.level,...next})) this.notify('Réglages du jeu enregistrés.');
    });
    this.canvas.addEventListener('keydown',event=>this.key(event));
    this.canvas.addEventListener('pointerdown',event=>this.pointerDown(event));
    this.canvas.addEventListener('pointermove',event=>this.pointerMove(event));
    this.canvas.addEventListener('pointerup',()=>this.finishStroke());
    this.canvas.addEventListener('pointercancel',()=>this.finishStroke());
    this.canvas.addEventListener('lostpointercapture',()=>this.finishStroke());
    this.lastTick=performance.now();
    this.timer=setInterval(()=>this.tick(),50);
    this.palette();
    this.showStamps();
  }

  element(selector) {return this.shell.querySelector(selector);}

  render(project,notes) {
    this.records=notes;
    const changedProject=project.path!==this.project?.path;
    if(!this.shell?.isConnected || changedProject) {
      this.unmount();
      this.mount(project);
      if(changedProject) this.path='';
      this.loadedText=undefined;
      this.clearEditState();
    }
    const available=this.records.some(record=>record.level);
    const menu=this.element('#level-choice');
    const options=Object.fromEntries(this.records.map(record=>[record.path,record.title]));
    if(!Object.hasOwn(options,this.path)) this.path=notes.find(record=>record.level)?.path||notes[0]?.path||'';
    if(this.record && this.loadedText!==this.record.text && !this.stroke) this.select(this.path);
    else this.validate();
    const markup=choices(options,this.path);
    if(menu.dataset.options!==markup) {menu.dataset.options=markup;menu.innerHTML=markup;}
    menu.value=this.path;
    this.element('[data-level-action="export"]').disabled=!available;
    this.element('[data-level-action="export-windows"]').disabled=!available;
    this.paint();
  }

  clearEditState() {
    this.finishRecording();
    this.stopPlayback();
    this.replay=null;
    this.journey=null;
    this.stroke=null;
    this.segmentStart=null;
    this.stampFrom=null;
    this.logicStudio.corner=null;
    this.peopleStudio.origin=null;
    this.platformStart=null;
    this.slot=-1;
    this.past=[];
    this.future=[];
  }

  select(path) {
    this.path=path;
    this.clearEditState();
    const record=this.record;
    this.loadedText=record?.text;
    this.cursor=Math.max(0,record?.level?.layers.objects.indexOf('spawn')??0);
    this.element('#level-choice').value=path;
    this.element('#level-seed').value=record?.level?.seed||'';
    this.fillHints(record?.level);
    this.fillOptions(record?.level);
    this.validate();
    this.paint();
  }

  fillHints(level) {
    const fields=this.element('#level-hints').elements;
    for(const key of Object.keys(hintLabels)) fields[key].value=level?.hints?.[key]||'';
  }

  fillOptions(level) {
    const form=this.element('#level-options');
    const fields=form.elements;
    const {minimap,hud,timer,score}=levelPlayOptions(level);
    for(const [key,checked] of Object.entries({minimap:minimap.enabled,fog:minimap.fog,hud:hud.enabled,clock:hud.clock,crystals:hud.crystals})) fields[key].checked=checked;
    for(const [key,entry] of Object.entries({objective:hud.objective,timer,...score})) fields[key].value=entry;
  }

  palette() {
    const query=searchText(this.element('#level-search').value.trim());
    this.element('#level-palette').innerHTML=Object.entries(tiles).filter(([,tile])=>
      tile.layer===this.layer && searchText(tile.label+' '+tile.group).includes(query)).map(([id,tile])=>
      '<button type="button" data-level-action="tile" data-tile="'+id+'" aria-pressed="'+(id===this.tile)+'"><i style="--tile-color:'+tile.color+'"></i>'+
      '<span>'+e(tile.label)+'<small>'+e(tile.group)+'</small></span></button>').join('')||'<p class="small-copy">Aucune tuile trouvée.</p>';
    this.element('#level-facing-field').hidden=this.tile!=='spawn' || this.tool==='erase' || this.tool==='cursor';
  }

  paint() {
    const record=this.record;
    const level=this.level;
    const empty=this.element('#level-empty');
    empty.hidden=!!level;
    empty.textContent=record?'Cette carte est illisible. Le fichier du coffre est conservé.':'Crée un niveau pour commencer à dessiner.';
    this.element('#level-layout').hidden=!level;
    this.element('#level-choice').disabled=!this.records.length || !!this.run;
    if(!level) return;
    this.element('.level-controls').inert=!!this.run || !!record.conflict;
    this.element('#level-directions').hidden=!this.run||!!this.replay;
    this.element('#level-logic').hidden=!!this.run;
    if(!this.run) this.logicStudio.update(this.element('#level-logic'),record,this.cursor,false);
    this.spriteStudio.update(this.element('#level-sprites'),record,!!this.run);
    this.peopleStudio.update(this.element('#level-people'),record,this.cursor,!!this.run);
    this.paintPlatforms(record);
    const hint=this.element('#level-run-hint');
    if(hint.textContent!==(this.run?.hint||'')) hint.textContent=this.run?.hint||'';
    hint.hidden=!this.run?.hint;
    for(const action of ['start','here','undo','redo']) this.element('[data-level-action="'+action+'"]').hidden=!!this.run;
    for(const action of ['return','pause']) this.element('[data-level-action="'+action+'"]').hidden=!this.run||!!this.replay;
    this.element('[data-level-action="stop"]').hidden=!this.run;
    this.element('[data-level-action="replay"]').hidden=!!this.run||!this.lastReplay();
    const pause=this.element('[data-level-action="pause"]');
    pause.textContent=this.run?.paused?'Reprendre':'Mettre en pause';
    pause.disabled=!!this.run?.won||!!this.run?.expired;
    this.element('.level-replay').hidden=!this.replay;
    if(this.replay) {
      const {index,trace}=this.replay;
      this.element('#level-replay-position').textContent='Commande '+index+'/'+trace.steps.length;
      const play=this.element('[data-level-action="replay-play"]');
      play.textContent=this.playingReplay?'Mettre le rejeu en pause':'Lire les commandes';
      play.disabled=index>=trace.steps.length;
      this.element('[data-level-action="replay-step"]').disabled=this.playingReplay||index>=trace.steps.length;
    }
    this.element('[data-level-action="undo"]').disabled=!this.past.length;
    this.element('[data-level-action="redo"]').disabled=!this.future.length;
    this.element('[data-level-action="camera"]').disabled=!!this.run||record.conflict;
    this.element('[data-level-action="jump-options"]').disabled=!!this.run||record.conflict;
    this.element('[data-level-action="effects"]').disabled=!!this.run||record.conflict;
    this.element('[data-level-action="font"]').disabled=!!this.run||record.conflict;
    this.element('[data-level-action="balance"]').disabled=!!this.run;
    this.element('[data-level-action="jump"]').hidden=!this.run||!level.jump;
    this.element('[data-level-action="resume"]').hidden=!!this.run || !this.canResume;
    this.element('[data-level-action="edit-exit"]').hidden=!!this.run || record?.level?.layers.objects[this.cursor]!=='exit';
    this.routes.inspect(record,this.cursor,!!this.run);
    const overlay=this.element('#level-collisions');
    overlay.checked=this.showCollisions||this.layer==='walls';
    overlay.disabled=this.layer==='walls';
    drawLevel(this.canvas,level,{cursor:this.cursor,run:this.run,collisions:!this.run && (this.showCollisions||this.layer==='walls')});
    this.canvas.style.setProperty('--level-ratio',String(this.canvas.width/this.canvas.height));
    applyLevelFont(this.element('.level-work'),this.run?level.font:null);
    drawMinimap(this.element('#level-minimap'),level,this.run);
    this.updateInteraction();
    drawInventory(this.element('#level-inventory'),this.run,this.slot);
    this.paintHUD();
    const [x,y]=position(level,this.cursor);
    const values=Object.keys(layers).map(layer=>tiles[level.layers[layer][this.cursor]]?.label).filter(Boolean);
    const status=this.run?this.journey.record.title+' · '+runStatus(level,this.run):
      'Case '+(x+1)+', '+(y+1)+(values.length?' · '+values.join(', '):'')+
      (this.segmentStart!==null?' · Choisis la seconde extrémité.':'')+
      (record.conflict?' · Brouillon en conflit. Retrouve-le dans les notes du coffre.':'');
    if(this.element('#level-status').textContent!==status) this.element('#level-status').textContent=status;
    this.element('#level-help').textContent=this.replay?'Lis les commandes à la vitesse choisie ou avance d’une image.':
      this.run?'Flèches ou boutons pour bouger. R pour revenir au repère. Échap pour quitter l’essai.':
      'Flèches pour sélectionner une case. Entrée ou Espace pour appliquer l’outil.';
  }

  validate() {
    this.routes.updateCatalog(this.records);
    this.canResume=!!restoreCheckpoint(this.routes.levels,store.read(this.checkpointKey,null));
    const warnings=this.record?.level?levelWarnings(this.record.level,this.routes.levels):[];
    this.element('#level-warning-count').textContent=warnings.length?String(warnings.length):'';
    this.element('#level-warnings').innerHTML=(warnings.length?warnings:['Aucun problème de parcours détecté.']).map(text=>'<li>'+e(text)+'</li>').join('');
  }

  saveExit(cell,link) {
    if(this.run || this.record?.level?.layers.objects[cell]!=='exit') return;
    const level=structuredClone(this.record.level);
    if(link) {
      level.links[cell]=link;
      const exit=resolveExit(level,cell,this.routes.levels);
      if(exit.kind!=='linked') {this.notify('Liaison indisponible · '+exit.reason+'.');return;}
    } else delete level.links[cell];
    if(this.commit(level)) this.notify('Liaison enregistrée.');
  }

  movePlayer(direction) {
    if(!this.run||this.replay||this.run.paused||this.run.won||this.run.expired) return;
    this.tick();
    if(this.run.expired) return;
    const before=this.journey.record;
    const reached=advanceJourney(this.journey,direction);
    this.capture(before,direction);
    if(this.run.won) this.finishRecording();
    if(!reached) return;
    const saved=saveCheckpoint(this.journey);
    if(!saved) return;
    try {
      store.write(this.checkpointKey,saved);
      this.canResume=true;
    } catch {this.notify('La sauvegarde locale du repère est indisponible.');}
  }

  capture(before,command) {
    if(!this.recording) return;
    if(this.recording.steps.length) recordStep(this.recording,before,this.journey.record,command,this.simTime-this.lastAction);
    else recordStep(this.recording,before,this.journey.record,command,this.simTime);
    this.lastAction=this.simTime;
  }

  finishRecording() {
    if(this.recording?.steps.length) {
      this.savedReplay=this.recording;
      try {store.write(this.replayKey,this.recording);} catch { /* l’essai courant reste disponible */ }
    }
    this.recording=null;
  }

  lastReplay() {
    if(this.cachedReplayKey!==this.replayKey) {
      this.savedReplay=store.read(this.replayKey,null);
      this.cachedReplayKey=this.replayKey;
    }
    return this.savedReplay?.steps?.length?this.savedReplay:null;
  }

  resetClock() {
    this.lastTick=performance.now();
    this.simTime=0;
  }

  openCamera() {
    const record=this.record;
    if(this.run||!record?.level||record.conflict) return;
    const {level}=record,options=level.camera||levelCamera({width:Math.min(10,level.width),height:Math.min(8,level.height)},level);
    this.show('level-camera','Caméra du niveau','<form data-level-camera class="section-stack">'+
      '<p class="small-copy">Les mesures sont en cases, à partir de la case 1. La caméra suit le personnage quand il sort de la zone neutre.</p>'+
      '<div class="level-camera-grid">'+Object.entries(cameraFields).map(([field,label])=>
        '<label class="field">'+e(label)+'<input type="number" name="'+field+'" min="1" max="40" required value="'+options[field]+'"></label>').join('')+
      '</div><p role="status" class="small-copy"></p><div class="dialog-actions">'+
      (level.camera?'<button name="reset" class="button ghost" type="submit" formnovalidate>Afficher tout le niveau</button>':'')+
      '<button class="button primary" type="submit">Enregistrer</button></div></form>');
    this.modal.querySelector('[data-level-camera]').addEventListener('submit',event=>{
      event.preventDefault();
      const form=event.currentTarget,next={...level};
      try {
        if(this.run||this.record?.path!==record.path||this.record.text!==record.text) throw new Error('Le niveau a changé. Rouvre les réglages de la caméra.');
        if(event.submitter?.name==='reset') delete next.camera;
        else next.camera=levelCamera(Object.fromEntries(new FormData(form)),next);
        if(this.commit(next)) this.close();
      } catch(error) {form.querySelector('[role=status]').textContent=error.message;}
    });
  }

  paintPlatforms(record) {
    const panel=this.element('#level-platforms'),list=panel.querySelector('.level-platform-list');
    panel.hidden=!!this.run;
    const origin=this.platformStart?.path===record.path?this.platformStart.index:null;
    const location=index=>position(record.level,index).map(value=>value+1).join(', ');
    panel.querySelector('[data-level-action="platform-start"]').disabled=record.conflict;
    panel.querySelector('[data-level-action="platform-end"]').disabled=record.conflict||origin===null;
    const html=(origin===null?'':'<p class="small-copy">Départ · '+location(origin)+'</p>')+
      (record.level.platforms?.length?'<ul class="level-platform-items">'+record.level.platforms.map(platform=>
        '<li><span>'+e(platform.name)+' · '+location(platform.start)+' → '+location(platform.end)+'</span>'+
        '<button type="button" class="text-button" data-level-action="platform-edit" data-value="'+e(platform.id)+'">Modifier '+e(platform.name)+'</button></li>').join('')+'</ul>':'');
    if(list.dataset.markup!==html){list.dataset.markup=html;list.innerHTML=html;}
  }

  openPlatform(id) {
    const record=this.record;
    if(this.run||!record?.level||record.conflict) return;
    const {level}=record,platforms=level.platforms||[],existing=platforms.find(row=>row.id===id);
    const proposed=platformFields(existing||{...platformDefaults,id:crypto.randomUUID(),name:'Plateforme '+(platforms.length+1),
      start:this.platformStart?.path===record.path?this.platformStart.index:undefined,end:this.cursor},level);
    if(!platformRouteOpen(level,proposed.start,proposed.end)) throw new Error('Dégage les murs et les obstacles sur le trajet de la plateforme.');
    this.show('level-platform','Plateforme mobile','<form data-level-platform class="section-stack">'+
      '<label class="field">Nom de la plateforme<input name="name" maxlength="65" required value="'+e(proposed.name)+'"></label>'+
      '<div class="level-camera-grid">'+Object.entries(platformLabels).map(([field,label])=>
        '<label class="field">'+e(label)+'<input type="number" step="50" name="'+field+'" min="'+(field==='travel'?250:0)+'" max="15000" required value="'+proposed[field]+'"></label>').join('')+
      '</div><p role="status" class="small-copy"></p><div class="dialog-actions">'+
      (existing?'<button name="remove" class="button ghost" type="submit" formnovalidate>Retirer la plateforme</button>':'')+
      '<button class="button primary" type="submit">Enregistrer</button></div></form>');
    this.modal.querySelector('[data-level-platform]').addEventListener('submit',event=>{
      event.preventDefault();
      const form=event.currentTarget;
      try {
        if(this.run||this.record?.path!==record.path||this.record.text!==record.text) throw new Error('Le niveau a changé. Rouvre la plateforme.');
        const remaining=platforms.filter(row=>row!==existing);
        const next=event.submitter?.name==='remove'?remaining:
          [...remaining,platformFields({...proposed,...Object.fromEntries(new FormData(form))},level)];
        if(next.length>12) throw new Error('Tu peux ajouter jusqu’à douze plateformes dans un niveau.');
        if(this.commit({...level,platforms:next})) {
          this.platformStart=null;
          this.close();
          this.paintPlatforms(this.record);
        }
      } catch(error) {form.querySelector('[role=status]').textContent=error.message;}
    });
  }

  openEffects() {
    const record=this.record;
    if(this.run||!record?.level||record.conflict) return;
    const {level}=record,options=level.effects||levelEffects({cell:this.cursor},level);
    const location=index=>position(level,index).map(value=>value+1).join(', ');
    this.show('level-effects','Effets et transitions','<form data-level-effects class="section-stack">'+
      '<label class="field">Particules<select name="particle" aria-label="Particules">'+choices(particleTypes,options.particle)+'</select></label>'+
      '<div class="field-line"><label class="field">Couleur des particules<input name="color" type="color" value="'+options.color+'"></label>'+
      '<label class="field">Quantité de particules<input name="intensity" type="number" min="2" max="24" required value="'+options.intensity+'"></label></div>'+
      '<label class="level-check"><input name="cursor" type="checkbox"'+(level.effects?'':' checked')+'> Placer l’émetteur sur la case '+location(this.cursor)+'</label>'+
      '<label class="field">Entrée depuis un autre niveau<select name="transition" aria-label="Entrée depuis un autre niveau">'+choices(transitionTypes,options.transition)+'</select></label>'+
      '<label class="field">Durée de la transition (ms)<input name="duration" type="number" min="80" max="1500" required value="'+options.duration+'"></label>'+
      '<p class="small-copy" role="status"></p><div class="dialog-actions"><button class="button primary" type="submit">Enregistrer</button></div></form>');
    this.modal.querySelector('[data-level-effects]').addEventListener('submit',event=>{
      event.preventDefault();
      const form=event.currentTarget,data=Object.fromEntries(new FormData(form));
      try {
        if(this.run||this.record?.path!==record.path||this.record.text!==record.text) throw new Error('Le niveau a changé. Rouvre les effets.');
        if(this.commit({...level,effects:levelEffects({...data,cell:data.cursor?this.cursor:options.cell},level)})) this.close();
      } catch(error) {form.querySelector('[role=status]').textContent=error.message;}
    });
  }

  openFont() {
    const record=this.record;
    if(this.run||!record?.level||record.conflict) return;
    const {level}=record,font=level.font;
    this.show('level-font','Police du jeu','<form data-level-font class="section-stack">'+
      '<label class="field">Fichier de police<input type="file" name="file" accept=".ttf,.otf,.woff,.woff2"'+(font?'':' required')+'></label>'+
      (font?'<p class="small-copy">Police actuelle · '+e(font.name)+'</p>':'')+
      '<div class="field-line"><label class="field">Taille du texte (px)<input type="number" name="size" min="11" max="28" required value="'+(font?.size||16)+'"></label>'+
      '<label class="field">Espacement des lettres (px)<input type="number" name="spacing" min="0" max="5" step="0.5" required value="'+(font?.spacing||0)+'"></label></div>'+
      '<div class="field-line"><button class="button" type="button" data-font-preview>Afficher l’aperçu</button>'+
      '<p class="level-font-sample">Objet trouvé · 32 points</p></div><p role="status" class="small-copy"></p>'+
      '<div class="dialog-actions">'+(font?'<button name="reset" class="button ghost" type="submit" formnovalidate>Utiliser la police d’origine</button>':'')+
      '<button class="button primary" type="submit">Enregistrer</button></div></form>');
    const form=this.modal.querySelector('[data-level-font]'),sample=form.querySelector('.level-font-sample');
    let revision=0;
    const chosen=async()=>{
      const {file,size,spacing}=Object.fromEntries(new FormData(form));
      if(!file.size&&!font) throw new Error('Choisis un fichier de police.');
      return file.size?fontFromFile(file,{size,spacing}):levelFont({...font,size,spacing});
    };
    const preview=async()=>{
      const id=++revision,status=form.querySelector('[role=status]');
      try {
        const next=await chosen();
        if(id===revision&&form.isConnected) {applyLevelFont(sample,next);status.textContent='';}
      } catch(error) {if(id===revision) status.textContent=error.message;}
    };
    form.querySelector('[data-font-preview]').addEventListener('click',()=>void preview());
    this.modal.addEventListener('close',()=>applyLevelFont(sample,null),{once:true});
    if(font) applyLevelFont(sample,font);
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      const next={...level},control=event.submitter;
      if(control.disabled) return;
      control.disabled=true;
      try {
        if(control.name==='reset') delete next.font;
        else next.font=await chosen();
        if(!form.isConnected||this.run||this.record?.path!==record.path||this.record.text!==record.text) throw new Error('Le niveau a changé. Rouvre la police.');
        if(this.commit(next)) this.close();
      } catch(error) {form.querySelector('[role=status]').textContent=error.message;}
      finally {control.disabled=false;}
    });
  }

  openBalance() {
    const record=this.record,trace=this.lastReplay();
    if(this.run||!record?.level) return;
    compareReplayScores(trace,this.routes.levels,record.level,[]);
    const {level}=record,current=level.score;
    this.show('level-balance','Comparer deux barèmes','<form data-level-balance class="section-stack">'+
      '<p class="small-copy">Les deux barèmes utilisent les mêmes commandes de ton dernier essai.</p>'+
      '<div class="level-camera-grid">'+Object.entries({crystal:'Points par cristal',checkpoint:'Points par repère',exit:'Points pour la sortie'})
        .map(([name,label])=>'<label class="field">'+label+'<input name="'+name+'" type="number" min="0" max="9999" required value="'+current[name]+'"></label>').join('')+
      '</div><div class="dialog-actions"><button type="submit" class="button primary">Comparer</button></div>'+
      '<div data-balance-results role="status" aria-live="polite"></div></form>');
    this.modal.querySelector('[data-level-balance]').addEventListener('submit',event=>{
      event.preventDefault();
      const form=event.currentTarget,target=form.querySelector('[data-balance-results]');
      try {
        if(this.record?.path!==record.path||this.record.text!==record.text) throw new Error('Le niveau a changé. Recommence l’essai.');
        const proposal=levelPlayOptions({score:Object.fromEntries(new FormData(form))}).score;
        const rows=compareReplayScores(trace,this.routes.levels,level,[current,proposal]);
        const secs=new Intl.NumberFormat('fr',{maximumFractionDigits:2}).format(rows[0].elapsed/1000);
        target.innerHTML='<p>'+secs+' s · '+(rows[0].won?'Sortie atteinte':'Sortie à atteindre')+'</p>'+
          '<div class="level-camera-grid">'+rows.map((entry,index)=>'<section class="card"><h3>'+
            (index?'Barème proposé':'Barème actuel')+'</h3><strong>'+entry.points+' points</strong><ul>'+
            entry.rows.map(row=>'<li>'+e(row.label)+' · '+row.count+' × '+row.points+'</li>').join('')+'</ul></section>').join('')+'</div>';
      } catch(error) {target.textContent=error.message;}
    });
  }

  openJump() {
    const record=this.record;
    if(this.run||!record?.level||record.conflict) return;
    const {level}=record,jump=level.jump||levelJump({});
    this.show('level-jump','Saut du personnage','<form data-level-jump class="section-stack">'+
      '<div class="level-camera-grid">'+Object.entries(jumpFields).map(([field,{label,min,max}])=>
        '<label class="field">'+e(label)+'<input type="number" name="'+field+'" min="'+min+'" max="'+max+'" required value="'+jump[field]+'"></label>').join('')+
      '</div><canvas width="500" height="130" class="jump-preview" role="img" aria-label="Courbe du saut"></canvas>'+
      '<div class="field-line"><button class="button" type="button" data-jump-preview>Essayer la courbe</button><span class="small-copy" role="status"></span></div>'+
      '<div class="dialog-actions">'+(level.jump?'<button name="reset" class="button ghost" type="submit" formnovalidate>Désactiver le saut</button>':'')+
      '<button class="button primary" type="submit">Enregistrer</button></div></form>');
    const form=this.modal.querySelector('[data-level-jump]');
    const canvas=form.querySelector('canvas'),status=form.querySelector('[role=status]'),ctx=canvas.getContext('2d');
    let revision=0;
    const paint=(options,elapsed)=>{
      const duration=options.rise+options.fall;
      ctx.fillStyle='#25213b';ctx.fillRect(0,0,500,130);ctx.strokeStyle='#c48fe5';ctx.lineWidth=2;ctx.beginPath();
      for(let ms=0;ms<=duration+10;ms+=10) {
        const x=18+462*Math.min(ms,duration)/duration,y=110-1.9*jumpHeight(options,ms);
        if(ms) ctx.lineTo(x,y);else ctx.moveTo(x,y);
      }
      ctx.stroke();ctx.fillStyle='#ffdc9b';
      ctx.fillRect(14+462*elapsed/duration,102-1.9*jumpHeight(options,elapsed),8,8);
    };
    const values=()=>levelJump(Object.fromEntries(new FormData(form)));
    const preview=animate=>{
      const id=++revision;
      try {
        const options=values();
        status.textContent='Durée totale · '+(options.rise+options.fall)+' ms';
        paint(options,0);
        if(!animate) return;
        const start=performance.now(),duration=options.rise+options.fall;
        const next=time=>{
          if(!form.isConnected||!this.modal.open||id!==revision) return;
          paint(options,Math.min(time-start,duration));
          if(time-start<duration) requestAnimationFrame(next);
        };
        requestAnimationFrame(next);
      } catch(error) {status.textContent=error.message;}
    };
    form.addEventListener('input',()=>preview(false));
    form.querySelector('[data-jump-preview]').addEventListener('click',()=>preview(true));
    form.addEventListener('submit',event=>{
      event.preventDefault();
      const next={...level};
      try {
        if(this.run||this.record?.path!==record.path||this.record.text!==record.text) throw new Error('Le niveau a changé. Rouvre les réglages du saut.');
        if(event.submitter?.name==='reset') delete next.jump;
        else next.jump=values();
        if(this.commit(next)) this.close();
      } catch(error) {status.textContent=error.message;}
    });
    preview(false);
  }

  tick() {
    if(!this.shell?.isConnected) {
      clearInterval(this.timer);
      const work=this.shell?.querySelector('.level-work');
      if(work) applyLevelFont(work,null);
      return;
    }
    const now=performance.now();
    const dt=Math.max(0,now-this.lastTick);
    this.lastTick=now;
    if(!this.run||this.replay||this.run.paused||this.run.won||this.run.expired) return;
    this.simTime+=dt;
    const {index,hint}=this.run;
    tickRun(this.level,this.run,dt);
    if(this.run.expired||index!==this.run.index||hint!==this.run.hint) this.paint();
    else {
      this.paintHUD();
      if(this.level.sprites?.sheet||this.level.jump||this.level.platforms?.length||this.level.effects||this.level.people?.actors.length) {
        drawLevel(this.canvas,this.level,{run:this.run});
      }
    }
    if(this.shell.contains(document.activeElement)) {
      let held=false,jump=false;
      try {
        const pads=[...(navigator.getGamepads?.()||[])];
        held=pads.some(pad=>pad?.buttons[3]?.pressed);
        jump=pads.some(pad=>pad?.buttons[2]?.pressed);
      } catch {}
      if(held&&!this.padInteraction&&interactionPrompt(this.level,this.run,'pad')) this.interact('pad',false);
      if(jump&&!this.padJump&&this.level.jump) this.jump(false);
      this.padInteraction=held;
      this.padJump=jump;
    }
  }

  updateInteraction() {
    const text=interactionPrompt(this.level,this.run,this.inputDevice);
    const target=this.element('#level-interaction');
    target.hidden=!text;
    target.textContent=text;
    this.element('[data-level-action=interact]').hidden=!text;
  }

  interact(device='keyboard',sync=true) {
    if(!this.run||this.replay||this.run.paused||this.run.expired) return;
    if(sync) this.tick();
    this.inputDevice=device;
    const record=this.journey.record;
    if(interactAt(this.level,this.run)) this.capture(record,'interact');
    this.paint();
  }

  jump(sync=true) {
    if(!this.run||this.replay) return;
    if(sync) this.tick();
    const record=this.journey.record;
    if(jumpAt(this.level,this.run)) this.capture(record,'jump');
    this.paint();
  }

  swapSlot(slot) {
    if(!this.run||this.run.paused) return;
    if(this.slot<0) this.slot=slot;
    else {
      if(this.slot!==slot&&moveInventory(this.run,this.slot,slot)) this.capture(this.journey.record,'slots:'+this.slot+':'+slot);
      this.slot=-1;
    }
    this.paint();
    this.element('[data-inventory-slot="'+slot+'"]')?.focus({preventScroll:true});
  }

  paintHUD() {
    drawHUD(this.element('#level-hud'),this.level,this.run);
    drawScore(this.element('#level-score'),this.level,this.run);
  }

  scheduleReplay() {
    clearTimeout(this.playTimer);
    const replay=this.replay;
    const speed=Number(this.element('#level-replay-speed').value)||1;
    const step=replay?.trace.steps[replay.index];
    if(!step) {this.stopPlayback();this.paint();return;}
    this.playTimer=setTimeout(()=>{
      if(!this.playingReplay||this.replay!==replay||!this.shell.isConnected) return;
      replayStep(replay);
      this.paint();
      this.scheduleReplay();
    },Math.max(32,Math.min(8000,step.ms/speed)));
  }

  stopPlayback() {
    clearTimeout(this.playTimer);
    this.playingReplay=false;
  }

  exitRun() {
    this.finishRecording();
    this.stopPlayback();
    this.replay=null;
    this.journey=null;
  }

  unmount() {
    clearInterval(this.timer);
    const work=this.shell?.querySelector('.level-work');
    if(work) applyLevelFont(work,null);
    this.exitRun();
  }

  backToCheckpoint() {
    if(!this.run||this.replay) return;
    this.tick();
    const record=this.journey.record;
    returnRun(this.level,this.run);
    this.capture(record,'return');
  }

  commit(level,before=this.record.level,history=true) {
    try {
      const record=this.record;
      if(JSON.stringify(level)===JSON.stringify(before)) return false;
      const text=this.save(record.path,record.text,level);
      record.text=text;
      this.loadedText=text;
      record.level=level;
      if(history) {
        this.past.push(before);
        if(this.past.length>32) this.past.shift();
        this.future=[];
      }
      this.validate();
      this.paint();
      return true;
    } catch(error) {
      this.notify(error.message);
      this.paint();
      return false;
    }
  }

  mark(indices,level=this.level) {
    brush(level,this.layer,indices,this.tool==='erase'?null:this.tile,this.facing);
  }

  showStamps() {
    const selector=this.element('#stamp-choice');
    const previous=selector.value;
    selector.innerHTML='<option value="">Choisir un motif</option>'+choices(Object.fromEntries(this.stamps.map(row=>[row.id,row.label])),previous);
    this.element('[data-level-action="stamp-use"]').disabled=!this.stamps.length;
  }

  useTool(index) {
    if(this.tool==='cursor') return;
    if(this.record.conflict) {this.notify('Résous le conflit dans la note du niveau.');return;}
    if(this.tool==='segment' && this.segmentStart===null) {this.segmentStart=index;return;}
    const next=structuredClone(this.level);
    if(this.tool==='stamp') {
      const stamp=this.stamps.find(row=>row.id===this.element('#stamp-choice').value);
      if(!stamp) {this.notify('Choisis un motif à placer.');return;}
      stampLevel(next,stamp,index);
      this.commit(next);
      return;
    }
    const cells=this.tool==='segment'?segmentCells(next.width,this.segmentStart,index):[index];
    this.segmentStart=null;
    this.mark(cells,next);
    this.commit(next);
  }

  pointerIndex(event) {
    const rect=this.canvas.getBoundingClientRect();
    const x=Math.floor((event.clientX-rect.x)*this.level.width/rect.width);
    const y=Math.floor((event.clientY-rect.y)*this.level.height/rect.height);
    return x>=0 && x<this.level.width && y>=0 && y<this.level.height?y*this.level.width+x:-1;
  }

  pointerDown(event) {
    if(!this.level || this.run || event.button!==0 || !event.isPrimary) return;
    const index=this.pointerIndex(event);
    if(index<0) return;
    this.cursor=index;
    this.canvas.focus({preventScroll:true});
    if(['brush','erase'].includes(this.tool) && !this.record.conflict) {
      const level=structuredClone(this.level);
      this.stroke={level,text:this.record.text,previous:index};
      this.mark([index]);
      this.canvas.setPointerCapture(event.pointerId);
    } else this.useTool(index);
    this.paint();
  }

  pointerMove(event) {
    if(!this.stroke || !event.isPrimary) return;
    const index=this.pointerIndex(event);
    if(index<0 || index===this.stroke.previous) return;
    this.mark(segmentCells(this.level.width,this.stroke.previous,index));
    this.stroke.previous=index;
    this.cursor=index;
    this.paint();
  }

  finishStroke() {
    if(!this.stroke) return;
    const stroke=this.stroke;
    this.stroke=null;
    if(this.record?.text===stroke.text) this.commit(stroke.level);
    else {
      this.select(this.path);
      this.notify('Le niveau a changé pendant le tracé. Recommence le geste sur la carte à jour.');
    }
    this.paint();
  }

  key(event) {
    if(!this.level || event.ctrlKey || event.metaKey || event.altKey) return;
    const moves=directionForKey(event.key);
    if(!moves && !['Enter',' ','Escape','r','R','e','E'].includes(event.key)) return;
    event.preventDefault();
    event.stopPropagation();
    if(this.run) {
      if(moves) {this.inputDevice='keyboard'; this.movePlayer(moves);}
      else if(event.key==='Escape') this.exitRun();
      else if(event.key.toLowerCase()==='r') this.backToCheckpoint();
      else if(event.key.toLowerCase()==='e') this.interact();
      else if(event.key===' '&&!event.repeat) this.jump();
    } else if(moves) {
      const next=moveIndex(this.level,this.cursor,moves);
      if(next>=0) this.cursor=next;
    } else if(event.key==='Escape') this.segmentStart=null;
    else if(event.key==='Enter'||event.key===' ') this.useTool(this.cursor);
    this.paint();
  }

  async action(name,id,event) {
    if(name==='export'||name==='export-windows') {
      const records=this.records.filter(record=>record.level).map(({title,level})=>({title,level}));
      await this.exportGame(this.project.title,records,this.record?.level?.id,name==='export-windows');
      return;
    }
    if(!this.level) return;
    if(name==='tile' && tiles[id]?.layer===this.layer) {
      this.tile=id;
      this.palette();
      [...this.element('#level-palette').querySelectorAll('button')].find(button=>button.dataset.tile===id)?.focus({preventScroll:true});
    } else if(name==='generate') {
      const field=this.element('#level-seed');
      const seed=field.value.trim();
      if(!seed){field.focus();this.notify('Écris une graine pour générer le décor.');return;}
      const next=structuredClone(this.level);
      seedGround(next,seed);
      this.commit(next);
    } else if(name==='camera') {
      this.openCamera();
    } else if(name==='jump-options') {
      this.openJump();
    } else if(name==='effects') {
      this.openEffects();
    } else if(name==='font') {
      this.openFont();
    } else if(name==='balance') {
      this.openBalance();
    } else if(name==='jump') {
      this.jump();
    } else if(name==='platform-start'&&!this.run) {
      this.platformStart={path:this.record.path,index:this.cursor};
      this.paintPlatforms(this.record);
    } else if(name==='platform-end'||name==='platform-edit') {
      this.openPlatform(id);
    } else if(name==='edit-exit') {
      this.routes.focus();
    } else if(name==='stamp-corner') {
      this.stampFrom=this.cursor;
      this.notify('Premier coin du motif enregistré.');
    } else if(name==='stamp-save') {
      const field=this.element('#stamp-name');
      const stamp=makeStamp(this.level,this.layer,this.stampFrom,this.cursor,field.value,crypto.randomUUID());
      const next=[...this.stamps.filter(row=>row.label!==stamp.label),stamp];
      if(next.length>30) throw new Error('Ce projet contient déjà 30 motifs. Réutilise un nom pour remplacer un motif.');
      store.write(this.stampKey,next);
      this.stamps=next;
      this.showStamps();
      this.element('#stamp-choice').value=stamp.id;
      this.stampFrom=null;
      this.notify('Motif enregistré dans le projet.');
    } else if(name==='stamp-use') {
      const stamp=this.stamps.find(row=>row.id===this.element('#stamp-choice').value);
      if(!stamp) {this.element('#stamp-choice').focus();return;}
      this.tool='stamp';
      this.layer=stamp.layer;
      this.element('#level-tool').value='stamp';
      this.element('#level-layer').value=stamp.layer;
      this.palette();
      this.canvas.focus({preventScroll:true});
    } else if(name==='start'||name==='here') {
      const index=name==='here'?this.cursor:this.level.layers.objects.findIndex((tile,index)=>tile==='spawn'&&!blocked(this.level,index));
      this.journey=beginJourney(this.routes.levels,this.record,index);
      if(this.run) {
        this.resetClock();
        this.slot=-1;
        this.inputDevice='keyboard';
        this.recording=beginRecording(this.record,index);
        this.canvas.focus({preventScroll:true});
      }
      else this.notify(name==='here'?'Choisis une case praticable.':'Place un point de départ praticable dans le calque Objets.');
    } else if(name==='resume') {
      this.journey=restoreCheckpoint(this.routes.levels,store.read(this.checkpointKey,null));
      if(this.run) {this.resetClock();this.slot=-1;this.canvas.focus({preventScroll:true});}
      else this.validate();
    } else if(name==='stop') {this.exitRun();this.canvas.focus({preventScroll:true});}
    else if(name==='return') this.backToCheckpoint();
    else if(name==='pause'&&this.run) {this.tick();this.run.paused=!this.run.paused;}
    else if(name==='replay'||name==='replay-restart') {
      this.stopPlayback();
      const replay=openReplay(this.lastReplay(),this.routes.levels);
      if(!replay) {this.notify('Le niveau a changé depuis cet enregistrement. Lance un nouvel essai.');return;}
      this.replay=replay;
      this.journey=replay.journey;
    } else if(name==='replay-step'&&this.replay&&!this.playingReplay) replayStep(this.replay);
    else if(name==='replay-play'&&this.replay) {
      if(this.playingReplay) this.stopPlayback();
      else {this.playingReplay=true;this.scheduleReplay();}
    }
    else if(name==='interact') this.interact(event?.pointerType==='touch'?'touch':'keyboard');
    else if(name.startsWith('move-')) {this.inputDevice=event?.pointerType==='touch'?'touch':'keyboard';this.movePlayer(name.slice(5));}
    else if(name==='undo'||name==='redo') {
      const from=name==='undo'?this.past:this.future,to=name==='undo'?this.future:this.past;
      const entry=from.at(-1),before=this.level;
      if(entry && this.commit(entry,before,false)) {
        from.pop();
        to.push(before);
        this.element('#level-seed').value=this.level.seed;
        this.fillHints(this.level);
        this.fillOptions(this.level);
      }
    }
    this.paint();
  }
}
