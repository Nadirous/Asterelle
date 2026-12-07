import { escapeHtml as e } from './model.mjs';
import { meshGrid, newTerrain, seasons, shapeTerrain, terrainFields, terrainPoint, vegetationPoints } from './scene-terrain.mjs';

const button=(kind,label)=>'<button type="button" class="button" data-land-action="'+kind+'">'+e(label)+'</button>';
const input=(title,name,value,type='text',extra='')=>'<label class="field">'+e(title)+'<input type="'+type+'" name="'+name+'" value="'+e(value)+'" '+extra+'></label>';
const num=(title,name,value,min,max)=>input(title,name,value,'number','min="'+min+'" max="'+max+'" step="any"');
const options=(title,name,list,value)=>'<label class="field">'+e(title)+'<select name="'+name+'" aria-label="'+e(title)+'">'+
  Object.entries(list).map(([id,label])=>'<option value="'+e(id)+'"'+(id===value?' selected':'')+'>'+e(label)+'</option>').join('')+'</select></label>';
const tabs={shape:'Relief',surface:'Surfaces',plant:'Végétation',route:'Chemins',season:'Saisons'};
const fmt=new Intl.NumberFormat('fr',{maximumFractionDigits:2});

export const terrainPanel='<details class="scene-terrain"><summary>Construire un terrain</summary><div class="field-line">'+
  button('edit','Ouvrir l’atelier de terrain')+button('export','Exporter le terrain en GLB')+'</div><p class="small-copy" data-terrain-status></p></details>';

export class SceneTerrainStudio {
  constructor(studio) {
    this.studio=studio;
    this.modal=studio.modal;
    studio.root.addEventListener('click',event=>{
      const control=event.target.closest('button[data-land-action]');
      const scope=studio.scope;
      if(!control||!scope?.panel.contains(control)) return;
      void this.action(scope,control.dataset.landAction).catch(error=>studio.notify(error.message));
    });
  }

  update(scope) {
    const {book,panel,ready,busy,source}=scope,terrain=book.terrain;
    const target=panel.querySelector('.scene-terrain');
    target.querySelector('[data-land-action=edit]').disabled=source.blocked||busy;
    target.querySelector('[data-land-action=export]').disabled=!ready||!terrain;
    target.querySelector('[data-terrain-status]').textContent=terrain?fmt.format(terrain.size)+' m · '+seasons[terrain.season]+
      ' · '+vegetationPoints(terrain).length+' plantes · '+terrain.routes.length+' chemins':'Crée un sol, puis sculpte ses hauteurs.';
  }

  async action(scope,kind) {
    if(kind==='edit') this.open(scope);
    if(kind==='export'&&scope.viewport?.terrain?.land.children.length) {
      const {exportMeshes}=await import('./game-scene-view.mjs');
      const data=await exportMeshes([scope.viewport.terrain.land]);
      if(this.studio.current(scope)&&await this.studio.bridge.exportFile('glb','Terrain de la scène.glb',new Uint8Array(data))) {
        this.studio.notify('Terrain GLB exporté.');
      }
    }
  }

  open(scope) {
    if(scope.source.blocked||scope.busy) return;
    const terrain=structuredClone(scope.book.terrain||newTerrain());
    const editor={scope,rev:scope.source.rev,terrain,tab:'shape',x:8,z:8,route:null,season:terrain.season};
    this.studio.show('scene-terrain-editor','Atelier de terrain','<form data-terrain-editor class="section-stack">'+
      '<nav class="field-line" aria-label="Outils de terrain">'+Object.entries(tabs).map(([id,label])=>
        '<button class="button" type="button" data-terrain-tab="'+id+'">'+label+'</button>').join('')+'</nav>'+
      '<div class="terrain-editor-layout"><div><canvas class="terrain-map" width="360" height="360" aria-label="Grille du terrain" role="application" tabindex="0"></canvas>'+
      '<p class="small-copy" data-terrain-position></p></div><div class="section-stack" data-terrain-fields></div></div>'+
      '<p role="status" class="small-copy"></p><div class="dialog-actions">'+
      (scope.book.terrain?'<button name="reset" type="submit" class="button ghost" formnovalidate>Retirer le terrain</button>':'')+
      '<button class="button primary" type="submit">Enregistrer le terrain</button></div></form>');
    const form=this.modal.querySelector('[data-terrain-editor]');
    editor.form=form;editor.canvas=form.querySelector('canvas');editor.fields=form.querySelector('[data-terrain-fields]');
    const status=form.querySelector('[role=status]');
    form.addEventListener('click',event=>{
      const selected=event.target.closest('button[data-terrain-tab],button[data-land-action]');
      if(!selected) return;
      try {
        this.readFields(editor);
        if(selected.dataset.terrainTab) editor.tab=selected.dataset.terrainTab;
        else this.edit(editor,selected.dataset.landAction);
        status.textContent='';
        this.paint(editor);
      } catch(error) {status.textContent=error.message;}
    });
    editor.fields.addEventListener('change',event=>{
      try {
        this.readFields(editor);
        if(event.target.name==='route-select') {editor.route=event.target.value;this.paint(editor);}
        else if(event.target.name==='season-edit') {editor.season=event.target.value;this.paint(editor);}
        else this.draw(editor);
        status.textContent='';
      } catch(error) {status.textContent=error.message;}
    });
    editor.canvas.addEventListener('pointerdown',event=>{
      const rect=editor.canvas.getBoundingClientRect();
      editor.x=Math.min(meshGrid-1,Math.max(0,Math.floor((event.clientX-rect.x)/rect.width*meshGrid)));
      editor.z=Math.min(meshGrid-1,Math.max(0,Math.floor((event.clientY-rect.y)/rect.height*meshGrid)));
      this.draw(editor);
    });
    editor.canvas.addEventListener('keydown',event=>{
      const moves={ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,-1],ArrowDown:[0,1]};
      if(!Object.hasOwn(moves,event.key)&&event.key!=='Enter') return;
      event.preventDefault();
      try {
        if(event.key==='Enter'&&editor.tab==='shape') {
          this.readFields(editor);this.edit(editor,'raise');
        } else if(Object.hasOwn(moves,event.key)) {
          const [x,z]=moves[event.key],limit=n=>Math.min(meshGrid-1,Math.max(0,n));
          editor.x=limit(editor.x+x);editor.z=limit(editor.z+z);
        }
        this.draw(editor);
      } catch(error) {status.textContent=error.message;}
    });
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      const control=event.submitter;
      if(control.disabled) return;
      control.disabled=true;
      try {
        if(!this.studio.current(scope)||scope.source.rev!==editor.rev) throw new Error('La scène a changé. Rouvre le terrain.');
        const book={...scope.book};
        if(control.name==='reset') delete book.terrain;
        else {
          this.readFields(editor);
          book.terrain=terrainFields(editor.terrain,scope.book.objects);
        }
        await this.studio.persist(scope,book);
        if(form.isConnected) this.studio.close();
      } catch(error) {status.textContent=error.message;}
      finally {control.disabled=false;}
    });
    this.paint(editor);
  }

  paint(editor) {
    const {terrain,tab,fields,form}=editor;
    for(const node of form.querySelectorAll('[data-terrain-tab]')) node.setAttribute('aria-pressed',String(node.dataset.terrainTab===tab));
    const common=(label,name,value)=>input(label,name,value,'color');
    if(tab==='shape') fields.innerHTML='<div class="scene-triple">'+num('Taille du sol (m)','size',terrain.size,4,120)+
      num('Altitude de base','base',terrain.base,-20,20)+num('Force du relief','strength',editor.strength??2,.2,8)+
      num('Rayon du pinceau','radius',editor.radius??2,1,6)+'</div><div class="field-line">'+
      button('raise','Lever le relief')+button('lower','Creuser le relief')+'</div>'+
      input('Nom du repère topographique','marker','')+button('mark','Poser le repère')+
      (terrain.markers.length?'<ul class="scene-note-list">'+terrain.markers.map(row=>'<li><span>'+e(row.name)+'</span></li>').join('')+'</ul>':'');
    if(tab==='surface') fields.innerHTML=common('Couleur des surfaces plates','grass',terrain.grass)+
      common('Couleur des pentes','stone',terrain.stone)+num('Pente à partir de (°)','angle',terrain.angle,5,80)+
      '<p class="small-copy">Les pentes au-dessus de cet angle reçoivent la texture rocheuse.</p>';
    if(tab==='plant') {
      const plant=terrain.plant||{type:'none',density:25,seed:12,slope:31};
      fields.innerHTML=options('Plantes','plant',{none:'Aucune',pine:'Sapins',shrub:'Buissons'},plant.type)+
        num('Nombre maximum de plantes','density',plant.density,0,180)+num('Graine de répartition','seed',plant.seed,0,999999)+
        num('Pente maximale à planter (°)','slope',plant.slope,5,85);
    }
    if(tab==='route') {
      const route=terrain.routes.find(row=>row.id===editor.route);
      fields.innerHTML='<div class="field-line">'+button('new-route','Dessiner un chemin')+
        (route?button('remove-route','Retirer ce chemin'):'')+'</div>'+
        (terrain.routes.length?options('Chemin à modifier','route-select',{'':'Choisir…',...Object.fromEntries(terrain.routes.map(row=>[row.id,row.name]))},route?.id||''):'')+
        (route?input('Nom du chemin','route-name',route.name)+num('Largeur du chemin (m)','route-width',route.width,.3,12)+
        button('route-point','Ajouter le point de la grille')+
        '<ul class="scene-note-list">'+route.points.map((row,index)=>'<li><span>'+fmt.format(row.x)+' · '+fmt.format(row.z)+'</span>'+
          num('Orientation du point '+(index+1)+' (°)','bearing-'+index,row.angle,-360,360)+'</li>').join('')+'</ul>':
          '<p class="small-copy">Choisis des points sur la grille et donne leur orientation pour cintrer le chemin.</p>');
    }
    if(tab==='season') {
      const key=editor.season||terrain.season,variant=terrain.seasons[key]||{grass:terrain.grass,stone:terrain.stone,plant:'#517b55',hide:[]};
      fields.innerHTML=options('Saison affichée dans la scène','season-active',seasons,terrain.season)+options('Saison à modifier','season-edit',seasons,key)+
        common('Sol plat de saison','season-grass',variant.grass)+common('Pente de saison','season-stone',variant.stone)+
        common('Feuillage de saison','season-plant',variant.plant)+
        '<fieldset><legend>Masquer ces objets pour '+e(seasons[key])+'</legend>'+editor.scope.book.objects.map(row=>
          '<label class="scene-check"><input type="checkbox" name="hide" value="'+e(row.id)+'"'+(variant.hide.includes(row.id)?' checked':'')+
          '> '+e(row.name)+'</label>').join('')+'</fieldset>';
    }
    this.draw(editor);
  }

  readFields(editor) {
    const data=new FormData(editor.form),terrain=editor.terrain;
    const read=(key,min,max)=>{
      const value=Number(data.get(key));
      if(data.get(key)===''||!Number.isFinite(value)||value<min||value>max) throw new Error('Vérifie les valeurs du terrain.');
      return value;
    };
    if(editor.tab==='shape') {
      terrain.size=read('size',4,120);terrain.base=read('base',-20,20);
      editor.strength=read('strength',.2,8);editor.radius=read('radius',1,6);
      editor.marker=String(data.get('marker')||'').trim();
    }
    if(editor.tab==='surface') {
      terrain.grass=data.get('grass');terrain.stone=data.get('stone');terrain.angle=read('angle',5,80);
    }
    if(editor.tab==='plant') terrain.plant=data.get('plant')==='none'?null:{type:data.get('plant'),density:read('density',0,180),
      seed:read('seed',0,999999),slope:read('slope',5,85)};
    if(editor.tab==='route') {
      const route=terrain.routes.find(row=>row.id===editor.route);
      if(route) {
        route.name=String(data.get('route-name')||'').trim()||'Chemin';
        route.width=read('route-width',.3,12);
        route.points.forEach((point,index)=>{point.angle=read('bearing-'+index,-360,360);});
      }
    }
    if(editor.tab==='season') {
      const key=editor.season||terrain.season;
      terrain.seasons[key]={grass:data.get('season-grass'),stone:data.get('season-stone'),plant:data.get('season-plant'),hide:data.getAll('hide')};
      terrain.season=data.get('season-active');
    }
  }

  edit(editor,kind) {
    const {terrain,x,z}=editor;
    const point=terrainPoint(terrain,x,z);
    if(kind==='raise'||kind==='lower') editor.terrain=shapeTerrain(terrain,x,z,editor.radius,editor.strength*(kind==='raise'?1:-1));
    if(kind==='mark') {
      if(!editor.marker||terrain.markers.length>=32) throw new Error('Nomme le repère. Le terrain peut en contenir jusqu’à 32.');
      terrain.markers.push({...point,name:editor.marker});
    }
    if(kind==='new-route') {
      if(terrain.routes.length>=8) throw new Error('Ce terrain contient déjà huit chemins.');
      editor.route=crypto.randomUUID();
      terrain.routes.push({id:editor.route,name:'Chemin '+terrain.routes.length,width:1.3,points:[]});
    }
    if(kind==='remove-route') {terrain.routes=terrain.routes.filter(row=>row.id!==editor.route);editor.route=null;}
    if(kind==='route-point') {
      const route=terrain.routes.find(row=>row.id===editor.route),previous=route.points.at(-1);
      if(route.points.length>=20) throw new Error('Un chemin peut contenir jusqu’à vingt points.');
      if(previous&&Math.hypot(previous.x-point.x,previous.z-point.z)<.01) throw new Error('Choisis un autre emplacement.');
      const angle=previous?Math.atan2(point.z-previous.z,point.x-previous.x)*180/Math.PI:0;
      if(previous&&route.points.length===1) previous.angle=angle;
      route.points.push({...point,angle});
    }
  }

  draw(editor) {
    const {terrain,canvas,x,z}=editor,ctx=canvas.getContext('2d'),size=canvas.width/meshGrid;
    const tint=terrain.seasons[terrain.season]?.grass||terrain.grass;
    ctx.fillStyle=tint;ctx.fillRect(0,0,canvas.width,canvas.height);
    for(const [index,height] of terrain.heights.entries()) {
      const row=Math.floor(index/meshGrid),col=index%meshGrid;
      ctx.fillStyle=height<0?'rgba(26,25,48,'+Math.min(.8,-height/8)+')':'rgba(249,231,173,'+Math.min(.8,height/12)+')';
      ctx.fillRect(col*size,row*size,size,size);
      ctx.strokeStyle='#3325474f';ctx.strokeRect(col*size,row*size,size,size);
    }
    const at=(x,z)=>[(x-terrain.x)/terrain.size*(meshGrid-1)+meshGrid/2,(z-terrain.z)/terrain.size*(meshGrid-1)+meshGrid/2].map(n=>n*size);
    for(const route of terrain.routes) {
      ctx.strokeStyle='#ffe2ab';ctx.lineWidth=3;ctx.beginPath();
      route.points.forEach((row,i)=>i?ctx.lineTo(...at(row.x,row.z)):ctx.moveTo(...at(row.x,row.z)));ctx.stroke();
    }
    ctx.fillStyle='#fff0c7';
    for(const row of terrain.markers) {
      const [x,z]=at(row.x,row.z);ctx.fillRect(x-3,z-3,6,6);
    }
    ctx.strokeStyle='#fff0c7';ctx.lineWidth=2;ctx.strokeRect(x*size+1,z*size+1,size-2,size-2);
    const point=terrainPoint(terrain,x,z);
    editor.form.querySelector('[data-terrain-position]').textContent='X '+fmt.format(point.x)+' m · Z '+fmt.format(point.z)+
      ' m · Altitude '+fmt.format(terrain.base+terrain.heights[z*meshGrid+x])+' m';
  }
}
