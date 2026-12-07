import { escapeHtml as e } from './model.mjs';
import { icon } from './icons.mjs';
import { assetLink, assetNameMatches, cleanAsset, clip, fold, kinds, readAssets, schemes, stages } from './game-assets.mjs';
import { freshScene, importModel, sceneForm, sceneObject } from './game-scene.mjs';
import { GameResourceStudio } from './game-resource-studio.mjs';
import './game-asset-studio.css';

const action=(id,label,value='',kind='button',symbol='')=>'<button type="button" class="'+kind+'" data-asset-action="'+id+'" data-value="'+e(value)+'">'+
  (symbol?icon(symbol):'')+e(label)+'</button>';
const input=(title,name,value,max=120,attributes='')=>'<label class="field">'+e(title)+'<input name="'+name+'" value="'+e(value||'')+'" maxlength="'+max+'" '+attributes+'></label>';
const picker=(title,name,options,selected)=>'<label class="field">'+e(title)+'<select name="'+name+'" aria-label="'+e(title)+'">'+
  Object.entries(options).map(([id,label])=>'<option value="'+e(id)+'"'+(selected===id?' selected':'')+'>'+e(label)+'</option>').join('')+'</select></label>';
const back=project=>'<button class="text-button project-back" data-action="open-project" data-value="'+e(project.path)+'">'+icon('chevron')+' Revenir au projet</button>';
const modelPreview=path=>/\.(?:glb|gltf)$/i.test(path||'');
const blenderFile=path=>/\.(?:blend|glb|gltf)$/i.test(path||'');

export class GameAssetStudio {
  constructor({root,modal,bridge,show,close,notify,save}) {
    Object.assign(this,{root,modal,bridge,show,close,notify,save});
    this.generator=new GameResourceStudio(this);
    root.addEventListener('click',event=>this.click(event));
    modal.addEventListener('click',event=>this.click(event));
    root.addEventListener('input',event=>{
      const {scope}=this;
      if(!scope?.panel.contains(event.target)||!event.target.closest('.asset-filters')) return;
      const form=new FormData(event.target.form);
      this.filter={source:form.get('source'),type:form.get('type'),scene:form.get('scene'),query:form.get('query')};
      this.paint(scope);
    });
    root.addEventListener('submit',event=>{
      if(!this.scope?.panel.contains(event.target)||!event.target.matches('.asset-filters')) return;
      event.preventDefault();
      void this.search().catch(error=>this.notify(error.message));
    });
    modal.addEventListener('submit',event=>{
      if(!event.target.matches('form[data-asset-form]')) return;
      event.preventDefault();
      void this.submit(event.target).catch(error=>this.notify(error.message));
    });
    modal.addEventListener('close',()=>this.releasePreview());
  }

  current(scope) {return this.scope===scope&&scope?.panel.isConnected;}
  args(scope) {return [scope.source.key,scope.project.path];}

  render(project,source) {
    const id=JSON.stringify([source.key,project.path]);
    if(this.current(this.scope)&&this.scope.id===id&&this.scope.source.rev===source.rev&&this.scope.source.blocked===source.blocked) return;
    let book;
    try {book=readAssets(source.text);} catch(error) {
      this.root.innerHTML='<section class="game-assets">'+back(project)+'<h1>Ressources du jeu</h1><p role="alert">'+e(error.message)+'</p>'+
        '<button class="button" data-note="'+e(source.path)+'">Ouvrir la note</button></section>';
      return;
    }
    const previous=this.scope?.id===id?this.scope:null;
    this.filter=previous?this.filter:{source:'project',query:'',type:'',scene:''};
    this.root.innerHTML='<section class="game-assets">'+back(project)+
      '<header class="asset-header"><div><h1>Ressources du jeu</h1><p>'+e(project.title)+'</p></div><div class="field-line">'+
      action('convention','Convention de noms','','button','settings')+action('report','Exporter les crédits','','button','download')+
      action('generate','Créer une ressource','','button','sparkles')+
      action('new','Ajouter une ressource','','button primary','plus')+'</div></header>'+
      (source.blocked?'<p role="alert">La note des ressources contient un brouillon. Termine son enregistrement avant de modifier la bibliothèque.</p>':'')+
      '<form class="asset-filters card">'+picker('Bibliothèque','source',{
        project:'Ressources et fichiers du projet',...(project.type==='roblox'&&this.bridge.assetSearch?{roblox:'Roblox Creator Store'}:{})},this.filter.source)+
      input('Recherche','query',this.filter.query,100,'type="search" placeholder="Nom, créateur ou mot-clé"')+
      picker('Type de ressource','type',{'':'Tous les types',...kinds},this.filter.type)+
      input('Scène ou zone','scene',this.filter.scene,100,'placeholder="Toutes les scènes"')+
      '<button class="button" type="submit">'+icon('search')+' Rechercher</button></form><div class="asset-results" aria-live="polite"></div></section>';
    const scope={id,project,source,book,panel:this.root.querySelector('.game-assets'),files:previous?.files||[],
      remote:previous?.remote||null,notice:'',error:''};
    this.scope=scope;
    this.paint(scope);
    void this.scan(scope);
  }

  async scan(scope) {
    if(!this.bridge.listAssets) return;
    try {
      const files=await this.bridge.listAssets(...this.args(scope));
      if(this.current(scope)) {scope.files=files;this.paint(scope);}
    } catch(error) {if(this.current(scope)){scope.notice=error.message;this.paint(scope);}}
  }

  row(entry,local=false) {
    const named=local||assetNameMatches(entry,this.scope.book);
    const mark=['approved','integrated'].includes(entry.stage)?'done':entry.stage==='making'?'work':'wait';
    const tags='<span>'+e(kinds[entry.type])+'</span><span>'+(local?'Fichier du projet':
      '<i class="state-mark" data-mark="'+mark+'" aria-hidden="true"></i> '+e(stages[entry.stage]))+'</span>'+
      (entry.scene?'<span>'+e(entry.scene)+'</span>':'');
    return '<li class="asset-row"><div><strong>'+e(entry.title)+'</strong><div class="asset-tags">'+tags+'</div>'+
      (entry.path?'<small>'+e(entry.path.slice(this.scope.project.folder.length+1))+'</small>':'')+
      (!local?'<p class="small-copy">'+e(entry.author||'Auteur à renseigner')+' · '+e(entry.rights||'Droits à vérifier')+'</p>':'')+
      (!named?'<p class="asset-warning">Hors convention de noms</p>':'')+
      (entry.cue?'<p class="small-copy">'+e(entry.cue)+'</p>':'')+'</div><div class="asset-row-actions">'+
      (entry.path&&(['sound','image'].includes(entry.type)||modelPreview(entry.path))&&this.bridge.assetPreview?action('preview','Aperçu',entry.path,'button','play'):'')+
      (entry.type==='model'&&blenderFile(entry.path)&&this.bridge.assetBlender?action('blender','Ouvrir dans Blender',entry.path,'text-button','box'):'')+
      (entry.source?action('visit','Source',entry.source,'text-button','link'):'')+
      action(local?'add-local':'edit',local?'Renseigner':'Modifier',local?entry.path:entry.id,'button')+'</div></li>';
  }

  paint(scope) {
    const {source,type,query,scene}=this.filter;
    const filters=scope.panel.querySelector('.asset-filters');
    const remote=source==='roblox';
    filters.elements.scene.disabled=remote;
    filters.elements.type.querySelectorAll('option').forEach(option=>{option.disabled=remote&&['animation','voice'].includes(option.value);});
    const area=scope.panel.querySelector('.asset-results');
    if(remote) {
      const found=scope.remote?.criteria===JSON.stringify(this.filter)?scope.remote:null;
      const message=scope.error||(!found?'Saisis un mot-clé pour rechercher dans le catalogue Roblox.':'');
      area.innerHTML=(message?'<p class="small-copy">'+e(message)+'</p>':'')+
        (scope.searching?'<p role="status">Recherche dans Roblox…</p>':'')+
        (found?'<ul class="asset-list">'+found.rows.map(row=>'<li class="asset-row"><div><strong>'+e(row.title)+'</strong>'+
        '<p class="small-copy">'+e(kinds[row.type])+' · '+e(row.author||'Créateur non indiqué')+'</p>'+
        (row.summary?'<p>'+e(row.summary)+'</p>':'')+(row.hasScripts?'<p class="asset-warning">Contient des scripts Roblox</p>':'')+'</div>'+
        '<div class="asset-row-actions">'+action('visit','Voir la fiche',row.url,'text-button','link')+
        action('add-roblox','Garder la référence',row.id,'button','plus')+'</div></li>').join('')+'</ul>'+
        (!found.rows.length?'<p>Aucun résultat dans cette catégorie.</p>':'')+(found.after?action('more','Résultats suivants'):''):'');
      return;
    }
    const terms=fold(query.trim()).split(/\s+/).filter(Boolean);
    const matches=entry=>(!type||entry.type===type||entry.type==='sound'&&type==='voice')&&
      (!scene||fold(entry.scene||'').includes(fold(scene)))&&
      terms.every(term=>fold([entry.title,entry.path,entry.author,entry.rights,entry.cue,entry.details].filter(Boolean).join(' ')).includes(term));
    const known=new Set(scope.book.items.map(item=>item.path).filter(Boolean));
    const local=scope.files.filter(file=>!known.has(file.path)&&matches(file));
    const assets=scope.book.items.filter(matches);
    const groups=new Map();
    for(const entry of assets) {
      const key=entry.scene||'Sans scène';
      if(!groups.has(key)) groups.set(key,[]);
      groups.get(key).push(entry);
    }
    area.innerHTML=(scope.notice?'<p class="small-copy">'+e(scope.notice)+'</p>':'')+
      [...groups].map(([title,items])=>'<section class="asset-group card"><div class="asset-group-head"><h2>'+e(title)+'</h2>'+
        '<p class="small-copy">'+items.filter(item=>item.stage==='needed').length+' à créer sur '+items.length+'</p></div>'+
        '<ul class="asset-list">'+items.map(item=>this.row(item)).join('')+'</ul></section>').join('')+
      (local.length?'<section class="asset-group card"><h2>Fichiers trouvés</h2><ul class="asset-list">'+local.map(entry=>this.row(entry,true)).join('')+'</ul></section>':'')+
      (assets.length||local.length?'':'<p class="small-copy">Aucune ressource trouvée.</p>');
  }

  async search(more=false) {
    const scope=this.scope;
    if(!this.current(scope)||this.filter.source!=='roblox'||scope.searching) return;
    const criteria=JSON.stringify(this.filter);
    const {query,type}=this.filter;
    if(!query.trim()) throw new Error('Saisis un nom de modèle, d’image ou de son.');
    if(!['model','image','sound'].includes(type)) throw new Error('Choisis Modèle 3D, Image ou Son dans le Creator Store.');
    const prev=scope.remote?.criteria===criteria?scope.remote:null;
    if(more&&!prev?.after) return;
    scope.searching=true;
    scope.error='';
    this.paint(scope);
    try {
      const result=await this.bridge.assetSearch(...this.args(scope),type,query,more?prev.after:'');
      if(this.current(scope)&&criteria===JSON.stringify(this.filter)) {
        const rows=more?[...prev.rows,...result.rows]:result.rows;
        scope.remote={criteria,after:rows.length<96?result.after:'',rows:[...new Map(rows.map(row=>[row.id,row])).values()]};
      }
    } catch(error) {if(this.current(scope)&&criteria===JSON.stringify(this.filter)) scope.error=error.message;}
    finally {scope.searching=false;if(this.current(scope)) this.paint(scope);}
  }

  edit(scope,entry={}) {
    this.editing={scope,entry};
    const usesFile=!!entry.path;
    this.show('asset-entry',entry.id?'Modifier la ressource':'Ajouter une ressource','<form data-asset-form="resource" class="section-stack">'+
      input('Nom','title',entry.title,120,'required')+ '<div class="field-line">'+
      picker('Type de ressource','type',kinds,entry.type||'image')+picker('État','stage',stages,entry.stage||'needed')+'</div>'+
      input('Scène ou zone','scene',entry.scene,100)+
      (usesFile?'<p class="small-copy">Fichier du projet · '+e(entry.path.slice(scope.project.folder.length+1))+'</p>':'')+
      input('Créateur ou attribution','author',entry.author,100)+
      input('Lien vers la source','source',entry.source,500,'type="url"')+
      input('Droits et conditions de réutilisation','rights',entry.rights,190)+
      input('Lien vers la licence ou le justificatif','proof',entry.proof,500,'type="url"')+
      input('Moment ou déclencheur du son','cue',entry.cue,125,'placeholder="Ex. à l’ouverture de la porte"')+
      '<label class="field">Notes<textarea name="details" maxlength="500" rows="2">'+e(entry.details||'')+'</textarea></label>'+
      '<div class="dialog-actions"><button type="submit" class="button primary">Enregistrer la ressource</button></div></form>');
  }

  async submit(form) {
    const edit=this.editing;
    if(!edit||!this.current(edit.scope)||edit.scope.source.blocked||this.saving) throw new Error('Rouvre la ressource depuis le projet actif.');
    const {scope,entry}=edit;
    const fields=Object.fromEntries(new FormData(form));
    const book={...scope.book};
    if(form.dataset.assetForm==='resource') {
      const item=cleanAsset({...entry,...fields,id:entry.id||crypto.randomUUID()});
      if(!entry.id&&book.items.length>=500) throw new Error('La bibliothèque contient déjà 500 ressources.');
      book.items=entry.id?book.items.map(row=>row.id===entry.id?item:row):[...book.items,item];
    } else {
      if(!Object.hasOwn(schemes,fields.scheme)) return;
      book.scheme=fields.scheme;book.prefix=clip(fields.prefix,24);
    }
    this.saving=true;
    try {
      await this.save(scope.source,book);
      if(form.isConnected&&this.editing===edit) this.close();
      this.notify('Bibliothèque enregistrée.');
    }
    finally {this.saving=false;}
  }

  releasePreview() {
    if(this.previewUrl) URL.revokeObjectURL(this.previewUrl);
    this.previewScene?.close();
    this.previewScene=null;
    this.previewUrl='';
    this.previewRequest=null;
  }

  async preview(scope,path) {
    this.releasePreview();
    const request=Symbol();
    this.previewRequest=request;
    const resource=await this.bridge.assetPreview(...this.args(scope),path);
    if(this.previewRequest!==request||!this.current(scope)) return;
    if(resource.mime.startsWith('model/')) {
      await this.previewModel(scope,path,resource,request);
      return;
    }
    this.previewUrl=URL.createObjectURL(new Blob([resource.bytes],{type:resource.mime}));
    const title=path.split('/').at(-1);
    const media=resource.mime.startsWith('image/')?
      '<img class="asset-preview" src="'+e(this.previewUrl)+'" alt="'+e(title)+'">':
      '<audio class="asset-preview" controls preload="metadata" src="'+e(this.previewUrl)+'"></audio>';
    this.show('asset-preview',title,media,false);
  }

  async previewModel(scope,path,resource,request) {
    const format=resource.mime==='model/gltf-binary'?'glb':'gltf';
    const form=sceneForm({id:'model',shape:'model',format,data:importModel(resource.bytes,format)});
    const title=path.split('/').at(-1);
    const {SceneViewport}=await import('./game-scene-view.mjs');
    if(this.previewRequest!==request||!this.current(scope)) return;
    this.show('asset-preview',title,'<div class="section-stack"><div class="scene-picture"><canvas role="img" aria-label="Modèle 3D tournant"></canvas></div>'+
      '<p class="small-copy" id="asset-model-stats" role="status">Lecture du modèle…</p><div class="field-line">'+
      '<label class="scene-check"><input type="checkbox" id="asset-model-spin" checked> Rotation de l’aperçu</label>'+
      action('model-export','Exporter en GLB',path,'button','download')+
      (this.bridge.assetBlender?action('blender','Ouvrir dans Blender',path,'button','box'):'')+'</div><div id="asset-model-motion"></div></div>',false);
    const canvas=this.modal.querySelector('canvas');
    const view=new SceneViewport(canvas);
    this.previewScene=view;
    const rotate=this.modal.querySelector('#asset-model-spin');
    view.spin=rotate.checked;
    rotate.addEventListener('change',()=>view.spin=rotate.checked);
    const stats=await view.load({...freshScene(),forms:[form],objects:[sceneObject({id:'model',name:title,form:form.id})]});
    if(this.previewScene!==view||!stats) return;
    view.frame('model');
    const locale=new Intl.NumberFormat('fr',{maximumFractionDigits:2});
    const size=view.measure('model').map(n=>locale.format(n)).join(' × ');
    this.modal.querySelector('#asset-model-stats').textContent=locale.format(stats.triangles)+' triangles · X × Y × Z · '+size;
    const animations=view.animations('model');
    if(animations.length) {
      const target=this.modal.querySelector('#asset-model-motion');
      target.innerHTML='<div class="field-line">'+picker('Animation','clip',Object.fromEntries(animations.map((clip,i)=>[i,clip.name||'Animation '+(i+1)])),'0')+
        picker('Vitesse de l’animation','speed',{'0.25':'Quart de vitesse','0.5':'Demi-vitesse','1':'Normale','0':'En pause'},'1')+'</div>'+
        '<label class="scene-check"><input id="asset-model-test" type="checkbox"> Essayer l’action au clavier</label>'+
        '<p class="small-copy" id="asset-model-help" hidden>Sur l’aperçu, Espace lance l’action et les flèches tournent la caméra.</p>';
      const clip=target.querySelector('[name=clip]'),speed=target.querySelector('[name=speed]');
      const test=target.querySelector('#asset-model-test');
      const restart=()=>view.animate('model',Number(clip.value),Number(speed.value),test.checked);
      view.animate('model',0);
      clip.addEventListener('change',restart);
      speed.addEventListener('change',()=>{if(view.mixer) view.mixer.timeScale=Number(speed.value);});
      test.addEventListener('change',()=>{
        target.querySelector('#asset-model-help').hidden=!test.checked;
        canvas.tabIndex=test.checked?0:-1;
        view.spin=!test.checked&&rotate.checked;
        restart();
        if(test.checked) canvas.focus({preventScroll:true});
      });
      canvas.addEventListener('keydown',event=>{
        if(!test.checked||event.altKey||event.metaKey||event.ctrlKey||![' ','ArrowLeft','ArrowRight'].includes(event.key)) return;
        event.preventDefault();
        event.stopPropagation();
        if(event.key===' ') {
          if(!event.repeat) view.triggerModel();
        } else view.controls.rotateLeft(event.key==='ArrowLeft'?.12:-.12);
      });
    }
  }

  click(event) {
    const button=event.target.closest('button[data-asset-action]');
    if(!button) return;
    const scope=this.scope;
    if(!this.current(scope)) return;
    const {assetAction:kind,value}=button.dataset;
    void this.action(scope,kind,value).catch(error=>this.notify(error.message));
  }

  async action(scope,kind,value) {
    const {book}=scope;
    if(kind==='blender') {
      if(await this.bridge.assetBlender(...this.args(scope),value)) this.notify('Blender ouvert avec le modèle.');
      return;
    }
    if(kind==='model-export'&&this.previewScene) {
      const buffer=await this.previewScene.export(['model'],true);
      if(await this.bridge.exportFile('glb',value.split('/').at(-1).replace(/\.[^.]+$/,'.glb'),new Uint8Array(buffer))) this.notify('Modèle GLB exporté.');
      return;
    }
    if(kind==='new') this.edit(scope);
    if(kind==='generate') this.generator.open(scope);
    if(kind==='edit') {
      const entry=book.items.find(row=>row.id===value);
      if(entry) this.edit(scope,entry);
    }
    if(kind==='add-local') {
      const entry=scope.files.find(row=>row.path===value);
      if(entry) this.edit(scope,{...entry,stage:'review',kind:'file'});
    }
    if(kind==='add-roblox') {
      const entry=scope.remote?.rows.find(row=>row.id===value);
      if(entry) this.edit(scope,{title:entry.title,type:entry.type,author:entry.author,source:entry.url,stage:'review',kind:'roblox'});
    }
    if(kind==='more') await this.search(true);
    if(kind==='visit') {
      const link=assetLink(value);
      if(this.bridge.openAssetLink) await this.bridge.openAssetLink(link);
      else window.open(link,'_blank','noopener,noreferrer');
    }
    if(kind==='preview') await this.preview(scope,value);
    if(kind==='convention') {
      this.editing={scope,entry:{}};
      this.show('asset-rule','Convention de noms','<form data-asset-form="convention" class="section-stack">'+
        picker('Format des noms','scheme',schemes,book.scheme)+input('Préfixe facultatif','prefix',book.prefix,24)+
        '<div class="dialog-actions"><button type="submit" class="button primary">Enregistrer la convention</button></div></form>');
    }
    if(kind==='report') {
      const markdown=['# Crédits · '+scope.project.title,...book.items.map(row=>[
        '## '+row.title,
        'Type et état · '+kinds[row.type]+' · '+stages[row.stage],
        'Attribution · '+(row.author||'À renseigner'),
        'Droits · '+(row.rights||'À vérifier'),
        row.source?'Source · '+row.source:'',
        row.proof?'Justificatif · '+row.proof:'',
        row.scene?'Scène · '+row.scene:'',
      ].filter(Boolean).join('\n\n'))].join('\n\n')+'\n';
      if(await this.bridge.exportFile('md','Crédits du jeu.md',new TextEncoder().encode(markdown))) this.notify('Crédits exportés.');
    }
  }
}
