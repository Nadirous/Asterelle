import { escapeHtml as e } from './model.mjs';
import { store } from './storage.mjs';
import { previewRoutine, routineActions, routineFields, routineTriggers } from './cowork-routines.mjs';

const select=(label,name,options,current)=>'<label class="field">'+e(label)+'<select name="'+name+'" aria-label="'+e(label)+'">'+
  Object.entries(options).map(([id,title])=>'<option value="'+e(id)+'"'+(id===current?' selected':'')+'>'+e(title)+'</option>').join('')+'</select></label>';
const action=(kind,label,id='',style='button')=>'<button type="button" class="'+style+'" data-routine-action="'+kind+'"' +
  ' data-routine-id="'+e(id)+'">'+e(label)+'</button>';
export const routineMarkup='<details class="cowork-comparison" id="cowork-routines"><summary>Automatiser le suivi d’un projet</summary>'+
  '<div class="section-stack"><p class="small-copy">Relie une condition à des actions locales et vérifie leur aperçu avant de les appliquer.</p>'+
  action('new','Créer un scénario')+'<div data-office-routines></div></div></details>';

export class CoworkRoutineStudio {
  constructor(office,context,save) {
    Object.assign(this,{office,context,save});
    office.root.addEventListener('click',event=>{
      const control=event.target.closest('button[data-routine-action]');
      if(!control||!office.isVisible()) return;
      const {routineAction:kind,routineId:id}=control.dataset;
      try {
        if(kind==='new'||kind==='edit') this.editor(id);
        if(kind==='preview') this.preview(id);
      } catch(error) {office.notify(error.message);}
    });
  }

  key() {return 'cowork-routines:'+JSON.stringify(this.office.missionContext().vault||'demo');}
  read() {
    const rows=store.read(this.key(),[]);
    return Array.isArray(rows)?rows.slice(0,30):[];
  }
  update() {
    const area=this.office.root.querySelector('#cowork-routines');
    if(!area) return;
    area.querySelector('[data-routine-action=new]').disabled=!this.office.missionContext().projects.length;
    const target=area.querySelector('[data-office-routines]');
    const rows=this.read(),projects=this.office.missionContext().projects;
    const markup=rows.length?'<ul class="claude-inbox-list">'+rows.map(row=>{
      const title=projects.find(project=>project.path===row.project)?.title;
      return '<li><div><strong>'+e(row.name)+'</strong><p class="small-copy">'+e(title||'Projet introuvable')+
        ' · '+e(routineTriggers[row.trigger])+' · '+row.actions.length+' actions</p></div><div class="field-line">'+
        action('edit','Modifier '+row.name,row.id,'text-button')+
        (title?action('preview','Simuler '+row.name,row.id):'')+'</div></li>';
    }).join('')+'</ul>':'';
    if(target.dataset.markup!==markup){target.dataset.markup=markup;target.innerHTML=markup;}
  }

  editor(id) {
    const {projects}=this.office.missionContext();
    if(!projects.length) throw new Error('Crée un projet avant de préparer un scénario.');
    const key=this.key(),rows=this.read(),existing=rows.find(row=>row.id===id);
    const entries={'':'Choisir…',...Object.fromEntries(projects.map(row=>[row.path,row.title]))};
    const draft=[...(existing?.actions||[{kind:'task',text:''}])];
    const suggested=projects.find(row=>row.path===this.office.scope.projectPath)?.path||projects[0].path;
    this.office.show('cowork-routine','Scénario par blocs','<form data-routine-editor class="section-stack">'+
      '<label class="field">Nom du scénario<input name="name" maxlength="65" required value="'+e(existing?.name||'')+'"></label>'+
      '<div class="field-line">'+select('Projet du scénario','project',entries,existing?.project||suggested)+
      select('Déclencheur','trigger',routineTriggers,existing?.trigger||'manual')+'</div>'+
      '<h3>Actions dans l’ordre</h3><div data-routine-steps></div>'+
      '<button class="button" type="button" data-routine-add>Ajouter une action</button>'+
      '<p class="small-copy" role="status"></p><div class="dialog-actions">'+
      (existing?'<button name="remove" class="button ghost" type="submit" formnovalidate>Retirer le scénario</button>':'')+
      '<button class="button primary" type="submit">Enregistrer le scénario</button></div></form>');
    const form=document.querySelector('[data-routine-editor]'),steps=form.querySelector('[data-routine-steps]');
    const capture=()=>[...steps.children].forEach((row,index)=>{
      draft[index]={kind:row.querySelector('select').value,text:row.querySelector('input').value};
    });
    const paint=()=>{
      steps.innerHTML=draft.map((row,index)=>'<fieldset><legend>Action '+(index+1)+'</legend><div class="field-line">'+
        select('Type d’action '+(index+1),'kind-'+index,routineActions,row.kind)+
        '<label class="field">Texte de l’action '+(index+1)+'<input name="text-'+index+'" required maxlength="220" value="'+e(row.text)+'"></label>'+
        (draft.length>1?'<button class="text-button" type="button" data-step-remove="'+index+'">Retirer</button>':'')+
        '</div></fieldset>').join('');
      form.querySelector('[data-routine-add]').disabled=draft.length>=8;
    };
    paint();
    form.querySelector('[data-routine-add]').addEventListener('click',()=>{capture();draft.push({kind:'note',text:''});paint();});
    steps.addEventListener('click',event=>{
      const button=event.target.closest('[data-step-remove]');
      if(button) {capture();draft.splice(Number(button.dataset.stepRemove),1);paint();}
    });
    form.addEventListener('submit',event=>{
      event.preventDefault();
      try {
        if(key!==this.key()) throw new Error('Le coffre actif a changé.');
        capture();
        const remove=event.submitter?.name==='remove';
        const now=this.read();
        if(!existing&&now.length>=30) throw new Error('Garde au maximum trente scénarios dans ce coffre.');
        const next=remove?now.filter(row=>row.id!==existing?.id):
          [...now.filter(row=>row.id!==existing?.id),routineFields({...Object.fromEntries(new FormData(form)),actions:draft,id:existing?.id||crypto.randomUUID()})];
        store.write(key,next);
        this.office.close();this.update();
      } catch(error) {form.querySelector('[role=status]').textContent=error.message;}
    });
  }

  preview(id) {
    const routine=this.read().find(row=>row.id===id);
    if(!routine) return;
    const context=this.context(routine.project);
    if(!context) throw new Error('Le projet de ce scénario est introuvable.');
    const plan=previewRoutine(routine,context);
    this.office.show('cowork-routine-preview','Simulation de '+routine.name,'<div class="section-stack">'+
      '<p>'+e(context.title)+' · '+e(routineTriggers[routine.trigger])+'</p><p role="status" data-routine-feedback>'+
      (plan.ready?'Condition remplie · '+plan.actions.length+' modifications proposées.':'La condition n’est pas remplie.')+'</p>'+
      '<p class="small-copy">'+plan.open+' tâches ouvertes · '+plan.due+' arrivées à échéance.</p>'+
      (plan.actions.length?'<ol>'+plan.actions.map(row=>'<li><strong>'+routineActions[row.kind]+'</strong> · '+e(row.text)+'</li>').join('')+'</ol>'+
        '<div class="dialog-actions"><button class="button primary" type="button" data-routine-apply>Appliquer au projet</button></div>':'')+'</div>');
    document.querySelector('[data-routine-apply]')?.addEventListener('click',async event=>{
      const button=event.currentTarget,status=document.querySelector('[data-routine-feedback]');
      button.disabled=true;
      try {
        await this.save(context,plan.text);
        status.textContent='Modifications enregistrées dans le projet.';
        button.hidden=true;
      } catch(error) {status.textContent=error.message;button.disabled=false;}
    });
  }
}
