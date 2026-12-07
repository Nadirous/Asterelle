import { escapeHtml } from './model.mjs';
import { icon } from './icons.mjs';
import { store } from './storage.mjs';
import { addEdit, blendNames, brushNames, color, drawingState, editLabel, smoothPoint } from './drawing.mjs';
import { DrawingRenderer } from './drawing-render.mjs';
import { drawingPng } from './drawing-png.mjs';
import { DrawingColorStudio } from './drawing-color-studio.mjs';
import { DrawingReferenceStudio } from './drawing-reference.mjs';
import { DrawingGestures } from './drawing-gestures.mjs';
import './drawing-studio.css';

const e=escapeHtml;
const starterColors=['#25243a','#f0b495','#f5e6ca','#83a99b','#b490c5','#6b7baa'];
const options=values=>Object.entries(values).map(([id,name])=>'<option value="'+e(id)+'">'+e(name)+'</option>').join('');
const button=(action,label,symbol='',style='button')=>
  '<button class="'+style+'" data-drawing-action="'+action+'" type="button">'+(symbol?icon(symbol):'')+e(label)+'</button>';
const slider=(id,label,min,max,value)=>'<label class="field">'+e(label)+'<input type="range" id="'+id+'" min="'+min+'" max="'+max+'" value="'+value+'"></label>';
const field=(id,name,control)=>'<div class="field"><label for="'+id+'">'+e(name)+'</label>'+control+'</div>';
const select=(id,name,values)=>field(id,name,'<select id="'+id+'">'+options(values)+'</select>');
const input=(id,name,attributes)=>field(id,name,'<input id="'+id+'" '+attributes+'>');

export class DrawingStudio {
  constructor({root,show,close,save,exportImage,exportAsset,notify}){
    Object.assign(this,{root,show,close,save,exportImage,notify});
    this.records=[];
    this.path='';
    this.renderer=new DrawingRenderer();
    this.comparisonRenderer=new DrawingRenderer();
    this.colorStudio=new DrawingColorStudio(this,{exportAsset});
    this.referenceStudio=new DrawingReferenceStudio(this,{exportAsset});
    this.gestures=new DrawingGestures(this);
    const saved=store.read('drawing-colors',[]);
    this.colors=Array.isArray(saved)?saved.filter(color):[];
    this.frame=0;
  }

  mount(project){
    this.projectPath=project.path;
    this.root.innerHTML='<div class="drawing-studio"><header class="drawing-heading"><div>'+
      '<button class="text-button project-back" data-action="open-project" data-value="'+e(project.path)+'">'+icon('chevron')+' Revenir au projet</button>'+
      '<h1>Dessin</h1><p>'+e(project.title)+'</p></div><div class="field-line">'+
      '<button class="button primary" type="button" data-action="new-drawing">'+icon('plus')+' Nouvelle toile</button>'+
      button('references','Références et formats','book')+
      button('export','Exporter en PNG','download')+'</div></header>'+
      '<div class="drawing-pick"><label for="drawing-choice">Toile</label><select class="control" id="drawing-choice"></select>'+
      '<span id="drawing-dimensions" class="muted"></span></div>'+
      '<p class="drawing-empty" id="drawing-empty"></p>'+
      '<div id="drawing-layout" class="drawing-layout"><aside class="card drawing-tools" aria-label="Outils de dessin">'+
      select('drawing-tool','Outil',{brush:'Pinceau',erase:'Gomme',lasso:'Lasso'})+
      select('drawing-brush','Brosse',brushNames)+
      input('drawing-color','Couleur','type="color" value="#25243a"')+
      '<div id="drawing-palette" class="drawing-palette" aria-label="Couleurs"></div>'+
      button('swatch','Garder la couleur','plus','text-button')+
      button('colors','Atelier des couleurs','panel')+
      slider('drawing-size','Taille de la brosse',1,180,14)+slider('drawing-stroke-opacity','Opacité de la brosse',1,100,100)+
      slider('drawing-smooth','Stabilisation du trait',0,95,0)+
      button('pen-settings','Préréglages du stylet')+
      '<details><summary>Sélection et maillage</summary><p class="small-copy">Choisis Lasso puis trace le contour de la zone.</p><div class="field-line">'+
      button('clear-selection','Retirer la sélection')+button('mirror-x','Copier en miroir horizontal')+button('mirror-y','Copier en miroir vertical')+'</div>'+
      slider('drawing-mesh-x','Centre du maillage horizontal (%)',10,90,50)+slider('drawing-mesh-y','Centre du maillage vertical (%)',10,90,50)+
      button('mesh','Appliquer le maillage')+'</details>'+
      '<details><summary>Repères</summary>'+
      select('drawing-symmetry','Symétrie',{none:'Aucune',vertical:'Axe vertical',horizontal:'Axe horizontal'})+
      '<div id="drawing-axis-row" hidden>'+slider('drawing-axis','Position de l’axe',0,100,50)+'</div>'+
      '<div class="field-line">'+input('drawing-columns','Colonnes','type="number" min="0" max="40" value="0"')+
      input('drawing-rows','Lignes','type="number" min="0" max="40" value="0"')+'</div>'+
      slider('drawing-rotation','Rotation de la vue',-180,180,0)+button('reset-rotation','Remettre la toile droite')+
      select('drawing-perspective','Points de fuite',{0:'Aucun',1:'Un point',2:'Deux points',3:'Trois points'})+
      '<div class="field-line"><label class="field">Point à régler<select id="drawing-vanishing-choice" aria-label="Point à régler"><option value="0">1</option><option value="1">2</option><option value="2">3</option></select></label>'+
      input('drawing-vanishing-x','Position horizontale (%)','type="number" min="-100" max="200" value="30"')+
      input('drawing-vanishing-y','Position verticale (%)','type="number" min="-100" max="200" value="45"')+'</div>'+
      '<label class="drawing-check"><input id="drawing-gray" type="checkbox"> Voir en gris</label></details></aside>'+
      '<section class="drawing-work" aria-label="Toile et historique"><div class="drawing-toolbar">'+button('undo','Annuler')+button('redo','Rétablir')+
      '<span id="drawing-status" class="muted" role="status"></span></div><div class="artboards">'+
      '<section><h2 id="drawing-current-label" hidden>Toile actuelle</h2><div class="drawing-frame"><div class="drawing-sheet" id="drawing-sheet">'+
      '<canvas tabindex="0" aria-label="Toile de dessin"></canvas><canvas id="drawing-perspective-guides" aria-hidden="true"></canvas></div></div></section>'+
      '<section id="drawing-previous" hidden><h2>État précédent</h2><div class="drawing-frame"><canvas aria-label="Aperçu de l’historique"></canvas></div></section></div>'+
      '<details class="drawing-history"><summary>Historique</summary><div id="drawing-history-tools">'+
      slider('drawing-timeline','État à comparer',0,0,0)+'<p id="drawing-history-label" class="small-copy"></p>'+
      '<div class="field-line">'+button('restore','Revenir à cet état')+button('close-preview','Fermer la comparaison')+'</div></div></details></section>'+
      '<aside class="card drawing-layers" aria-label="Calques de la toile"><div class="drawing-panel-head"><h2>Calques</h2>'+
      button('new-layer','Ajouter','plus','text-button')+'</div><div id="drawing-layer-list" class="drawing-layer-list"></div>'+
      '<div id="drawing-layer-tools">'+
      '<div class="field-line">'+button('move-up','Monter')+button('move-down','Descendre')+'</div>'+
      select('drawing-blend','Fusion',blendNames)+
      slider('drawing-opacity','Opacité du calque',0,100,100)+
      select('drawing-clip','Masque d’écrêtage',{'':'Aucun'})+
      '<label class="drawing-check"><input id="drawing-alpha" type="checkbox"> Verrouiller la transparence</label>'+
      '<div class="field-line">'+button('edit-layer','Renommer ou ranger','','text-button')+
      button('remove-layer','Retirer le calque','','text-button')+'</div></div>'+
      '<div class="drawing-panel-head"><h2>Groupes</h2>'+button('new-group','Ajouter un groupe','plus','text-button')+'</div>'+
      '<div id="drawing-group-list" class="drawing-layer-list"></div></aside></div></div>';
    this.shell=this.root.firstElementChild;
    this.canvas=this.element('#drawing-sheet canvas');
    this.historyCanvas=this.element('#drawing-previous canvas');
    this.vanishing=[[30,45],[78,42],[53,-20]];
    this.shell.addEventListener('click',event=>{
      const element=event.target.closest('button[data-drawing-action]');
      if(element) void this.action(element.dataset.drawingAction,element.dataset.value).catch(error=>this.notify(error.message));
    });
    this.shell.addEventListener('change',event=>{
      const element=event.target;
      if(element.id==='drawing-choice') this.select(element.value);
      else if(element.dataset.visibility) this.visibility(element);
      else if(['drawing-blend','drawing-opacity','drawing-alpha','drawing-clip'].includes(element.id)) this.updateLayer();
      else if(element.id==='drawing-vanishing-choice') {
        const [x,y]=this.vanishing[Number(element.value)];
        this.element('#drawing-vanishing-x').value=x;this.element('#drawing-vanishing-y').value=y;
      } else if(['drawing-vanishing-x','drawing-vanishing-y'].includes(element.id)) {
        const index=Number(this.element('#drawing-vanishing-choice').value);
        this.vanishing[index][element.id.endsWith('-x')?0:1]=Math.min(200,Math.max(-100,Number(element.value)||0));
        this.paintCanvas();
      }
      else this.paint();
    });
    this.element('#drawing-rotation').addEventListener('input',()=>this.paintCanvas());
    for(const axis of ['x','y']) this.element('#drawing-mesh-'+axis).addEventListener('input',()=>this.gestures.previewMesh());
    this.element('#drawing-timeline').addEventListener('input',event=>{
      this.previewAt=Number(event.target.value);
      this.paintHistory();
    });
    this.element('.drawing-history').addEventListener('toggle',event=>{
      if(!event.target.open && this.previewAt!==null) {
        this.previewAt=null;
        this.paintHistory();
      }
    });
    this.canvas.addEventListener('pointerdown',event=>this.down(event));
    this.canvas.addEventListener('pointermove',event=>this.move(event));
    this.canvas.addEventListener('pointerup',event=>this.up(event));
    this.canvas.addEventListener('pointercancel',()=>this.cancelStroke());
    this.canvas.addEventListener('lostpointercapture',()=>this.cancelStroke());
    this.canvas.addEventListener('keydown',event=>{
      if(!(event.ctrlKey||event.metaKey)) return;
      const key=event.key.toLowerCase();
      if(key!=='z'&&key!=='y') return;
      event.preventDefault();
      event.stopPropagation();
      this.seek(this.record.drawing.cursor+(key==='y'||event.shiftKey?1:-1));
    });
    this.palette();
  }

  element(selector){return this.shell.querySelector(selector);}
  get record(){return this.records.find(item=>item.path===this.path);}
  get layer(){return this.scene?.layers.find(layer=>layer.id===this.layerId);}

  render(project,records){
    const current=this.record;
    const selected=records.find(record=>record.path===current?.path);
    if(selected && selected.text===current.text) selected.drawing=current.drawing;
    this.records=records;
    const projectChanged=this.projectPath!==project.path;
    if(!this.shell?.isConnected || projectChanged) {
      this.cancelStroke();
      this.mount(project);
      if(projectChanged) this.path='';
      this.loadedText=undefined;
      this.previewAt=null;
    }
    const menu=this.element('#drawing-choice');
    const choices=options(Object.fromEntries(records.map(record=>[record.path,record.title])));
    if(menu.dataset.options!==choices) {menu.dataset.options=choices;menu.innerHTML=choices;}
    if(!this.record) this.path=records[0]?.path||'';
    menu.value=this.path;
    menu.disabled=!records.length;
    if(this.loadedText!==this.record?.text) this.loadScene();
    this.paint();
  }

  select(path){
    this.cancelStroke();
    this.gestures.mesh=null;
    this.shell.querySelector('.drawing-floating-ref')?.remove();
    this.path=path;
    this.layerId=null;
    this.previewAt=null;
    this.element('#drawing-choice').value=path;
    this.loadScene();
    this.paint();
  }

  loadScene(){
    const record=this.record;
    this.loadedText=record?.text;
    this.scene=record?.drawing?drawingState(record.drawing):null;
    if(!this.layer) this.layerId=this.scene?.layers.at(-1)?.id;
  }

  palette(){
    this.element('#drawing-palette').innerHTML=[...new Set([...starterColors,...this.colors])].map(tone=>
      '<button class="drawing-swatch" type="button" data-drawing-action="color" data-value="'+tone+'" style="--swatch:'+tone+
      '" aria-label="Couleur '+tone+'" title="'+tone+'"></button>').join('');
  }

  paint(){
    if(!this.shell?.isConnected) return;
    const record=this.record,document=record?.drawing;
    this.element('#drawing-layout').hidden=!document;
    const empty=this.element('#drawing-empty');
    empty.hidden=!!document;
    empty.textContent=record?'Cette toile ne peut pas être lue. Le fichier du coffre est conservé.':'Crée une toile pour commencer à dessiner.';
    this.element('[data-drawing-action="export"]').disabled=!document;
    this.element('[data-drawing-action="references"]').disabled=!document;
    this.element('#drawing-dimensions').textContent=document?document.width+' × '+document.height+' px · '+document.dpi+' ppp':'';
    if(!document || !this.scene) return;
    this.element('#drawing-axis-row').hidden=this.element('#drawing-symmetry').value==='none';
    this.element('[data-drawing-action="undo"]').disabled=document.cursor===0||record.conflict;
    this.element('[data-drawing-action="redo"]').disabled=document.cursor===document.edits.length||record.conflict;
    this.element('.drawing-layers').inert=record.conflict;
    for(const action of ['clear-selection','mirror-x','mirror-y','mesh'])
      this.element('[data-drawing-action="'+action+'"]').disabled=!document.selection||record.conflict;
    this.element('#drawing-status').textContent=record.conflict?'Brouillon de toile en conflit.':
      this.layer?.alphaLock?'Transparence verrouillée':'';
    this.paintLayers();
    this.paintCanvas();
    this.paintHistory();
  }

  paintLayers(){
    const list=this.element('#drawing-layer-list');
    const markup=[...this.scene.layers].reverse().map(layer=>'<div class="drawing-layer">'+
      '<input type="checkbox" data-visibility="layer" data-value="'+e(layer.id)+'" aria-label="Afficher le calque '+e(layer.name)+'"'+(layer.visible?' checked':'')+'>'+
      '<button type="button" class="text-button" data-drawing-action="select-layer" data-value="'+e(layer.id)+'" aria-pressed="'+(layer===this.layer)+'">'+
      e(layer.name)+' <small>'+e(this.scene.groups.get(layer.group).name)+'</small></button></div>').join('');
    if(list.dataset.markup!==markup){list.dataset.markup=markup;list.innerHTML=markup;}
    const groups=this.element('#drawing-group-list');
    const markupGroups=[...this.scene.groups.values()].map(group=>'<label class="drawing-check"><input type="checkbox" data-visibility="group" data-value="'+
      e(group.id)+'"'+(group.visible?' checked':'')+'> '+e(group.name)+'</label>').join('');
    if(groups.dataset.markup!==markupGroups){groups.dataset.markup=markupGroups;groups.innerHTML=markupGroups;}
    const layer=this.layer;
    this.element('#drawing-blend').value=layer.blend;
    this.element('#drawing-opacity').value=layer.opacity*100;
    this.element('#drawing-alpha').checked=layer.alphaLock;
    this.element('[data-drawing-action="remove-layer"]').disabled=this.scene.layers.length===1;
    const index=this.scene.layers.indexOf(layer);
    const clip=this.element('#drawing-clip');
    clip.innerHTML=options({'':'Aucun',...Object.fromEntries(this.scene.layers.slice(0,index).map(base=>[base.id,base.name]))});
    clip.value=[...clip.options].some(option=>option.value===layer.clip)?layer.clip:'';
    this.element('[data-drawing-action="move-up"]').disabled=index===this.scene.layers.length-1;
    this.element('[data-drawing-action="move-down"]').disabled=index===0;
  }

  paintCanvas(){
    if(!this.scene || !this.shell?.isConnected) return;
    const sheet=this.element('#drawing-sheet');
    sheet.style.setProperty('--drawing-ratio',String(this.scene.width/this.scene.height));
    const degrees=Number(this.element('#drawing-rotation').value),angle=degrees*Math.PI/180;
    const {width,height}=this.scene,cosine=Math.abs(Math.cos(angle)),sine=Math.abs(Math.sin(angle));
    this.viewScale=Math.min(1,width/(width*cosine+height*sine),height/(width*sine+height*cosine));
    sheet.style.setProperty('--drawing-angle',degrees+'deg');
    sheet.style.setProperty('--drawing-scale',String(this.viewScale));
    const cols=Number(this.element('#drawing-columns').value);
    const rows=Number(this.element('#drawing-rows').value);
    sheet.style.setProperty('--drawing-cols',String(cols||1));
    sheet.style.setProperty('--drawing-rows',String(rows||1));
    sheet.classList.toggle('grid-horizontal',rows>0&&rows<=40);
    sheet.classList.toggle('grid-vertical',cols>0&&cols<=40);
    sheet.classList.toggle('grayscale',this.element('#drawing-gray').checked);
    this.shell.classList.toggle('pixel-preview',['pixel','dither'].includes(this.element('#drawing-brush').value));
    this.renderer.compose(this.canvas,this.scene,{draft:this.stroke?.edit});
    this.perspective();
  }

  perspective() {
    const guides=this.element('#drawing-perspective-guides');
    const count=Number(this.element('#drawing-perspective').value);
    guides.hidden=!count&&!this.gestures.selection;
    if(guides.hidden) return;
    const {width,height}=this.scene;
    if(guides.width!==width) guides.width=width;
    if(guides.height!==height) guides.height=height;
    const ctx=guides.getContext('2d');
    ctx.clearRect(0,0,width,height);
    ctx.lineWidth=Math.max(1,width/820);
    for(let i=0;i<count;i++) {
      const [x,y]=this.vanishing[i],cx=x*width/100,cy=y*height/100;
      ctx.strokeStyle=['#703cc99a','#087eab9a','#a2471d9a'][i];
      ctx.fillStyle=ctx.strokeStyle;
      for(let j=0;j<20;j++) {
        const angle=j*Math.PI/20,length=Math.hypot(width,height)*4;
        const dx=Math.cos(angle)*length,dy=Math.sin(angle)*length;
        ctx.beginPath();ctx.moveTo(cx-dx,cy-dy);ctx.lineTo(cx+dx,cy+dy);ctx.stroke();
      }
      ctx.beginPath();ctx.arc(cx,cy,Math.max(4,width/140),0,Math.PI*2);ctx.fill();
    }
    this.gestures.draw(ctx,'#5633a3');
  }

  paintHistory(){
    const document=this.record?.drawing;
    if(!document) return;
    const input=this.element('#drawing-timeline');
    input.max=document.edits.length;
    const step=Math.min(this.previewAt??document.cursor,document.edits.length);
    input.value=step;
    const label=step?editLabel(document.edits[step-1]):'Toile vierge';
    this.element('#drawing-history-label').textContent=step+' / '+document.edits.length+' · '+label;
    this.element('[data-drawing-action="restore"]').disabled=this.record.conflict||step===document.cursor;
    this.element('[data-drawing-action="close-preview"]').disabled=this.previewAt===null;
    const visible=this.previewAt!==null;
    this.element('#drawing-previous').hidden=!visible;
    this.element('#drawing-current-label').hidden=!visible;
    this.element('.artboards').classList.toggle('has-comparison',visible);
    if(visible) this.comparisonRenderer.compose(this.historyCanvas,drawingState(document,step));
  }

  commit(document){
    try{
      const record=this.record;
      record.text=this.save(record.path,record.text,document);
      record.drawing=document;
      this.loadScene();
      this.paint();
      return true;
    } catch(error) {
      this.notify(error.message);
      this.paint();
      return false;
    }
  }

  edit(edit){
    if(!this.record?.drawing||this.record.conflict) return false;
    return this.commit(addEdit(this.record.drawing,edit));
  }

  seek(cursor){
    const document=this.record?.drawing;
    if(!document || cursor<0 || cursor>document.edits.length || cursor===document.cursor || this.record.conflict) return;
    this.previewAt=null;
    this.commit({...document,cursor});
  }

  layerEdit(layer,update){
    return {type:'layer',id:layer.id,name:layer.name,group:layer.group,
      visible:layer.visible,opacity:layer.opacity,blend:layer.blend,alphaLock:layer.alphaLock,clip:layer.clip||'',...update};
  }

  updateLayer(){
    if(!this.layer) return;
    this.edit(this.layerEdit(this.layer,{blend:this.element('#drawing-blend').value,
      opacity:Number(this.element('#drawing-opacity').value)/100,alphaLock:this.element('#drawing-alpha').checked,clip:this.element('#drawing-clip').value}));
  }

  visibility(element){
    const id=element.dataset.value;
    if(element.dataset.visibility==='group') {
      const group=this.scene.groups.get(id);
      if(group) this.edit({...group,type:'group',visible:element.checked});
    } else {
      const layer=this.scene.layers.find(layer=>layer.id===id);
      if(layer) this.edit(this.layerEdit(layer,{visible:element.checked}));
    }
  }

  point(event,tool=this.stroke?.edit.tool||'brush'){
    const rect=this.canvas.getBoundingClientRect();
    const angle=Number(this.element('#drawing-rotation').value)*Math.PI/180;
    const dx=event.clientX-rect.x-rect.width/2,dy=event.clientY-rect.y-rect.height/2;
    const scale=this.viewScale||1;
    const x=this.canvas.width*(.5+(dx*Math.cos(angle)+dy*Math.sin(angle))/(this.canvas.clientWidth*scale));
    const y=this.canvas.height*(.5+(-dx*Math.sin(angle)+dy*Math.cos(angle))/(this.canvas.clientHeight*scale));
    const round=(value,max)=>Math.round(Math.max(0,Math.min(max,value))*100)/100;
    return [round(x,this.canvas.width),round(y,this.canvas.height),this.gestures.pressure(event,tool)];
  }

  down(event){
    if(!this.scene || this.stroke || this.gestures.path || !event.isPrimary) return;
    const layer=this.layer;
    const tool=this.gestures.inputTool(event,this.element('#drawing-tool').value);
    if(!tool) return;
    if(this.record.conflict || !layer.visible || layer.opacity===0 || !this.scene.groups.get(layer.group).visible) {
      this.notify('Choisis un calque visible et disponible.');
      return;
    }
    if(tool==='lasso') {this.gestures.start(event);return;}
    if(tool==='erase'&&layer.alphaLock) {
      this.notify('Désactive le verrouillage de transparence avant de gommer.');
      return;
    }
    this.canvas.focus({preventScroll:true});
    const edit={type:'stroke',id:layer.id,tool,brush:this.element('#drawing-brush').value,
      color:this.element('#drawing-color').value,size:Number(this.element('#drawing-size').value),
      opacity:Number(this.element('#drawing-stroke-opacity').value)/100,alphaLock:layer.alphaLock,
      symmetry:this.element('#drawing-symmetry').value,axis:Number(this.element('#drawing-axis').value)/100,
      points:[this.point(event,tool)]};
    this.stroke={edit,pointer:event.pointerId,text:this.record.text,smooth:Number(this.element('#drawing-smooth').value)};
    this.canvas.setPointerCapture(event.pointerId);
    this.paintCanvas();
  }

  move(event){
    if(this.gestures.move(event)) return;
    if(this.stroke?.pointer!==event.pointerId) return;
    const points=this.stroke.edit.points;
    const point=smoothPoint(points.at(-1),this.point(event),this.stroke.smooth);
    if(Math.hypot(point[0]-points.at(-1)[0],point[1]-points.at(-1)[1])<0.24) return;
    points.push(point);
    if(!this.frame) this.frame=requestAnimationFrame(()=>{
      this.frame=0;
      this.paintCanvas();
    });
  }

  up(event){
    if(this.gestures.finish(event)) return;
    if(this.stroke?.pointer!==event.pointerId) return;
    const {edit,text}=this.stroke;
    if(edit.points.length>1) {
      const end=this.point(event);
      end[2]=edit.points.at(-1)[2];
      if(Math.hypot(end[0]-edit.points.at(-1)[0],end[1]-edit.points.at(-1)[1])>0.24) edit.points.push(end);
    }
    this.cancelStroke();
    if(this.record?.text!==text){
      this.notify('La toile a changé pendant le geste. Recommence le trait sur la version à jour.');
      return;
    }
    this.edit(edit);
  }

  cancelStroke(){
    this.gestures.cancel();
    if(this.frame) cancelAnimationFrame(this.frame);
    this.frame=0;
    if(this.stroke){
      this.stroke=null;
      this.paintCanvas();
    }
  }

  copyLayer(layer,bitmap){
    const next=addEdit(addEdit(this.record.drawing,layer),bitmap);
    if(!this.commit(next)) return false;
    this.layerId=layer.id;this.paintLayers();
    return true;
  }

  labelForm(action){
    const layer=action==='edit-layer'?this.layer:null;
    const isGroup=action==='new-group';
    const groupNames=Object.fromEntries([...this.scene.groups].map(([id,group])=>[id,group.name]));
    const group=layer?.group??this.layer?.group;
    const groupField=field('drawing-form-group','Groupe','<select name="group" id="drawing-form-group">'+Object.entries(groupNames).map(([id,name])=>
      '<option value="'+e(id)+'"'+(id===group?' selected':'')+'>'+e(name)+'</option>').join('')+'</select>');
    this.formRecord={path:this.record.path,text:this.record.text};
    this.show('drawing-label',isGroup?'Nouveau groupe':layer?'Réglages du calque':'Nouveau calque',
      '<form data-form="drawing-label"><input type="hidden" name="action" value="'+action+'">'+
      '<input type="hidden" name="id" value="'+e(layer?.id||'')+'">'+
      '<label class="field">Nom<input name="name" maxlength="80" required value="'+e(layer?.name||'')+'"></label>'+
      (isGroup?'':groupField)+'<div class="dialog-actions"><button type="submit" class="button primary">Enregistrer</button></div></form>');
  }

  saveForm(type,form){
    if(this.record?.path!==this.formRecord?.path || this.record?.text!==this.formRecord?.text) throw new Error('La toile a changé. Rouvre ce formulaire.');
    if(type==='drawing-export') return this.export(form.get('group'));
    const action=form.get('action'),name=String(form.get('name')||'').trim();
    if(!name||name.length>80) throw new Error('Choisis un nom de 80 caractères maximum.');
    if(action==='new-group') {
      if(this.edit({type:'group',id:crypto.randomUUID(),name,visible:true})) this.close();
      return;
    }
    const group=form.get('group');
    if(!this.scene.groups.has(group)) throw new Error('Ce groupe n’existe plus.');
    const current=this.scene.layers.find(layer=>layer.id===form.get('id'));
    if(action==='edit-layer'&&!current) throw new Error('Ce calque n’existe plus.');
    const layer=current||{id:crypto.randomUUID(),visible:true,opacity:1,blend:'source-over',alphaLock:false};
    if(this.edit(this.layerEdit(layer,{name,group}))) {
      this.layerId=layer.id;
      this.close();
      this.paintLayers();
    }
  }

  exportForm(){
    const groups=Object.fromEntries([...this.scene.groups].map(([id,group])=>[id,group.name]));
    this.formRecord={path:this.record.path,text:this.record.text};
    this.show('drawing-export','Exporter en PNG','<form data-form="drawing-export">'+
      '<label class="field">Contenu<select name="group"><option value="">Tous les calques visibles</option>'+options(groups)+'</select></label>'+
      '<p class="small-copy">Le fond transparent et la résolution de la toile sont conservés.</p>'+
      '<div class="dialog-actions"><button type="submit" class="button primary">Enregistrer le PNG</button></div></form>');
  }

  async export(group){
    if(group&&!this.scene.groups.has(group)) throw new Error('Ce groupe n’existe plus.');
    const output=document.createElement('canvas');
    const title=this.record.title+(group?' — '+this.scene.groups.get(group).name:'');
    this.renderer.compose(output,this.scene,{group});
    const bytes=await drawingPng(output,this.record.drawing.dpi);
    if(await this.exportImage(title,bytes)) this.close();
  }

  async action(action,id) {
    if(!this.record?.drawing) return;
    if(action==='color') this.element('#drawing-color').value=id;
    else if(action==='colors') this.colorStudio.open();
    else if(action==='references') this.referenceStudio.open();
    else if(action==='pen-settings') this.gestures.configure();
    else if(action==='mirror-x'||action==='mirror-y') this.gestures.mirror(action.at(-1));
    else if(action==='mesh') this.gestures.applyMesh();
    else if(action==='clear-selection') {this.gestures.mesh=null;this.commit({...this.record.drawing,selection:null});}
    else if(action==='reset-rotation') {this.element('#drawing-rotation').value=0;this.paintCanvas();}
    else if(action==='swatch'){
      this.colors=[...new Set([...this.colors,this.element('#drawing-color').value])];
      store.write('drawing-colors',this.colors);
      this.palette();
    } else if(action==='undo') this.seek(this.record.drawing.cursor-1);
    else if(action==='redo') this.seek(this.record.drawing.cursor+1);
    else if(action==='restore'&&this.previewAt!==null) this.seek(this.previewAt);
    else if(action==='close-preview'){this.previewAt=null;this.paintHistory();}
    else if(action==='select-layer'){
      this.layerId=id;
      this.paint();
      [...this.element('#drawing-layer-list').querySelectorAll('button')].find(item=>item.dataset.value===id)?.focus({preventScroll:true});
    }else if(['new-layer','edit-layer','new-group'].includes(action)) this.labelForm(action);
    else if(action==='move-up'||action==='move-down') this.edit({type:'order',id:this.layer.id,delta:action==='move-up'?1:-1});
    else if(action==='remove-layer') this.edit({type:'remove',id:this.layer.id});
    else if(action==='export') this.exportForm();
  }
}
