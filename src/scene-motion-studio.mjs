import { escapeHtml as e } from './model.mjs';
import { clipFields, freshMotion, jointFields, keyFields, maxClips, maxJoints, receiveMotion, removeJoint, rotationAxes, shareMotion } from './scene-motion.mjs';

const button=(kind,label,id='',type='button')=>'<button class="'+type+'" type="button" data-motion="'+kind+'" data-id="'+e(id)+'">'+e(label)+'</button>';
const input=(name,label,value,attrs='')=>'<label class="field">'+e(label)+'<input name="'+name+'" value="'+e(value)+'" '+attrs+'></label>';
const num=(name,label,value,min,max)=>input(name,label,value,'type="number" step="any" min="'+min+'" max="'+max+'" required');
const vec=(key,label,value,low,high)=>'<fieldset class="scene-triple"><legend>'+e(label)+'</legend>'+
  ['X','Y','Z'].map((axis,i)=>num(key+i,axis,value[i],low,high)).join('')+'</fieldset>';
const select=(key,label,rows,value)=>'<label class="field">'+e(label)+'<select name="'+key+'" aria-label="'+e(label)+'">'+
  Object.entries(rows).map(([id,name])=>'<option value="'+e(id)+'"'+(id===value?' selected':'')+'>'+e(name)+'</option>').join('')+'</select></label>';
const vector=(fields,key)=>[0,1,2].map(index=>fields[key+index]);

export const motionPanel='<details class="scene-motion section-stack"><summary>Animer les pièces</summary>'+
  '<div class="field-line">'+button('split','Séparer les maillages')+button('joint','Régler l’articulation de l’objet')+
  button('new-clip','Nouvelle animation','','button primary')+'</div><div class="motion-content"></div>'+
  '<input type="file" accept=".json,application/json" id="motion-import" hidden></details>';

export class SceneMotionStudio {
  constructor({root,modal,bridge,show,close,notify,current,save}) {
    Object.assign(this,{root,modal,bridge,show,close,notify,current,save});
    root.addEventListener('click',event=>{
      const button=event.target.closest('button[data-motion]');
      const scope=this.scope;
      if(button&&this.current(scope)&&scope.panel.contains(button)) void this.action(scope,button.dataset.motion,button.dataset.id).catch(error=>this.notify(error.message));
    });
    modal.addEventListener('submit',event=>{
      if(!event.target.matches('[data-motion-form]')) return;
      event.preventDefault();
      void this.submit(event.target,event.submitter?.name==='remove').catch(error=>this.notify(error.message));
    });
  }

  mount(scope) {
    this.unmount();
    this.scope=scope;
    const panel=scope.panel.querySelector('.scene-motion');
    panel.addEventListener('input',event=>{
      if(event.target.id==='motion-time') {
        this.stop(scope);
        const clip=this.clip(scope);
        if(clip) scope.viewport?.rigSeek(this.motion(scope),clip,event.target.valueAsNumber);
        this.clock(scope);
      }
    });
    panel.addEventListener('change',event=>{
      const target=event.target;
      if(target.name==='motion-clip') {scope.motionClip=target.value;this.update(scope);}
      if(target.name==='motion-speed'&&scope.motionPlaying) this.play(scope,Number(target.value));
      if(target.id==='motion-import'&&target.files[0]) {
        const file=target.files[0];target.value='';
        void this.import(scope,file).catch(error=>this.notify(error.message));
      }
    });
    panel.addEventListener('toggle',event=>{
      if(event.target===panel&&!panel.open) this.stop(scope,true);
    });
    this.interval=setInterval(()=>this.clock(scope),120);
    this.update(scope);
  }

  unmount() {clearInterval(this.interval);if(this.scope) this.stop(this.scope,true);this.scope=null;}
  motion(scope) {return scope.book.motion||freshMotion();}
  clip(scope) {return this.motion(scope).clips.find(clip=>clip.id===scope.motionClip);}
  panel(scope) {return scope.panel.querySelector('.scene-motion');}

  availability(scope) {
    const panel=this.panel(scope),motion=this.motion(scope),item=scope.book.objects.find(row=>row.id===scope.selected);
    const locked=scope.source.blocked||scope.busy;
    const rigged=motion.joints.some(joint=>joint.object===item?.id);
    const model=item&&item.part===undefined&&scope.book.forms.some(form=>form.id===item.form&&form.shape==='model');
    panel.querySelector('[data-motion=split]').disabled=locked||!scope.ready||!model||rigged||scope.viewport.rigParts(item.id).length<2;
    panel.querySelector('[data-motion=joint]').disabled=locked||!item||!rigged&&motion.joints.length>=maxJoints;
    panel.querySelector('[data-motion=new-clip]').disabled=locked||!motion.joints.length||motion.clips.length>=maxClips;
    for(const node of panel.querySelectorAll('[data-motion=play],[data-motion=export]')) node.disabled=!scope.ready||!this.clip(scope)?.keys.length;
  }

  update(scope) {
    if(this.scope!==scope) return;
    this.stop(scope,true);
    const motion=this.motion(scope);
    if(!this.clip(scope)) scope.motionClip=motion.clips[0]?.id||'';
    const clip=this.clip(scope),target=this.panel(scope).querySelector('.motion-content');
    const parts=motion.joints.length?'<ul class="motion-joints">'+motion.joints.map(joint=>
      '<li><span>'+e(joint.name)+'</span><small>'+e(rotationAxes[joint.axis]+(joint.axis==='free'?'':' · '+joint.low+'° à '+joint.high+'°'))+
      '</small>'+button('edit-joint','Modifier '+joint.name,joint.id,'text-button')+'</li>').join('')+'</ul>':
      '<p class="small-copy">Choisis un objet, puis place son point de rotation.</p>';
    const clips=clip?'<div class="field-line">'+select('motion-clip','Animation',Object.fromEntries(motion.clips.map(row=>[row.id,row.name])),clip.id)+
      button('edit-clip','Modifier l’animation')+button('pose','Ajouter une pose','','button primary')+'</div>'+
      '<div class="motion-track"><label class="field">Position dans l’animation<input id="motion-time" type="range" min="0" max="'+clip.duration+'" value="0" step=".001"></label>'+
      '<output id="motion-clock" for="motion-time">0.00 s</output></div><div class="field-line">'+button('play','Lire l’animation')+
      select('motion-speed','Vitesse',{'0.25':'Quart de vitesse','0.5':'Demi-vitesse','1':'Normale'},'1')+
      button('export','Exporter le GLB animé')+button('share','Exporter les poses')+'</div>'+
      (clip.keys.length?'<ul class="motion-keys">'+clip.keys.map((key,index)=>'<li>'+button('seek',key.time+' s · '+(
        motion.joints.find(joint=>joint.id===key.joint)?.name||''),String(index),'text-button')+button('edit-key','Modifier',String(index))+'</li>').join('')+'</ul>':
        '<p class="small-copy">Ajoute des poses aux moments à animer.</p>'):'';
    target.innerHTML=parts+clips+(motion.joints.length?button('import','Importer des poses','','text-button'):'');
    this.availability(scope);
  }

  clock(scope) {
    if(!this.current(scope)||this.scope!==scope) return;
    const output=this.panel(scope).querySelector('#motion-clock');
    const slider=this.panel(scope).querySelector('#motion-time');
    if(!output||!slider) return;
    const time=scope.viewport?.motionAction?.time??slider.valueAsNumber??0;
    slider.value=time;
    output.value=time.toFixed(2)+' s';
  }

  stop(scope,reset=false) {
    if(reset) scope.viewport?.clearRig();
    else if(scope.viewport?.motionMixer) scope.viewport.motionMixer.timeScale=0;
    scope.motionPlaying=false;
    const button=this.panel(scope)?.querySelector('[data-motion=play]');
    if(button) button.textContent='Lire l’animation';
  }

  play(scope,speed) {
    const clip=this.clip(scope);
    if(!clip||!scope.ready) return;
    scope.viewport.rigPlay(this.motion(scope),clip,speed);
    scope.motionPlaying=true;
    this.panel(scope).querySelector('[data-motion=play]').textContent='Mettre l’animation en pause';
  }

  async import(scope,file) {
    if(file.size>300_000||scope.source.blocked) throw new Error('Choisis un fichier de poses Asterelle de moins de 300 Ko.');
    const revision=scope.source;
    const data=JSON.parse(await file.text());
    if(!this.current(scope)||scope.source!==revision) throw new Error('La scène a changé. Réessaie depuis l’animation active.');
    const motion=receiveMotion(data,this.motion(scope),()=>crypto.randomUUID());
    scope.motionClip=motion.clips.at(-1).id;
    await this.save(scope,{...scope.book,motion});
    this.notify('Poses importées dans l’animation.');
  }

  async action(scope,kind,id) {
    const motion=this.motion(scope),clip=this.clip(scope),panel=this.panel(scope);
    const selected=scope.book.objects.find(row=>row.id===scope.selected);
    if(kind==='play') {
      if(scope.motionPlaying) this.stop(scope);
      else this.play(scope,Number(panel.querySelector('[name=motion-speed]').value));
      return;
    }
    if(kind==='seek'&&clip?.keys[Number(id)]) {
      this.stop(scope);
      scope.viewport?.rigSeek(motion,clip,clip.keys[Number(id)].time);
      this.clock(scope);return;
    }
    if(kind==='export'&&clip?.keys.length&&scope.ready) {
      const bytes=await scope.viewport.exportRig(motion,clip);
      if(this.current(scope)&&await this.bridge.exportFile('glb',clip.name+'.glb',new Uint8Array(bytes))) this.notify('Animation GLB exportée.');
      return;
    }
    if(kind==='share'&&clip?.keys.length) {
      const bytes=new TextEncoder().encode(JSON.stringify(shareMotion(motion,clip),null,2));
      if(await this.bridge.exportFile('json',clip.name+'.json',bytes)) this.notify('Fichier de poses exporté.');
      return;
    }
    if(scope.source.blocked||scope.busy) return;
    if(kind==='import') {panel.querySelector('#motion-import').click();return;}
    if(kind==='split'&&selected&&scope.ready) {
      const parts=scope.viewport.rigParts(selected.id);
      if(parts.length<2) return;
      if(scope.book.objects.length-1+parts.length>180) throw new Error('La séparation dépasserait la limite de volumes de la scène.');
      const pieces=parts.map(part=>({...selected,id:crypto.randomUUID(),name:part.name.slice(0,80),part:part.path}));
      scope.selected=pieces[0].id;
      await this.save(scope,{...scope.book,objects:scope.book.objects.flatMap(row=>row.id===selected.id?pieces:[row])});
      this.notify('Les maillages sont maintenant des pièces distinctes.');
      return;
    }
    this.editor(scope,kind,id);
  }

  editor(scope,kind,id) {
    const {book}=scope,motion=this.motion(scope),clip=this.clip(scope);
    const item=book.objects.find(row=>row.id===scope.selected);
    let title,body,row,oldIndex;
    if(kind==='joint'||kind==='edit-joint') {
      row=motion.joints.find(joint=>kind==='joint'?joint.object===item?.id:joint.id===id);
      if(!item&&!row) return;
      const suitable=Object.fromEntries(motion.joints.filter(joint=>joint.id!==row?.id).map(joint=>[joint.id,joint.name]));
      title='Régler l’articulation';
      body=input('name','Nom de l’articulation',row?.name||item.name,'maxlength="60" required')+
        select('parent','Articulation parente',{'':'Aucune',...suitable},row?.parent||'')+
        vec('pivot','Point de rotation',row?.pivot||item.point,-300,300)+select('axis','Axe autorisé',rotationAxes,row?.axis||'free')+
        '<div class="field-line">'+num('low','Angle minimum (°)',row?.low??-90,-180,0)+num('high','Angle maximum (°)',row?.high??90,0,180)+'</div>';
    } else if(kind==='new-clip'||kind==='edit-clip') {
      row=kind==='edit-clip'?clip:null;
      title=row?'Modifier l’animation':'Nouvelle animation';
      body=input('name','Nom de l’animation',row?.name||'','maxlength="70" required')+num('duration','Durée en secondes',row?.duration??2,.1,60);
    } else if(clip&&(kind==='pose'||kind==='edit-key')) {
      oldIndex=kind==='edit-key'?Number(id):-1;
      row=clip.keys[oldIndex];
      title=row?'Modifier la pose':'Ajouter une pose';
      body=select('joint','Articulation',Object.fromEntries(motion.joints.map(joint=>[joint.id,joint.name])),row?.joint||'')+
        num('time','Temps de la pose (s)',row?.time??Math.min(clip.duration,Number(this.panel(scope).querySelector('#motion-time').value)),0,clip.duration)+
        vec('rotation','Angles de la pose (°)',row?.rotation||[0,0,0],-180,180);
    }
    if(!body) return;
    this.editing={scope,source:scope.source,kind,row,clip,oldIndex,item};
    this.show('scene-motion-editor',title,'<form class="section-stack" data-motion-form>'+body+
      '<div class="dialog-actions">'+(row?'<button class="button ghost" name="remove" type="submit" formnovalidate>Retirer</button>':'')+
      '<button class="button primary" type="submit">Enregistrer</button></div></form>');
  }

  async submit(form,remove) {
    const context=this.editing;
    if(!context||!this.current(context.scope)||context.source!==context.scope.source||context.scope.source.blocked) {
      throw new Error('Rouvre cette animation depuis la scène active.');
    }
    const {scope,kind,row,clip,item,oldIndex}=context;
    const fields=Object.fromEntries(new FormData(form)),motion=this.motion(scope);
    let next;
    if(kind==='joint'||kind==='edit-joint') {
      if(remove&&row) next=removeJoint(motion,row.id);
      else {
        const joint=jointFields({...fields,pivot:vector(fields,'pivot'),id:row?.id||crypto.randomUUID(),object:row?.object||item.id});
        next={...motion,joints:row?motion.joints.map(item=>item.id===row.id?joint:item):[...motion.joints,joint]};
      }
    } else if(kind==='new-clip'||kind==='edit-clip') {
      if(remove&&row) next={...motion,clips:motion.clips.filter(item=>item.id!==row.id)};
      else {
        const newClip=clipFields({...fields,id:row?.id||crypto.randomUUID(),keys:row?.keys||[]});
        next={...motion,clips:row?motion.clips.map(item=>item.id===row.id?newClip:item):[...motion.clips,newClip]};
        scope.motionClip=newClip.id;
      }
    } else {
      const keys=clip.keys.filter((_,index)=>index!==oldIndex);
      if(!remove) keys.push(keyFields({...fields,rotation:vector(fields,'rotation')},clip.duration));
      const newClip=clipFields({...clip,keys});
      next={...motion,clips:motion.clips.map(item=>item.id===clip.id?newClip:item)};
    }
    await this.save(scope,{...scope.book,motion:next});
    if(form.isConnected&&this.editing===context) this.close();
    this.notify('Animation enregistrée dans le projet.');
  }
}
