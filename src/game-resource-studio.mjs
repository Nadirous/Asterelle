import { escapeHtml as e } from './model.mjs';
import { freshScene, importModel, sceneForm, sceneObject } from './game-scene.mjs';
import { makeResource, resourceMotifs, resourceThemes, resourceTypes } from './game-resource-factory.mjs';

const select=(label,name,options)=>'<label class="field">'+e(label)+'<select name="'+name+'">'+
  Object.entries(options).map(([id,title])=>'<option value="'+id+'">'+e(title)+'</option>').join('')+'</select></label>';

export class GameResourceStudio {
  constructor(assets) {
    this.assets=assets;
    this.modal=assets.modal;
    this.modal.addEventListener('close',()=>this.release());
  }

  release() {
    this.urls?.forEach(url=>URL.revokeObjectURL(url));
    this.views?.forEach(view=>view.close());
    this.urls=[];
    this.views=[];
    this.request=null;
  }

  open(scope) {
    this.release();
    this.assets.show('asset-create','Créer une ressource','<form class="section-stack" data-resource-creator>'+
      '<label class="field">Nom de la ressource<input name="name" required maxlength="70"></label><div class="resource-fields">'+
      select('Format','type',resourceTypes)+select('Ambiance','theme',resourceThemes)+select('Motif','motif',resourceMotifs)+'</div>'+
      '<div class="field-line"><button class="button primary" type="submit">Créer deux variantes</button>'+
      '<p class="small-copy" role="status">Création locale, sans compte IA.</p></div>'+
      '<div class="resource-variants"></div></form>');
    const form=this.modal.querySelector('[data-resource-creator]');
    form.addEventListener('submit',event=>{
      event.preventDefault();
      void this.create(scope,form);
    });
  }

  async create(scope,form) {
    if(!this.assets.current(scope)||!form.isConnected) return;
    this.release();
    const request=Symbol(),fields=Object.fromEntries(new FormData(form));
    this.request=request;
    const output=form.querySelector('.resource-variants'),status=form.querySelector('[role=status]');
    const create=form.querySelector('button[type=submit]');
    const active=()=>this.request===request&&form.isConnected&&this.assets.current(scope);
    create.disabled=true;
    status.textContent='Préparation des variantes…';
    output.replaceChildren();
    try {
      const variants=await Promise.all([0,1].map(index=>makeResource(fields,index)));
      if(!active()) return;
      const clean=fields.name.replace(/[^\p{L}\p{M}\p{N} _-]/gu,' ').trim().replace(/^[ _-]+/,'')||'Ressource';
      for(const [index,resource] of variants.entries()) {
        const label='Variante '+(index+1),name=clean+' - '+(index+1)+'.'+resource.kind;
        const card=document.createElement('section');
        card.className='card resource-variant';
        card.innerHTML='<h3>'+label+'</h3><div class="resource-media"></div><div class="field-line">'+
          '<button class="button" type="button" data-resource-download>Télécharger cette variante</button>'+
          (this.assets.bridge.saveGeneratedAsset?'<button class="button primary" type="button" data-resource-save>Ranger dans le projet</button>':'')+
          '</div>';
        output.append(card);
        const area=card.querySelector('.resource-media');
        card.querySelector('[data-resource-download]').addEventListener('click',event=>this.save(scope,resource,name,event.target,status,false));
        card.querySelector('[data-resource-save]')?.addEventListener('click',event=>this.save(scope,resource,name,event.target,status,true));
        if(resource.kind==='glb') {
          const {SceneViewport}=await import('./game-scene-view.mjs');
          if(!active()) return;
          area.innerHTML='<div class="scene-picture"><canvas role="img" aria-label="'+label+' du modèle 3D"></canvas></div>';
          const mesh=sceneForm({id:'resource',shape:'model',format:'glb',data:importModel(resource.bytes,'glb')});
          const viewport=new SceneViewport(area.querySelector('canvas'));
          this.views.push(viewport);
          await viewport.load({...freshScene(),forms:[mesh],objects:[sceneObject({id:mesh.id,form:mesh.id,name:fields.name})]});
          if(!active()) return;
          viewport.frame(mesh.id);
          viewport.spin=true;
        } else {
          const url=URL.createObjectURL(new Blob([resource.bytes],{type:resource.mime}));
          this.urls.push(url);
          area.innerHTML=resource.kind==='png'?'<img alt="'+label+'" src="'+e(url)+'">':
            '<audio controls preload="metadata" aria-label="'+label+'" src="'+e(url)+'"></audio>';
        }
      }
      status.textContent='Deux variantes prêtes à essayer.';
    } catch(error) {
      if(active()) status.textContent=error.message;
    } finally {
      if(active()) create.disabled=false;
    }
  }

  async save(scope,resource,name,button,status,local) {
    if(button.disabled||!this.assets.current(scope)) return;
    const {bridge}=this.assets;
    button.disabled=true;
    try {
      if(local) {
        const path=await bridge.saveGeneratedAsset(...this.assets.args(scope),resource.kind,name,resource.bytes);
        status.textContent='Rangée dans '+path.split('/').slice(-2).join('/')+'.';
        void this.assets.scan(scope);
      } else if(await bridge.exportFile(resource.kind,name,resource.bytes)) {
        status.textContent='Variante exportée.';
      }
    } catch(error) {status.textContent=error.message;}
    finally {button.disabled=false;}
  }
}
