import { escapeHtml, searchFolders, titleOf } from './model.mjs';
import { icon } from './icons.mjs';
import { store } from './storage.mjs';
import { canReserve, freeSlots, slotOptions } from './calendar.mjs';
import { cleanTaskFilters, closeTasks, defaultTaskFilters, energyLabels, ensureTaskId, filteredTasks, inTaskFolder, minutesLabel,
  reviseTask, taskFields, taskGroups, tasksIn, validTaskDay } from './tasks.mjs';
import './task-planner.css';

const e=escapeHtml;
const statuses={all:'Toutes les tâches',active:'À faire',done:'Terminées',clarify:'À clarifier',quick:'Tâches rapides'};
const sorter={note:'Ordre des notes',minutes:'Durée estimée',energy:'Niveau d’énergie'};
const option=(value,label,selected)=>'<option value="'+e(value)+'"'+(selected===value?' selected':'')+'>'+e(label)+'</option>';
const options=(items,selected)=>Object.entries(items).map(([id,label])=>option(id,label,selected)).join('');
const field=(key,label,control)=>'<div class="field"><label for="planner-'+key+'">'+e(label)+'</label>'+control+'</div>';
const input=(key,label,value,attributes='')=>field(key,label,'<input id="planner-'+key+'" name="'+key+
  '" value="'+e(value??'')+'" '+attributes+'>');
const number=(key,label,value,min,max,required=false)=>input(key,label,value,
  'type="number" step="1" min="'+min+'" max="'+max+'"'+(required?' required':''));
const select=(key,label,items,current)=>field(key,label,'<select id="planner-'+key+'" name="'+key+'">'+options(items,current)+'</select>');
const action=(name,label,{path='',index='',value='',style='button',aria='',pressed}={})=>
  '<button class="'+style+'" type="button" data-planner="'+name+'" data-plan-path="'+e(path)+'" data-plan-line="'+e(index)+
  '" data-plan-value="'+e(value)+'"'+(aria?' aria-label="'+e(aria)+'"':'')+(pressed===undefined?'':' aria-pressed="'+pressed+'"')+'>'+e(label)+'</button>';
const taskAction=(operation,label,task)=>action(operation,label,{path:task.note.path,index:task.index,style:'text-button',
  aria:label+' · '+task.label});
const submit=label=>'<div class="dialog-actions"><button type="submit" class="button primary">'+e(label)+'</button></div></form>';

function taskRow(task) {
  const title=task.label||task.title;
  const details=[task.due||'',task.minutes?minutesLabel(task.minutes):'',energyLabels[task.energy]||'',
    task.vagueDate?'Échéance à préciser · '+task.vagueDate:'',task.needsClarity?'À clarifier':''].filter(Boolean);
  return '<li class="task-row"><button type="button" class="tick '+(task.done?'done':'')+'" data-task="'+task.index+
    '" data-task-path="'+e(task.note.path)+'" aria-label="'+e((task.done?'Remettre à faire':'Terminer')+' · '+title)+
    '" aria-pressed="'+task.done+'">'+(task.done?'✓':'')+'</button><div class="planner-task-body"><strong>'+e(title)+'</strong>'+
    (details.length?'<small>'+e(details.join(' · '))+'</small>':'')+
    (task.excerpt?'<details><summary>Passage d’origine</summary><p>'+e(task.excerpt)+'</p></details>':'')+
    '</div><div class="planner-task-actions"><button type="button" class="wiki-link" data-note="'+e(task.note.path)+'">'+e(titleOf(task.note.path))+
    '</button>'+taskAction('edit','Modifier',task)+(!task.done?taskAction('reserve','Réserver du temps',task):'')+'</div></li>';
}

function taskResults(tasks,filters) {
  const groups=taskGroups(filteredTasks(tasks,filters),filters.order);
  return groups.length?groups.map(group=>(group.label?'<h3 class="planner-group">'+e(group.label)+'</h3>':'')+
    '<ul class="planner-task-list">'+group.entries.map(taskRow).join('')+'</ul>').join(''):
    '<p class="small-copy planner-empty">'+(tasks.length?'Aucune tâche pour ces filtres.':
      'Ajoute une tâche Markdown « - [ ] À faire » dans une note. Une date @AAAA-MM-JJ l’affiche dans le calendrier.')+'</p>';
}

export class TaskPlanner {
  constructor({show,close,notify,getVault,getNotes,getFolder,setFolder,agendaDay,saveTask,makeTask,addEvent,getEvents,revealDay,refresh,afterTask}) {
    Object.assign(this,{show,close,notify,getVault,getNotes,getFolder,setFolder,agendaDay,saveTask,makeTask,addEvent,getEvents,
      revealDay,refresh,afterTask});
    this.filters=defaultTaskFilters();
    this.expanded=false;
  }

  scope() {
    const key=this.getVault()?.key;
    if(this.key!==key) {
      this.key=key;
      this.filters=defaultTaskFilters();
      this.expanded=false;
    }
  }

  panel(tasks,notes,folder) {
    this.scope();
    const previous=$('#planner-filters');
    if(previous) this.expanded=previous.open;
    const folders=searchFolders(notes);
    if(folder&&folder!=='/'&&!folders.includes(folder)) folders.push(folder);
    const saved=this.key?store.read('agenda-task-filters:'+this.key,null):null;
    return '<section class="card inspector-section planner-section" aria-labelledby="planner-title"><header class="planner-heading">'+
      '<h2 id="planner-title">Tâches Markdown</h2><select class="control" id="project-filter" aria-label="Filtrer par dossier">'+
      option('','Tous les dossiers',folder)+option('/','À la racine',folder)+folders.map(item=>option(item,item,folder)).join('')+
      '</select></header><div class="field-line planner-shortcuts">'+
      action('quick','Tâches rapides',{pressed:this.filters.status==='quick'})+
      action('clarify','À clarifier',{pressed:this.filters.status==='clarify'})+action('duplicates','Comparer les tâches proches')+
      '</div><details id="planner-filters"'+(this.expanded?' open':'')+'><summary>Filtres et tri</summary>'+
      '<div class="planner-filter-grid">'+select('filter-status','État des tâches',statuses,this.filters.status)+
      select('filter-order','Regrouper par',sorter,this.filters.order)+
      number('filter-minutes','Durée maximale (minutes)',this.filters.minutes,1,1440)+
      select('filter-energy','Filtrer par énergie',{'':'Tous les niveaux',...energyLabels},this.filters.energy)+'</div>'+
      '<div class="field-line planner-filter-actions">'+action('save-filters','Mémoriser les filtres')+
        (saved?action('load-filters','Reprendre mes filtres'):'')+action('reset','Réinitialiser',{style:'text-button'})+'</div></details>'+
      '<div id="planner-task-results">'+taskResults(tasks,this.filters)+'</div></section>';
  }

  filterChanged(target) {
    const name=target.id.replace('planner-filter-','');
    if(!['status','minutes','energy','order'].includes(name)) return;
    this.scope();
    this.filters=cleanTaskFilters({...this.filters,[name]:target.value});
    this.refreshResults();
  }

  refreshResults() {
    const root=$('#planner-task-results');
    if(!root) {this.refresh();return;}
    const folder=this.getFolder();
    root.innerHTML=taskResults(tasksIn(this.getNotes()).filter(task=>inTaskFolder(task,folder)),this.filters);
    for(const name of ['quick','clarify']) {
      $('[data-planner="'+name+'"]')?.setAttribute('aria-pressed',String(this.filters.status===name));
    }
  }

  act(name,node) {
    this.scope();
    const {planPath,planLine,planValue}=node.dataset;
    if(name==='quick'||name==='clarify') {
      this.filters={...this.filters,status:this.filters.status===name?'all':name};
      const state=$('#planner-filter-status');
      if(state) state.value=this.filters.status;
      this.refreshResults();
    } else if(name==='save-filters') {
      if(!this.key) return;
      store.write('agenda-task-filters:'+this.key,{folder:this.getFolder(),filters:this.filters});
      this.refresh();
      this.notify('Filtres de tâches mémorisés.');
    } else if(name==='load-filters') {
      const saved=store.read('agenda-task-filters:'+this.key,null);
      if(!saved) return;
      this.setFolder(typeof saved.folder==='string'?saved.folder:'');
      this.filters=cleanTaskFilters(saved.filters);
      this.refresh();
    } else if(name==='reset') {
      this.filters=defaultTaskFilters();
      this.setFolder('');
      this.refresh();
    } else if(name==='duplicates') this.showDuplicates();
    else if(name==='edit'||name==='reserve') this.openTask(name,planPath,Number(planLine));
    else if(name==='propose') this.showSlots(node.closest('form'));
    else if(name==='pick-slot') {
      const form=node.closest('form');
      form.elements.time.value=planValue;
      form.elements.time.focus();
    }
  }

  note(path) {
    const note=this.getNotes().find(note=>note.path===path);
    if(!note || !this.key) throw new Error('Cette note n’est plus disponible.');
    return {path,key:this.key,text:note.text,rev:note.rev};
  }

  openCreate(path,source='') {
    this.scope();
    const note=this.note(path);
    this.source={note,excerpt:source.trim().slice(0,1200),action:'create'};
    this.show('planner-task',source?'Créer une action liée':'Ajouter une tâche',this.taskForm(null,source?'Créer l’action':'Ajouter',this.source.excerpt));
  }

  openTask(action,path,index) {
    const note=this.note(path);
    const task=tasksIn([note]).find(item=>item.index===index);
    if(!task) throw new Error('Cette tâche n’est plus disponible.');
    this.source={note,task,action};
    if(action==='edit') this.show('planner-task','Modifier la tâche',this.taskForm(task,'Enregistrer',task.excerpt));
    else this.show('planner-slot','Réserver du temps pour cette tâche',this.slotForm(task));
  }

  taskForm(task,label,excerpt='') {
    return '<form data-form="planner-task">'+(excerpt?'<div class="planner-excerpt"><strong>Passage d’origine</strong><p>'+e(excerpt)+'</p></div>':'')+
      input('title','Tâche',task?.label,'maxlength="180" required')+
      input('due','Échéance (facultative)',validTaskDay(task?.due)?task.due:'','type="date"')+
      '<div class="field-line">'+number('minutes','Estimation (minutes)',task?.minutes,1,1440)+
      select('energy','Niveau d’énergie',{'':'Non renseigné',...energyLabels},task?.energy??'')+'</div>'+
      '<label class="planner-check"><input type="checkbox" name="clarify" value="yes"'+(task?.needsClarity?' checked':'')+'>'+
      'Préciser la prochaine action</label>'+submit(label);
  }

  slotForm(task) {
    return '<form data-form="planner-slot"><p><strong>'+e(task.label||task.title)+'</strong></p><div class="field-line">'+
      input('day','Date du créneau',this.agendaDay(),'type="date" required')+
      input('time','Heure de début','09:00','type="time" required')+
      number('duration','Durée (minutes)',task.minutes??30,1,1440,true)+'</div><div class="field-line">'+
      number('bufferBefore','Marge avant (minutes)',0,0,180)+
      number('bufferAfter','Marge après (minutes)',0,0,180)+'</div>'+
      '<details><summary>Trouver un créneau libre</summary><div class="field-line">'+
      input('from','Plage à partir de','09:00','type="time"')+
      input('to','Plage jusqu’à','18:00','type="time"')+'</div>'+
      action('propose','Chercher les créneaux')+'<div id="planner-slots" role="status"></div></details>'+submit('Réserver le créneau');
  }

  showSlots(node) {
    const form=new FormData(node);
    const day=form.get('day');
    if(!validTaskDay(day)) throw new Error('Choisis une date valide.');
    const slots=freeSlots(this.getEvents(day),day,form.get('from'),form.get('to'),slotOptions(form));
    node.querySelector('#planner-slots').innerHTML=slots.length?
      '<div class="field-line planner-slots">'+slots.slice(0,24).map(slot=>action('pick-slot',slot,{value:slot,style:'button',aria:'Choisir '+slot})).join('')+
      '</div><p class="small-copy">Un rendez-vous sans durée occupe 30 minutes dans cette recherche.</p>':
      '<p class="small-copy">Aucun créneau disponible dans cette plage.</p>';
  }

  showDuplicates() {
    const scoped=tasksIn(this.getNotes()).filter(task=>inTaskFolder(task,this.getFolder()));
    const pairs=closeTasks(scoped);
    const row=task=>'<div><strong>'+e(task.label)+'</strong> <button type="button" class="wiki-link" data-note="'+e(task.note.path)+
      '">'+e(task.note.path)+'</button></div>';
    this.show('planner-duplicates','Tâches proches',pairs.length?'<ul class="planner-comparisons">'+
      pairs.map(({first,second})=>'<li>'+row(first)+row(second)+'</li>').join('')+'</ul>':'<p>Aucune paire de tâches proches dans ce dossier.</p>');
  }

  async submit(type,form,node) {
    const state=this.source;
    const submit=node.querySelector('button[type="submit"]');
    if(!state||submit.disabled) return;
    submit.disabled=true;
    try {
      if(type==='planner-slot') await this.reserve(state,form,node);
      else {
        const {note,task,excerpt}=state;
        const fields=taskFields(form,{id:task?.id??crypto.randomUUID(),excerpt:task?.excerpt??excerpt,column:task?.column,worked:task?.worked});
        const text=task?reviseTask(note.text,task.index,fields):this.makeTask(note.text,fields.title,fields.due,fields.meta);
        await this.saveTask(note,text);
        if(node.isConnected) this.close();
        this.afterTask(note.path,!task);
      }
    } finally {submit.disabled=false;}
  }

  async reserve(state,form,node) {
    const {note,task}=state;
    const day=form.get('day'),time=form.get('time'),slot=slotOptions(form);
    if(!validTaskDay(day)) throw new Error('Choisis une date valide.');
    const validate=()=>{
      if(note.key!==this.getVault()?.key) throw new Error('Le coffre a changé.');
      if(!canReserve(this.getEvents(day),day,time,slot)) throw new Error('Ce créneau et ses marges doivent être libres dans la journée.');
    };
    validate();
    const id=task.id??crypto.randomUUID();
    await this.saveTask(note,task.id?note.text:ensureTaskId(note.text,task.index,id));
    validate();
    this.addEvent({id:crypto.randomUUID(),title:task.label||task.title,day,time,...slot,task:{id,path:note.path}});
    if(node.isConnected) this.close();
    this.revealDay(day);
    this.notify('Créneau réservé.');
  }
}

function $(selector){return document.querySelector(selector);}
