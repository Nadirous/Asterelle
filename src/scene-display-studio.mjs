import { escapeHtml as e } from './model.mjs';
import { sceneDisplay } from './scene-display.mjs';

export const displayPanel='<details class="scene-display"><summary>Optimiser l’affichage</summary>'+
  '<label class="scene-check"><input type="checkbox" data-display-cull> Masquer les objets hors champ</label>'+
  '<button class="button" type="button" data-display-add>Ajouter un niveau de détail</button>'+
  '<p class="small-copy" data-display-metrics></p><div data-display-rows></div></details>';

export class SceneDisplayStudio {
  constructor(studio) {
    this.studio=studio;
    this.modal=studio.modal;
    studio.root.addEventListener('change',event=>{
      const scope=studio.scope;
      if(!event.target.matches('[data-display-cull]')||!scope?.panel.contains(event.target)) return;
      const config=scope.book.display||{rows:[]};
      void this.save(scope,{...config,cull:event.target.checked}).catch(error=>{this.update(scope);studio.notify(error.message);});
    });
    studio.root.addEventListener('click',event=>{
      const button=event.target.closest('button[data-display-add],button[data-display-edit]'),scope=studio.scope;
      if(button&&scope?.panel.contains(button)) this.open(scope,button.dataset.displayEdit);
    });
  }

  update(scope) {
    const {book,panel,source,busy}=scope,constraints=source.blocked||busy;
    const cull=panel.querySelector('[data-display-cull]');
    cull.checked=book.display?.cull===true;cull.disabled=constraints;
    panel.querySelector('[data-display-add]').disabled=constraints||book.objects.length<2;
    const list=panel.querySelector('[data-display-rows]');
    const labels=new Map(book.objects.map(row=>[row.id,row.name]));
    list.innerHTML=book.display?.rows.length?'<ul class="scene-note-list">'+book.display.rows.map(row=>
      '<li><span>'+e(labels.get(row.main))+' → '+e(labels.get(row.low))+'</span><small>'+row.distance+' m</small>'+
      '<button class="text-button" type="button" data-display-edit="'+e(row.main)+'"'+(constraints?' disabled':'')+'>Modifier</button></li>').join('')+'</ul>':
      '<p class="small-copy">Associe un volume détaillé à un modèle plus léger lorsque la caméra s’éloigne.</p>';
    this.metrics(scope,scope.viewport?.display?.stats);
  }

  metrics(scope,stats) {
    if(!this.studio.current(scope)) return;
    const status=scope.panel.querySelector('[data-display-metrics]');
    const text=stats&&(scope.book.display?.rows.length||scope.book.display?.cull)?
      stats.on+' volumes visibles · '+stats.off+' hors champ · '+stats.low+' modèles simplifiés':'';
    if(status.textContent!==text) status.textContent=text;
  }

  async save(scope,config) {
    await this.studio.persist(scope,{...scope.book,display:sceneDisplay(config,scope.book.objects)});
  }

  open(scope,id) {
    if(scope.source.blocked||scope.busy||scope.book.objects.length<2) return;
    const config=scope.book.display||{cull:false,rows:[]},existing=config.rows.find(row=>row.main===id),rev=scope.source.rev;
    const primary=existing?.main||scope.selected||scope.book.objects[0].id;
    const low=existing?.low||scope.book.objects.find(row=>row.id!==primary).id;
    const picker=(label,key,selected)=>'<label class="field">'+e(label)+'<select name="'+key+'" aria-label="'+e(label)+'">'+
      scope.book.objects.map(row=>'<option value="'+e(row.id)+'"'+(selected===row.id?' selected':'')+'>'+e(row.name)+'</option>').join('')+
      '</select></label>';
    this.studio.show('scene-display-editor','Niveau de détail','<form data-display-form class="section-stack">'+
      picker('Volume détaillé','main',primary)+picker('Volume simplifié','low',low)+
      '<label class="field">Distance de transition (m)<input name="distance" type="number" step="any" min="1" max="300" required value="'+(existing?.distance??12)+'"></label>'+
      '<label class="scene-check"><input name="hideSource" type="checkbox"'+(existing?.hideSource===false?'':' checked')+
      '> Masquer l’exemplaire du modèle simplifié à sa position d’origine</label><p class="small-copy" role="status"></p><div class="dialog-actions">'+
      (existing?'<button name="remove" class="button ghost" type="submit" formnovalidate>Retirer le niveau de détail</button>':'')+
      '<button class="button primary" type="submit">Enregistrer</button></div></form>');
    const form=this.modal.querySelector('[data-display-form]');
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      const submit=event.submitter;
      if(submit.disabled) return;
      submit.disabled=true;
      try {
        if(!this.studio.current(scope)||rev!==scope.source.rev) throw new Error('La scène a changé. Rouvre les niveaux de détail.');
        const fields=Object.fromEntries(new FormData(form)),rows=config.rows.filter(row=>row!==existing);
        if(submit.name!=='remove') rows.push({...fields,hideSource:fields.hideSource==='on'});
        await this.save(scope,{...config,rows});
        if(form.isConnected) this.studio.close();
      } catch(error) {form.querySelector('[role=status]').textContent=error.message;}
      finally {submit.disabled=false;}
    });
  }
}
