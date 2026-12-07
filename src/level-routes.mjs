import { escapeHtml } from './model.mjs';
import { icon } from './icons.mjs';
import { blocked, indexLevels, position, resolveExit } from './level-runtime.mjs';

const e=escapeHtml;
const coordinates=(level,index)=>position(level,index).map(value=>value+1).join(', ');
const option=(value,label)=>'<option value="'+e(value)+'">'+e(label)+'</option>';

export const routesMarkup='<details class="level-routes" id="level-routes"><summary>Carte des niveaux</summary>'+
  '<p class="small-copy" id="route-help">Choisis une sortie pour relier deux niveaux.</p>'+
  '<div class="level-route-form" id="route-form" hidden>'+
  '<h3 id="route-heading"></h3><div class="level-route-fields">'+
  '<div class="field"><label for="route-level">Niveau d’arrivée</label><select id="route-level"></select></div>'+
  '<div class="field" id="route-entry-field"><label for="route-entry">Point d’arrivée</label><select id="route-entry"></select></div>'+
  '<button class="button primary" type="button" id="route-save">Enregistrer la liaison</button></div></div>'+
  '<div class="level-network" id="level-network"></div></details>';

export class LevelRoutes {
  constructor(root,{open,save}) {
    this.root=root;
    this.open=open;
    this.save=save;
    this.levelMenu=root.querySelector('#route-level');
    this.entryMenu=root.querySelector('#route-entry');
    this.levels=new Map();
    this.levelMenu.addEventListener('change',()=>this.updateEntries());
    this.entryMenu.addEventListener('change',()=>this.updateSave());
    root.addEventListener('click',event=>{
      const exit=event.target.closest('button[data-route-path]');
      if(exit) this.open(exit.dataset.routePath,Number(exit.dataset.routeCell));
      else if(this.active && event.target.closest('#route-save')) {
        const levelId=this.levelMenu.value;
        this.save(this.active.cell,levelId?{levelId,entry:Number(this.entryMenu.value)}:null);
      }
    });
  }

  updateCatalog(records) {
    this.levels=indexLevels(records);
    const markup=records.filter(record=>record.level).map(record=>{
      const {level}=record;
      const exits=level.layers.objects.flatMap((tile,index)=>{
        if(tile!=='exit') return [];
        const exit=resolveExit(level,index,this.levels);
        const destination=exit.kind==='linked'?e(exit.record.title)+' <small>· Arrivée '+coordinates(exit.record.level,exit.entry)+'</small>':
          exit.kind==='broken'?e(exit.reason):'Fin du jeu';
        return ['<li><button type="button" class="text-button" data-route-path="'+e(record.path)+'" data-route-cell="'+index+'">'+
          'Sortie '+coordinates(level,index)+'</button>'+icon('arrow')+
          '<span class="'+(exit.kind==='broken'?'route-broken':'')+'">'+destination+'</span></li>'];
      }).join('');
      return '<section class="level-node"><h3>'+e(record.title)+'</h3>'+
        (exits?'<ul>'+exits+'</ul>':'<p class="small-copy">Aucune sortie placée.</p>')+'</section>';
    }).join('');
    const network=this.root.querySelector('#level-network');
    if(network.dataset.layout!==markup) {
      network.dataset.layout=markup;
      network.innerHTML=markup;
    }
  }

  inspect(record,cell,playing) {
    const form=this.root.querySelector('#route-form');
    const editable=!playing && record?.level?.layers.objects[cell]==='exit';
    form.hidden=!editable;
    this.root.querySelector('#route-help').hidden=editable;
    this.root.hidden=playing;
    if(!editable) {
      this.active=null;
      return;
    }
    const link=record.level.links?.[cell];
    const key=JSON.stringify([record.path,cell,link]);
    const changed=this.active?.key!==key;
    const known=link && !this.levels.get(link.levelId);
    const current=changed?(link?.levelId||''):this.levelMenu.value;
    this.active={key,cell,record};
    this.root.querySelector('#route-heading').textContent='Sortie '+coordinates(record.level,cell);
    const options=option('','Fin du jeu')+[...this.levels].filter(([,target])=>target).map(([id,target])=>option(id,target.title)).join('')+
      (known?option(link.levelId,'Destination introuvable ou ambiguë'):'');
    if(this.levelMenu.dataset.options!==options) {
      this.levelMenu.dataset.options=options;
      this.levelMenu.innerHTML=options;
    }
    this.levelMenu.value=current;
    this.updateEntries(changed&&link?String(link.entry):undefined);
  }

  updateEntries(preferred) {
    const id=this.levelMenu.value;
    const target=this.levels.get(id);
    const oldTarget=this.entryMenu.dataset.target;
    const selected=preferred??(oldTarget===id?this.entryMenu.value:'');
    const entries=target?.level.layers.objects.flatMap((tile,index)=>
      tile==='spawn'?[{index,label:'Départ '+coordinates(target.level,index),disabled:blocked(target.level,index)}]:[])||[];
    this.entryMenu.dataset.target=id;
    const options=option('','Choisir un départ')+entries.map(({index,label,disabled})=>
      '<option value="'+index+'"'+(disabled?' disabled':'')+'>'+e(label)+(disabled?' · bloqué':'')+'</option>').join('');
    if(this.entryMenu.dataset.options!==options) {
      this.entryMenu.dataset.options=options;
      this.entryMenu.innerHTML=options;
    }
    this.entryMenu.value=entries.some(({index})=>String(index)===selected)?selected:'';
    this.root.querySelector('#route-entry-field').hidden=!id;
    this.updateSave();
  }

  updateSave() {
    const id=this.levelMenu.value;
    const target=this.levels.get(id);
    this.root.querySelector('#route-save').disabled=!!this.active?.record.conflict ||
      (!!id && (!target || !this.entryMenu.value || blocked(target.level,Number(this.entryMenu.value))));
  }

  focus() {
    this.root.open=true;
    this.levelMenu.focus();
  }
}
