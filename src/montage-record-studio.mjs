import { escapeHtml as e } from './model.mjs';
import { timeLabel } from './montage.mjs';

export class MontageRecordStudio {
  constructor(studio) {
    this.studio=studio;
    this.modal=studio.modal;
    this.modal.addEventListener('close',()=>this.release());
  }

  release() {
    this.visit=null;
    this.finish(true);
  }

  finish(discard=false) {
    const session=this.session;
    if(!session) return;
    if(discard) this.session=null;
    clearInterval(session.clock);
    for(const lane of session.lanes) {
      if(lane.recorder.state!=='inactive') lane.recorder.stop();
      if(discard) lane.stream.getTracks().forEach(track=>track.stop());
    }
  }

  open(scope) {
    this.release();
    if(!navigator.mediaDevices?.getUserMedia||!globalThis.MediaRecorder) throw new Error('Cet appareil ne peut pas enregistrer les micros depuis cette vue.');
    this.studio.show('montage-record','Enregistrer des pistes','<div class="section-stack" data-capture-pistes>'+
      '<p class="small-copy">Choisis le micro de la voix et les autres entrées que tu veux enregistrer séparément.</p>'+
      '<div class="field-line"><button class="button" type="button" data-load-mics>Afficher les micros</button>'+
      '<button class="button primary" type="button" data-start-mics disabled>Enregistrer les pistes</button>'+
      '<button class="button" type="button" data-stop-mics hidden>Terminer la prise</button></div>'+
      '<div class="field-line" data-capture-devices></div><p role="status" class="small-copy"></p><div data-capture-results></div></div>');
    const target=this.modal.querySelector('[data-capture-pistes]'),status=target.querySelector('[role=status]'),devices=target.querySelector('[data-capture-devices]');
    const start=target.querySelector('[data-start-mics]'),stop=target.querySelector('[data-stop-mics]'),load=target.querySelector('[data-load-mics]');
    const visit={scope,target,status,devices,start,stop,load};
    this.visit=visit;
    load.addEventListener('click',async()=>{
      load.disabled=true;
      try {
        const sample=await navigator.mediaDevices.getUserMedia({video:false,audio:true});
        sample.getTracks().forEach(track=>track.stop());
        const inputs=(await navigator.mediaDevices.enumerateDevices()).filter(row=>row.kind==='audioinput'&&row.deviceId!=='default'&&row.deviceId!=='communications');
        if(this.visit!==visit) return;
        const list=inputs.length?inputs:[{deviceId:'',label:'Micro par défaut'}];
        devices.replaceChildren(...list.map((row,index)=>{
          const label=document.createElement('label');
          label.className='scene-check';
          const box=document.createElement('input');
          box.type='checkbox';box.value=row.deviceId;box.checked=index===0;
          box.dataset.label=row.label||'Micro '+(index+1);
          label.append(box,' '+box.dataset.label);
          return label;
        }));
        start.disabled=false;
        status.textContent='Sélectionne jusqu’à trois entrées.';
      } catch {if(this.visit===visit) status.textContent='Le micro n’est pas accessible. Vérifie l’autorisation audio de cet appareil.';}
      finally {if(this.visit===visit) load.disabled=false;}
    });
    start.addEventListener('click',()=>void this.record(visit));
    stop.addEventListener('click',()=>this.finish());
  }

  async record(visit) {
    if(this.session||this.visit!==visit) return;
    const {target,status,devices,start,stop,load}=visit;
    const chosen=[...devices.querySelectorAll('input:checked')];
    if(!chosen.length||chosen.length>3) {status.textContent='Sélectionne une à trois entrées.';return;}
    start.disabled=true;load.disabled=true;
    const opened=await Promise.allSettled(chosen.map(node=>navigator.mediaDevices.getUserMedia({
      audio:node.value?{deviceId:{exact:node.value}}:true,video:false,
    })));
    const streams=opened.filter(result=>result.status==='fulfilled').map(result=>result.value);
    const cleanup=()=>streams.forEach(stream=>stream.getTracks().forEach(track=>track.stop()));
    if(this.visit!==visit) {cleanup();return;}
    if(streams.length!==chosen.length) {
      cleanup();status.textContent='Une des entrées n’a pas pu être ouverte. Choisis une autre combinaison.';
      start.disabled=false;load.disabled=false;return;
    }
    const session={lanes:[],clock:null};
    const results=target.querySelector('[data-capture-results]');
    const outputs=target.ownerDocument.createElement('ol');
    outputs.className='montage-list';
    results.replaceChildren(outputs);
    this.session=session;
    try {
      const type=['audio/webm;codecs=opus','audio/webm'].find(candidate=>MediaRecorder.isTypeSupported(candidate));
      if(!type) throw new Error('Le format d’enregistrement audio WebM est indisponible.');
      session.lanes=streams.map((stream,index)=>{
        const recorder=new MediaRecorder(stream,{mimeType:type});
        const lane={recorder,stream,blocks:[],name:chosen[index].dataset.label};
        recorder.addEventListener('dataavailable',event=>{if(event.data.size) lane.blocks.push(event.data);});
        recorder.addEventListener('error',()=>{
          status.textContent='Une entrée audio a interrompu la prise.';
          this.finish();
        },{once:true});
        recorder.addEventListener('stop',()=>{
          stream.getTracks().forEach(track=>track.stop());
          lane.done=true;
          if(this.visit===visit&&this.session===session&&lane.blocks.length) this.renderTrack(lane,index,outputs,status);
          if(session.lanes.every(row=>row.done)&&this.session===session) {
            this.session=null;
            stop.hidden=true;start.disabled=false;load.disabled=false;
            status.textContent='Prise terminée. Chaque entrée peut être exportée séparément.';
          }
        },{once:true});
        return lane;
      });
      const began=performance.now();
      for(const lane of session.lanes) lane.recorder.start(350);
      stop.hidden=false;
      status.textContent='Enregistrement · '+timeLabel(0);
      session.clock=setInterval(()=>{
        const elapsed=Math.round(performance.now()-began);
        status.textContent='Enregistrement · '+timeLabel(elapsed);
        if(elapsed>=300_000) this.finish();
      },250);
    } catch(error) {
      this.finish(true);cleanup();
      start.disabled=false;load.disabled=false;
      status.textContent=error.message;
    }
  }

  renderTrack(lane,index,target,status) {
    const row=document.createElement('li');
    row.innerHTML='<strong>Piste '+(index+1)+' · '+e(lane.name)+'</strong><button class="button" type="button">Exporter la piste '+(index+1)+'</button>';
    target.append(row);
    row.querySelector('button').addEventListener('click',async event=>{
      const button=event.currentTarget;
      button.disabled=true;
      try {
        const audio=new Blob(lane.blocks,{type:'audio/webm'});
        if(await this.studio.bridge.exportFile('webm','Prise audio - piste '+(index+1)+'.webm',new Uint8Array(await audio.arrayBuffer()))) {
          status.textContent='Piste '+(index+1)+' exportée.';
        }
      } catch(error) {status.textContent=error.message;}
      finally {button.disabled=false;}
    });
  }
}
