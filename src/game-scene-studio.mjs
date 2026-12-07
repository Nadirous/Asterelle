import { escapeHtml as e } from './model.mjs';
import { icon } from './icons.mjs';
import { defaultLight, importModel, maxModelBytes, maxObjects, primitives, readScene, sceneForm, sceneLight, sceneNote, sceneObject, scenePlayer, solarLight } from './game-scene.mjs';
import { removeJoint } from './scene-motion.mjs';
import { SceneMotionStudio, motionPanel } from './scene-motion-studio.mjs';
import { SceneWalkStudio, walkPanel } from './scene-walk-studio.mjs';
import { SceneTerrainStudio, terrainPanel } from './scene-terrain-studio.mjs';
import { SceneDisplayStudio, displayPanel } from './scene-display-studio.mjs';
import { SceneEffectsStudio, effectsPanel } from './scene-effects-studio.mjs';
import { SceneMaterialStudio, materialPanel } from './scene-material-studio.mjs';
import './game-scene.css';

const views={orbit:'Perspective',top:'Dessus',front:'Face',side:'Profil',player:'Caméra joueur',dual:'Deux caméras'};
const shapes=Object.fromEntries(Object.entries(primitives).filter(([id])=>id!=='model'));
const locale=new Intl.NumberFormat('fr',{maximumFractionDigits:2});
const axis=['X','Y','Z'];
const number=(name,label,value,min=-200,max=200,step=.05)=>'<label class="field">'+e(label)+
  '<input type="number" name="'+name+'" value="'+e(value)+'" min="'+min+'" max="'+max+'" step="'+step+'" required></label>';
const picker=(name,label,options,selected)=>'<label class="field">'+e(label)+'<select name="'+name+'" aria-label="'+e(label)+'">'+
  Object.entries(options).map(([id,title])=>'<option value="'+e(id)+'"'+(id===selected?' selected':'')+'>'+e(title)+'</option>').join('')+'</select></label>';
const input=(name,label,value='',limit=80)=>'<label class="field">'+e(label)+'<input name="'+name+'" value="'+e(value)+'" maxlength="'+limit+'"></label>';
const description=(name,label,value='',limit=240)=>'<label class="field">'+e(label)+'<textarea name="'+name+'" rows="2" maxlength="'+limit+'">'+e(value)+'</textarea></label>';
const color=(name,label,value)=>'<label class="field scene-color">'+e(label)+'<input type="color" name="'+name+'" value="'+e(value)+'"></label>';
const dimensions=(group,values,min,max,step=.05)=>'<fieldset class="scene-triple"><legend>'+e(group)+'</legend>'+
  axis.map((label,i)=>number('axis'+i,label,values[i],min,max,step)).join('')+'</fieldset>';
const vector=(fields,key)=>axis.map((_,i)=>fields[key+i]);
const positionFields=(label,prefix,point)=>'<fieldset class="scene-triple"><legend>'+e(label)+'</legend>'+
  axis.map((key,i)=>number(prefix+i,key,point[i],-200,200,'any')).join('')+'</fieldset>';
const control=(key,label,symbol='',style='button')=>'<button type="button" class="'+style+'" data-scene-action="'+key+'">'+
  (symbol?icon(symbol):'')+e(label)+'</button>';
const pickerFile='<input id="scene-import-file" type="file" accept=".glb,.gltf" hidden>';

export class GameSceneStudio {
  constructor({root,modal,bridge,show,close,notify,save}) {
    Object.assign(this,{root,modal,bridge,show,close,notify,save});
    this.walk=new SceneWalkStudio(this);
    this.terrain=new SceneTerrainStudio(this);
    this.display=new SceneDisplayStudio(this);
    this.effects=new SceneEffectsStudio(this);
    this.materials=new SceneMaterialStudio(this);
    this.motion=new SceneMotionStudio({root,modal,bridge,show,close,notify,current:scope=>this.current(scope),
      save:(scope,book)=>this.persist(scope,book)});
    root.addEventListener('click',event=>{
      const button=event.target.closest('button[data-scene-action]');
      if(button&&this.scope?.panel.contains(button)) void this.action(button).catch(error=>this.notify(error.message));
    });
    modal.addEventListener('submit',event=>{
      const form=event.target;
      if(!form.matches('[data-scene-editor]')) return;
      event.preventDefault();
      void this.submit(form,event.submitter?.name==='remove').catch(error=>this.notify(error.message));
    });
  }

  unmount() {
    this.motion.unmount();
    this.scope?.viewport?.close();
    this.scope=null;
    this.editing=null;
  }

  current(scope) {return this.scope===scope&&!!scope?.panel.isConnected;}
  item(scope) {return scope.book.objects.find(item=>item.id===scope.selected);}
  node(scope,selector) {return scope.panel.querySelector(selector);}

  render(project,source) {
    const key=JSON.stringify([source.key,source.path]);
    if(this.current(this.scope)&&this.scope.key===key&&this.scope.source.rev===source.rev&&
      this.scope.source.text===source.text&&this.scope.source.blocked===source.blocked) return;
    const back='<button class="text-button project-back" data-action="open-project" data-value="'+e(project.path)+'">'+icon('chevron')+' Revenir au projet</button>';
    let book;
    try {book=readScene(source.text);} catch(error) {
      this.unmount();
      this.root.innerHTML='<section class="game-scene">'+back+'<h1>Scène 3D</h1><p role="alert">'+e(error.message)+'</p>'+
        '<button class="button" data-note="'+e(source.path)+'">Ouvrir la note</button></section>';
      return;
    }
    if(this.current(this.scope)&&this.scope.key===key) {
      const scope=this.scope;
      Object.assign(scope,{source,book});
      this.update(scope);
      if(scope.viewport) void this.refresh(scope);
      return;
    }
    this.unmount();
    this.root.innerHTML='<section class="game-scene">'+back+'<header class="asset-header"><div><h1>Scène 3D</h1><p>'+e(project.title)+'</p></div>'+
      '<div class="field-line">'+control('new','Ajouter un volume','plus','button primary')+control('import','Importer un modèle','download')+pickerFile+'</div></header>'+
      '<div class="scene-layout"><section class="card scene-stage" aria-label="Vue de la scène">'+
      '<div class="field-line">'+picker('scene-view','Vue',views,'orbit')+control('frame','Cadrer','target')+
      '<label class="scene-check"><input type="checkbox" id="scene-spin"> Rotation de l’aperçu</label></div>'+
      '<div class="scene-picture"><canvas role="img" aria-label="Aperçu de la scène 3D"></canvas>'+
      '<div class="scene-camera-labels" hidden><span>Édition</span><span>Joueur</span></div></div>'+
      '<p id="scene-info" class="small-copy" role="status">Ouverture de la scène…</p>'+
      '<details><summary>Coupe et point de vue du joueur</summary><div class="field-line">'+
      picker('scene-cut','Plan de coupe',{'':'Aucun',x:'Coupe X',y:'Coupe Y',z:'Coupe Z'},'')+
      '<label class="field">Position de la coupe<input type="range" min="-30" max="30" step=".1" value="0" name="cut-at"></label>'+
      control('pose','Régler la caméra joueur','settings')+'</div></details>'+motionPanel+walkPanel+terrainPanel+
      '</section><aside class="card scene-tools"><h2>Objets</h2><p class="small-copy">Coche les objets à exporter. Les flèches permettent de parcourir la liste.</p>'+
      '<div id="scene-objects"></div><details id="scene-gallery"><summary>Miniatures des volumes</summary><div id="scene-thumbnails" class="scene-thumbnails"></div>'+
      '<div class="field-line">'+control('gallery-prev','Précédents')+control('gallery-next','Suivants')+'</div></details>'+
      '<div id="scene-item-actions" class="field-line">'+control('edit','Modifier','settings')+
      control('instance','Créer une instance','copy')+control('snap','Accrocher à un objet','link')+control('remove','Retirer','','button ghost')+'</div>'+
      '<div class="field-line">'+control('export','Exporter la sélection en GLB','download')+'</div></aside></div>'+
      '<div class="scene-extras"><section class="card section-stack" aria-labelledby="scene-shape-heading"><h2 id="scene-shape-heading">Poids de la scène</h2>'+
      '<div id="scene-metrics" aria-live="polite"></div>'+control('budget','Régler le budget de triangles','settings')+displayPanel+materialPanel+'</section>'+
      '<section class="card section-stack"><h2>Éclairages</h2><label class="field">Ambiance<select id="scene-light" aria-label="Ambiance"></select></label>'+
      '<div class="field-line">'+control('light','Modifier','settings')+control('new-light','Ajouter une ambiance','plus')+'</div>'+
      '<details id="scene-sun"><summary>Simulation du soleil</summary><div class="field-line">'+number('scene-latitude','Latitude (°)',48,-89,89,'any')+
      number('scene-day','Jour de l’année',172,1,365,1)+'</div><label class="field">Heure solaire'+
      '<input type="range" min="0" max="24" step="0.25" value="12" name="scene-hour"></label><p class="small-copy" id="scene-sun-info"></p></details>'+effectsPanel+'</section>'+
      '<section class="card section-stack"><h2>Notes placées dans la scène</h2><div id="scene-notes"></div>'+control('note','Ajouter une note','plus')+'</section></div></section>';
    const scope={key,project,source,book,panel:this.root.querySelector('.game-scene'),selected:book.objects[0]?.id,
      checked:new Set(),busy:false,ready:false};
    this.scope=scope;
    this.motion.mount(scope);
    scope.panel.addEventListener('change',event=>{
      if(!this.current(scope)) return;
      void this.change(scope,event.target).catch(error=>this.notify(error.message));
    });
    scope.panel.addEventListener('input',event=>{
      if(event.target.name==='cut-at') this.updateCut(scope);
      if(event.target.closest('#scene-sun')) this.updateSun(scope);
    });
    this.node(scope,'#scene-sun').addEventListener('toggle',()=>this.updateSun(scope));
    this.node(scope,'#scene-gallery').addEventListener('toggle',()=>this.updateGallery(scope));
    this.node(scope,'#scene-objects').addEventListener('keydown',event=>{
      if(!['ArrowDown','ArrowUp','Home','End'].includes(event.key)) return;
      const buttons=[...this.node(scope,'#scene-objects').querySelectorAll('button[data-object]')];
      const index=buttons.indexOf(event.target);
      if(index<0) return;
      event.preventDefault();
      const next=event.key==='Home'?0:event.key==='End'?buttons.length-1:
        (index+buttons.length+(event.key==='ArrowDown'?1:-1))%buttons.length;
      buttons[next].click();
      this.node(scope,'#scene-objects').querySelector('[aria-pressed=true]')?.focus();
    });
    this.update(scope);
    void this.openViewport(scope);
  }

  async openViewport(scope) {
    try {
      const {SceneViewport}=await import('./game-scene-view.mjs');
      if(!this.current(scope)) return;
      scope.viewport=new SceneViewport(this.node(scope,'canvas'),{walk:true});
      scope.viewport.display.changed=stats=>{if(scope.viewport.mode!=='dual') this.display.metrics(scope,stats);};
      await this.refresh(scope);
      if(this.current(scope)) scope.viewport.frame();
    } catch {if(this.current(scope)) this.node(scope,'#scene-info').textContent='L’aperçu 3D nécessite WebGL. Tu peux toujours préparer les objets.';}
  }

  async refresh(scope) {
    const mark=Symbol();
    scope.refresh=mark;
    scope.ready=false;
    this.controls(scope);
    const info=this.node(scope,'#scene-info');
    try {
      const stats=await scope.viewport.load(scope.book);
      if(!this.current(scope)||scope.refresh!==mark||!stats) return;
      scope.stats=stats;
      scope.ready=true;
      scope.viewport.select(scope.selected);
      info.textContent=scope.book.objects.length?'Fais glisser la scène pour tourner. Utilise la molette pour zoomer.':'Ajoute un volume ou importe un modèle pour commencer.';
      this.metrics(scope);
      this.updateSun(scope);
      this.updateGallery(scope);
    } catch(error) {
      if(this.current(scope)&&scope.refresh===mark) info.textContent=error.message||'Impossible d’afficher ce modèle.';
    } finally {if(this.current(scope)&&scope.refresh===mark) this.controls(scope);}
  }

  update(scope) {
    const {book}=scope;
    if(!this.item(scope)) scope.selected=book.objects[0]?.id;
    const active=this.node(scope,'#scene-objects');
    const focused=active.contains(document.activeElement)?document.activeElement?.dataset.object:'';
    const ids=new Set(book.objects.map(item=>item.id));
    for(const id of scope.checked) if(!ids.has(id)) scope.checked.delete(id);
    active.innerHTML=book.objects.length?'<ul class="scene-list">'+book.objects.map(row=>
      '<li><button type="button" data-scene-action="select" data-object="'+e(row.id)+'" aria-pressed="'+(row.id===scope.selected)+'">'+e(row.name)+'</button>'+
      '<label title="Inclure dans l’export"><input type="checkbox" data-export-object="'+e(row.id)+'" aria-label="'+
      e('Exporter '+row.name)+'" '+(scope.checked.has(row.id)?'checked':'')+'></label></li>').join('')+'</ul>':'<p class="small-copy">Aucun objet.</p>';
    if(focused) [...active.querySelectorAll('button[data-object]')].find(button=>button.dataset.object===focused)?.focus({preventScroll:true});
    const item=this.item(scope);
    const notes=book.notes.map(note=>'<li><span>'+e(note.body)+'</span><small>'+e(note.point.map(value=>locale.format(value)).join(' · '))+'</small>'+
      '<button class="text-button" type="button" data-scene-action="edit-note" data-note-id="'+e(note.id)+'">Modifier</button></li>');
    this.node(scope,'#scene-notes').innerHTML=(item?.requirement||item?.assumption?'<dl class="scene-brief">'+
      (item.requirement?'<dt>Besoin · '+e(item.name)+'</dt><dd>'+e(item.requirement)+'</dd>':'')+
      (item.assumption?'<dt>Hypothèse · '+e(item.name)+'</dt><dd>'+e(item.assumption)+'</dd>':'')+'</dl>':'')+
      (notes.length?'<ul class="scene-note-list">'+notes.join('')+'</ul>':'<p class="small-copy">Ajoute un repère avec une remarque.</p>');
    this.node(scope,'#scene-light').innerHTML=book.lights.map(light=>'<option value="'+e(light.id)+'"'+
      (light.id===book.light?' selected':'')+'>'+e(light.name)+'</option>').join('');
    scope.viewport?.select(scope.selected);
    this.motion.update(scope);
    this.controls(scope);
    this.metrics(scope);
  }

  controls(scope) {
    const locked=scope.source.blocked||scope.busy;
    const row=!!this.item(scope);
    for(const name of ['new','import','edit','instance','snap','remove','pose','budget','light','new-light','note','export']) {
      const node=this.node(scope,'[data-scene-action="'+name+'"]');
      node.disabled=name==='export'?!scope.ready||!row:name==='snap'?locked||!scope.ready||!row||scope.book.objects.length<2:
        locked||(['edit','remove','instance'].includes(name)&&!row);
    }
    this.node(scope,'#scene-light').disabled=locked;
    if(this.motion.scope===scope) this.motion.availability(scope);
    this.walk.update(scope);
    this.terrain.update(scope);
    this.display.update(scope);
    this.effects.update(scope);
    this.materials.update(scope);
  }

  metrics(scope) {
    const {stats,book}=scope;
    const node=this.node(scope,'#scene-metrics');
    node.innerHTML=stats?'<dl class="scene-figures"><div><dt>Triangles</dt><dd>'+locale.format(stats.triangles)+' / '+
      locale.format(book.budget)+'</dd></div><div><dt>Mémoire graphique estimée</dt><dd>'+locale.format(stats.bytes/1024)+' Ko</dd></div></dl>'+
      (stats.triangles>book.budget?'<p class="asset-warning">Le budget de triangles est dépassé.</p>':'')+
      (stats.copies.length?'<details><summary>Géométries identiques ('+stats.copies.length+')</summary><ul>'+stats.copies.slice(0,20).map(pair=>
        '<li>'+e(pair.join(' et '))+'</li>').join('')+'</ul></details>':''):'<p class="small-copy">Les mesures s’affichent après le chargement.</p>';
  }

  updateCut(scope) {
    const axis=this.node(scope,'[name=scene-cut]').value;
    scope.viewport?.cut(axis,Number(this.node(scope,'[name=cut-at]').value));
  }

  updateSun(scope) {
    if(!scope.viewport) return;
    const panel=this.node(scope,'#scene-sun');
    const base=scope.book.lights.find(item=>item.id===scope.book.light);
    if(!panel.open) {scope.viewport.light(base);return;}
    const get=name=>panel.querySelector('[name=scene-'+name+']').valueAsNumber;
    const lat=get('latitude'),day=get('day'),hour=get('hour');
    if(![lat,day,hour].every(Number.isFinite)||Math.abs(lat)>89||day<1||day>365) return;
    const lens=solarLight(base,lat,day,hour);
    scope.viewport.light(lens);
    const bearing=(lens.azimuth+360)%360;
    this.node(scope,'#scene-sun-info').textContent=locale.format(hour)+' h solaires · Hauteur '+locale.format(lens.height)+
      '° · Direction '+locale.format(bearing)+'° depuis le nord (+Z)';
  }

  updateGallery(scope) {
    const panel=this.node(scope,'#scene-gallery');
    if(!panel.open||!scope.ready) return;
    const size=8,list=scope.book.objects;
    const page=Math.max(0,Math.min(scope.galleryPage||0,Math.ceil(list.length/size)-1));
    scope.galleryPage=page;
    const thumbs=this.node(scope,'#scene-thumbnails');
    const group=list.slice(page*size,(page+1)*size);
    thumbs.innerHTML=group.map(row=>{
      const picture=scope.viewport.thumbnail(row.id);
      return '<button class="button" type="button" data-scene-action="select" data-object="'+e(row.id)+'">'+
        (picture?'<img alt="" src="'+e(picture)+'">':'')+'<span>'+e(row.name)+'</span></button>';
    }).join('')||'<p class="small-copy">Aucun objet.</p>';
    this.node(scope,'[data-scene-action=gallery-prev]').disabled=page===0;
    this.node(scope,'[data-scene-action=gallery-next]').disabled=(page+1)*size>=list.length;
  }

  async change(scope,target) {
    if(target.name==='scene-view'&&scope.viewport) {
      scope.viewport.mode=target.value;
      this.node(scope,'.scene-camera-labels').hidden=target.value!=='dual';
    }
    if(target.id==='scene-spin'&&scope.viewport) scope.viewport.spin=target.checked;
    if(target.name==='scene-cut') this.updateCut(scope);
    if(target.dataset.exportObject) {
      if(target.checked) scope.checked.add(target.dataset.exportObject);
      else scope.checked.delete(target.dataset.exportObject);
    }
    if(target.id==='scene-light') await this.persist(scope,{...scope.book,light:target.value});
    if(target.id==='scene-import-file'&&target.files[0]) {
      const file=target.files[0];
      target.value='';
      if(file.size>maxModelBytes) throw new Error('Choisis un GLB ou glTF avec textures intégrées de 1,5 Mo maximum.');
      const format=file.name.split('.').at(-1).toLowerCase();
      const bytes=new Uint8Array(await file.arrayBuffer());
      const data=importModel(bytes,format);
      const form=sceneForm({id:crypto.randomUUID(),shape:'model',format,data});
      const {makeMesh}=await import('./game-scene-view.mjs');
      const model=await makeMesh(form);
      model.traverse(object=>{
        if(object.isMesh) {
          object.geometry.dispose();
          for(const material of Array.isArray(object.material)?object.material:[object.material]) {
            for(const resource of Object.values(material)) if(resource?.isTexture) resource.dispose();
            material.dispose();
          }
        }
      });
      const object=sceneObject({id:crypto.randomUUID(),form:form.id,name:file.name.replace(/\.[^.]+$/,'')});
      await this.add(scope,object,form);
    }
  }

  async persist(scope,book) {
    if(!this.current(scope)||scope.busy||scope.source.blocked) throw new Error('Rouvre la scène depuis le projet actif avant de l’enregistrer.');
    scope.busy=true;
    this.controls(scope);
    try {await this.save(scope.source,book);}
    finally {scope.busy=false;if(this.current(scope)) this.controls(scope);}
  }

  async add(scope,object,form) {
    if(scope.book.objects.length>=maxObjects) throw new Error('Cette scène contient déjà '+maxObjects+' objets.');
    const book={...scope.book,objects:[...scope.book.objects,object],
      forms:form?[...scope.book.forms,form]:scope.book.forms};
    const previous=scope.selected;
    scope.selected=object.id;
    try {await this.persist(scope,book);}
    catch(error){scope.selected=previous;throw error;}
  }

  editor(scope,kind,id) {
    const item=this.item(scope);
    const book=scope.book;
    let fields,title;
    if(['edit','new'].includes(kind)) {
      const row=kind==='edit'?item:sceneObject({name:'Cube',point:[0,.5,0]});
      if(!row) return;
      const form=book.forms.find(entry=>entry.id===row.form)||sceneForm({});
      title=kind==='edit'?'Modifier le volume':'Ajouter un volume';
      fields=input('name','Nom du volume',row.name)+positionFields('Position','point',row.point)+
        '<div class="field-line">'+number('angle','Rotation (°)',row.angle,-360,360,'any')+number('scale','Échelle',row.scale,.05,20,'any')+'</div>'+
        (form.shape==='model'?'':picker('shape','Forme',shapes,form.shape)+dimensions('Dimensions',form.dimensions,.05,200,'any')+
          '<div class="field-line">'+color('color','Couleur',form.color)+number('sides','Facettes de la colonne',form.sides,3,48,1)+'</div>')+
        (book.objects.filter(object=>object.form===form.id).length>1?'<p class="small-copy">La forme et la couleur sont partagées entre les instances de ce volume.</p>':'')+
        '<details'+(row.requirement||row.assumption?' open':'')+'><summary>Annoter ce volume</summary>'+
        description('requirement','Besoin',row.requirement)+description('assumption','Hypothèse',row.assumption)+'</details>';
      this.editing={scope,kind,row,form};
    } else {
      this.editing={scope,kind};
      if(kind==='budget') {
        title='Budget de triangles';
        fields=number('budget','Nombre de triangles',book.budget,10,5_000_000,1);
      }
      if(kind==='snap'&&item) {
        this.editing.item=item;
        title='Accrocher '+item.name;
        fields=picker('target','Objet de référence',Object.fromEntries(book.objects.filter(row=>row.id!==item.id).map(row=>[row.id,row.name])))+
          picker('mode','Type d’accrochage',{face:'Face à face',vertex:'Sommet à sommet'})+
          picker('side','Côté de l’objet de référence',{'+x':'X positif','-x':'X négatif','+y':'Y positif','-y':'Y négatif','+z':'Z positif','-z':'Z négatif'});
      }
      if(kind==='pose') {
        title='Caméra joueur';
        fields=positionFields('Position de la caméra','point',book.player.point)+number('angle','Orientation (°)',book.player.angle,-360,360,'any');
      }
      if(['light','new-light'].includes(kind)) {
        const light=kind==='light'?book.lights.find(item=>item.id===book.light):{...defaultLight,id:'',name:'Nouvelle ambiance'};
        this.editing.light=light;
        title=light.id?'Modifier l’éclairage':'Ajouter un éclairage';
        fields=input('name','Nom de l’ambiance',light.name,70)+'<div class="field-line">'+color('sky','Couleur du ciel',light.sky)+color('color','Couleur de la lumière',light.color)+'</div>'+
          '<div class="field-line">'+number('power','Intensité de la lumière',light.power,0,8,'any')+number('fill','Lumière ambiante',light.fill,0,5,'any')+'</div>'+
          '<div class="field-line">'+number('azimuth','Direction (°)',light.azimuth,-360,360,'any')+number('height','Hauteur (°)',light.height,-85,85,'any')+'</div>';
      }
      if(['note','edit-note'].includes(kind)) {
        const note=book.notes.find(entry=>entry.id===id)||{point:item?.point??[0,1.5,0]};
        this.editing.note=note;
        title=note.id?'Modifier le repère':'Ajouter une note dans la scène';
        fields=description('body','Remarque',note.body,500)+positionFields('Position du repère','point',note.point);
      }
    }
    this.editing.source=scope.source;
    this.show('game-scene-editor',title,'<form class="section-stack" data-scene-editor>'+fields+
      '<div class="dialog-actions">'+(this.editing.note?.id?'<button class="button ghost" type="submit" name="remove">Retirer la note</button>':'')+
      '<button class="button primary" type="submit">Enregistrer</button></div></form>');
  }

  async submit(form,removeNote) {
    const edit=this.editing;
    if(!edit||!this.current(edit.scope)||edit.scope.source!==edit.source||edit.scope.source.blocked) throw new Error('Rouvre cette scène avant de l’enregistrer.');
    const {scope,kind}=edit;
    const fields=Object.fromEntries(new FormData(form));
    const book={...scope.book};
    if(kind==='remove') {
      book.objects=book.objects.filter(row=>row.id!==edit.item.id);
      const joint=book.motion?.joints.find(row=>row.object===edit.item.id);
      if(joint) book.motion=removeJoint(book.motion,joint.id);
    }
    else if(kind==='new'||kind==='edit') {
      const shape=edit.form.shape==='model'?edit.form:sceneForm({...edit.form,...fields,dimensions:vector(fields,'axis'),
        id:edit.form.id||crypto.randomUUID()});
      const object=sceneObject({...edit.row,...fields,id:edit.row.id||crypto.randomUUID(),form:shape.id,point:vector(fields,'point')});
      if(kind==='new') await this.add(scope,object,shape);
      else {
        book.forms=book.forms.map(row=>row.id===shape.id?shape:row);
        book.objects=book.objects.map(row=>row.id===object.id?object:row);
      }
    } else if(kind==='snap') {
      const point=scope.viewport.snap(edit.item.id,fields.target,fields.side,fields.mode);
      if(point.some(value=>Math.abs(value)>200)) throw new Error('Cet accrochage placerait le volume au-delà de la zone de travail.');
      book.objects=book.objects.map(row=>row.id===edit.item.id?{...row,point}:row);
    } else if(kind==='pose') book.player=scenePlayer({...fields,point:vector(fields,'point')});
    else if(kind==='budget') book.budget=Number(fields.budget);
    else if(kind==='note'||kind==='edit-note') {
      if(!edit.note.id&&book.notes.length>=100) throw new Error('La scène contient déjà 100 notes.');
      if(removeNote&&edit.note.id) book.notes=book.notes.filter(row=>row.id!==edit.note.id);
      else {
        const note=sceneNote({...fields,point:vector(fields,'point'),id:edit.note.id||crypto.randomUUID()});
        book.notes=edit.note.id?book.notes.map(row=>row.id===note.id?note:row):[...book.notes,note];
      }
    } else {
      if(!edit.light.id&&book.lights.length>=20) throw new Error('La scène contient déjà 20 éclairages.');
      const light=sceneLight({...fields,id:edit.light.id||crypto.randomUUID()});
      book.lights=edit.light.id?book.lights.map(row=>row.id===light.id?light:row):[...book.lights,light];
      book.light=light.id;
    }
    if(kind!=='new') await this.persist(scope,book);
    if(this.editing===edit&&form.isConnected) this.close();
    this.notify('Scène enregistrée dans le projet.');
  }

  async action(button) {
    const kind=button.dataset.sceneAction,scope=this.scope;
    const item=this.item(scope);
    if(kind==='select') {
      scope.selected=button.dataset.object;
      this.update(scope);
    } else if(kind==='gallery-prev'||kind==='gallery-next') {
      scope.galleryPage=(scope.galleryPage||0)+(kind==='gallery-next'?1:-1);
      this.updateGallery(scope);
    } else if(kind==='frame') scope.viewport?.frame(item?.id);
    else if(kind==='import') this.node(scope,'#scene-import-file').click();
    else if(kind==='export') {
      const ids=scope.checked.size?[...scope.checked]:item?[item.id]:[];
      if(!scope.viewport||!scope.ready||!ids.length) return;
      const bytes=await scope.viewport.export(ids,true);
      if(this.current(scope)&&await this.bridge.exportFile('glb',ids.length===1?'Objet 3D.glb':'Sélection 3D.glb',new Uint8Array(bytes))) this.notify('Modèle GLB exporté.');
    } else if(kind==='instance'&&item) {
      await this.add(scope,{...item,id:crypto.randomUUID(),name:(item.name+' · instance').slice(0,80),
        point:[Math.min(200,item.point[0]+1.5),item.point[1],item.point[2]]});
    } else if(kind==='remove'&&item) {
      this.editing={scope,kind:'remove',item,source:scope.source};
      this.show('game-scene-remove','Retirer ce volume','<form data-scene-editor><p>Retirer « '+e(item.name)+' » de la scène ?</p>'+
        '<div class="dialog-actions"><button class="button primary" type="submit">Retirer de la scène</button></div></form>');
    } else this.editor(scope,kind,button.dataset.noteId);
  }
}
