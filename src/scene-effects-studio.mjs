import { escapeHtml as e } from './model.mjs';
import { defaultEffects, sceneEffects } from './scene-effects.mjs';

const number=(label,name,value,min,max)=>'<label class="field">'+e(label)+'<input type="number" step="any" name="'+name+'" value="'+value+
  '" min="'+min+'" max="'+max+'" required></label>';
const check=(label,name,value)=>'<label class="scene-check"><input name="'+name+'" type="checkbox"'+(value?' checked':'')+'> '+e(label)+'</label>';

export const effectsPanel='<details class="scene-effects"><summary>Finitions de la vue 3D</summary>'+
  '<button class="button" type="button" data-effects-edit>Régler l’image et les reflets</button><p class="small-copy" data-effects-status></p></details>';

export class SceneEffectsStudio {
  constructor(studio) {
    this.studio=studio;
    this.modal=studio.modal;
    studio.root.addEventListener('click',event=>{
      const button=event.target.closest('button[data-effects-edit]'),scope=studio.scope;
      if(button&&scope?.panel.contains(button)) this.open(scope);
    });
  }

  update(scope) {
    const {book,panel,source,busy}=scope;
    panel.querySelector('[data-effects-edit]').disabled=source.blocked||busy;
    const fx=book.effects;
    const summary=fx?[
      fx.contrast?'Contraste ajusté':'',
      fx.fog?'Brouillard':'',
      fx.depth?'Profondeur de champ':'',
      fx.shadows?'Ombres de contact':'',
      fx.probe.object?'Reflets · '+(book.objects.find(row=>row.id===fx.probe.object)?.name||'volume'):'',
    ].filter(Boolean).join(' · '):'';
    panel.querySelector('[data-effects-status]').textContent=summary;
  }

  open(scope) {
    if(scope.source.blocked||scope.busy) return;
    const fx=scope.book.effects||defaultEffects,rev=scope.source.rev;
    const choices=scope.book.objects.map(object=>'<option value="'+e(object.id)+'"'+(fx.probe.object===object.id?' selected':'')+'>'+e(object.name)+'</option>').join('');
    this.studio.show('scene-effects-editor','Image et reflets','<form data-effects-form class="section-stack">'+
      '<fieldset class="scene-triple"><legend>Image</legend>'+number('Contraste','contrast',fx.contrast,-.7,.7)+
      check('Profondeur de champ','depth',fx.depth)+number('Distance de mise au point (m)','focus',fx.focus,.2,180)+
      number('Flou hors focus','blur',fx.blur,.001,.12)+'</fieldset>'+
      '<fieldset class="scene-triple"><legend>Brouillard</legend>'+check('Afficher le brouillard','fog',fx.fog)+
      '<label class="field">Couleur du brouillard<input type="color" name="fogColor" value="'+fx.fogColor+'"></label>'+
      number('Début du brouillard (m)','fogNear',fx.fogNear,0,180)+number('Fin du brouillard (m)','fogFar',fx.fogFar,.01,240)+'</fieldset>'+
      '<fieldset class="scene-triple"><legend>Contact au sol</legend>'+check('Afficher les ombres de contact','shadows',fx.shadows)+
      number('Étendue de l’ombre','shadowSize',fx.shadowSize,.4,3)+'</fieldset>'+
      '<fieldset class="scene-triple"><legend>Sonde de réflexion</legend><label class="field">Volume qui reçoit les reflets'+
      '<select name="probe" aria-label="Volume qui reçoit les reflets"><option value="">Aucun</option>'+choices+'</select></label>'+
      number('Force des reflets','probe-power',fx.probe.power,.2,3)+'</fieldset>'+
      '<p class="small-copy" role="status"></p><div class="dialog-actions"><button class="button primary" type="submit">Enregistrer</button></div></form>');
    const form=this.modal.querySelector('[data-effects-form]');
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      const control=event.submitter;
      if(control.disabled) return;
      control.disabled=true;
      try {
        if(!this.studio.current(scope)||rev!==scope.source.rev) throw new Error('La scène a changé. Rouvre les finitions.');
        const values=Object.fromEntries(new FormData(form));
        const effects=sceneEffects({...values,depth:values.depth==='on',fog:values.fog==='on',shadows:values.shadows==='on',
          probe:{object:values.probe,power:values['probe-power']}},scope.book.objects);
        await this.studio.persist(scope,{...scope.book,effects});
        if(form.isConnected) this.studio.close();
      } catch(error) {form.querySelector('[role=status]').textContent=error.message;}
      finally {control.disabled=false;}
    });
  }
}
