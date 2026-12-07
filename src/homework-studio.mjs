import { dayKey, escapeHtml, fromDay } from './model.mjs';
import { icon } from './icons.mjs';
import { channels, duration, extractInstructions, isSubmitted, methods, plannedSteps, plannedWeeks,
  reviseHomework, sortedWorks } from './homework.mjs';
import { HomeworkPracticeStudio } from './homework-practice-studio.mjs';
import { SchoolJournalStudio } from './school-journal-studio.mjs';
import './homework-studio.css';

const e=escapeHtml;
const calendar=new Intl.DateTimeFormat('fr-FR',{day:'numeric',month:'short',year:'numeric'});
const time=on=>'<time datetime="'+e(on)+'">'+calendar.format(fromDay(on))+'</time>';
const options=(items,selected)=>Object.entries(items).map(([id,label])=>
  '<option value="'+e(id)+'"'+(id===selected?' selected':'')+'>'+e(label)+'</option>').join('');
const field=(key,label,control)=>'<div class="field"><label for="homework-field-'+key+'">'+e(label)+'</label>'+control+'</div>';
const control=(key,tag,attributes)=>'<'+tag+' id="homework-field-'+key+'" name="'+key+'"'+attributes;
const input=(key,label,value,attributes)=>field(key,label,control(key,'input',' value="'+e(value??'')+'" '+attributes+'>'));
const text=(key,label,value,max=140)=>input(key,label,value,'maxlength="'+max+'" required');
const date=(key,label,value)=>input(key,label,value,'type="date" min="1900-01-01" max="2199-12-31" required');
const number=(key,label,value,min,max)=>input(key,label,value,'type="number" min="'+min+'" max="'+max+'" step="1" required');
const area=(key,label,value,max,required=true)=>field(key,label,control(key,'textarea',' rows="5" maxlength="'+max+'"'+
  (required?' required':'')+'>'+e(value??'')+'</textarea>'));
const select=(key,label,items,current)=>field(key,label,control(key,'select','>')+options(items,current)+'</select>');
const hidden=(key,value)=>'<input type="hidden" name="'+key+'" value="'+e(value)+'">';
const paragraph=(text,kind='homework-text')=>'<p class="'+kind+'">'+e(text)+'</p>';
const submitLabel=label=>'<div class="dialog-actions"><button type="submit" class="button primary">'+e(label)+'</button></div></form>';
const lines={
  steps:{add:'Ajouter une étape',label:'Étape',toggle:'Terminer l’étape'},
  instructions:{add:'Ajouter une consigne',label:'Consigne',toggle:'Vérifier la consigne'},
  parts:{add:'Ajouter une pièce',label:'Pièce à remettre',toggle:'Vérifier la pièce'},
  questions:{add:'Ajouter une question',label:'Question à poser',toggle:'Marquer la question résolue'},
  criteria:{toggle:'Vérifier le critère'},
  feedback:{toggle:'Terminer la correction'},
};

function action(name,label,{id='',kind='',target='',style='button',symbol='',aria='',pressed}={}) {
  return '<button class="'+style+'" type="button" data-homework-action="'+name+'" data-id="'+e(id)+'" data-kind="'+kind+
    '" data-target="'+e(target)+'"'+(aria?' aria-label="'+e(aria)+'"':'')+
    (pressed===undefined?'':' aria-pressed="'+pressed+'"')+'>'+(symbol?icon(symbol):'')+e(label)+'</button>';
}

function itemList(items,kind,editable,additional=()=>'',canEdit=false) {
  return '<ul class="homework-list">'+items.map(item=>'<li class="homework-item">'+
    (editable?action('toggle',item.done?'✓':'',{id:item.id,kind,style:'tick'+(item.done?' done':''),
      aria:lines[kind].toggle+' · '+item.title,pressed:item.done}):
      '<span class="homework-indicator" aria-label="'+(item.done?'Traité':'À traiter')+'">'+(item.done?'✓':'○')+'</span>')+
    '<div><strong>'+e(item.title)+'</strong>'+additional(item)+'</div>'+
    (editable&&canEdit?action('line','Modifier',{id:item.id,kind,style:'text-button',aria:'Modifier '+item.title}):'')+'</li>').join('')+'</ul>';
}

function subsection(title,body,button='') {
  return '<section class="homework-section"><header><h3>'+e(title)+'</h3>'+button+'</header>'+body+'</section>';
}

function panel(id,title,content) {
  return '<details class="card homework-card homework-panel" data-homework-panel="'+id+'"><summary>'+e(title)+'</summary>'+content+'</details>';
}

export class HomeworkStudio {
  constructor({root,show,close,save,notify,notes}) {
    Object.assign(this,{root,show,close,save,notify});
    this.selected='';
    this.filter='all';
    this.pending=false;
    this.practice=new HomeworkPracticeStudio(this,{notes});
    this.journal=new SchoolJournalStudio(this);
  }

  render(project,source) {
    const prior=this.source;
    const projectChanged=prior?.path!==source.path||prior?.key!==source.key;
    this.project=project;
    this.source=source;
    if(projectChanged) {this.selected='';this.filter='all';}
    if(!this.shell?.isConnected||projectChanged||prior.rev!==source.rev||prior.text!==source.text||prior.blocked!==source.blocked) {
      this.paint(!projectChanged);
    }
  }

  visibleWorks() {
    const works=sortedWorks(this.source.book?.works||[]);
    if(this.filter==='all') return works;
    return works.filter(work=>isSubmitted(work)===(this.filter==='submitted'));
  }

  paint(keepPanels=true) {
    const opened=keepPanels&&this.shell?.isConnected?
      new Set([...this.shell.querySelectorAll('details[open]')].map(node=>node.dataset.homeworkPanel)):
      new Set(['statement','preparation']);
    const {book,blocked}=this.source;
    const editable=!!book&&!blocked;
    const works=this.visibleWorks();
    const item=works.find(work=>work.id===this.selected)||works[0];
    this.selected=item?.id||'';
    this.root.innerHTML='<div class="homework-book"><header class="homework-heading"><div>'+
      '<button class="text-button project-back" type="button" data-action="open-project" data-value="'+e(this.project.path)+'">'+
      icon('chevron')+' Revenir au projet</button><h1>Devoirs</h1><p>'+e(this.project.title)+'</p></div>'+
      '<div class="field-line">'+action('methods','Fiches méthode',{symbol:'book'})+
      '<button type="button" class="button" data-action="reference-library">Pages de manuel</button>'+
      (book?action('school-journal','Cahier de suivi',{symbol:'book'}):'')+
      (editable?action('work','Nouveau devoir',{style:'button primary',symbol:'plus'}):'')+'</div></header>'+
      (blocked?paragraph('Enregistre ou récupère le brouillon dans Notes pour reprendre ici.','note-warning'):'')+
      (!book?paragraph('Ouvre Devoirs.md dans Notes pour récupérer le contenu du cahier.','note-warning'):
        '<div class="homework-layout"><aside class="card homework-card homework-rail">'+
        '<label for="homework-filter">Afficher</label><select class="control" id="homework-filter">'+
        options({all:'Tous les devoirs',todo:'À faire',submitted:'Rendus'},this.filter)+'</select>'+
        (works.length?'<ul class="homework-work-list">'+works.map(work=>'<li>'+
          '<button class="text-button homework-select" type="button" data-homework-action="select" data-target="'+e(work.id)+
          '" aria-pressed="'+(work===item)+'"><span>'+e(work.title)+'</span><small>'+e(work.subject)+' · '+time(work.due)+
          (isSubmitted(work)?' · Rendu':'')+'</small></button></li>').join('')+'</ul>':
          paragraph('Aucun devoir dans cette liste.','muted'))+
        this.workload(book)+'</aside><div class="homework-content">'+(item?this.details(item,editable):
          '<section class="card homework-card homework-empty"><h2>'+(book.works.length?'Aucun devoir à afficher':'Prépare ton premier devoir')+
          '</h2>'+(book.works.length?'':'<p>Rassemble l’énoncé, les étapes et la remise au même endroit.</p>')+'</section>')+'</div></div>')+'</div>';
    this.shell=this.root.firstElementChild;
    for(const detail of this.shell.querySelectorAll('details')) detail.open=opened.has(detail.dataset.homeworkPanel);
    this.shell.addEventListener('change',event=>{
      if(event.target.id==='homework-filter') {
        this.filter=event.target.value;
        this.paint(false);
        this.shell.querySelector('#homework-filter')?.focus({preventScroll:true});
      }
    });
    this.shell.addEventListener('click',event=>{
      const button=event.target.closest('button[data-homework-action]');
      if(!button) return;
      const {homeworkAction,id,kind,target}=button.dataset;
      if(homeworkAction==='select') {
        if(this.filter==='submitted'&&!this.visibleWorks().some(work=>work.id===target)) this.filter='todo';
        this.selected=target;
        this.paint(false);
        this.focusWork();
      } else if(homeworkAction==='toggle') void this.toggle(kind,id).catch(error=>this.notify(error.message));
      else if(homeworkAction==='school-journal') this.journal.open();
      else if(homeworkAction==='methods') {
        this.show('homework-methods','Fiches méthode',Object.values(methods).filter(method=>method.guide).map(method=>
          '<details class="homework-method"><summary>'+e(method.label)+'</summary><ol>'+
          method.guide.map(description=>'<li>'+e(description)+'</li>').join('')+'</ol></details>').join(''),false);
      }
      else this.openForm(homeworkAction,id,kind,target);
    });
  }

  focusWork() {
    this.shell.querySelector('.homework-select[aria-pressed="true"]')?.focus({preventScroll:true});
  }

  workload(book) {
    const weeks=plannedWeeks(book);
    const content=weeks.length?'<ul class="homework-week-list">'+weeks.map(week=>'<li>'+
      '<h3>Semaine du '+time(week.monday)+'</h3><span>'+e(duration(week.minutes))+' estimées</span><ul>'+
      week.works.map(work=>'<li>'+action('select',work.title,{target:work.id,style:'text-button'})+
        '<small>'+e(duration(work.minutes))+' · '+time(work.due)+'</small></li>').join('')+'</ul></li>').join('')+'</ul>':
      paragraph('Aucun devoir à préparer.','muted');
    return '<details class="homework-workload" data-homework-panel="workload"><summary>Charge par semaine</summary>'+content+'</details>';
  }

  details(work,editable) {
    const addLine=kind=>editable?action('line',lines[kind].add,{kind,symbol:'plus',style:'text-button'}):'';
    const items=(kind,additional,edit=false,entries=work[kind])=>itemList(entries,kind,editable,additional,edit);
    const assignment=paragraph(work.statement)+subsection('Consignes retenues',
      items('instructions',undefined,true),
      editable?'<div class="field-line">'+action('extract','Repérer les consignes')+addLine('instructions')+'</div>':'');
    const prep=subsection('Étapes',items('steps',item=>'<small>Date proposée · '+time(item.on)+'</small>',true,plannedSteps(work)),addLine('steps'))+
      subsection('Questions à poser',items('questions',undefined,true),addLine('questions'));
    const rubric=subsection('Pièces à remettre',items('parts',undefined,true),addLine('parts'))+
      subsection('Grille d’évaluation',items('criteria',item=>'<small>'+e(item.source)+
        (item.points===null?'':' · '+e(new Intl.NumberFormat('fr').format(item.points))+' points')+'</small>'),
        editable?action('rubric','Importer une grille',{symbol:'plus',style:'text-button'}):'');
    const receipt=subsection('Preuves de remise',work.receipts.length?
      '<ul class="homework-evidence">'+[...work.receipts].reverse().sort((a,b)=>b.on.localeCompare(a.on)).map(item=>'<li><header><strong>'+e(item.edition)+'</strong>'+
        time(item.on)+'</header>'+paragraph(item.proof)+'</li>').join('')+'</ul>':'',
      editable?action('receipt','Noter une remise',{symbol:'plus',style:'text-button'}):'');
    const correction=subsection('Corrigé de référence',work.correction?paragraph(work.correction):'',
      editable?action('correction',work.correction?'Modifier le corrigé':'Ajouter le corrigé',
        {symbol:work.correction?'':'plus',style:'text-button'}):'');
    const feedback=subsection('Corrections à retravailler',items('feedback',item=>
      '<small>'+time(item.on)+'</small>'+paragraph(item.quote)),
      editable?action('feedback','Ajouter un retour',{symbol:'plus',style:'text-button'}):'');
    return '<section class="card homework-card homework-identity"><header><h2>'+e(work.title)+'</h2>'+
      (editable?action('work','Modifier le devoir',{target:work.id,style:'text-button'}):'')+'</header>'+
      '<dl class="homework-info"><div><dt>Matière</dt><dd>'+e(work.subject)+'</dd></div>'+
      '<div><dt>Thème</dt><dd>'+e(work.topic)+'</dd></div>'+
      '<div><dt>Remise</dt><dd>'+time(work.due)+(isSubmitted(work)?' · Rendu':'')+'</dd></div>'+
      '<div><dt>Format</dt><dd>'+e(work.format)+'</dd></div>'+
      '<div><dt>Canal</dt><dd>'+channels[work.channel]+'</dd></div>'+
      '<div><dt>Charge prévue</dt><dd>'+e(duration(work.minutes))+'</dd></div></dl></section>'+
      panel('statement','Énoncé et consignes',assignment)+
      panel('preparation','Préparation',prep)+
      panel('rubric','Pièces et grille d’évaluation',rubric)+
      panel('receipt','Remises et corrections',receipt+correction+feedback)+this.practice.panel(work,editable);
  }

  openForm(operation,target,kind,workId) {
    const {book,blocked}=this.source;
    if(!book||blocked||this.pending) return;
    const work=book.works.find(item=>item.id===(operation==='work'?workId:this.selected));
    let title,body,button='Enregistrer';
    if(operation==='work') {
      title=work?'Modifier le devoir':'Nouveau devoir';
      body=text('title','Titre du devoir',work?.title)+
        '<div class="field-line">'+text('subject','Matière',work?.subject,80)+text('topic','Thème',work?.topic)+'</div>'+
        area('statement','Énoncé',work?.statement,14000)+
        '<div class="field-line">'+date('due','Date de remise',work?.due??dayKey())+
        number('minutes','Charge estimée (minutes)',work?.minutes??60,1,6000)+'</div>'+
        '<div class="field-line">'+text('format','Format attendu',work?.format,100)+
        select('channel','Canal de remise',channels,work?.channel??'platform')+'</div>'+
        (work?'':select('method','Structure de départ',Object.fromEntries(Object.entries(methods).map(([id,method])=>[id,method.label])),'blank'));
    } else if(!work) return;
    else if(operation==='line') {
      const current=work[kind].find(item=>item.id===target);
      title=current?'Modifier la ligne':lines[kind].add;
      body=text('title',lines[kind].label,current?.title,450)+
        (kind==='steps'?number('days','Jours avant la remise',current?.days??1,0,365):'');
    } else if(operation==='extract') {
      title='Consignes repérées';
      const suggested=extractInstructions(work.statement);
      const accepted=new Set(work.instructions.map(item=>item.title.trim().toLocaleLowerCase('fr')));
      body='<div class="homework-checks">'+suggested.map((item,index)=>{
        const exists=accepted.has(item.trim().toLocaleLowerCase('fr'));
        return '<label><input type="checkbox" name="candidate" value="'+index+'"'+(exists?' disabled':' checked')+'>'+e(item)+'</label>';
      }).join('')+'</div>';
      if(!suggested.length) body=paragraph('Aucune consigne repérée. Ajoute-la depuis l’énoncé.','muted');
      button='Garder les consignes cochées';
    } else if(operation==='rubric') {
      title='Importer une grille';
      body=field('attachment','Fichier de critères TXT ou TSV',control('attachment','input',' type="file" accept=".txt,.tsv,.md,text/plain,text/tab-separated-values">'))+
        area('content','Ou colle les critères','',16000,false)+
        paragraph('Un critère par ligne. Dans un TSV, la deuxième colonne peut contenir les points.','small-copy');
      button='Importer les critères';
    } else if(operation==='receipt') {
      title='Noter une remise';
      body=date('on','Date réelle de remise',dayKey())+text('edition','Version remise','',120)+
        area('proof','Confirmation ou preuve de remise','',3000);
    } else if(operation==='correction') {
      title='Corrigé de référence';
      body=area('correction','Texte du corrigé',work.correction,14000);
    } else if(operation==='feedback') {
      title='Ajouter un retour';
      body=area('quote','Retour de l’enseignant','',3000)+text('title','Point précis à retravailler','',450);
    } else return;
    this.formSource=this.source;
    this.show('homework-form',title,'<form data-form="homework-form">'+hidden('operation',operation)+hidden('id',target)+
      hidden('work',work?.id??'')+hidden('kind',kind)+body+submitLabel(button));
  }

  async toggle(kind,id) {
    if(!this.source.book||this.source.blocked||this.pending) return;
    const form=new FormData();
    for(const [key,value] of Object.entries({work:this.selected,kind,id})) form.set(key,value);
    await this.commit(this.source,'toggle',form);
    [...this.shell.querySelectorAll('[data-homework-action="toggle"]')].find(node=>node.dataset.id===id&&node.dataset.kind===kind)
      ?.focus({preventScroll:true});
  }

  async submit(form,node) {
    if(this.pending) return;
    const source=this.formSource,current=this.source;
    if(!source||source.key!==current.key||source.path!==current.path||source.rev!==current.rev||source.text!==current.text||current.blocked) {
      throw new Error('Le cahier a changé. Rouvre le formulaire.');
    }
    const submit=node.querySelector('button[type="submit"]');
    if(submit.disabled) return;
    const operation=form.get('operation');
    submit.disabled=true;
    try {
      if(operation==='rubric') {
        const file=form.get('attachment');
        if(file?.size) {
          if(String(form.get('content')||'').trim()) throw new Error('Choisis un fichier ou un texte collé.');
          if(file.size>64_000) throw new Error('La grille dépasse 64 Ko.');
          const bytes=await file.arrayBuffer();
          try{form.set('content',new TextDecoder('utf-8',{fatal:true}).decode(bytes));}
          catch{throw new Error('Choisis une grille enregistrée en UTF-8.');}
          form.set('source',file.name.slice(0,180));
        }
      }
      const edited=await this.commit(source,operation,form);
      if(node.isConnected) this.close();
      if(operation==='rubric') this.notify('Grille importée.');
      const currentScope=this.shell?.isConnected&&source.key===this.source.key&&source.path===this.source.path;
      if(operation==='work'&&!form.get('work')&&currentScope) {
        this.filter='all';
        this.selected=edited.id;
        this.paint(false);
        this.focusWork();
      } else if(operation==='receipt'&&this.filter==='todo'&&currentScope) {
        this.filter='submitted';
        this.selected=edited.id;
        this.paint();
        this.focusWork();
      }
    } finally {submit.disabled=false;}
  }

  async commit(source,operation,form) {
    if(this.pending) throw new Error('Un enregistrement est déjà en cours.');
    this.pending=true;
    try {
      const edited=reviseHomework(source.book,operation,form,{makeId:()=>crypto.randomUUID()});
      await this.save(source,edited.book);
      return edited;
    } finally {this.pending=false;}
  }
}
