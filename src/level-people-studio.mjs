import { escapeHtml as e } from './model.mjs';
import { position } from './level-runtime.mjs';
import { actorVariant, actorRouteOpen, freshPeople, levelActor, levelPeople } from './level-people.mjs';

const action=(kind,label,id='',style='button')=>'<button type="button" class="'+style+'" data-people-action="'+kind+'" data-people-id="'+e(id)+'">'+e(label)+'</button>';
const input=(label,name,value,attrs='')=>'<label class="field">'+e(label)+'<input name="'+name+'" value="'+e(value)+'" '+attrs+'></label>';
const picker=(label,items,selected)=>'<label class="field">'+e(label)+'<select name="variant" aria-label="'+e(label)+'">'+
  [['','Apparence d’origine'],...items.map(row=>[row.id,row.name])].map(([id,name])=>
    '<option value="'+e(id)+'"'+(selected===id?' selected':'')+'>'+e(name)+'</option>').join('')+'</select></label>';
const coord=(level,index)=>position(level,index).map(n=>n+1).join(', ');

export const peoplePanel='<details class="level-checks" id="level-people"><summary>Personnages du niveau</summary>'+
  '<p class="small-copy">Choisis le départ et l’arrivée d’une patrouille sur la carte. Pour un personnage immobile, garde la même case.</p>'+
  '<div class="field-line">'+action('origin','Marquer le départ du personnage')+action('actor','Placer le personnage')+
  action('variant','Créer une variante')+action('player','Choisir l’apparence du joueur')+'</div><div class="level-people-list"></div></details>';

export class LevelPeopleStudio {
  constructor({root,modal,show,close,notify,context,save}) {
    Object.assign(this,{root,modal,show,close,notify,context,save});
    root.addEventListener('click',event=>{
      const control=event.target.closest('button[data-people-action]');
      if(!control||!root.contains(control)) return;
      try {this.action(control.dataset.peopleAction,control.dataset.peopleId);}
      catch(error) {this.notify(error.message);}
    });
  }

  update(panel,record,index,playing) {
    if(!panel||!record?.level) return;
    panel.hidden=!!playing;
    if(playing) return;
    const people=record.level.people||freshPeople();
    const origin=this.origin?.path===record.path?this.origin.index:null;
    const target=panel.querySelector('.level-people-list');
    const html=(origin===null?'':'<p class="small-copy">Départ · '+coord(record.level,origin)+'</p>')+
      '<ul class="level-platform-items">'+people.variants.map(row=>'<li><span>'+e(row.name)+' · '+row.speed+' %'+(people.player===row.id?' · Joueur':'')+'</span>'+
      action('variant','Modifier '+row.name,row.id,'text-button')+'</li>').join('')+
      people.actors.map(row=>'<li><span>'+e(row.name)+' · '+coord(record.level,row.start)+(row.start===row.end?' · Immobile':' → '+coord(record.level,row.end))+
      '</span>'+action('actor','Modifier '+row.name,row.id,'text-button')+'</li>').join('')+'</ul>';
    if(target.dataset.markup!==html){target.dataset.markup=html;target.innerHTML=html;}
    for(const node of panel.querySelectorAll('button[data-people-action]')) {
      node.disabled=record.conflict||node.dataset.peopleAction==='actor'&&!node.dataset.peopleId&&origin===null||
        node.dataset.peopleAction==='player'&&!people.variants.length;
    }
  }

  action(kind,id) {
    const {record,index,playing}=this.context();
    if(playing||!record?.level||record.conflict) return;
    const {level}=record,people=level.people||freshPeople();
    if(kind==='origin') {
      this.origin={path:record.path,index};
      this.update(this.root.querySelector('#level-people'),record,index,false);
      return;
    }
    const variants=people.variants,actors=people.actors;
    const existing=kind==='variant'?variants.find(row=>row.id===id):actors.find(row=>row.id===id);
    const start=this.origin?.path===record.path?this.origin.index:index;
    const fields=existing||(kind==='actor'?levelActor({id:crypto.randomUUID(),name:'Gardien',start,end:index},level,variants):
      actorVariant({id:crypto.randomUUID(),name:'Variante '+(variants.length+1)}));
    let markup;
    if(kind==='variant') markup=input('Nom de la variante','name',fields.name,'maxlength="65" required')+
      '<div class="field-line">'+input('Teinte','color',fields.color,'type="color"')+
      input('Cadence de l’animation (%)','speed',fields.speed,'type="number" min="25" max="250" required')+'</div>'+
      '<p class="small-copy">Les variantes utilisent les animations définies dans Personnage animé.</p>';
    if(kind==='player') markup=picker('Variante du joueur',variants,people.player);
    if(kind==='actor') {
      markup=input('Nom du personnage','name',fields.name,'maxlength="65" required')+picker('Apparence du personnage',variants,fields.variant)+
        '<p class="small-copy">Départ '+coord(level,fields.start)+' · Arrivée '+coord(level,fields.end)+'</p>'+
        '<div class="field-line">'+input('Durée de la patrouille (ms)','travel',fields.travel,'type="number" min="300" max="12000" required')+
        input('Distance de réaction (cases)','radius',fields.radius,'type="number" min="1" max="5" required')+'</div>'+
        input('Message quand le joueur approche','message',fields.message,'maxlength="160" placeholder="Ex. Bienvenue près du phare"');
    }
    this.show('level-people-editor',{variant:'Variante de personnage',player:'Apparence du joueur',actor:'Personnage du niveau'}[kind],
      '<form class="section-stack" data-people-form>'+markup+'<p class="small-copy" role="status"></p><div class="dialog-actions">'+
      (existing?'<button name="remove" class="button ghost" type="submit" formnovalidate>Retirer</button>':'')+
      '<button class="button primary" type="submit">Enregistrer</button></div></form>');
    this.modal.querySelector('[data-people-form]').addEventListener('submit',event=>{
      event.preventDefault();
      const form=event.currentTarget,data=Object.fromEntries(new FormData(form)),next={...people};
      try {
        const active=this.context();
        if(active.playing||active.record?.path!==record.path||active.record.text!==record.text) throw new Error('Le niveau a changé. Rouvre le personnage.');
        const remove=event.submitter?.name==='remove';
        if(kind==='player') next.player=data.variant;
        if(kind==='variant') next.variants=[...variants.filter(row=>row!==existing),...(remove?[]:[actorVariant({...fields,...data})])];
        if(kind==='actor') {
          if(!remove&&!actorRouteOpen(level,fields.start,fields.end)) throw new Error('Le trajet doit rester sur un sol praticable, sans mur ni obstacle.');
          next.actors=[...actors.filter(row=>row!==existing),...(remove?[]:[levelActor({...fields,...data},level,variants)])];
        }
        if(this.save({...level,people:levelPeople(next,level)})) {
          if(kind==='actor') this.origin=null;
          this.close();
          this.update(this.root.querySelector('#level-people'),this.context().record,index,false);
        }
      } catch(error) {form.querySelector('[role=status]').textContent=error.message;}
    });
  }
}
