import { escapeHtml as e } from './model.mjs';
import { defaultWalk, sceneWalk } from './scene-walk.mjs';

const button=(kind,label)=>'<button type="button" class="button" data-walk="'+kind+'">'+e(label)+'</button>';
const number=(label,name,value,min,max)=>'<label class="field">'+e(label)+'<input type="number" step="any" name="'+name+'" value="'+value+
  '" min="'+min+'" max="'+max+'" required></label>';
const locale=new Intl.NumberFormat('fr',{maximumFractionDigits:2});

export const walkPanel='<details class="scene-walk"><summary>Tester le déplacement</summary><div class="field-line">'+
  button('first','Marcher dans la scène')+button('third','Suivre le personnage')+button('stop','Revenir à l’édition')+
  button('settings','Régler le déplacement')+button('physics','Régler la gravité et les surfaces')+button('trigger','Ajouter un déclencheur')+'</div>'+
  '<p class="small-copy" data-walk-help hidden>Avance avec Z, Q, S, D ou les flèches. Fais glisser la vue pour regarder autour de toi. Échap quitte l’essai.</p>'+
  '<p class="small-copy" data-walk-current></p><p class="small-copy" role="status" data-walk-trigger></p>'+
  '<p class="small-copy" data-walk-physics></p>'+
  '<div class="field-line">'+button('left','Tourner à gauche')+button('right','Tourner à droite')+button('step','Avancer')+
  button('record','Enregistrer le trajet')+button('finish','Arrêter le trajet')+button('export','Exporter le trajet JSON')+'</div>'+
  '<details><summary>Navigation et confort</summary><form data-walk-route class="field-line">'+
  number('Destination X','x',0,-200,200)+number('Destination Z','z',0,-200,200)+
  '<button class="button" type="submit">Calculer un chemin</button></form><p data-walk-route-result class="small-copy" role="status"></p></details>'+
  '<details><summary>Contrôler la direction du regard</summary><div class="field-line">'+button('gaze','Vérifier les repères visibles')+
  '</div><div data-walk-gaze></div></details><div data-walk-zones></div></details>';

export class SceneWalkStudio {
  constructor(studio) {
    this.studio=studio;
    this.modal=studio.modal;
    studio.root.addEventListener('click',event=>{
      const control=event.target.closest('button[data-walk]');
      const scope=studio.scope;
      if(!control||!scope?.panel.contains(control)) return;
      void this.action(scope,control.dataset.walk,control.dataset.zone).catch(error=>studio.notify(error.message));
    });
    studio.root.addEventListener('submit',event=>{
      if(!event.target.matches('[data-walk-route]')) return;
      event.preventDefault();
      const scope=studio.scope;
      if(!scope?.ready||!scope.viewport?.walk) return;
      const fields=Object.fromEntries(new FormData(event.target)),status=scope.panel.querySelector('[data-walk-route-result]');
      try {
        const {path,easy}=scope.viewport.walk.navigate(Number(fields.x),Number(fields.z));
        if(!path.length) status.textContent='Aucun passage praticable. Déplace la destination hors des volumes.';
        else {
          const length=path.slice(1).reduce((sum,point,i)=>sum+Math.hypot(point[0]-path[i][0],point[1]-path[i][1]),0);
          status.textContent='Chemin praticable · '+locale.format(length)+' m. '+(easy.length?
            'Un trajet reste accessible avec la largeur de confort choisie.':'Passage étroit sur le trajet ou autour de la destination.');
        }
      } catch(error) {status.textContent=error.message;}
    });
  }

  update(scope) {
    const panel=scope.panel.querySelector('.scene-walk'),walk=scope.viewport?.walk;
    const playing=!!walk?.playing,recording=!!walk?.recording;
    for(const node of panel.querySelectorAll('button[data-walk]')) {
      const kind=node.dataset.walk;
      node.disabled=!scope.ready||(['settings','trigger','physics'].includes(kind)&&(scope.source.blocked||scope.busy))||
        kind==='trigger'&&!scope.book.objects.length;
      node.hidden=kind==='stop'&&!playing||['left','right','step','record','finish'].includes(kind)&&!playing||
        kind==='finish'&&!recording||kind==='record'&&recording||kind==='export'&&!walk?.trace?.length;
    }
    const zones=scope.book.walk?.triggers||[];
    const list=panel.querySelector('[data-walk-zones]');
    const html=zones.length?'<h3>Volumes déclencheurs</h3><ul class="scene-note-list">'+zones.map(row=>
      '<li><span>'+e(scope.book.objects.find(object=>object.id===row.object)?.name||'Volume')+' · '+e(row.message)+'</span>'+
      '<button class="text-button" type="button" data-walk="trigger" data-zone="'+e(row.object)+'">Modifier</button></li>').join('')+'</ul>':'';
    if(list.dataset.markup!==html){list.dataset.markup=html;list.innerHTML=html;}
    panel.querySelector('[data-walk-help]').hidden=!playing;
    panel.querySelector('[data-walk-route] button').disabled=!scope.ready;
    const current=panel.querySelector('[data-walk-current]');
    const status=playing?'Position '+walk.position.toArray().map(value=>locale.format(value)).join(' · ')+
      ' · Yeux à '+locale.format(walk.config.eye)+' m'+(walk.mode==='third'?' · Distance de caméra '+locale.format(walk.cameraDistance)+' m':'')+
      (recording?' · Enregistrement du trajet':''):'';
    if(current.textContent!==status) current.textContent=status;
    const trigger=panel.querySelector('[data-walk-trigger]'),message=playing?(walk.trigger||''):'';
    if(trigger.textContent!==message) trigger.textContent=message;
    const physics=panel.querySelector('[data-walk-physics]');
    const moved=playing&&walk.config.surfaces?walk.boxes.filter(row=>walk.config.surfaces.movable.includes(row.id)&&
      row.object.position.distanceTo(row.home)>.015).slice(0,4):[];
    const positions=moved.map(row=>row.object.name+' · '+locale.format(row.object.position.distanceTo(row.home))+' m parcourus').join(' / ');
    if(physics.textContent!==positions) physics.textContent=positions;
  }

  async action(scope,kind,id) {
    const walk=scope.viewport?.walk;
    if(!walk||!scope.ready) return;
    if(kind==='first'||kind==='third') walk.start(kind,()=>{if(this.studio.current(scope)) this.update(scope);});
    if(kind==='stop') {if(walk.recording) walk.endTrace();walk.stop();}
    if(kind==='left'||kind==='right') walk.yaw+=(kind==='left'?1:-1)*.18*walk.config.sensitivity;
    if(kind==='step') walk.walk([0,-1],.22);
    if(['settings','trigger','physics'].includes(kind)) this.editor(scope,kind,id);
    if(kind==='record') walk.record();
    if(kind==='finish') walk.endTrace();
    if(kind==='export'&&walk.trace?.length) {
      const content=JSON.stringify({version:1,project:scope.project.title,samples:walk.trace},null,2);
      if(await this.studio.bridge.exportFile('json','Trajet de la scène.json',new TextEncoder().encode(content))) this.studio.notify('Trajet exporté.');
    }
    if(kind==='gaze') {
      const rows=walk.gaze();
      scope.panel.querySelector('[data-walk-gaze]').innerHTML=rows.length?'<ul class="scene-note-list">'+rows.map(row=>
        '<li><span>'+e(row.body)+'</span><small>'+row.degrees+'° hors du centre · '+locale.format(row.distance)+' m · '+
        (row.blocked?'Masqué par un volume':row.degrees>34?'En dehors du regard':'Dans le champ')+'</small></li>').join('')+'</ul>':
        '<p class="small-copy">Ajoute des notes repères dans la scène pour vérifier leur visibilité.</p>';
    }
    this.update(scope);
  }

  editor(scope,kind,id) {
    if(scope.source.blocked||scope.busy) return;
    const current=scope.book.walk||defaultWalk,original=scope.source.rev;
    const trigger=current.triggers.find(row=>row.object===id);
    const surface=current.surfaces||{gravity:9.81,flat:.85,slope:.46,slide:25,push:.5,movable:[]};
    const physics='<div class="scene-triple">'+number('Gravité (m/s²)','gravity',surface.gravity,1,24)+
      number('Adhérence du sol','flat',surface.flat,.08,2)+number('Adhérence en pente','slope',surface.slope,.05,2)+
      number('Inclinaison qui fait glisser (°)','slide',surface.slide,5,75)+number('Facilité à pousser les volumes','push',surface.push,.15,1)+'</div>'+
      '<fieldset><legend>Volumes mobiles pendant le test</legend>'+scope.book.objects.map(row=>
        '<label class="scene-check"><input type="checkbox" name="movable" value="'+e(row.id)+'"'+(surface.movable.includes(row.id)?' checked':'')+'> '+e(row.name)+'</label>').join('')+'</fieldset>';
    const fields=kind==='physics'?physics:kind==='settings'?'<div class="scene-triple">'+
      number('Hauteur des yeux (m)','eye',current.eye,.6,3)+number('Rayon du personnage (m)','radius',current.radius,.16,1.3)+
      number('Marge de confort (m)','comfort',current.comfort,.25,2.4)+number('Vitesse (m/s)','speed',current.speed,.4,9)+
      number('Sensibilité du regard','sensitivity',current.sensitivity,.2,3)+number('Distance de la caméra (m)','distance',current.distance,1.3,9)+'</div>':
      '<p class="small-copy">Le volume choisi laisse passer le personnage et affiche le message à l’entrée.</p>'+
      '<label class="field">Volume déclencheur<select name="object" aria-label="Volume déclencheur">'+scope.book.objects.map(object=>
        '<option value="'+e(object.id)+'"'+((trigger?.object??scope.selected)===object.id?' selected':'')+'>'+e(object.name)+'</option>').join('')+
      '</select></label><label class="field">Message à l’entrée<input name="message" maxlength="160" required value="'+e(trigger?.message||'')+'"></label>';
    this.studio.show('scene-walk-edit',{settings:'Déplacement du personnage',trigger:'Volume déclencheur',physics:'Gravité et surfaces'}[kind],
      '<form class="section-stack" data-scene-walk-form>'+fields+'<p class="small-copy" role="status"></p><div class="dialog-actions">'+
      (trigger||kind==='physics'&&current.surfaces?'<button name="remove" class="button ghost" type="submit" formnovalidate>'+
        (kind==='physics'?'Désactiver les réglages physiques':'Retirer le déclencheur')+'</button>':'')+
      '<button class="button primary" type="submit">Enregistrer</button></div></form>');
    const form=this.modal.querySelector('[data-scene-walk-form]');
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      const submit=event.submitter;
      if(submit.disabled) return;
      submit.disabled=true;
      try {
        if(!this.studio.current(scope)||scope.source.rev!==original) throw new Error('La scène a changé. Rouvre les réglages.');
        const values=new FormData(form),data=Object.fromEntries(values);
        const next={...current};
        if(kind==='settings') Object.assign(next,data);
        if(kind==='trigger') next.triggers=current.triggers.filter(row=>row.object!==id&&row.object!==data.object);
        if(kind==='trigger'&&submit.name!=='remove') next.triggers.push({object:data.object,message:data.message});
        if(kind==='physics'&&submit.name==='remove') delete next.surfaces;
        if(kind==='physics'&&submit.name!=='remove') next.surfaces={...data,movable:values.getAll('movable')};
        await this.studio.persist(scope,{...scope.book,walk:sceneWalk(next,scope.book.objects)});
        if(form.isConnected) this.studio.close();
      } catch(error) {form.querySelector('[role=status]').textContent=error.message;}
      finally {submit.disabled=false;}
    });
  }
}
