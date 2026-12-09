import { escapeHtml as e } from './model.mjs';
import { icon } from './icons.mjs';
import { store } from './storage.mjs';
import { chapterFile, cutDuration, cutList, montageEntry, rangeEntry, readMontage, subtitleFile, timeLabel, titleAnchors, titleStyles, toMilliseconds, videoPresets } from './montage.mjs';
import { removeFromCuts, transcriptCues } from './montage-transcript.mjs';
import { audioLevelReport } from './montage-audio.mjs';
import { MontageProductionStudio, productionMarkup } from './montage-production-studio.mjs';
import { MontageWaveStudio } from './montage-wave-studio.mjs';
import { MontageSyncStudio } from './montage-sync-studio.mjs';
import { MontageRecordStudio } from './montage-record-studio.mjs';
import { MontagePhotoStudio } from './montage-photo-studio.mjs';
import './montage-studio.css';

const control=(action,label,id='',style='text-button')=>'<button type="button" class="'+style+'" data-montage="'+action+'" data-id="'+e(id)+'">'+e(label)+'</button>';
const modes={A:'Version A',B:'Version B'};
const names={cuts:'Extrait',titles:'Titre à incruster',subtitles:'Sous-titre'};
const input=(name,label,content='',attrs='')=>'<label class="field">'+e(label)+'<input name="'+name+'" value="'+e(content)+'" '+attrs+'></label>';
const options=(name,label,map,current='')=>'<label class="field">'+e(label)+'<select name="'+name+'" aria-label="'+e(label)+'">'+
  Object.entries(map).map(([id,title])=>'<option value="'+e(id)+'"'+(id===current?' selected':'')+'>'+e(title)+'</option>').join('')+'</select></label>';
const fold=value=>String(value||'').normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();

async function sourceIdentity(file) {
  const sample=128*1024;
  const slice=file.size<=sample*2?file:new Blob([file.slice(0,sample),file.slice(-sample)]);
  const hash=await crypto.subtle.digest('SHA-256',await slice.arrayBuffer());
  return {name:file.name,size:file.size,sample:[...new Uint8Array(hash)].map(byte=>byte.toString(16).padStart(2,'0')).join('')};
}

export class MontageStudio {
  constructor({root,modal,bridge,show,close,notify,save}) {
    Object.assign(this,{root,modal,bridge,show,close,notify,save});
    this.production=new MontageProductionStudio(this);
    this.wave=new MontageWaveStudio(this);
    this.sync=new MontageSyncStudio(this);
    this.recorder=new MontageRecordStudio(this);
    this.photos=new MontagePhotoStudio(this);
    root.addEventListener('click',event=>{
      const button=event.target.closest('[data-montage]');
      if(button&&this.scope?.panel.isConnected) void this.action(button.dataset.montage,button.dataset.id).catch(error=>this.notify(error.message));
    });
    modal.addEventListener('submit',event=>{
      if(!event.target.matches('[data-montage-editor]')) return;
      event.preventDefault();
      void this.submit(event.target,event.submitter?.name==='remove').catch(error=>this.notify(error.message));
    });
    modal.addEventListener('input',event=>{
      const {form,name,value}=event.target;
      if(!form?.matches('[data-montage-editor]')) return;
      if(name==='start-slider'||name==='end-slider') form.elements[name.split('-')[0]].value=value;
      if(name==='start'||name==='end') {
        const slider=form.elements[name+'-slider'];
        if(slider) slider.value=value;
      }
    });
  }

  unmount() {
    this.wave.stop();
    this.sync.release();
    this.recorder.release();
    this.photos.release(this.scope);
    this.scope?.job?.abort();
    this.stopPreview(this.scope);
    if(this.mediaUrl) URL.revokeObjectURL(this.mediaUrl);
    if(this.scope?.proxy?.url) URL.revokeObjectURL(this.scope.proxy.url);
    this.mediaUrl='';
    this.scope=null;
    this.edit=null;
  }

  render(project,source) {
    const id=JSON.stringify([source.key,source.path]);
    const back='<button class="text-button project-back" data-action="open-project" data-value="'+e(project.path)+'">'+icon('chevron')+' Revenir au projet</button>';
    let book;
    try {book=readMontage(source.text);} catch(error) {
      this.unmount();
      this.root.innerHTML='<section class="montage-studio">'+back+'<h1>Montage</h1><p role="alert">'+e(error.message)+'</p><button class="button" data-note="'+e(source.path)+'">Ouvrir la note</button></section>';
      return;
    }
    if(this.scope?.id===id&&this.scope.panel.isConnected) {
      if(this.scope.source.rev===source.rev&&this.scope.source.blocked===source.blocked) return;
      Object.assign(this.scope,{book,source});
      this.update();
      return;
    }
    this.unmount();
    this.root.innerHTML='<section class="montage-studio">'+back+'<header class="montage-heading"><div><h1>Montage</h1><p>'+e(project.title)+'</p></div></header>'+
      '<div class="montage-layout"><section class="card section-stack">'+
      '<h2>Vidéo et repères</h2><div class="workbench-start" id="montage-empty"><h3>Commencer le montage</h3>'+
      '<p>Choisis ta vidéo, puis ajoute un extrait à la timeline. Tu peux aussi préparer ta liste de plans avant d’importer des images.</p></div>'+
      '<p class="small-copy montage-source" id="montage-source" hidden></p>'+
      '<label class="field"><span id="montage-source-label">Choisir une vidéo</span><input id="montage-upload" type="file" accept="video/*"></label>'+
      '<button class="text-button" type="button" data-montage="forget-source" hidden>Autoriser une autre vidéo</button>'+
      '<div class="montage-player"><video id="montage-video" controls preload="metadata" playsinline hidden></video>'+
      '<div id="montage-inlays" aria-hidden="true"></div><div class="montage-safe" hidden aria-hidden="true"></div></div>'+
      '<label class="scene-check"><input type="checkbox" id="montage-safe"> Afficher les marges sûres</label>'+
      '<p class="small-copy" id="montage-status" role="status"></p>'+
      '<div class="field-line">'+control('proxy-generate','Créer une copie légère','','button')+
      '<button class="button ghost" type="button" data-montage="cancel-proxy" hidden>Annuler la copie</button>'+
      '<label class="scene-check" id="montage-proxy-field" hidden><input type="checkbox" id="montage-proxy"> Lire la copie légère</label></div>'+
      '<div class="field-line">'+control('angles','Synchroniser deux angles','','button')+
      control('sync-check','Contrôler le décalage son/image','','button')+'</div>'+
      '<div class="field-line">'+control('markers','Ajouter un repère','','button primary')+control('chapters','Exporter les chapitres','','button')+'</div>'+
      '<div id="montage-markers"></div></section><section class="card section-stack"><h2>Liste de plans</h2>'+
      '<label class="field">Chercher un plan<input id="montage-find" type="search" placeholder="Nom, lieu ou mot-clé"></label>'+
      control('shots','Ajouter un plan','','button')+'<div id="montage-shots"></div></section></div>'+
      '<section class="card section-stack montage-track"><h2>Timeline du montage</h2><div class="field-line">'+
      options('montage-variant','Version du montage',modes,'A')+control('cuts','Ajouter un extrait','','button primary')+
      control('preview','Lire la coupe','','button')+control('transcript','Couper depuis les paroles','','button')+'<span class="small-copy" id="montage-lengths"></span></div>'+
      '<div id="montage-cuts"></div><details><summary>Titres et sous-titres</summary><div class="field-line">'+
      control('titles','Ajouter un titre','','button')+control('subtitles','Ajouter un sous-titre','','button')+'</div><div id="montage-captions"></div></details>'+
      '<details><summary>Exporter le montage ou les photogrammes</summary><div class="field-line">'+
      options('montage-preset','Format de sortie',Object.fromEntries(Object.entries(videoPresets).map(([id,row])=>[id,row.label])),'landscape')+
      '<label class="scene-check"><input type="checkbox" id="montage-burn"> Incruster les sous-titres dans la vidéo</label></div>'+
      '<div class="field-line">'+control('video','Exporter en WebM','','button primary')+control('sub-file','Exporter les sous-titres VTT','','button')+'</div>'+
      '<div class="field-line">'+control('queue-add','Ajouter à la file de rendus','','button')+
      control('audio-check','Vérifier le niveau audio','','button')+control('wave-edit','Ouvrir l’éditeur audio','','button')+
      control('record','Enregistrer des pistes','','button')+'</div>'+
      '<div id="montage-render-queue"></div>'+
      '<div class="field-line">'+input('montage-interval','Intervalle des photogrammes (s)',2,'type="number" step="0.1" min="0.1" max="86400"')+
      control('frames','Exporter la planche PNG','','button')+'</div><p id="montage-render-status" role="status" class="small-copy"></p>'+
      '<button class="button ghost" type="button" data-montage="cancel-render" hidden>Annuler le rendu</button></details></section>'+productionMarkup+
      '<section class="card section-stack montage-track"><h2>Photos</h2>'+control('photos','Ouvrir la planche de photos','','button')+'</section></section>';
    const panel=this.root.querySelector('.montage-studio');
    const video=panel.querySelector('video');
    const sourceKey='montage-source:'+id;
    this.scope={id,project,source,book,panel,video,queue:[],sourceKey,expected:store.read(sourceKey,null)};
    const scope=this.scope;
    panel.querySelector('#montage-upload').addEventListener('change',event=>{
      const {files}=event.currentTarget;
      const file=files[0];
      event.currentTarget.value='';
      if(file) void this.attachSource(scope,file).catch(error=>this.notify(error.message));
    });
    video.addEventListener('loadedmetadata',()=>{
      if(this.scope!==scope) return;
      if(!scope.usingProxy) scope.duration=video.duration;
      if(!scope.usingProxy&&scope.candidate&&video.currentSrc===this.mediaUrl) {
        scope.expected=scope.candidate;
        scope.candidate=null;
        try {store.write(scope.sourceKey,scope.expected);} catch {this.notify('La vidéo est lisible. Son lien n’a pas pu être mémorisé.');}
      }
      if(scope.resumeAt!==undefined) {
        video.currentTime=Math.min(scope.resumeAt,Math.max(0,video.duration-.01));
        scope.resumeAt=undefined;
      }
      panel.querySelector('#montage-status').textContent=scope.usingProxy?'Copie légère affichée. Les rendus utilisent la vidéo d’origine.':'Vidéo prête.';
      this.update();
    });
    video.addEventListener('error',()=>{
      if(this.scope!==scope) return;
      panel.querySelector('#montage-status').textContent='Ce format vidéo ne peut pas être lu ici.';
      this.update();
    });
    for(const name of ['timeupdate','seeked','loadedmetadata']) video.addEventListener(name,()=>this.overlays(scope));
    panel.querySelector('#montage-find').addEventListener('input',()=>this.shots(scope));
    panel.querySelector('[name=montage-variant]').addEventListener('change',()=>{
      this.stopPreview(scope);
      this.update();
    });
    panel.querySelector('#montage-safe').addEventListener('change',()=>this.overlays(scope));
    panel.querySelector('#montage-proxy').addEventListener('change',event=>{
      if(!scope.proxy||scope.job) return;
      this.useProxy(scope,event.target.checked);
    });
    this.update();
  }

  async attachSource(scope,file) {
    if(scope.job) return this.notify('Attends la fin du rendu avant de choisir une vidéo.');
    const request=scope.attachment=Symbol();
    const selected=await sourceIdentity(file);
    if(this.scope!==scope||scope.attachment!==request||scope.job) return;
    const {panel,video,expected}=scope;
    const status=panel.querySelector('#montage-status');
    if(expected&&(expected.size!==selected.size||expected.sample!==selected.sample)) {
      status.textContent='Ce fichier ne correspond pas à la vidéo attendue. Tes coupes sont conservées.';
      return;
    }
    this.stopPreview(scope);
    if(scope.proxy) URL.revokeObjectURL(scope.proxy.url);
    if(this.mediaUrl) URL.revokeObjectURL(this.mediaUrl);
    Object.assign(scope,{file,candidate:selected,queue:[],duration:undefined,resumeAt:undefined,usingProxy:false,proxy:null,alignment:null,syncPoints:[]});
    panel.querySelector('#montage-proxy').checked=false;
    this.mediaUrl=URL.createObjectURL(file);
    video.src=this.mediaUrl;
    video.hidden=false;
    status.textContent='Ouverture de la vidéo…';
    this.update();
  }

  update() {
    const {panel,book,video,source,expected}=this.scope;
    const label=panel.querySelector('#montage-source');
    label.hidden=!expected;
    label.textContent=expected?'Vidéo attendue · '+expected.name:'';
    panel.querySelector('#montage-source-label').textContent=expected?'Relier la vidéo':'Choisir une vidéo';
    panel.querySelector('[data-montage="forget-source"]').hidden=!expected;
    const canSeek=Number.isFinite(video.duration)&&video.duration>0&&!video.error;
    const marked=[...book.markers].sort((a,b)=>a.at-b.at);
    panel.querySelector('#montage-markers').innerHTML=marked.length?'<ul class="montage-list">'+marked.map(row=>
      '<li><time>'+timeLabel(row.at)+'</time><strong>'+e(row.title)+'</strong><div class="field-line">'+
      (canSeek&&row.at<video.duration*1000?control('seek','Aller au repère',row.id):'')+control('edit-markers','Modifier',row.id)+'</div></li>').join('')+'</ul>':
      '<p class="small-copy">Ajoute un repère pour retrouver un passage ou préparer les chapitres.</p>';
    this.shots(this.scope);
    this.tracks(this.scope);
    this.production.update(this.scope);
    panel.querySelector('[data-montage=chapters]').disabled=!marked.length;
    for(const button of panel.querySelectorAll('[data-montage=markers],[data-montage=shots],[data-montage=titles],[data-montage=subtitles],[data-montage=cuts],[data-montage^=edit]')) button.disabled=source.blocked;
  }

  shots(scope) {
    const {book,panel}=scope;
    const total=book.shots.reduce((sum,row)=>sum+row.length,0);
    const query=fold(panel.querySelector('#montage-find').value.trim()).split(/\s+/).filter(Boolean);
    const list=book.shots.filter(row=>query.every(word=>fold([row.title,row.place,row.keywords].join(' ')).includes(word)));
    const groups=new Map();
    for(const row of list) {
      const place=row.place||'Lieu à préciser';
      groups.set(place,[...(groups.get(place)||[]),row]);
    }
    panel.querySelector('#montage-shots').innerHTML=book.shots.length?
      '<p>Durée cible totale · <strong>'+timeLabel(total)+'</strong></p>'+([...groups].map(([place,rows])=>
        '<section class="montage-shot-group"><h3>'+e(place)+'</h3><ol class="montage-list">'+rows.map(row=>
          '<li><strong>'+e(row.title)+'</strong><time>'+timeLabel(row.length)+'</time>'+
          control('edit-shots','Modifier',row.id)+'</li>').join('')+'</ol></section>').join('')||'<p class="small-copy">Aucun plan trouvé.</p>'):
      '<p class="small-copy">Note les plans à tourner et la durée prévue de chacun.</p>';
  }

  variant(scope) {return scope.panel.querySelector('[name=montage-variant]').value;}

  tracks(scope) {
    const {book,panel,video,job}=scope;
    const variant=this.variant(scope);
    const cuts=book.cuts||[];
    const selected=cuts.filter(row=>row.variant===variant);
    const playable=Number.isFinite(video.duration)&&video.duration>0&&!video.error;
    panel.querySelector('#montage-empty').hidden=playable;
    panel.querySelector('#montage-lengths').textContent=cuts.length?Object.entries(modes).map(([id,label])=>
      label+' · '+timeLabel(cutDuration(cuts.filter(row=>row.variant===id)))).join('  /  '):'';
    const total=cutDuration(selected);
    panel.querySelector('#montage-cuts').innerHTML=selected.length?
      '<div class="montage-timeline" aria-label="Ordre des extraits">'+selected.map(row=>
        '<button class="button" type="button" style="--clip-weight:'+Math.max(1,(row.end-row.start)/total*100)+'" data-montage="edit-cuts" data-id="'+e(row.id)+'">'+e(row.title)+'</button>').join('')+'</div>'+
      '<ol class="montage-list">'+selected.map((row,index)=>'<li><strong>'+e(row.title)+'</strong><time>'+timeLabel(row.start)+' – '+timeLabel(row.end)+'</time>'+
        (index?control('move-up','Avancer '+row.title,row.id):'')+
        (index<selected.length-1?control('move-down','Reculer '+row.title,row.id):'')+
        control('edit-cuts','Modifier',row.id)+'</li>').join('')+'</ol>':'<p class="small-copy">Ajoute des extraits pour construire une coupe à partir de la vidéo.</p>';
    panel.querySelector('#montage-captions').innerHTML=['titles','subtitles'].flatMap(kind=>[...(book[kind]||[])].sort((a,b)=>a.start-b.start)
      .map(row=>'<li><strong>'+e(row.title)+'</strong><time>'+timeLabel(row.start)+' – '+timeLabel(row.end)+'</time>'+
        (kind==='subtitles'?'<small>'+new Intl.NumberFormat('fr',{maximumFractionDigits:1}).format(row.title.length*1000/(row.end-row.start))+' car./s</small>':'')+
        control('edit-'+kind,'Modifier',row.id)+'</li>')).map(row=>'<ul class="montage-list">'+row+'</ul>').join('');
    for(const action of ['preview','video','sub-file','frames','transcript']) panel.querySelector('[data-montage='+action+']').disabled=!!job||!playable||!!cuts.length&&!selected.length;
    for(const action of ['queue-add','audio-check']) panel.querySelector('[data-montage='+action+']').disabled=!!job||!playable||!!cuts.length&&!selected.length;
    for(const action of ['angles','sync-check']) panel.querySelector('[data-montage='+action+']').disabled=!!job||!playable;
    panel.querySelector('[data-montage=sub-file]').disabled||=!book.subtitles?.length;
    panel.querySelector('#montage-upload').disabled=!!job;
    panel.querySelector('[data-montage=proxy-generate]').disabled=!!job||!playable||!!scope.proxy;
    panel.querySelector('#montage-proxy').disabled=!!job;
    panel.querySelector('#montage-proxy-field').hidden=!scope.proxy;
    panel.querySelector('[data-montage=cancel-proxy]').hidden=!scope.proxyJob;
    panel.querySelector('[data-montage=cancel-render]').hidden=!job;
    this.paintQueue(scope);
    this.overlays(scope);
  }

  overlays(scope) {
    if(this.scope!==scope) return;
    const {panel,book,video}=scope;
    const at=Math.round(video.currentTime*1000);
    const overlays=[];
    for(const [kind,rows] of [['title',book.titles],['subtitle',book.subtitles]]) for(const row of rows||[]) {
      if(row.start<=at&&at<row.end) overlays.push(kind==='title'?'<div class="montage-inlay" data-anchor="'+row.anchor+'" data-style="'+row.style+'">'+
        (row.image?'<img alt="" src="'+e(row.image)+'">':'')+'<div><strong>'+e(row.title)+'</strong><small>'+
        e([row.secondary,row.date].filter(Boolean).join(' · '))+'</small></div></div>':
        '<div class="montage-subtitle">'+e(row.title)+'</div>');
    }
    const target=panel.querySelector('#montage-inlays');
    const next=video.hidden?'':overlays.join('');
    if(target.dataset.content!==next){target.innerHTML=next;target.dataset.content=next;}
    panel.querySelector('.montage-safe').hidden=video.hidden||!panel.querySelector('#montage-safe').checked;
  }

  stopPreview(scope) {
    if(!scope) return;
    cancelAnimationFrame(scope.previewFrame);
    scope.preview?.abort();
    if(scope.preview) scope.video.pause();
    scope.preview=null;
    scope.panel.querySelector('[data-montage=preview]').textContent='Lire la coupe';
  }

  async preview(scope,cuts) {
    const {video,panel}=scope;
    const button=panel.querySelector('[data-montage=preview]');
    if(scope.preview) {this.stopPreview(scope);button.textContent='Lire la coupe';return;}
    const controller=new AbortController();
    scope.preview=controller;
    button.textContent='Arrêter l’aperçu';
    try {
      const {seekVideo}=await import('./montage-render.mjs');
      for(const row of cuts) {
        await seekVideo(video,row.start/1000,controller.signal);
        if(controller.signal.aborted) return;
        await video.play();
        await new Promise(resolve=>{
          const end=()=>{controller.signal.removeEventListener('abort',end);resolve();};
          const watch=()=>{
            if(controller.signal.aborted||video.paused||video.ended||video.currentTime>=row.end/1000){end();return;}
            scope.previewFrame=requestAnimationFrame(watch);
          };
          controller.signal.addEventListener('abort',end,{once:true});
          scope.previewFrame=requestAnimationFrame(watch);
        });
        if(controller.signal.aborted||video.paused) break;
        video.pause();
      }
    } catch(error) {
      if(!controller.signal.aborted) throw error;
    } finally {if(scope.preview===controller){this.stopPreview(scope);button.textContent='Lire la coupe';}}
  }

  async renderMedia(scope,cuts,kind) {
    if(scope.job) return;
    this.stopPreview(scope);
    const {panel,book}=scope;
    panel.querySelector('[data-montage=preview]').textContent='Lire la coupe';
    const job=new AbortController();
    scope.job=job;
    this.tracks(scope);
    const status=panel.querySelector('#montage-render-status');
    status.textContent='Préparation du rendu…';
    try {
      const {frameSheet,renderCut}=await import('./montage-render.mjs');
      const progress=fraction=>{status.textContent='Rendu en cours · '+Math.round(100*fraction)+' %';};
      const preset=videoPresets[panel.querySelector('[name=montage-preset]').value];
      const variant=this.variant(scope);
      const frames=kind==='frames';
      const interval=frames?toMilliseconds(panel.querySelector('[name=montage-interval]').value):0;
      if(frames&&interval<100) throw new Error('Choisis un intervalle d’au moins 0,1 seconde.');
      const result=frames?await frameSheet(this.mediaUrl,cuts,interval,{signal:job.signal,progress}):
        await renderCut(this.mediaUrl,book,cuts,preset,{signal:job.signal,progress,file:scope.file,burnSubtitles:panel.querySelector('#montage-burn').checked});
      if(job.signal.aborted||this.scope!==scope) return;
      if(await this.bridge.exportFile(frames?'png':'webm',(frames?'Photogrammes ':'Montage ')+variant+(frames?'.png':'.webm'),result)) status.textContent='Export terminé.';
      else status.textContent='Enregistrement annulé.';
    } catch(error) {
      if(job.signal.aborted) status.textContent='Rendu arrêté.';
      else {status.textContent=error.message;throw error;}
    } finally {scope.job=null;if(this.scope===scope) this.tracks(scope);}
  }

  async action(action,id) {
    const scope=this.scope;
    if(action==='cancel-render'||action==='cancel-proxy') {scope.job?.abort();return;}
    if(action==='forget-source') {
      if(scope.job) return this.notify('Attends la fin du rendu avant de choisir une vidéo.');
      store.write(scope.sourceKey,null);
      scope.expected=null;
      scope.candidate=null;
      scope.attachment=null;
      this.update();
      scope.panel.querySelector('#montage-status').textContent='Tu peux choisir une autre vidéo. Vérifie les repères et les coupes après le remplacement.';
      scope.panel.querySelector('#montage-upload').focus();
      return;
    }
    if(action==='proxy-generate') {await this.generateProxy(scope);return;}
    if(action==='angles'||action==='sync-check') {
      this.stopPreview(scope);
      scope.video.pause();
      if(action==='angles') this.sync.angles(scope,this.mediaUrl);
      else this.sync.sound(scope,this.mediaUrl);
      return;
    }
    if(action==='transcript') {this.openTranscript(scope);return;}
    if(action==='audio-check') {await this.openAudioCheck(scope);return;}
    if(action==='wave-edit') {this.stopPreview(scope);this.wave.open(scope);return;}
    if(action==='record') {this.stopPreview(scope);scope.video.pause();this.recorder.open(scope);return;}
    if(action==='photos') {this.photos.open(scope);return;}
    if(action.startsWith('queue-')) {await this.queueAction(scope,action,id);return;}
    if(['preview','video','sub-file','frames'].includes(action)) {
      const duration=toMilliseconds(scope.duration??scope.video.duration);
      const variant=this.variant(scope);
      const cuts=cutList(scope.book,variant,duration);
      if(action==='preview') await this.preview(scope,cuts);
      else if(action==='sub-file') {
        const bytes=new TextEncoder().encode(subtitleFile(scope.book.subtitles,cuts));
        if(await this.bridge.exportFile('vtt','Sous-titres '+variant+'.vtt',bytes)) this.notify('Sous-titres exportés.');
      } else await this.renderMedia(scope,cuts,action);
      return;
    }
    if(action==='seek') {
      const row=scope.book.markers.find(item=>item.id===id);
      if(row&&Number.isFinite(scope.video.duration)&&row.at<scope.video.duration*1000) scope.video.currentTime=row.at/1000;
      return;
    }
    if(action==='chapters') {
      const duration=scope.duration??scope.video.duration;
      if(!Number.isFinite(duration)||duration<=0) throw new Error('Choisis la vidéo pour connaître sa durée et exporter les chapitres.');
      const bytes=new TextEncoder().encode(chapterFile(scope.book.markers,toMilliseconds(duration)));
      if(await this.bridge.exportFile('vtt','Chapitres — '+scope.project.title+'.vtt',bytes)) this.notify('Chapitres exportés.');
      return;
    }
    if(scope.source.blocked||this.saving) throw new Error('Attends l’enregistrement du carnet de montage.');
    if(action==='move-up'||action==='move-down') {
      const cuts=[...(scope.book.cuts||[])];
      const variant=this.variant(scope);
      const positions=cuts.map((row,index)=>row.variant===variant?index:-1).filter(index=>index>=0);
      const here=positions.findIndex(index=>cuts[index].id===id);
      const [from,to]=[positions[here],positions[here+(action==='move-up'?-1:1)]];
      if(from!==undefined&&to!==undefined) {
        [cuts[from],cuts[to]]=[cuts[to],cuts[from]];
        this.saving=true;
        try {await this.save(scope.source,{...scope.book,cuts});} finally {this.saving=false;}
      }
      return;
    }
    const kind=action.replace(/^edit-/,'');
    const row=(scope.book[kind]||[]).find(item=>item.id===id);
    this.edit={scope,kind,row,rev:scope.source.rev};
    if(Object.hasOwn(names,kind)) {
      this.rangeDialog(scope,kind,row);
      return;
    }
    const shot=kind==='shots';
    const seconds=shot?(row?.length??5000)/1000:(row?.at??Math.round(scope.video.currentTime*1000))/1000;
    this.show('montage-editor',row?(shot?'Modifier le plan':'Modifier le repère'):(shot?'Nouveau plan':'Nouveau repère'),
      '<form class="section-stack" data-montage-editor><label class="field">Titre<input name="title" required maxlength="100" value="'+e(row?.title||'')+'"></label>'+
      '<label class="field">'+(shot?'Durée cible (secondes)':'Position (secondes)')+'<input name="seconds" type="number" min="'+(shot?'0.001':'0')+'" max="86400" step="0.001" required value="'+seconds+'"></label>'+
      (shot?input('place','Lieu de tournage',row?.place||'','maxlength="90"')+
        input('keywords','Mots-clés ou annotation',row?.keywords||'','maxlength="180"'):'')+
      '<div class="dialog-actions">'+(row?'<button class="button ghost" type="submit" name="remove" value="yes" formnovalidate>Retirer</button>':'')+
      '<button class="button primary" type="submit">Enregistrer</button></div></form>');
  }

  useProxy(scope,enabled) {
    this.stopPreview(scope);
    scope.resumeAt=scope.video.currentTime;
    scope.usingProxy=enabled;
    scope.panel.querySelector('#montage-proxy').checked=enabled;
    scope.video.src=enabled?scope.proxy.url:this.mediaUrl;
  }

  async generateProxy(scope) {
    if(scope.job||scope.proxy||!scope.file) return;
    const {video,panel,file}=scope,duration=toMilliseconds(scope.duration??video.duration);
    if(duration>600_000) throw new Error('La copie légère est limitée à dix minutes.');
    this.stopPreview(scope);
    const job=new AbortController(),url=this.mediaUrl;
    scope.job=job;
    scope.proxyJob=job;
    this.tracks(scope);
    const status=panel.querySelector('#montage-status');
    status.textContent='Préparation de la copie légère…';
    try {
      const {renderCut}=await import('./montage-render.mjs');
      const scale=Math.min(1,480/Math.max(video.videoWidth,video.videoHeight));
      const dimension=value=>Math.max(2,Math.floor(value*scale/2)*2);
      const preset={width:dimension(video.videoWidth),height:dimension(video.videoHeight),fps:18,bps:410_000};
      const result=await renderCut(url,{},[{start:0,end:duration}],preset,{file,proxy:true,signal:job.signal,
        progress:fraction=>{status.textContent='Copie légère · '+Math.round(fraction*100)+' %';}});
      if(this.scope!==scope||job.signal.aborted) return;
      scope.proxy={url:URL.createObjectURL(new Blob([result],{type:'video/webm'}))};
      this.useProxy(scope,true);
    } catch(error) {
      status.textContent=job.signal.aborted?'Création de la copie arrêtée.':error.message;
    } finally {scope.job=null;scope.proxyJob=null;if(this.scope===scope) this.tracks(scope);}
  }

  paintQueue(scope) {
    const target=scope.panel.querySelector('#montage-render-queue');
    const html=scope.queue.length?'<h3>File de rendus</h3><ol class="montage-list">'+scope.queue.map((item,index)=>
      '<li><strong>'+e(item.name)+'</strong><span>'+e(item.status)+'</span><div class="field-line">'+
      (scope.job?'':(index?control('queue-up','Avancer '+item.name,item.id):'')+
        (index<scope.queue.length-1?control('queue-down','Reculer '+item.name,item.id):'')+
        control('queue-remove','Retirer '+item.name,item.id))+'</div></li>').join('')+'</ol>'+
      (scope.job?'':control('queue-run','Exporter la file en ZIP','','button primary')):'';
    if(target.dataset.content!==html){target.dataset.content=html;target.innerHTML=html;}
  }

  async queueAction(scope,action,id) {
    if(scope.job) return;
    const {queue,panel}=scope;
    if(action==='queue-add') {
      if(queue.length>=6) throw new Error('Cette file peut contenir jusqu’à six rendus.');
      const variant=this.variant(scope),preset=panel.querySelector('[name=montage-preset]').value;
      const burnSubtitles=panel.querySelector('#montage-burn').checked;
      const duration=toMilliseconds(scope.video.duration);
      const cuts=cutList(scope.book,variant,duration);
      if(cutDuration(cuts)>120_000) throw new Error('Cet export local est limité à deux minutes par montage.');
      queue.push({id:crypto.randomUUID(),name:'Version '+variant+' · '+videoPresets[preset].label,
        variant,preset,burnSubtitles,book:scope.book,cuts,status:'En attente',bytes:null});
    } else if(action==='queue-run') {
      await this.renderQueue(scope);
      return;
    } else {
      const from=queue.findIndex(row=>row.id===id);
      if(from<0) return;
      if(action==='queue-remove') queue.splice(from,1);
      else {
        const to=from+(action==='queue-up'?-1:1);
        if(queue[to]) [queue[from],queue[to]]=[queue[to],queue[from]];
      }
    }
    this.paintQueue(scope);
  }

  async renderQueue(scope) {
    if(!scope.queue.length||scope.job) return;
    this.stopPreview(scope);
    const job=new AbortController(),url=this.mediaUrl,file=scope.file;
    const status=scope.panel.querySelector('#montage-render-status');
    scope.job=job;
    this.tracks(scope);
    try {
      const [{renderCut},{zipSync}]=await Promise.all([import('./montage-render.mjs'),import('three/addons/libs/fflate.module.js')]);
      let total=0;
      for(const row of scope.queue) {
        job.signal.throwIfAborted();
        if(!row.bytes) {
          row.status='En cours';this.paintQueue(scope);
          try {
            row.bytes=await renderCut(url,row.book,row.cuts,videoPresets[row.preset],{file,signal:job.signal,burnSubtitles:row.burnSubtitles,
              progress:fraction=>{
                const state=Math.round(fraction*100)+' %';
                if(state!==row.status) {row.status=state;this.paintQueue(scope);}
              }});
          } catch(error) {
            row.status=job.signal.aborted?'Arrêté':error.message;
            throw error;
          }
        }
        row.status='Prêt';this.paintQueue(scope);
        total+=row.bytes.length;
        if(total>140_000_000) throw new Error('Retire quelques vidéos prêtes avant d’exporter le ZIP de 140 Mo maximum.');
      }
      job.signal.throwIfAborted();
      if(this.scope!==scope) return;
      const entries=Object.fromEntries(scope.queue.map((row,index)=>[(index+1)+' - Version '+row.variant+' - '+row.preset+'.webm',row.bytes]));
      if(await this.bridge.exportFile('zip','Rendus du montage.zip',zipSync(entries,{level:0}))) status.textContent='File de rendus exportée.';
      else status.textContent='ZIP disponible depuis la file.';
    } catch(error) {
      status.textContent=job.signal.aborted?'Rendu arrêté.':error.message;
    } finally {scope.job=null;if(this.scope===scope) this.tracks(scope);}
  }

  async openAudioCheck(scope) {
    if(scope.job||scope.checkingAudio) return;
    this.stopPreview(scope);
    const file=scope.file,variant=this.variant(scope),book=scope.book;
    const cuts=cutList(book,variant,toMilliseconds(scope.video.duration));
    if(cutDuration(cuts)>120_000) throw new Error('Choisis une coupe de deux minutes maximum pour vérifier son niveau.');
    scope.checkingAudio=true;
    try {
      const {sourceAudio}=await import('./montage-render.mjs');
      const audio=await sourceAudio(file,scope.video);
      if(this.scope!==scope||scope.file!==file||scope.book!==book) return;
      if(!audio) {this.show('montage-audio-check','Niveau audio','<p>Aucune piste audio lisible dans cette vidéo.</p>');return;}
      const result=audioLevelReport(audio,cuts),format=new Intl.NumberFormat('fr',{maximumFractionDigits:1});
      const db=value=>Number.isFinite(value)?format.format(value)+' dBFS':'Silence';
      this.show('montage-audio-check','Niveau audio de la version '+variant,'<div class="section-stack">'+
        '<p><strong>Crête maximale</strong> · '+db(result.peak)+'</p><p>'+result.clipped+' passages proches de la saturation · '+result.quiet+
        ' passages sous −35 dBFS RMS.</p>'+(result.passages.length?'<ol class="montage-list">'+result.passages.map(row=>
          '<li><time>'+timeLabel(row.time)+'</time><strong>'+(row.kind==='clip'?'Risque de saturation':'Niveau bas')+'</strong><span>'+
          db(row.kind==='clip'?row.peak:row.rms)+'</span><button class="text-button" type="button" data-audio-seek="'+row.origin+'">Écouter à cet endroit</button></li>').join('')+
          '</ol>':'<p>Aucun passage à vérifier avec ces seuils.</p>')+'</div>');
      for(const button of this.modal.querySelectorAll('[data-audio-seek]')) button.addEventListener('click',()=>{
        if(this.scope!==scope||scope.file!==file) return;
        scope.video.currentTime=Number(button.dataset.audioSeek)/1000;
        this.close();
        void scope.video.play().catch(()=>{});
      });
    } finally {scope.checkingAudio=false;}
  }

  openTranscript(scope) {
    if(scope.source.blocked||this.saving) throw new Error('Attends l’enregistrement du carnet de montage.');
    const revision=scope.source.rev,duration=toMilliseconds(scope.video.duration),variant=this.variant(scope),file=scope.file;
    const destination=variant==='A'?'B':'A',cuts=cutList(scope.book,variant,duration);
    const occupied=scope.book.cuts?.some(row=>row.variant===destination);
    this.show('montage-transcript','Couper depuis les paroles','<form data-transcript class="section-stack">'+
      '<p class="small-copy">Coche les passages à retirer de la version '+variant+'. La coupe obtenue sera dans la version '+destination+'.</p>'+
      '<label class="field">Transcription SRT ou VTT<input name="transcript" type="file" accept=".srt,.vtt,text/vtt"></label>'+
      (scope.book.subtitles?.length?'<button type="button" class="button" data-use-subtitles>Utiliser les sous-titres du carnet</button>':'')+
      '<div class="montage-transcript-list" aria-label="Passages de la transcription"></div>'+
      (occupied?'<label class="scene-check"><input name="overwrite" type="checkbox" required> Remplacer les extraits de la version '+destination+'</label>':'')+
      '<p role="status" class="small-copy"></p><div class="dialog-actions">'+
      '<button class="button primary" type="submit" disabled>Créer la coupe '+destination+'</button></div></form>');
    const form=this.modal.querySelector('[data-transcript]'),rows=form.querySelector('.montage-transcript-list');
    const status=form.querySelector('[role=status]'),create=form.querySelector('button[type=submit]');
    let cues=[],loading=0;
    const show=list=>{
      cues=list.filter(row=>row.start<duration);
      rows.innerHTML=cues.map(row=>'<label class="montage-transcript-row"><input name="cut" type="checkbox" value="'+e(row.id)+'">'+
        '<time>'+timeLabel(row.start)+'</time><span>'+e(row.title)+'</span></label>').join('');
      status.textContent=cues.length?cues.length+' passages chargés.':'Aucun passage dans cette vidéo.';
      create.disabled=true;
    };
    const selected=data=>{
      const choice=new Set(data.getAll('cut'));
      return cues.filter(row=>choice.has(row.id));
    };
    form.elements.transcript.addEventListener('change',async()=>{
      const chosen=form.elements.transcript.files[0],ticket=++loading;
      if(!chosen) return;
      show([]);
      try {
        if(chosen.size>500_000) throw new Error('Choisis un fichier SRT ou VTT de 500 Ko maximum.');
        const parsed=transcriptCues(await chosen.text());
        if(ticket===loading&&form.isConnected) show(parsed);
      } catch(error) {if(ticket===loading) status.textContent=error.message;}
    });
    form.querySelector('[data-use-subtitles]')?.addEventListener('click',()=>{loading++;show(scope.book.subtitles);});
    rows.addEventListener('change',()=>{
      try {
        let next=0;
        const preview=removeFromCuts(cuts,selected(new FormData(form)),destination,()=>String(++next));
        status.textContent=preview.length+' extraits conservés · '+timeLabel(cutDuration(preview));
        create.disabled=false;
      } catch(error) {status.textContent=error.message;create.disabled=true;}
    });
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      if(create.disabled||this.saving) return;
      create.disabled=true;
      try {
        if(!form.isConnected||this.scope!==scope||scope.source.rev!==revision||scope.source.blocked||file!==scope.file) {
          throw new Error('Le montage ou la source a changé. Rouvre la transcription.');
        }
        const next=removeFromCuts(cuts,selected(new FormData(form)),destination,()=>crypto.randomUUID());
        const originals=scope.book.cuts?.length?scope.book.cuts.filter(row=>row.variant!==destination):
          cuts.map(row=>rangeEntry({...row,id:crypto.randomUUID(),variant},'cuts'));
        if(originals.length+next.length>120) throw new Error('La timeline contient déjà trop d’extraits pour ajouter cette version.');
        this.saving=true;
        await this.save(scope.source,{...scope.book,cuts:[...originals,...next]});
        if(this.scope===scope&&form.isConnected) {
          scope.panel.querySelector('[name=montage-variant]').value=destination;
          this.update();
          this.close();
        }
      } catch(error) {status.textContent=error.message;}
      finally {create.disabled=false;this.saving=false;}
    });
  }

  rangeDialog(scope,kind,row) {
    const {video}=scope;
    const duration=Number.isFinite(video.duration)?video.duration:86_400;
    const start=row?row.start/1000:Math.min(Math.round(video.currentTime*1000)/1000,Math.max(0,duration-.001));
    const end=row?row.end/1000:Math.min(duration,start+(kind==='cuts'?5:3));
    const bounds=(name,title,content)=>input(name,title,content,'type="number" step="0.001" min="0" max="86400" required')+
      (duration!==86_400?input(name+'-slider',title+' sur la timeline',content,'type="range" min="0" max="'+duration+'" step="0.001"'):'');
    let fields=input('title',kind==='subtitles'?'Texte à lire':'Titre',row?.title||'','required maxlength="'+(kind==='subtitles'?260:100)+'"')+
      '<div class="montage-trim">'+['start','end'].map((name,index)=>'<div>'+bounds(name,index?'Fin (s)':'Début (s)',index?end:start)+'</div>').join('')+'</div>';
    if(kind==='cuts') fields+=options('variant','Version du montage',modes,row?.variant||this.variant(scope));
    if(kind==='titles') fields+=input('secondary','Nom ou complément',row?.secondary||'','maxlength="100"')+
      input('date','Date affichée',row?.date||'','maxlength="40"')+
      options('anchor','Placement',titleAnchors,row?.anchor||'center')+options('style','Apparence',titleStyles,row?.style||'dark')+
      '<label class="field">Visuel à incruster (facultatif)<input type="file" name="image" accept="image/png,image/jpeg,image/webp"></label>'+
      (row?.image?'<label class="scene-check"><input type="checkbox" name="remove-image"> Retirer le visuel actuel</label>':'');
    this.show('montage-editor',names[kind],'<form class="section-stack" data-montage-editor>'+fields+
      '<div class="dialog-actions">'+(row?'<button class="button ghost" type="submit" name="remove" formnovalidate>Retirer</button>':'')+
      '<button class="button primary" type="submit">Enregistrer</button></div></form>');
  }

  async submit(form,remove) {
    const edit=this.edit;
    if(!edit||this.scope!==edit.scope||!edit.scope.panel.isConnected||edit.rev!==edit.scope.source.rev||edit.scope.source.blocked||this.saving) {
      throw new Error('Rouvre cette fiche depuis le carnet de montage actif.');
    }
    const {scope,kind,row}=edit;
    const entries=scope.book[kind]||[];
    let next;
    if(remove&&row) next=entries.filter(item=>item.id!==row.id);
    else {
      const ranged=Object.hasOwn(names,kind);
      if(!row&&entries.length>=(ranged?120:250)) throw new Error('Le carnet a atteint sa limite pour cette piste.');
      const fields=new FormData(form);
      const id=row?.id||crypto.randomUUID();
      const time=ranged?0:toMilliseconds(fields.get('seconds'));
      let image=fields.get('remove-image')?'':row?.image;
      const uploaded=fields.get('image');
      if(kind==='titles'&&uploaded?.size) {
        if(uploaded.size>400_000||!['image/png','image/jpeg','image/webp'].includes(uploaded.type)) throw new Error('Choisis un visuel PNG, JPEG ou WebP de 400 Ko maximum.');
        image=await new Promise((resolve,reject)=>{
          const reader=new FileReader();
          reader.addEventListener('load',()=>resolve(reader.result),{once:true});
          reader.addEventListener('error',()=>reject(new Error('Le visuel ne peut pas être ouvert.')),{once:true});
          reader.readAsDataURL(uploaded);
        });
        const preview=new Image();
        preview.src=image;
        await preview.decode().catch(()=>{throw new Error('Ce visuel est illisible.');});
      }
      if(this.edit!==edit||edit.rev!==scope.source.rev||this.scope!==scope) throw new Error('Rouvre cette fiche depuis le carnet de montage actif.');
      const current=ranged?rangeEntry({...Object.fromEntries(fields),id,image,start:toMilliseconds(fields.get('start')),end:toMilliseconds(fields.get('end'))},kind):
        montageEntry({id,title:fields.get('title'),length:time,at:time,place:fields.get('place'),keywords:fields.get('keywords')},kind);
      const duration=Math.round(scope.video.duration*1000);
      if(ranged&&Number.isFinite(duration)&&current.end>duration) throw new Error('Place la fin avant la fin de la vidéo.');
      if(kind==='markers'&&Number.isFinite(duration)&&time>=duration) {
        throw new Error('Place le repère avant la fin de la vidéo.');
      }
      if(kind==='markers'&&entries.some(item=>item.id!==current.id&&item.at===current.at)) throw new Error('Un repère existe déjà à ce moment.');
      next=row?entries.map(item=>item.id===row.id?current:item):[...entries,current];
    }
    this.saving=true;
    try {
      await this.save(scope.source,{...scope.book,[kind]:next});
      if(form.isConnected&&this.edit===edit) this.close();
      this.notify('Carnet de montage enregistré.');
    } finally {this.saving=false;}
  }
}
