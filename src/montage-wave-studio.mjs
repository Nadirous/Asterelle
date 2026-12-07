import { escapeHtml as e } from './model.mjs';
import { audioEdit, audioLoudness, audioRate, editedAudio, fadeShapes, layoutLoop, loudnessTargets, waveEnvelope } from './montage-wave-edit.mjs';
import { wavPCM } from './wave.mjs';

const field=(label,key,value,min,max,step='0.001')=>'<label class="field">'+e(label)+'<input type="number" name="'+key+
  '" value="'+value+'" min="'+min+'" max="'+max+'" step="'+step+'" required></label>';
const select=(label,key,items,selected)=>'<label class="field">'+e(label)+'<select name="'+key+'" aria-label="'+e(label)+'">'+
  Object.entries(items).map(([id,title])=>'<option value="'+e(id)+'"'+(selected===id?' selected':'')+'>'+e(title)+'</option>').join('')+'</select></label>';
const format=new Intl.NumberFormat('fr',{maximumFractionDigits:1});

export class MontageWaveStudio {
  constructor(studio) {
    this.studio=studio;
    this.modal=studio.modal;
    this.modal.addEventListener('close',()=>this.stop());
  }

  stop() {
    this.clip?.stop();
    this.clip=null;
    if(this.context) void this.context.close().catch(()=>{});
    this.context=null;
  }

  open(scope) {
    this.stop();
    const available=!!scope.file;
    this.studio.show('montage-wave','Éditeur audio','<div class="section-stack"><div class="field-line">'+
      '<label class="field">Ouvrir une piste audio<input type="file" accept="audio/*,.wav,.mp3,.ogg,.flac,.m4a" data-wave-upload></label>'+
      (available?'<button class="button" type="button" data-wave-video>Utiliser le son de la vidéo</button>':'')+'</div>'+
      '<p class="small-copy" role="status" data-wave-status></p><div data-wave-editor></div><div data-wave-mix></div></div>');
    const target=this.modal.querySelector('[data-wave-editor]'),status=this.modal.querySelector('[data-wave-status]');
    const mix={tracks:[],target:this.modal.querySelector('[data-wave-mix]'),bpm:120};
    let ticket=0;
    const load=async file=>{
      const revision=++ticket;
      this.stop();
      target.replaceChildren();
      status.textContent='Lecture de la piste…';
      try {
        if(file.size>70_000_000) throw new Error('Choisis une piste de moins de 70 Mo pour la modifier.');
        const bytes=await file.arrayBuffer();
        const buffer=await new OfflineAudioContext(2,1,audioRate).decodeAudioData(bytes).catch(()=>{
          throw new Error('Ce fichier audio ne peut pas être décodé ici.');
        });
        if(buffer.duration<.01||buffer.duration>600) throw new Error('Choisis une piste de dix minutes maximum.');
        if(revision!==ticket||!target.isConnected||this.studio.scope!==scope) return;
        status.textContent=file.name+' · '+format.format(buffer.duration)+' s';
        this.editor(scope,target,buffer,file.name,mix);
      } catch(error) {if(revision===ticket) status.textContent=error.message;}
    };
    this.modal.querySelector('[data-wave-upload]').addEventListener('change',event=>{
      const file=event.target.files[0];
      if(file) void load(file);
    });
    this.modal.querySelector('[data-wave-video]')?.addEventListener('click',()=>void load(scope.file));
  }

  editor(scope,target,audio,name,mix) {
    const duration=Math.floor(audio.duration*1000)/1000;
    target.innerHTML='<form class="section-stack" data-wave-controls><canvas class="montage-waveform" width="640" height="130" role="img" aria-label="Forme d’onde de la piste"></canvas>'+
      '<div class="field-line">'+select('Cliquer sur l’onde pour définir','pick',{start:'Début de la coupe',end:'Fin de la coupe',noiseStart:'Début du bruit',noiseEnd:'Fin du bruit'},'start')+
      field('Début de la coupe (s)','start',0,0,duration)+field('Fin de la coupe (s)','end',Math.min(120,duration),0,duration)+
      field('Décalage avant la piste (s)','offset',0,0,15)+'</div>'+
      '<details><summary>Fondus et espace stéréo</summary><div class="field-line">'+
      field('Fondu d’entrée (s)','fadeIn',0,0,120)+field('Fondu de sortie (s)','fadeOut',0,0,120)+select('Courbe du fondu','shape',fadeShapes,'linear')+
      field('Panoramique au début (%)','panA',0,-100,100,'1')+field('Panoramique à la fin (%)','panB',0,-100,100,'1')+'</div></details>'+
      '<details><summary>Atténuer le bruit de fond</summary><div class="field-line">'+field('Début du bruit (s)','noiseStart',0,0,duration)+
      field('Fin du bruit (s)','noiseEnd',Math.min(.2,duration),0,duration)+field('Atténuation du bruit (dB)','noise',0,0,24,'1')+'</div>'+
      '<p class="small-copy">Choisis un court passage avec le bruit seul. Les passages sous ce niveau seront atténués.</p></details>'+
      '<details><summary>Mesurer la sonie</summary><div class="field-line">'+field('Gain (dB)','gain',0,-28,28,'0.1')+
      select('Cible de diffusion','target',loudnessTargets,'-16')+'<button class="button" data-measure type="button">Mesurer le niveau</button>'+
      '<button class="button" data-normalize type="button">Ajuster à la cible</button></div><p data-measurement role="status"></p></details>'+
      '<details><summary>Boucler sur le tempo du mixage</summary><div class="field-line">'+
      '<label class="scene-check"><input type="checkbox" name="loop"> Aligner ce motif sur le tempo</label>'+
      field('Longueur du motif (temps)','beats',2,1,16,'1')+field('Répétitions du motif','loops',4,1,24,'1')+
      field('Temps de départ dans le mixage','beatStart',0,0,64,'1')+'</div></details>'+
      '<p class="small-copy" data-wave-feedback role="status"></p><div class="field-line">'+
      '<button class="button" data-play-original type="button">Écouter l’original</button>'+
      '<button class="button" data-play-edit type="button">Écouter la piste modifiée</button>'+
      '<button class="button" data-stop-edit type="button">Arrêter</button>'+
      '<button class="button" data-add-mix type="button">Ajouter la piste au mixage</button>'+
      '<button class="button primary" type="submit">Exporter en WAV</button></div></form>';
    const form=target.querySelector('form'),canvas=form.querySelector('canvas'),message=form.querySelector('[data-wave-feedback]');
    const measure=form.querySelector('[data-measurement]'),ctx=canvas.getContext('2d');
    const env=waveEnvelope(audio,640),{width:w,height:h}=canvas;
    const values=()=>audioEdit(Object.fromEntries(new FormData(form)),duration);
    const paint=()=>{
      ctx.fillStyle='#252039';ctx.fillRect(0,0,w,h);
      const start=form.elements.start.valueAsNumber,end=form.elements.end.valueAsNumber;
      const x=start/duration*w,region=(end-start)/duration*w;
      ctx.fillStyle='#514775';ctx.fillRect(x,0,region,h);
      if(Number(form.elements.noise.value)>0) {
        const a=form.elements.noiseStart.valueAsNumber,b=form.elements.noiseEnd.valueAsNumber;
        ctx.fillStyle='#816c48';ctx.fillRect(a/duration*w,0,(b-a)/duration*w,h);
      }
      ctx.fillStyle='#c9a9ff';
      env.forEach(([low,high],index)=>ctx.fillRect(index,h/2-high*h*.41,1,Math.max(1,(high-low)*h*.41)));
      ctx.fillStyle='#fff0ce';ctx.fillRect(x,0,2,h);ctx.fillRect(x+region-1,0,2,h);
      measure.textContent='';
    };
    form.addEventListener('input',paint);paint();
    canvas.addEventListener('pointerdown',event=>{
      const rect=canvas.getBoundingClientRect();
      const p=Math.min(1,Math.max(0,(event.clientX-rect.x)/rect.width));
      form.elements[form.elements.pick.value].value=(p*duration).toFixed(3);
      paint();
    });
    const check=fn=>async()=>{
      try {message.textContent='';await fn();}
      catch(error) {message.textContent=error.message;}
    };
    const analyse=align=>{
      const options=values(),audioResult=editedAudio(audio,{...options,offset:0});
      let result=audioLoudness(audioResult,audioRate);
      if(align) {
        if(result.lufs===null) throw new Error('Choisis au moins 0,4 seconde de son audible.');
        const requested=Number(form.elements.target.value)-result.lufs;
        const safe=Math.min(requested,-1-result.peak);
        const gain=Math.round(Math.max(-28,Math.min(28,options.gain+safe))*10)/10;
        form.elements.gain.value=String(gain);
        result=audioLoudness(editedAudio(audio,{...options,offset:0,gain}),audioRate);
      }
      const loudness=result.lufs===null?'Aucune sonie mesurable':format.format(result.lufs)+' LUFS intégrés';
      const peak=Number.isFinite(result.peak)?format.format(result.peak)+' dBFS en crête':'silence';
      measure.textContent=loudness+' · '+peak;
    };
    const play=async original=>{
      const options=values();
      const channels=original?editedAudio(audio,{...options,offset:0,fadeIn:0,fadeOut:0,noise:0,panA:0,panB:0,gain:0}):editedAudio(audio,options);
      await this.playChannels(channels,form);
      message.textContent=original?'Lecture de l’original.':'Lecture de la piste modifiée.';
    };
    form.querySelector('[data-measure]').addEventListener('click',check(()=>analyse(false)));
    form.querySelector('[data-normalize]').addEventListener('click',check(()=>analyse(true)));
    form.querySelector('[data-play-original]').addEventListener('click',check(()=>play(true)));
    form.querySelector('[data-play-edit]').addEventListener('click',check(()=>play(false)));
    form.querySelector('[data-stop-edit]').addEventListener('click',()=>{this.stop();message.textContent='Lecture arrêtée.';});
    form.querySelector('[data-add-mix]').addEventListener('click',check(()=>{
      if(mix.tracks.length>=4) throw new Error('Ce mixage contient déjà quatre pistes.');
      const edit=values();
      const loop=form.elements.loop.checked?Object.fromEntries(['beats','loops','beatStart'].map(key=>[key,form.elements[key].valueAsNumber])):null;
      if(loop&&(![loop.beats,loop.loops,loop.beatStart].every(Number.isInteger)||
        loop.beats<1||loop.beats>16||loop.loops<1||loop.loops>24||loop.beatStart<0||loop.beatStart>64||
        (loop.beats*loop.loops+loop.beatStart)*60/mix.bpm>120)) {
        throw new Error('Règle les temps et réduis la boucle pour qu’elle tienne en deux minutes.');
      }
      mix.tracks.push({name,edit,loop,channels:editedAudio(audio,loop?{...edit,offset:0}:edit)});
      this.renderMix(mix);
      message.textContent='Piste ajoutée au mixage.';
    }));
    form.addEventListener('submit',event=>{
      event.preventDefault();
      const control=event.submitter;
      if(control.disabled) return;
      void check(async()=>{
        control.disabled=true;
        try {
          if(this.studio.scope!==scope) throw new Error('Rouvre la piste du projet actif.');
          if(await this.exportChannels(editedAudio(audio,values()),name.replace(/\.[^.]+$/,'')+' - montage.wav')) {
            message.textContent='Piste WAV exportée.';
          }
        } finally {control.disabled=false;}
      })();
    });
  }

  async playChannels(channels,target) {
    this.clip?.stop();this.clip=null;
    const context=this.context??=new AudioContext({sampleRate:audioRate});
    await context.resume();
    if(!target.isConnected||!this.modal.open||this.context!==context) return;
    const buffer=context.createBuffer(2,channels[0].length,audioRate);
    channels.forEach((channel,index)=>buffer.copyToChannel(channel,index));
    const source=context.createBufferSource();
    source.buffer=buffer;source.connect(context.destination);
    source.onended=()=>{if(this.clip===source) this.clip=null;};
    this.clip=source;
    source.start();
  }

  async exportChannels(stereo,name) {
    const pcm=new Float32Array(stereo[0].length*2);
    for(let i=0;i<stereo[0].length;i++) {pcm[i*2]=stereo[0][i];pcm[i*2+1]=stereo[1][i];}
    return this.studio.bridge.exportFile('wav',name,wavPCM([pcm],audioRate,2));
  }

  renderMix(mix) {
    const {target,tracks}=mix;
    target.innerHTML=tracks.length?'<h3>Mixage</h3>'+field('Tempo du mixage (BPM)','mix-bpm',mix.bpm,30,260,'1')+
      '<ol class="montage-list">'+tracks.map((row,index)=>
      '<li><strong>'+e(row.name)+'</strong><span>'+(row.loop?'Temps '+row.loop.beatStart+' · '+row.loop.beats+' temps × '+row.loop.loops:
        format.format(row.edit.offset)+' s → '+format.format(row.edit.offset+row.edit.length)+' s')+
      '</span><button type="button" class="text-button" data-mix-remove="'+index+'">Retirer</button></li>').join('')+'</ol>'+
      '<div class="field-line"><button class="button" type="button" data-mix-play>Écouter le mixage</button>'+
      '<button class="button primary" type="button" data-mix-export>Exporter le mixage WAV</button></div>'+
      '<p class="small-copy" role="status"></p>':'';
    const audio=()=>{
      const sources=tracks.map(row=>row.loop?layoutLoop(row.channels,audioRate,mix.bpm,row.loop):row.channels);
      const length=Math.max(...sources.map(channels=>channels[0].length));
      const result=[new Float32Array(length),new Float32Array(length)];
      for(const source of sources) for(const [ch,values] of source.entries()) {
        for(let i=0;i<values.length;i++) result[ch][i]+=values[i];
      }
      let peak=1;
      for(const plane of result) for(const value of plane) peak=Math.max(peak,Math.abs(value));
      if(peak>1) for(const plane of result) for(let i=0;i<plane.length;i++) plane[i]/=peak;
      return result;
    };
    for(const node of target.querySelectorAll('[data-mix-remove]')) node.addEventListener('click',()=>{
      tracks.splice(Number(node.dataset.mixRemove),1);this.renderMix(mix);
    });
    const status=target.querySelector('[role=status]');
    target.querySelector('[name="mix-bpm"]')?.addEventListener('change',event=>{
      const bpm=event.target.valueAsNumber;
      if(!Number.isInteger(bpm)||bpm<30||bpm>260||tracks.some(row=>row.loop&&(row.loop.beats*row.loop.loops+row.loop.beatStart)*60/bpm>120)) {
        event.target.value=mix.bpm;status.textContent='Choisis un tempo de 30 à 260 BPM et des boucles d’au maximum deux minutes.';return;
      }
      mix.bpm=bpm;status.textContent='Tempo du mixage · '+bpm+' BPM.';
    });
    target.querySelector('[data-mix-play]')?.addEventListener('click',()=>void this.playChannels(audio(),target).catch(error=>{status.textContent=error.message;}));
    target.querySelector('[data-mix-export]')?.addEventListener('click',async event=>{
      const button=event.currentTarget;
      button.disabled=true;
      try {if(await this.exportChannels(audio(),'Mixage.wav')) status.textContent='Mixage WAV exporté.';}
      catch(error) {status.textContent=error.message;}
      finally {button.disabled=false;}
    });
  }
}
