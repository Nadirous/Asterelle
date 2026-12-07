import { dayKey, escapeHtml as e } from './model.mjs';
import { icon } from './icons.mjs';
import { compareConcepts,designFields,designRow,hypothesisLabels,motivationLabels,normalizeConstraints,readDesign } from './game-design.mjs';
import './game-design-studio.css';

const action=(id,label,value='',kind='button',symbol='')=>'<button type="button" class="'+kind+'" data-game-design="'+id+'" data-value="'+e(value)+'">'+
  (symbol?icon(symbol):'')+e(label)+'</button>';
const tabs={concept:'Idée et variantes',loop:'Boucle et motivations',development:'Références et hypothèses',production:'Limites et tutoriel'};
const titles={
  concepts:['Concepts du jeu','Ajouter un concept'],loop:['Boucle de jeu','Ajouter une action'],
  motivations:['Motivations du joueur','Relier une motivation'],references:['Carnet de références','Ajouter une référence'],
  hypotheses:['Hypothèses à vérifier','Ajouter une hypothèse'],quotas:['Limites de la version','Fixer une limite'],
  decisions:['Journal des décisions','Noter une décision'],promises:['Promesse par public','Adapter la description'],
  tutorial:['Tutoriel progressif','Ajouter une étape'],
};
const card=(title,body)=>'<section class="card section-stack design-card"><h2>'+e(title)+'</h2>'+body+'</section>';
const strip=(key,value)=>value===''||value===undefined?'':e((key==='motivation'?motivationLabels[value]:key==='status'?hypothesisLabels[value]:value)??value);
const options={motivation:motivationLabels,status:hypothesisLabels};
const orderedKeys=new Set(['loop','tutorial']);
const available=[
  ['days','Temps disponible (jours)','number',false],['skills','Compétences disponibles','list',false],['equipment','Matériel disponible','list',false],
];

function field([key,label,kind,required],value='') {
  const need=required?' required':'';
  const base=' name="'+key+'"'+need;
  const text=e(label);
  if(options[kind]) return '<label class="field">'+text+'<select'+base+' aria-label="'+text+'">'+
    Object.entries(options[kind]).map(([id,title])=>'<option value="'+id+'"'+(id===value?' selected':'')+'>'+e(title)+'</option>').join('')+'</select></label>';
  if(kind==='long') return '<label class="field">'+text+'<textarea'+base+' rows="3" maxlength="1500">'+e(value)+'</textarea></label>';
  const type=['number','date','url'].includes(kind)?kind:'text';
  const attributes=kind==='number'?' min="0" max="9999" step="1"':kind==='list'?' maxlength="300" placeholder="Sépare par des virgules"':' maxlength="'+(kind==='url'?500:150)+'"';
  return '<label class="field">'+text+'<input'+base+' type="'+type+'" value="'+e(value)+'"'+attributes+'></label>';
}

export class GameDesignStudio {
  constructor({root,modal,show,close,notify,save,openLink}) {
    Object.assign(this,{root,modal,show,close,notify,save,openLink});
    root.addEventListener('click',event=>this.click(event));
    modal.addEventListener('submit',event=>{
      if(!event.target.matches('[data-design-editor]')) return;
      event.preventDefault();
      void this.submit(event.target).catch(error=>this.notify(error.message));
    });
    this.tab='concept';
  }

  current(scope) {return this.scope===scope&&scope?.panel.isConnected;}
  render(project,source) {
    const id=JSON.stringify([source.key,project.path]);
    if(this.current(this.scope)&&this.scope.id===id&&this.scope.source.rev===source.rev&&this.scope.source.blocked===source.blocked) return;
    if(this.scope?.id!==id) this.tab='concept';
    const back='<button class="text-button project-back" data-action="open-project" data-value="'+e(project.path)+'">'+icon('chevron')+' Revenir au projet</button>';
    let book;
    try {book=readDesign(source.text);} catch(error) {
      this.root.innerHTML='<section class="game-design">'+back+'<h1>Conception du jeu</h1><p role="alert">'+e(error.message)+'</p>'+
        '<button class="button" data-note="'+e(source.path)+'">Ouvrir la note</button></section>';
      return;
    }
    const active=book.concepts.find(row=>row.id===book.active);
    this.root.innerHTML='<section class="game-design">'+back+'<header class="asset-header"><div><h1>Conception du jeu</h1><p>'+e(project.title)+
      (active?' · '+e(active.title):'')+'</p></div>'+action('new','Ajouter un concept','concepts','button primary','plus')+'</header>'+
      (source.blocked?'<p role="alert">La note de conception contient un brouillon non enregistré.</p>':'')+
      '<nav class="game-test-nav" aria-label="Conception du jeu">'+Object.entries(tabs).map(([id,label])=>
        '<button type="button" class="button" data-game-design="tab" data-value="'+id+'" aria-pressed="'+(id===this.tab)+'">'+label+'</button>').join('')+'</nav>'+
      '<div class="game-design-content"></div></section>';
    this.scope={project,source,book,id,panel:this.root.querySelector('.game-design'),active};
    this.showTab(this.scope,this.tab);
  }

  showTab(scope,id) {
    this.tab=id;
    for(const tab of scope.panel.querySelectorAll('button[data-game-design=tab]')) tab.setAttribute('aria-pressed',String(tab.dataset.value===id));
    const area=scope.panel.querySelector('.game-design-content');
    const {book,active}=scope;
    if(id==='concept') {
      const current=active?this.row('concepts',active,0,[active]):'<p class="small-copy">Renseigne la promesse, le public, la mécanique et les contraintes de ton premier concept.</p>';
      const compare=compareConcepts(book).map(({concept,over,gaps,blockers})=>{
        const parts=[over>0?over+' jours au-delà du temps disponible':null,
          gaps.skills.length?'Compétences à trouver · '+gaps.skills.join(', '):null,
          gaps.equipment.length?'Matériel à trouver · '+gaps.equipment.join(', '):null].filter(Boolean);
        return '<li><div><strong>'+e(concept.title)+'</strong><p>'+e(concept.days===''?'Durée à estimer':concept.days+' j')+
          (parts.length?' · '+e(parts.join(' · ')):blockers===0?' · Aucun écart renseigné':'')+'</p></div><div class="field-line">'+
          (active?.id===concept.id?'<span class="design-active">Concept actif</span>':action('choose','Choisir ce concept',concept.id))+
          action('edit','Modifier '+concept.title,'concepts/'+concept.id,'text-button')+'</div></li>';
      }).join('');
      area.innerHTML=card('Concept actif',current)+
        card('Concepts et contraintes disponibles',action('constraints','Régler les ressources disponibles','','button','settings')+
          (compare?'<ol class="design-list">'+compare+'</ol>':'<p class="small-copy">Les concepts seront classés selon les ressources manquantes et la durée.</p>'))+
        this.collection(scope,'promises');
    }
    if(id==='loop') area.innerHTML=this.collection(scope,'loop')+this.collection(scope,'motivations');
    if(id==='development') area.innerHTML=this.collection(scope,'references')+this.collection(scope,'hypotheses');
    if(id==='production') area.innerHTML=this.collection(scope,'quotas')+this.collection(scope,'tutorial')+this.collection(scope,'decisions');
  }

  collection(scope,type) {
    const [title,add]=titles[type];
    const records=scope.book[type].filter(row=>row.concept===scope.book.active);
    if(type==='decisions') records.sort((a,b)=>b.date.localeCompare(a.date));
    const ordered=orderedKeys.has(type);
    const list=records.length?'<'+(ordered?'ol':'ul')+' class="design-list'+(ordered?' design-sequence':'')+'">'+
      records.map((row,index)=>this.row(type,row,index,records)).join('')+'</'+(ordered?'ol':'ul')+'>':'';
    const loopReturn=type==='loop'&&records.length>1?'<p class="design-loop-return">'+icon('orbit')+' Puis retour à '+e(records[0].title)+'</p>':'';
    return card(title,scope.active?action('new',add,type,'button','plus')+(list||'<p class="small-copy">Aucune fiche pour ce concept.</p>')+loopReturn:
      '<p class="small-copy">Sélectionne un concept pour rassembler ses fiches.</p>');
  }

  row(type,row,index,entries) {
    const {title,audience,motivation}=row;
    const caption=title||motivationLabels[motivation]||audience;
    const fields=designFields[type].filter(([key])=>key!=='title'&&(key!=='audience'||title)&&key!=='motivation'&&row[key]!=='');
    const html='<dl>'+fields.map(([name,label])=>row[name]===undefined?'':'<div><dt>'+e(label)+'</dt><dd>'+
      (name==='link'?action('source','Ouvrir la source',row[name],'text-button','link'):strip(name,row[name]))+'</dd></div>').join('')+'</dl>';
    const controls='<div class="design-actions">'+action('edit','Modifier '+caption,type+'/'+row.id,'button')+
      (orderedKeys.has(type)?(index>0?action('move','Monter '+caption,type+'/'+row.id+'/up','text-button','chevron-up'):'')+
        (index<entries.length-1?action('move','Descendre '+caption,type+'/'+row.id+'/down','text-button','chevron-down'):''):'')+'</div>';
    const warning=type==='quotas'&&row.planned>row.maximum?'<p class="asset-warning">Dépassement de '+(row.planned-row.maximum)+'</p>':'';
    const content='<div><h3>'+e(caption)+'</h3>'+html+warning+'</div>'+controls;
    return type==='concepts'?'<div class="design-record">'+content+'</div>':'<li>'+content+'</li>';
  }

  edit(scope,type,id='') {
    const row=type==='constraints'?scope.book.constraints:scope.book[type].find(item=>item.id===id);
    if(type!=='constraints'&&type!=='concepts'&&!scope.active) throw new Error('Choisis le concept à travailler.');
    this.editing={scope,type,row};
    const values=type==='constraints'?available:designFields[type];
    const body=values.map(entry=>field(entry,row?.[entry[0]]??(entry[0]==='date'?dayKey():''))).join('');
    const heading=type==='constraints'?'Ressources disponibles':row?'Modifier la fiche':titles[type][1];
    this.show('design-editor',heading,'<form class="section-stack" data-design-editor="'+type+'"><div class="design-form">'+body+'</div>'+
      '<div class="dialog-actions"><button class="button primary" type="submit">Enregistrer</button></div></form>');
  }

  async submit(form) {
    const context=this.editing;
    if(!context||!this.current(context.scope)) throw new Error('Rouvre la fiche du projet.');
    const {scope,type,row}=context;
    const values=Object.fromEntries(new FormData(form));
    const book={...scope.book};
    if(type==='constraints') book.constraints=normalizeConstraints(values);
    else {
      const list=book[type];
      const entry=designRow(type,{...values,id:row?.id||crypto.randomUUID(),concept:row?.concept||scope.book.active});
      if(!row&&list.length>=160) throw new Error('Ce carnet contient déjà 160 fiches de ce type.');
      book[type]=row?list.map(item=>item.id===row.id?entry:item):[...list,entry];
      if(type==='concepts'&&!book.active) book.active=entry.id;
    }
    await this.persist(scope,book);
    if(form.isConnected&&this.editing===context) this.close();
  }

  async persist(scope,book) {
    if(!this.current(scope)||scope.source.blocked||this.saving) throw new Error('Le carnet de conception contient une modification en cours.');
    this.saving=true;
    try {await this.save(scope.source,book);this.notify('Conception enregistrée.');}
    finally {this.saving=false;}
  }

  click(event) {
    const button=event.target.closest('button[data-game-design]');
    const scope=this.scope;
    if(!button||!this.current(scope)) return;
    const {gameDesign:kind,value}=button.dataset;
    void this.action(scope,kind,value).catch(error=>this.notify(error.message));
  }

  async action(scope,kind,value) {
    if(kind==='tab') {this.showTab(scope,value);return;}
    if(kind==='new'||kind==='edit') {this.edit(scope,...value.split('/'));return;}
    if(kind==='constraints') {this.edit(scope,'constraints');return;}
    if(kind==='source') {await this.openLink(value);return;}
    if(kind==='choose'&&scope.book.concepts.some(row=>row.id===value)) {
      await this.persist(scope,{...scope.book,active:value});
      return;
    }
    if(kind==='move') {
      const [type,id,dir]=value.split('/');
      if(!orderedKeys.has(type)) return;
      const records=scope.book[type].filter(row=>row.concept===scope.book.active);
      const at=records.findIndex(row=>row.id===id);
      const target=records[at+(dir==='up'?-1:1)];
      if(at<0||!target) return;
      const reordered=scope.book[type].map(row=>row.id===id?target:row.id===target.id?records[at]:row);
      await this.persist(scope,{...scope.book,[type]:reordered});
    }
  }
}
