import { dayKey, escapeHtml as e } from './model.mjs';
import { icon } from './icons.mjs';
import { ensureTaskId, moveTaskCard, recordTaskWork, taskColumns, tasksIn } from './tasks.mjs';
import { store } from './storage.mjs';
import './task-board.css';

const control=(key,label,value='',style='button')=>'<button type="button" class="'+style+'" data-board="'+key+'" data-value="'+e(value)+'">'+e(label)+'</button>';
const time=seconds=>Math.floor(seconds/60)+':'+String(seconds%60).padStart(2,'0');
const limits=value=>{
  const result={};
  for(const key of Object.keys(taskColumns)) {
    const current=value?.[key];
    result[key]=Number.isInteger(current)&&current>=0&&current<=100?current:0;
  }
  return result;
};
const hash=row=>JSON.stringify([row.note.path,row.id||row.index,row.label]);
const routines={first:['Lire les rendez-vous de la journée','Choisir la priorité du jour'],
  last:['Mettre à jour les tâches restantes','Vérifier les rendez-vous de demain']};
const routineNames={first:'Commencer la journée',last:'Clôturer la journée'};

export class TaskBoard {
  constructor({root,notify,save}) {
    Object.assign(this,{root,notify,save});
    root.addEventListener('change',event=>{
      const scope=this.scope,node=event.target;
      if(!scope?.panel.contains(node)||this.busy) return;
      if(node.matches('[data-board-column]')) {
        const card=scope.rows.find(row=>hash(row)===node.dataset.boardColumn);
        if(card) void this.move(scope,card,node.value).catch(error=>{
          this.notify(error.message);
          if(scope.panel.isConnected) {scope.markup=null;this.paint(scope);}
        });
      }
      if(node.matches('[data-board-limit]')) {
        scope.limits=limits({...scope.limits,[node.dataset.boardLimit]:node.valueAsNumber});
        node.value=scope.limits[node.dataset.boardLimit];
        store.write(scope.key+':limits',scope.limits);
        this.paint(scope);
      }
      if(node.matches('[data-board-break]')) {
        scope.breakMinutes=Math.min(60,Math.max(1,Math.round(node.valueAsNumber)||5));
        node.value=scope.breakMinutes;
        store.write(scope.key+':break',scope.breakMinutes);
      }
      if(node.matches('[data-routine-check]')) {
        const key=scope.key+':routines:'+dayKey();
        const checked=new Set(store.read(key,[]));
        if(node.checked) checked.add(node.dataset.routineCheck);
        else checked.delete(node.dataset.routineCheck);
        store.write(key,[...checked]);
      }
    });
    root.addEventListener('submit',event=>{
      const scope=this.scope,form=event.target;
      if(!scope?.panel.contains(form)||!form.matches('[data-routine-editor]')) return;
      event.preventDefault();
      const fields=new FormData(form);
      scope.routines=Object.fromEntries(Object.keys(routines).map(key=>[key,[...new Set(String(fields.get(key)||'').split(/\r?\n/)
        .map(row=>row.trim().slice(0,120)).filter(Boolean))].slice(0,12)]));
      store.write(scope.key+':routine-list',scope.routines);
      this.routine(scope);
      this.notify('Routines enregistrées.');
    });
    root.addEventListener('click',event=>{
      const scope=this.scope,node=event.target.closest('button[data-board]');
      if(!node||!scope?.panel.contains(node)||this.busy) return;
      void this.action(scope,node.dataset.board,node.dataset.value).catch(error=>this.notify(error.message));
    });
  }

  mount(project,key,cache) {
    this.root.innerHTML='<section class="task-board"><button class="text-button project-back" data-action="open-project" data-value="'+e(project.path)+'">'+
      icon('chevron')+' Revenir au projet</button><header class="asset-header"><div><h1>Tableau des tâches</h1><p>'+e(project.title)+'</p></div>'+
      '<button class="button primary" type="button" data-action="project-task">'+icon('plus')+' Ajouter une tâche</button></header>'+
      '<div id="task-timer" class="card task-timer" hidden></div><div class="task-board-columns"></div>'+
      '<details class="card"><summary>Limites des colonnes et durée de pause</summary><div class="field-line task-board-options"></div></details>'+
      '<details class="card"><summary>Routines du jour</summary><div class="task-routines"></div><details><summary>Personnaliser les listes</summary>'+
      '<form class="section-stack" data-routine-editor></form></details></details></section>';
    const scope={vault:key,key:cache,project,panel:this.root.querySelector('.task-board'),rows:[],limits:limits(store.read(cache+':limits',{})),
      breakMinutes:store.read(cache+':break',5),routines:store.read(cache+':routine-list',routines)};
    scope.panel.querySelector('.task-board-options').innerHTML=Object.entries(taskColumns).map(([id,name])=>
      '<label class="field">Limite · '+e(name)+'<input type="number" data-board-limit="'+id+'" min="0" max="100" step="1" value="'+scope.limits[id]+'"></label>').join('')+
      '<label class="field">Pause (minutes)<input type="number" data-board-break min="1" max="60" step="1" value="'+e(scope.breakMinutes)+'"></label>'+
      '<small class="small-copy">Une limite de 0 laisse la colonne ouverte.</small>';
    this.scope=scope;
    this.routine(scope);
    clearInterval(this.interval);
    this.interval=setInterval(()=>this.tick(scope),250);
  }

  render(project,key,notes) {
    const cache='task-board:'+JSON.stringify([key,project.path]);
    if(this.scope?.key!==cache||!this.scope.panel.isConnected) this.mount(project,key,cache);
    const scope=this.scope;
    scope.rows=tasksIn(notes.filter(note=>note.path.startsWith(project.folder+'/')));
    this.paint(scope);
    this.timer(scope);
  }

  unmount() {clearInterval(this.interval);}

  routine(scope) {
    const date=dayKey();
    scope.routineDate=date;
    const checked=new Set(store.read(scope.key+':routines:'+date,[]));
    scope.panel.querySelector('.task-routines').innerHTML=Object.entries(routineNames).map(([id,title])=>
      '<section class="section-stack"><h2>'+e(title)+'</h2>'+scope.routines[id].map(label=>{
        const hash=JSON.stringify([id,label]);
        return '<label class="scene-check"><input type="checkbox" data-routine-check="'+e(hash)+'"'+(checked.has(hash)?' checked':'')+'> '+e(label)+'</label>';
      }).join('')+'</section>').join('');
    scope.panel.querySelector('[data-routine-editor]').innerHTML=Object.entries(routineNames).map(([id,title])=>
      '<label class="field">'+e(title)+'<textarea name="'+id+'" rows="3" maxlength="1600">'+e(scope.routines[id].join('\n'))+'</textarea></label>').join('')+
      '<button class="button primary" type="submit">Enregistrer les routines</button>';
  }

  paint(scope) {
    const markup=Object.entries(taskColumns).map(([id,name])=>{
      const items=scope.rows.filter(row=>row.column===id);
      const maximum=scope.limits[id];
      return '<section class="card task-column"><h2>'+e(name)+' <span>'+items.length+(maximum?' / '+maximum:'')+'</span></h2>'+
        (maximum&&items.length>=maximum?'<p class="small-copy">Limite atteinte</p>':'')+
        (items.length?'<ul>'+items.map(row=>'<li class="task-board-card"><strong>'+e(row.label)+'</strong>'+
          (row.due?'<time datetime="'+e(row.due)+'">'+e(row.due)+'</time>':'')+
          (row.worked?'<small>'+time(row.worked)+' de travail cumulé</small>':'')+
          '<div class="task-card-actions"><select aria-label="'+e('Déplacer '+row.label)+'" data-board-column="'+e(hash(row))+'">'+
          Object.entries(taskColumns).map(([column,title])=>'<option value="'+column+'"'+(id===column?' selected':'')+'>'+e(title)+'</option>').join('')+
          '</select>'+(row.done?'':control('start','Chronométrer',hash(row),'text-button'))+'</div></li>').join('')+'</ul>':'<p class="small-copy">Aucune tâche.</p>')+'</section>';
    }).join('');
    const content=scope.panel.querySelector('.task-board-columns');
    if(scope.markup!==markup) {
      scope.markup=markup;
      content.innerHTML=markup;
    }
  }

  async change(scope,card,text) {
    this.busy=true;
    for(const node of scope.panel.querySelectorAll('select[data-board-column],button[data-board]')) node.disabled=true;
    try {await this.save({path:card.note.path,text:card.note.text,key:scope.vault},text);}
    finally {
      this.busy=false;
      if(scope.panel.isConnected) for(const node of scope.panel.querySelectorAll('select[data-board-column],button[data-board]')) node.disabled=false;
    }
  }

  async move(scope,card,column) {
    if(card.column===column) return;
    if(scope.limits[column]&&scope.rows.filter(row=>row.column===column).length>=scope.limits[column]) {
      throw new Error('La colonne « '+taskColumns[column]+' » a atteint sa limite.');
    }
    await this.change(scope,card,moveTaskCard(card.note.text,card.index,column));
  }

  measure(session,now=Date.now()) {
    return session.worked+(session.start?Math.max(0,now-session.start):0);
  }

  timer(scope) {
    const target=scope.panel.querySelector('#task-timer');
    const active=this.session;
    target.hidden=!active;
    if(!active) {target.replaceChildren();delete target.dataset.state;return;}
    const state=JSON.stringify([active.id,active.start,active.until,scope.key]);
    if(target.dataset.state===state) {this.tick(scope);return;}
    target.dataset.state=state;
    target.innerHTML='<div><strong>'+e(active.label)+'</strong><p class="small-copy">'+e(active.project)+'</p></div>'+
      '<output id="task-time" aria-label="Temps de travail"></output><span class="small-copy" id="task-break-status"></span>'+
      '<div class="field-line">'+(active.start?control('break','Prendre une pause'):control('resume','Reprendre le travail'))+
      (active.key===scope.key?control('finish','Enregistrer la séance','','button primary'):
        '<button class="button" type="button" data-action="open-project" data-value="'+e(active.path)+'">Ouvrir le projet de la séance</button>')+'</div>';
    this.tick(scope);
  }

  tick(scope) {
    if(!scope.panel.isConnected) {clearInterval(this.interval);return;}
    if(scope.routineDate!==dayKey()) this.routine(scope);
    if(!this.session) return;
    const output=scope.panel.querySelector('#task-time');
    if(!output) return;
    const seconds=Math.floor(this.measure(this.session)/1000);
    output.value=time(seconds);
    const status=scope.panel.querySelector('#task-break-status');
    const remaining=Math.max(0,Math.ceil((this.session.until-Date.now())/1000));
    status.textContent=this.session.start?'':remaining?'Pause · '+time(remaining):'Pause terminée';
  }

  async action(scope,kind,value) {
    if(kind==='start') {
      if(this.session) throw new Error('Enregistre la séance en cours avant de lancer un autre chrono.');
      const card=scope.rows.find(row=>hash(row)===value);
      if(!card||card.done) return;
      const id=card.id||crypto.randomUUID();
      if(!card.id) await this.change(scope,card,ensureTaskId(card.note.text,card.index,id));
      this.session={key:scope.key,path:scope.project.path,project:scope.project.title,label:card.label,id,start:Date.now(),worked:0,until:0};
    } else {
      const session=this.session;
      if(!session) return;
      if(kind==='break') Object.assign(session,{worked:this.measure(session),start:0,until:Date.now()+scope.breakMinutes*60_000});
      if(kind==='resume') Object.assign(session,{start:Date.now(),until:0});
      if(kind==='finish') {
        const card=scope.rows.find(row=>row.id===session.id);
        if(!card) throw new Error('Retrouve cette tâche dans le projet de la séance.');
        const seconds=Math.floor(this.measure(session)/1000);
        await this.change(scope,card,recordTaskWork(card.note.text,card.index,seconds));
        this.session=null;
        this.notify('Temps de travail enregistré.');
      }
    }
    if(this.scope?.panel.isConnected) this.timer(this.scope);
  }
}
