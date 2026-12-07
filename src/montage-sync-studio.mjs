import { escapeHtml as e } from './model.mjs';
import { timeLabel } from './montage.mjs';

const timing=(name,label,min=0)=>'<label class="field">'+e(label)+'<input type="number" step="0.001" min="'+min+'" value="0" name="'+name+'"></label>';
const transport=(attribute,label)=>'<button type="button" class="button" '+attribute+'>'+e(label)+'</button>';
const format=new Intl.NumberFormat('fr',{signDisplay:'exceptZero',maximumFractionDigits:0});
const length=video=>Number.isFinite(video.duration)?video.duration:0;
const time=video=>Math.round(video.currentTime*1000)/1000;

export class MontageSyncStudio {
  constructor(studio) {
    this.studio=studio;
    this.modal=studio.modal;
    this.modal.addEventListener('close',()=>this.release());
  }

  release() {
    this.active?.abort();
    this.active=null;
    for(const video of this.videos||[]) {video.pause();video.removeAttribute('src');video.load();}
    this.videos=[];
    if(this.extraUrl) URL.revokeObjectURL(this.extraUrl);
    this.extraUrl='';
  }

  setup(title,markup,url) {
    this.release();
    this.studio.show('montage-sync',title,'<div class="section-stack" data-montage-sync>'+markup+'</div>');
    const target=this.modal.querySelector('[data-montage-sync]');
    this.videos=[...target.querySelectorAll('video')];
    this.videos[0].src=url;
    this.active=new AbortController();
    return {target,signal:this.active.signal};
  }

  angles(scope,url) {
    const {target,signal}=this.setup('Synchroniser deux angles','<label class="field">Vidéo du deuxième angle'+
      '<input type="file" accept="video/*" data-angle-upload></label><div class="montage-angle-grid"><section>'+
      '<h3>Angle A</h3><video controls preload="metadata" playsinline aria-label="Angle A"></video>'+
      transport('data-mark-a','Prendre la position A')+timing('angle-a','Instant du repère A (s)')+'</section><section>'+
      '<h3>Angle B</h3><video controls preload="metadata" playsinline aria-label="Angle B"></video>'+
      transport('data-mark-b','Prendre la position B')+timing('angle-b','Instant du repère B (s)')+'</section></div>'+
      '<div class="field-line">'+transport('data-align','Aligner sur les deux repères')+
      transport('data-switch','Basculer d’angle')+'</div><p role="status" class="small-copy"></p>',url);
    const [a,b]=this.videos,status=target.querySelector('[role=status]'),switcher=target.querySelector('[data-switch]');
    const startA=target.querySelector('[name=angle-a]'),startB=target.querySelector('[name=angle-b]');
    if(scope.alignment?.a===scope.file?.name) {
      startA.value=scope.alignment.startA;
      startB.value=scope.alignment.startB;
    }
    let offset=null,current=a,alternateName='';
    if(!Number.isNaN(scope.video.currentTime)) a.addEventListener('loadedmetadata',()=>{a.currentTime=Math.min(scope.video.currentTime,length(a)-.001);},{once:true,signal});
    switcher.disabled=true;
    target.querySelector('[data-angle-upload]').addEventListener('change',event=>{
      const file=event.target.files[0];
      if(!file) return;
      b.pause();
      if(this.extraUrl) URL.revokeObjectURL(this.extraUrl);
      this.extraUrl=URL.createObjectURL(file);
      b.src=this.extraUrl;
      alternateName=file.name;
      offset=null;switcher.disabled=true;
      status.textContent='Choisis le même événement visible dans les deux prises.';
    },{signal});
    target.querySelector('[data-mark-a]').addEventListener('click',()=>startA.value=time(a),{signal});
    target.querySelector('[data-mark-b]').addEventListener('click',()=>startB.value=time(b),{signal});
    const align=async()=>{
      const {seekVideo}=await import('./montage-render.mjs');
      const first=startA.valueAsNumber,second=startB.valueAsNumber;
      if(!Number.isFinite(first)||!Number.isFinite(second)||first<0||second<0||first>=length(a)||second>=length(b)) {
        throw new Error('Choisis un repère visible dans la durée de chacune des deux vidéos.');
      }
      a.pause();b.pause();
      await Promise.all([seekVideo(a,first,signal),seekVideo(b,second,signal)]);
      offset=second-first;
      scope.alignment={a:scope.file?.name,b:alternateName,startA:first,startB:second};
      current=a;
      switcher.disabled=false;
      status.textContent='Angle A aligné · différence B − A de '+format.format(offset*1000)+' ms.';
    };
    target.querySelector('[data-align]').addEventListener('click',event=>{
      const button=event.currentTarget;
      button.disabled=true;
      void align().catch(error=>{if(!signal.aborted) status.textContent=error.message;})
        .finally(()=>button.disabled=false);
    },{signal});
    switcher.addEventListener('click',async()=>{
      if(offset===null||switcher.disabled) return;
      switcher.disabled=true;
      try {
        const {seekVideo}=await import('./montage-render.mjs');
        const previous=current,next=previous===a?b:a;
        const at=previous.currentTime+(next===b?offset:-offset),playing=!previous.paused;
        if(at<0||at>=length(next)) throw new Error('L’autre prise ne couvre pas ce passage.');
        previous.pause();
        await seekVideo(next,at,signal);
        current=next;
        if(playing) await current.play();
        status.textContent='Angle '+(next===a?'A':'B')+' actif · '+timeLabel(Math.round(at*1000));
      } catch(error) {if(!signal.aborted) status.textContent=error.message;}
      finally {switcher.disabled=false;}
    },{signal});
    b.addEventListener('play',()=>{a.pause();current=b;},{signal});
    a.addEventListener('play',()=>{b.pause();current=a;},{signal});
  }

  sound(scope,url) {
    const {target,signal}=this.setup('Contrôler le décalage son/image',
      '<video controls preload="metadata" playsinline aria-label="Vidéo à vérifier"></video>'+
      '<div class="field-line">'+timing('picture','Repère de l’image (s)')+transport('data-picture','Prendre l’image actuelle')+
      timing('sound','Repère du son (s)')+transport('data-peak','Chercher un pic près de l’image')+'</div>'+
      '<div class="field-line">'+transport('data-point','Ajouter la mesure')+'</div>'+
      '<p class="small-copy" role="status"></p><div data-sync-points></div>',url);
    const [video]=this.videos,status=target.querySelector('[role=status]');
    const picture=target.querySelector('[name=picture]'),sound=target.querySelector('[name=sound]'),list=target.querySelector('[data-sync-points]');
    const measure=scope.syncPoints??=[];
    let audio;
    const paint=()=>{
      const differences=measure.map(row=>row.ms).sort((a,b)=>a-b);
      const middle=Math.floor(differences.length/2);
      const median=differences.length%2?differences[middle]:(differences[middle-1]+differences[middle])/2;
      list.innerHTML=measure.length?'<p>Décalage médian · <strong>'+format.format(median)+' ms</strong></p><ol class="montage-list">'+
        measure.map(row=>'<li><span>Image '+timeLabel(row.picture)+'</span><span>Son '+timeLabel(row.sound)+'</span><strong>'+
          format.format(row.ms)+' ms</strong></li>').join('')+'</ol>':'';
    };
    paint();
    target.querySelector('[data-picture]').addEventListener('click',()=>{picture.value=time(video);},{signal});
    target.querySelector('[data-peak]').addEventListener('click',async event=>{
      const button=event.currentTarget;
      button.disabled=true;
      try {
        const at=picture.valueAsNumber;
        if(!Number.isFinite(at)||at<0||at>=length(video)) throw new Error('Choisis d’abord un repère sur l’image.');
        const {sourceAudio}=await import('./montage-render.mjs');
        audio??=await sourceAudio(scope.file,video);
        if(signal.aborted) return;
        if(!audio) throw new Error('Aucune piste sonore lisible.');
        const plane=audio.getChannelData(0),rate=audio.sampleRate;
        const from=Math.floor(Math.max(0,at-.75)*rate),to=Math.min(plane.length,Math.floor((at+.75)*rate));
        let best=0,location=0;
        for(let i=from;i<to;i++) {
          const value=Math.abs(plane[i]);
          if(value>best) {best=value;location=i;}
        }
        if(best<.005) throw new Error('Aucun pic sonore net à moins de 750 ms de ce repère.');
        sound.value=(location/rate).toFixed(3);
        status.textContent='Pic sonore proposé près du repère. Tu peux ajuster sa position.';
      } catch(error) {if(!signal.aborted) status.textContent=error.message;}
      finally {button.disabled=false;}
    },{signal});
    target.querySelector('[data-point]').addEventListener('click',()=>{
      const pictureAt=picture.valueAsNumber,soundAt=sound.valueAsNumber;
      if(![pictureAt,soundAt].every(value=>Number.isFinite(value)&&value>=0&&value<length(video))) {
        status.textContent='Choisis deux repères dans la vidéo.';return;
      }
      const pic=Math.round(pictureAt*1000),aud=Math.round(soundAt*1000);
      if(!measure.some(row=>row.picture===pic)&&measure.length>=24) {status.textContent='24 mesures sont déjà renseignées.';return;}
      const here=measure.findIndex(row=>row.picture===pic),row={picture:pic,sound:aud,ms:aud-pic};
      if(here>=0) measure[here]=row;else measure.push(row);
      status.textContent='Mesure enregistrée pour cette source.';
      paint();
    },{signal});
  }
}
