import { escapeHtml as e } from './model.mjs';
import { icon } from './icons.mjs';
import { applies,blocks,entryFrom,metrics,obstacles,operators,progressionRows,readProgression,resultForMode,sampleResources,sampleValues,selectValues } from './game-progression.mjs';
import './game-progression-studio.css';

const action=(id,label,value='',kind='button',symbol='')=>'<button type="button" class="'+kind+'" data-game-progression="'+id+'" data-value="'+e(value)+'">'+
  (symbol?icon(symbol):'')+e(label)+'</button>';
const tabs={curve:'Courbe et récompenses',resources:'Ressources',tests:'Objectifs et défis',route:'Parcours',modes:'Bonus et variantes'};
const labels={levels:['Paliers d’expérience','Ajouter un palier'],resources:['Apparition de ressources','Ajouter une ressource'],
  objectives:['Objectifs annexes','Ajouter un objectif'],challenges:['Défis à vérifier','Ajouter un défi'],
  obstacles:['Difficultés du parcours','Ajouter un repère'],upgrades:['Coût des améliorations','Ajouter une amélioration'],
  unlocks:['Contenus déverrouillables','Ajouter un contenu bonus'],modes:['Variantes de jeu','Ajouter un mode']};
const card=(title,body)=>'<section class="card section-stack"><h2>'+e(title)+'</h2>'+body+'</section>';
const fmt=new Intl.NumberFormat('fr',{maximumFractionDigits:2});
const input=(label,key,value='',options='')=>'<label class="field">'+e(label)+'<input name="'+key+'" value="'+e(value)+'" '+options+'></label>';
const picker=(label,key,items,selected)=>'<label class="field">'+e(label)+'<select name="'+key+'" aria-label="'+e(label)+'">'+
  Object.entries(items).map(([id,title])=>'<option value="'+e(id)+'"'+(selected===id?' selected':'')+'>'+e(title)+'</option>').join('')+'</select></label>';
const testcase=(metric,sample)=>input(metrics[metric],metric,sample[metric],'type="number" min="0" max="1000000" step="1"');
const names=(input)=>Object.fromEntries([...new Set(input)].map(value=>[value,value]));

function field([key,label,kind,required],value='') {
  if(selectValues[kind]) return picker(label,key,selectValues[kind],value);
  if(kind==='long') return '<label class="field">'+e(label)+'<textarea name="'+key+'" rows="3" maxlength="500" '+(required?'required':'')+'>'+e(value)+'</textarea></label>';
  const type=['num','decimal','percent','percentMode'].includes(kind)?'number':'text';
  const cap=kind==='percent'?'max="100"':kind==='percentMode'?'max="500"':type==='number'?'max="1000000"':'maxlength="120"';
  return input(label,key,value,(required?'required ':'')+'type="'+type+'" '+cap+(type==='number'?' min="0" step="'+(kind==='decimal'?'.1':'1')+'"':''));
}

export class GameProgressionStudio {
  constructor({root,modal,show,close,notify,save}) {
    Object.assign(this,{root,modal,show,close,notify,save});
    root.addEventListener('click',event=>this.click(event));
    root.addEventListener('input',event=>{
      if(!event.target.matches('.progression-simulation input,.progression-simulation select')) return;
      const data=new FormData(event.target.form);
      for(const key of Object.keys(metrics)) if(data.has(key)) this.sample[key]=Math.max(0,Number(data.get(key))||0);
      if(data.has('zone')) this.zone=data.get('zone');
      if(data.has('seed')) this.seed=data.get('seed');
      if(data.has('attempts')) this.attempts=Math.min(999,Math.max(1,Number(data.get('attempts'))||1));
      if(data.has('signal')) this.signal=data.get('signal');
      this.results(this.scope);
    });
    root.addEventListener('submit',event=>{if(event.target.matches('.progression-simulation')) event.preventDefault();});
    modal.addEventListener('submit',event=>{
      if(!event.target.matches('[data-progression-editor]')) return;
      event.preventDefault();
      void this.submit(event.target).catch(error=>this.notify(error.message));
    });
  }

  current(scope) {return this.scope===scope&&!!scope?.panel.isConnected;}
  render(project,source) {
    const id=JSON.stringify([source.key,project.path]);
    if(this.current(this.scope)&&this.scope.id===id&&this.scope.source.rev===source.rev&&this.scope.source.blocked===source.blocked) return;
    if(this.scope?.id!==id) Object.assign(this,{tab:'curve',sample:sampleValues(),attempts:20,seed:'Météore',zone:'',signal:''});
    const back='<button class="text-button project-back" data-action="open-project" data-value="'+e(project.path)+'">'+icon('chevron')+' Revenir au projet</button>';
    let book;
    try {book=readProgression(source.text);} catch(error) {
      this.root.innerHTML='<section class="game-progression">'+back+'<h1>Progression du jeu</h1><p role="alert">'+e(error.message)+'</p>'+
        '<button class="button" data-note="'+e(source.path)+'">Ouvrir la note</button></section>';
      return;
    }
    this.root.innerHTML='<section class="game-progression">'+back+'<header class="asset-header"><div><h1>Progression du jeu</h1><p>'+e(project.title)+'</p></div></header>'+
      (source.blocked?'<p role="alert">La note de progression contient un brouillon non enregistré.</p>':'')+
      '<nav class="game-test-nav" aria-label="Progression du jeu">'+Object.entries(tabs).map(([key,title])=>
        '<button type="button" class="button" data-game-progression="tab" data-value="'+key+'" aria-pressed="'+(key===this.tab)+'">'+title+'</button>').join('')+'</nav>'+
      '<div class="game-progression-content"></div></section>';
    this.scope={id,source,book,project,panel:this.root.querySelector('.game-progression')};
    this.showTab(this.scope,this.tab);
  }

  list(scope,kind,rows) {
    const [title,create]=labels[kind];
    const html=rows.map(({row,description})=>'<li><div><h3>'+e(row.title||row.scene)+'</h3>'+description+'</div>'+
      action('edit','Modifier '+(row.title||row.scene),kind+'/'+row.id,'text-button')+'</li>').join('');
    return card(title,action('edit',create,kind,'button','plus')+(html?'<ul class="release-items">'+html+'</ul>':'<p class="small-copy">Aucune fiche pour le moment.</p>'));
  }

  showTab(scope,id) {
    const {book}=scope;
    this.tab=id;
    for(const button of scope.panel.querySelectorAll('[data-game-progression=tab]')) button.setAttribute('aria-pressed',String(button.dataset.value===id));
    const area=scope.panel.querySelector('.game-progression-content');
    if(id==='curve') {
      const curve=progressionRows(book);
      const maximum=Math.max(1,...curve.map(row=>row.item.threshold));
      area.innerHTML=this.list(scope,'levels',curve.map(({item:row,repeat,increment})=>({row,
        description:'<div class="progression-bar" role="img" aria-label="'+e(row.title+' · '+row.threshold+' XP')+'"><i style="width:'+row.threshold/maximum*100+'%"></i></div>'+
          '<p>'+fmt.format(row.threshold)+' XP cumulés · '+fmt.format(increment)+' XP depuis le palier précédent</p><p>Récompense · '+e(row.reward)+'</p>'+
          (repeat?'<p class="asset-warning">Même récompense que le palier précédent.</p>':'')})));
    }
    if(id==='resources') {
      const zones=names(book.resources.map(row=>row.zone));
      const controls=picker('Zone à simuler','zone',{'':'Toutes les zones',...zones},this.zone)+
        input('Nombre d’essais','attempts',this.attempts,'type="number" min="1" max="999" step="1"')+input('Graine','seed',this.seed,'maxlength="60"');
      area.innerHTML=this.list(scope,'resources',book.resources.map(row=>({row,description:'<p>'+e(row.zone)+' · '+row.probability+' % · '+row.amount+' par apparition</p>'})))+
        card('Simulation des apparitions','<form class="progression-simulation">'+controls+'</form><div class="progression-results" role="status"></div>');
    }
    if(id==='tests') {
      const controls=Object.keys(metrics).map(metric=>testcase(metric,this.sample)).join('')+
        picker('Déclencheur à essayer','signal',{'':'Aucun',...names(book.objectives.map(row=>row.signal))},this.signal);
      area.innerHTML=this.list(scope,'objectives',book.objectives.map(row=>({row,description:'<p>'+e(row.system)+' · '+e(row.signal)+'</p>'+
          (row.reward?'<p>Récompense · '+e(row.reward)+'</p>':'')})))+
        this.list(scope,'challenges',book.challenges.map(row=>({row,description:'<p>'+e(metrics[row.metric]+' '+operators[row.operation]+' '+row.goal)+'</p>'})))+
        card('Essayer un cas','<form class="progression-simulation">'+controls+'</form><div class="progression-results" role="status"></div>');
    }
    if(id==='route') {
      const steps=[...book.obstacles].sort((a,b)=>a.scene.localeCompare(b.scene,'fr')||a.point-b.point);
      const costs=[...book.upgrades].sort((a,b)=>a.cost/a.rate-b.cost/b.rate);
      area.innerHTML=this.list(scope,'obstacles',steps.map(row=>({row,
        description:'<p>'+e(row.scene)+' · Étape '+row.point+' · '+e(obstacles[row.kind])+'</p><p>'+e(row.hint)+'</p>'})))+
        this.list(scope,'upgrades',costs.map(row=>({row,description:'<p>'+fmt.format(row.cost)+' ressources · '+fmt.format(row.rate)+' par minute · <strong>'+
          fmt.format(row.cost/row.rate)+' min estimées</strong></p>'+(row.prerequisite?'<p>'+e(row.prerequisite)+'</p>':'')})));
    }
    if(id==='modes') {
      area.innerHTML=this.list(scope,'unlocks',book.unlocks.map(row=>({row,description:'<p>'+e(row.variant)+' · '+e(metrics[row.metric]+' '+operators[row.operation]+' '+row.goal)+'</p>'})))+
        this.list(scope,'modes',book.modes.map(row=>({row,description:'<p>'+e(row.scene)+' · '+row.time+' s · '+row.lives+' vies · '+row.multiplier+' % des ressources</p>'+
          (row.note?'<p>'+e(row.note)+'</p>':'')})))+
        card('Comparer avec les mêmes données','<form class="progression-simulation">'+Object.keys(metrics).map(metric=>testcase(metric,this.sample)).join('')+
          '</form><div class="progression-results" role="status"></div>');
    }
    this.results(scope);
  }

  results(scope) {
    if(!this.current(scope)) return;
    const target=scope.panel.querySelector('.progression-results');
    if(!target) return;
    const {book}=scope;
    if(this.tab==='resources') {
      const events=book.resources.filter(resource=>!this.zone||resource.zone===this.zone);
      target.innerHTML=events.length?'<ul class="release-items">'+sampleResources(events,this.attempts,this.seed||'Jeu').map(({item,expected,count})=>
        '<li><strong>'+e(item.title)+'</strong><span>Attendu '+fmt.format(expected)+' · Obtenu '+fmt.format(count)+'</span></li>').join('')+'</ul>':
        '<p class="small-copy">Ajoute des ressources pour lancer la simulation.</p>';
    }
    if(this.tab==='tests') {
      const links=book.objectives.filter(item=>item.signal===this.signal);
      target.innerHTML=(links.length?'<p>Objectifs déclenchés · '+e(links.map(item=>item.title).join(', '))+'</p>':'<p>Aucun objectif déclenché.</p>')+
        '<ul class="release-items">'+book.challenges.map(row=>'<li><strong>'+e(row.title)+'</strong><span>'+ (applies(row,this.sample)?'Réussi':'Non atteint')+'</span></li>').join('')+'</ul>';
    }
    if(this.tab==='modes') {
      const bonus=book.unlocks.filter(row=>applies(row,this.sample));
      target.innerHTML=(bonus.length?'<p>Bonus accessibles · '+e(bonus.map(row=>row.title+' ('+row.variant+')').join(', '))+'</p>':'<p>Aucun bonus accessible.</p>')+
        '<ul class="release-items">'+book.modes.map(mode=>{
          const {state,withinTime,possible}=resultForMode(mode,this.sample,book);
          return '<li><div><strong>'+e(mode.title)+'</strong><p>'+e(mode.scene)+' · '+(withinTime?'Dans le temps':'Temps dépassé')+' · '+state.coins+
            ' ressources · '+state.lives+' vie'+(state.lives===1?'':'s')+'</p><p>Défis accessibles · '+e(possible.map(row=>row.title).join(', ')||'Aucun')+'</p></div></li>';
        }).join('')+'</ul>';
    }
  }

  editor(scope,kind,id='') {
    const row=scope.book[kind].find(entry=>entry.id===id)||{};
    this.active={scope,kind,row};
    const body=blocks[kind].map(entry=>field(entry,row[entry[0]]??'')).join('');
    const heading=row.id?'Modifier la fiche':labels[kind][1];
    this.show('progression-editor',heading,'<form class="section-stack" data-progression-editor="'+kind+'">'+body+
      '<div class="dialog-actions"><button class="button primary" type="submit">Enregistrer</button></div></form>');
  }

  async submit(form) {
    const context=this.active;
    if(!context||!this.current(context.scope)||context.scope.source.blocked||this.saving) throw new Error('Rouvre la progression du projet.');
    const {scope,kind,row}=context;
    const fields=Object.fromEntries(new FormData(form));
    const book={...scope.book};
    const entry=entryFrom(kind,{...fields,id:row.id||crypto.randomUUID()});
    const list=book[kind];
    if(!row.id&&list.length>=150) throw new Error('Ce projet contient déjà 150 fiches de ce type.');
    if(kind==='levels'&&list.some(item=>item.id!==row.id&&item.threshold===entry.threshold)) throw new Error('Ce palier d’expérience existe déjà.');
    book[kind]=row.id?list.map(item=>item.id===row.id?entry:item):[...list,entry];
    this.saving=true;
    try {
      await this.save(scope.source,book);
      if(form.isConnected&&this.active===context) this.close();
      this.notify('Progression enregistrée.');
    } finally {this.saving=false;}
  }

  click(event) {
    const button=event.target.closest('button[data-game-progression]');
    const scope=this.scope;
    if(!button||!this.current(scope)) return;
    const {gameProgression:kind,value}=button.dataset;
    if(kind==='tab') this.showTab(scope,value);
    if(kind==='edit') this.editor(scope,...value.split('/'));
  }
}
