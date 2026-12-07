import { escapeHtml as e } from './model.mjs';
import { emptyMaterials, maskTypes, materialNode, patternTypes, sceneMaterials } from './scene-material.mjs';

const select=(label,name,options,current)=>'<label class="field">'+e(label)+'<select name="'+name+'" aria-label="'+e(label)+'">'+
  Object.entries(options).map(([id,title])=>'<option value="'+e(id)+'"'+(id===current?' selected':'')+'>'+e(title)+'</option>').join('')+'</select></label>';
const action=(id,label,value='',kind='button')=>'<button type="button" class="'+kind+'" data-material-action="'+id+'" data-value="'+e(value)+'">'+e(label)+'</button>';
const color=(label,name,value)=>'<label class="field">'+e(label)+'<input type="color" name="'+name+'" value="'+e(value)+'"></label>';
const number=(label,name,value,min,max)=>'<label class="field">'+e(label)+'<input type="number" step="any" name="'+name+'" value="'+value+
  '" min="'+min+'" max="'+max+'" required></label>';

export const materialPanel='<details class="scene-materials"><summary>Matériaux et textures</summary><div class="field-line">'+
  action('new','Créer un matériau')+action('atlas','Regrouper des textures')+'</div>'+
  '<div data-material-library></div></details>';

export class SceneMaterialStudio {
  constructor(studio) {
    this.studio=studio;
    this.modal=studio.modal;
    studio.root.addEventListener('click',event=>{
      const control=event.target.closest('button[data-material-action]'),scope=studio.scope;
      if(!control||!scope?.panel.contains(control)) return;
      void this.action(scope,control.dataset.materialAction,control.dataset.value).catch(error=>studio.notify(error.message));
    });
    studio.root.addEventListener('change',event=>{
      const scope=studio.scope;
      if(!event.target.matches('[name=scene-material-assign]')||!scope?.panel.contains(event.target)) return;
      const config=scope.book.materials||emptyMaterials();
      const links={...config.links,[scope.selected]:event.target.value};
      void this.save(scope,{...config,links}).catch(error=>{this.update(scope);studio.notify(error.message);});
    });
  }

  update(scope) {
    const {book,panel,source,busy}=scope,settings=book.materials||emptyMaterials(),disabled=source.blocked||busy;
    const library=panel.querySelector('[data-material-library]');
    const selected=book.objects.find(row=>row.id===scope.selected);
    const html=(settings.atlas?'<p class="small-copy">'+settings.atlas.regions.length+' images réunies · '+settings.atlas.width+' × '+settings.atlas.height+
      ' px</p>'+action('atlas-export','Exporter l’atlas PNG'):'')+
      (settings.nodes.length?'<ul class="scene-note-list">'+settings.nodes.map(row=>'<li><span>'+e(row.name)+' · '+e(patternTypes[row.pattern])+
        '</span>'+action('edit','Modifier '+row.name,row.id,'text-button')+'</li>').join('')+'</ul>':'')+
      (selected&&settings.nodes.length?select('Matériau de '+selected.name,'scene-material-assign',
        {'':'Matériau d’origine',...Object.fromEntries(settings.nodes.map(row=>[row.id,row.name]))},settings.links[selected.id]||''):'');
    if(library.dataset.markup!==html){library.dataset.markup=html;library.innerHTML=html;}
    for(const node of panel.querySelectorAll('.scene-materials button,.scene-materials select')) node.disabled=disabled;
  }

  async save(scope,config) {
    await this.studio.persist(scope,{...scope.book,materials:sceneMaterials(config,scope.book.objects)});
  }

  async action(scope,kind,id) {
    const config=scope.book.materials||emptyMaterials();
    if(kind==='atlas-export'&&config.atlas) {
      const bytes=Uint8Array.from(atob(config.atlas.data.split(',')[1]),char=>char.charCodeAt(0));
      if(await this.studio.bridge.exportFile('png','Atlas des textures.png',bytes)) this.studio.notify('Atlas des textures exporté.');
      return;
    }
    if(scope.source.blocked||scope.busy) return;
    if(kind==='atlas') this.atlas(scope,config);
    if(kind==='new'||kind==='edit') await this.editor(scope,config,id);
  }

  atlas(scope,config) {
    const rev=scope.source.rev;
    this.studio.show('scene-atlas-editor','Regrouper des textures','<form data-texture-atlas class="section-stack">'+
      '<label class="field">Images à réunir<input type="file" name="files" accept="image/png,image/webp,image/jpeg" multiple required></label>'+
      '<p class="small-copy">Choisis de une à douze images qui doivent être chargées ensemble.</p>'+
      '<img class="scene-atlas-preview" alt="Aperçu de l’atlas" hidden><p class="small-copy" role="status"></p>'+
      '<div class="dialog-actions"><button class="button primary" type="submit" disabled>Enregistrer l’atlas</button></div></form>');
    const form=this.modal.querySelector('[data-texture-atlas]'),status=form.querySelector('[role=status]'),preview=form.querySelector('img');
    let draft=null,ticket=0;
    form.elements.files.addEventListener('change',async()=>{
      const version=++ticket;
      draft=null;preview.hidden=true;
      form.querySelector('button').disabled=true;
      try {
        const {makeTextureAtlas}=await import('./scene-material-view.mjs');
        const result=await makeTextureAtlas([...form.elements.files.files]);
        if(version!==ticket||!form.isConnected) return;
        const old=new Map((config.atlas?.regions||[]).map(row=>[row.name,row.id]));
        const used=new Set();
        for(const row of result.regions) if(old.has(row.name)&&!used.has(row.name)) {
          row.id=old.get(row.name);used.add(row.name);
        }
        try {sceneMaterials({...config,atlas:result},scope.book.objects);}
        catch(error) {
          if(config.nodes.some(row=>row.pattern==='atlas'&&!result.regions.some(region=>region.id===row.region))) {
            throw new Error('Choisis aussi les images déjà utilisées par les matériaux ou change d’abord leurs textures.');
          }
          throw error;
        }
        draft=result;preview.src=result.data;preview.hidden=false;
        status.textContent=result.regions.length+' images · '+result.width+' × '+result.height+' px';
        form.querySelector('button').disabled=false;
      } catch(error) {if(version===ticket) status.textContent=error.message;}
    });
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      const submit=event.submitter;
      if(!draft||submit.disabled) return;
      submit.disabled=true;
      try {
        if(!this.studio.current(scope)||rev!==scope.source.rev) throw new Error('La scène a changé. Regroupe les images à nouveau.');
        await this.save(scope,{...config,atlas:draft});
        if(form.isConnected) this.studio.close();
      } catch(error) {status.textContent=error.message;}
      finally {submit.disabled=false;}
    });
  }

  async editor(scope,config,id) {
    const rev=scope.source.rev,{nodeCanvas}=await import('./scene-material-view.mjs');
    if(!this.studio.current(scope)||rev!==scope.source.rev) return;
    const old=config.nodes.find(row=>row.id===id);
    const node=old||materialNode({name:'Matériau',id:crypto.randomUUID()},config.atlas);
    const regions=Object.fromEntries((config.atlas?.regions||[]).map(row=>[row.id,row.name]));
    const patterns=config.atlas?patternTypes:Object.fromEntries(Object.entries(patternTypes).filter(([id])=>id!=='atlas'));
    this.studio.show('scene-material-editor','Nœuds du matériau','<form data-material-form class="section-stack">'+
      '<label class="field">Nom du matériau<input name="name" required maxlength="72" value="'+e(node.name)+'"></label>'+
      '<div class="material-nodes"><fieldset><legend>Couleur</legend>'+color('Couleur de base','color',node.color)+
      color('Couleur du motif','accent',node.accent)+'</fieldset><fieldset><legend>Texture</legend>'+
      select('Motif','pattern',patterns,node.pattern)+(config.atlas?select('Image de l’atlas','region',regions,node.region):'')+
      '</fieldset><fieldset><legend>Masque</legend>'+select('Opacité','mask',maskTypes,node.mask)+'</fieldset></div>'+
      '<div class="field-line">'+number('Rugosité','roughness',node.roughness,.05,1)+number('Aspect métallique','metalness',node.metalness,0,1)+
      '<canvas width="96" height="96" role="img" aria-label="Aperçu du matériau"></canvas></div>'+
      '<p class="small-copy" role="status"></p><div class="dialog-actions">'+
      (old?'<button name="remove" class="button ghost" type="submit" formnovalidate>Retirer le matériau</button>':'')+
      '<button class="button primary" type="submit">Enregistrer</button></div></form>');
    const form=this.modal.querySelector('[data-material-form]'),status=form.querySelector('[role=status]'),canvas=form.querySelector('canvas');
    const atlasImage=config.atlas?new Image():null;
    const draft=()=>materialNode({...Object.fromEntries(new FormData(form)),id:node.id},config.atlas);
    const paint=()=>{
      try {
        const values=draft(),context=canvas.getContext('2d');
        if(form.elements.region) form.elements.region.closest('label').hidden=values.pattern!=='atlas';
        context.clearRect(0,0,96,96);
        context.drawImage(nodeCanvas(values,atlasImage?.complete&&atlasImage.naturalWidth?atlasImage:null,
          config.atlas?.regions.find(row=>row.id===values.region)),0,0,96,96);
        status.textContent='';
      } catch(error) {status.textContent=error.message;}
    };
    if(atlasImage) {atlasImage.onload=paint;atlasImage.src=config.atlas.data;}
    form.addEventListener('input',paint);paint();
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      const submit=event.submitter;
      if(submit.disabled) return;
      submit.disabled=true;
      try {
        if(!this.studio.current(scope)||rev!==scope.source.rev) throw new Error('La scène a changé. Rouvre le matériau.');
        const nodes=config.nodes.filter(row=>row.id!==node.id);
        if(submit.name!=='remove') nodes.push(draft());
        await this.save(scope,{...config,nodes});
        if(form.isConnected) this.studio.close();
      } catch(error) {status.textContent=error.message;}
      finally {submit.disabled=false;}
    });
  }
}
