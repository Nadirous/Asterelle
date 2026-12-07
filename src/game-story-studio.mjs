import { escapeHtml as e } from './model.mjs';
import { icon } from './icons.mjs';
import { characterFrom, choiceFrom, clueFrom, estimatedLine, eventFrom, inconsistency, inspectStory, key, mayChoose, readStory, sceneFrom, termFrom, voiceCsv } from './game-story.mjs';
import './game-story-studio.css';

const action=(id,label,value='',kind='button',symbol='')=>'<button type="button" class="'+kind+'" data-game-story="'+id+'" data-value="'+e(value)+'">'+
  (symbol?icon(symbol):'')+e(label)+'</button>';
const input=(label,name,value='',options='')=>'<label class="field">'+e(label)+'<input name="'+name+'" value="'+e(value)+'" '+options+'></label>';
const area=(label,name,value='',length=2000)=>'<label class="field">'+e(label)+'<textarea name="'+name+'" rows="3" maxlength="'+length+'">'+e(value)+'</textarea></label>';
const select=(label,name,options,selected)=>'<label class="field">'+e(label)+'<select name="'+name+'" aria-label="'+e(label)+'">'+Object.entries(options)
  .map(([id,title])=>'<option value="'+e(id)+'"'+(selected===id?' selected':'')+'>'+e(title)+'</option>').join('')+'</select></label>';
const card=(title,body)=>'<section class="card section-stack"><h2>'+e(title)+'</h2>'+body+'</section>';
const tabs={graph:'Dialogues',play:'Essayer le récit',people:'Personnages et vocabulaire',clues:'Indices',timeline:'Chronologie'};
const makers={scenes:sceneFrom,choices:choiceFrom,characters:characterFrom,terms:termFrom,clues:clueFrom,events:eventFrom};
const termsIn=(scene,term)=>{
  const haystack=key(scene.line);
  return term.aliases.filter(alias=>{
    const token=key(alias).replace(/[.*+?^${}()|[\]\\]/g,'\\$&');
    return token&&new RegExp('(^|[^\\p{L}\\p{N}])'+token+'([^\\p{L}\\p{N}]|$)','u').test(haystack);
  });
};

export class GameStoryStudio {
  constructor({root,modal,bridge,show,close,notify,save}) {
    Object.assign(this,{root,modal,bridge,show,close,notify,save});
    root.addEventListener('click',event=>this.click(event));
    root.addEventListener('change',event=>{
      if(event.target.id==='story-speed'&&this.current(this.scope)) {this.wpm=Number(event.target.value);this.showTab(this.scope,this.tab);}
    });
    modal.addEventListener('submit',event=>{
      if(!event.target.matches('[data-story-editor]')) return;
      event.preventDefault();
      void this.submit(event.target).catch(error=>this.notify(error.message));
    });
    this.tab='graph';
    this.wpm=145;
    this.resetPlay();
  }

  current(scope) {return this.scope===scope&&scope?.panel.isConnected;}
  resetPlay() {this.progress={scene:'',items:new Map(),choices:new Set(),objectives:[],route:[]};}
  render(project,source) {
    const id=JSON.stringify([source.key,project.path]);
    if(this.current(this.scope)&&this.scope.id===id&&this.scope.source.rev===source.rev&&this.scope.source.blocked===source.blocked) return;
    if(this.scope?.id!==id) {this.tab='graph';this.resetPlay();}
    const back='<button class="text-button project-back" data-action="open-project" data-value="'+e(project.path)+'">'+icon('chevron')+' Revenir au projet</button>';
    let book;
    try {book=readStory(source.text);} catch(error) {
      this.root.innerHTML='<section class="game-story">'+back+'<h1>Récit du jeu</h1><p role="alert">'+e(error.message)+'</p>'+
        '<button class="button" data-note="'+e(source.path)+'">Ouvrir la note</button></section>';
      return;
    }
    const names=Object.fromEntries(book.scenes.map(row=>[row.id,row.title]));
    const people=Object.fromEntries(book.characters.map(row=>[row.id,row.name]));
    this.root.innerHTML='<section class="game-story">'+back+'<header class="asset-header"><div><h1>Récit du jeu</h1><p>'+e(project.title)+'</p></div><div class="field-line">'+
      action('csv','Exporter les répliques','','button','download')+action('edit','Ajouter une scène','scenes','button primary','plus')+'</div></header>'+
      (source.blocked?'<p role="alert">La note du récit contient un brouillon non enregistré.</p>':'')+
      '<nav class="game-test-nav" aria-label="Récit du jeu">'+Object.entries(tabs).map(([row,label])=>
        '<button type="button" class="button" data-game-story="tab" data-value="'+row+'" aria-pressed="'+(row===this.tab)+'">'+label+'</button>').join('')+'</nav>'+
      '<div class="game-story-content"></div></section>';
    this.scope={id,source,book,names,people,project,panel:this.root.querySelector('.game-story')};
    this.showTab(this.scope,this.tab);
  }

  routeLink(scope,id) {
    return action('scene',scope.names[id]||'Scène introuvable',id,'text-button','arrow');
  }

  showTab(scope,id) {
    this.tab=id;
    for(const button of scope.panel.querySelectorAll('[data-game-story=tab]')) button.setAttribute('aria-pressed',String(button.dataset.value===id));
    const {book}=scope;
    const target=scope.panel.querySelector('.game-story-content');
    if(id==='play') {target.innerHTML=this.playView(scope);return;}
    if(id==='graph') {
      const audit=inspectStory(book);
      const failures=[
        ...audit.unreachable.map(scene=>['Scène sans accès',scene.id]),
        ...audit.blocked.map(scene=>['Branche sans issue',scene.id]),
        ...audit.broken.map(({scene,choice})=>['Destination introuvable pour « '+choice.label+' »',scene.id]),
      ];
      const pace=select('Rythme de lecture','story-speed',{110:'Posé · 110 mots/min',145:'Naturel · 145 mots/min',190:'Rapide · 190 mots/min'},String(this.wpm))
        .replace('name="story-speed"','id="story-speed" name="story-speed"');
      const nodes=book.scenes.map(scene=>{
        const duration=estimatedLine(scene,this.wpm);
        return '<article class="card story-scene" id="story-scene-'+e(scene.id)+'" tabindex="-1"><div class="asset-group-head">'+
          '<div><h3>'+e(scene.title)+'</h3><p class="small-copy">Chapitre '+scene.chapter+' · '+e(scope.people[scene.speaker]||'Narration')+' · '+Math.round(duration.seconds)+' s</p></div>'+
          action('edit','Modifier '+scene.title,'scenes/'+scene.id,'text-button')+'</div><p>'+e(scene.line)+'</p>'+
          (scene.ending?'<p class="design-active">Fin du récit</p>':'')+
          (scene.id===(book.start||book.scenes[0].id)?'<strong>Début du récit</strong>':action('start','Définir comme début',scene.id,'text-button'))+
          '<ul class="story-branches">'+scene.choices.map(choice=>'<li><div><strong>'+e(choice.label)+'</strong>'+this.routeLink(scope,choice.target)+
          (choice.item?'<small>Objet requis · '+e(choice.item)+'</small>':'')+
          (choice.prior?'<small>Accessible après le choix précédent indiqué</small>':'')+
          (choice.objective?'<small>Objectif · '+e(choice.objective)+'</small>':'')+'</div>'+
          action('edit','Modifier '+choice.label,'choices/'+scene.id+'/'+choice.id,'text-button')+'</li>').join('')+'</ul>'+
          (!scene.ending?action('edit','Ajouter un choix','choices/'+scene.id,'button','plus'):'')+'</article>';
      });
      target.innerHTML=card('Vérifier les branches',pace+
        (failures.length?'<ul class="screen-warnings">'+failures.map(([label,scene])=>'<li>'+e(label)+' · '+this.routeLink(scope,scene)+'</li>').join('')+'</ul>':
          '<p class="small-copy">'+(book.scenes.length?'Chaque scène est reliée au départ et conduit à une fin.':'Ajoute la première scène du récit.')+'</p>'))+
        '<div class="story-graph">'+nodes.join('')+'</div>';
    }
    if(id==='people') target.innerHTML=card('Personnages',action('edit','Ajouter un personnage','characters','button primary','plus')+
      '<ul class="release-items">'+book.characters.map(row=>'<li><div><h3>'+e(row.name)+'</h3><p>'+e(row.role)+'</p>'+
        (row.arc?'<p>'+e(row.arc)+'</p>':'')+
        '<div class="field-line">'+book.scenes.filter(scene=>scene.speaker===row.id).map(scene=>this.routeLink(scope,scene.id)).join('')+'</div></div>'+
        action('edit','Modifier '+row.name,'characters/'+row.id,'text-button')+'</li>').join('')+'</ul>')+
      card('Vocabulaire du monde',action('edit','Ajouter un terme','terms','button primary','plus')+
        '<ul class="release-items">'+book.terms.map(row=>'<li><div><h3>'+e(row.title)+'</h3><p>'+e(row.meaning)+'</p>'+
          (row.aliases.length?'<p class="small-copy">Variantes à harmoniser · '+e(row.aliases.join(', '))+'</p>':'')+
          '<div class="field-line">'+book.scenes.filter(scene=>termsIn(scene,row).length).map(scene=>this.routeLink(scope,scene.id)).join('')+'</div></div>'+
          action('edit','Modifier '+row.title,'terms/'+row.id,'text-button')+'</li>').join('')+'</ul>');
    if(id==='clues') target.innerHTML=card('Indices et révélations',action('edit','Ajouter un indice','clues','button primary','plus')+
      '<ul class="release-items">'+book.clues.map(row=>'<li><div><h3>'+e(row.title)+'</h3><div class="field-line">Apparition '+this.routeLink(scope,row.found)+
        ' Révélation '+this.routeLink(scope,row.reveal)+' Résolution '+this.routeLink(scope,row.solved)+'</div><p>'+e(row.notes)+'</p></div>'+
        action('edit','Modifier '+row.title,'clues/'+row.id,'text-button')+'</li>').join('')+'</ul>');
    if(id==='timeline') {
      const warnings=inconsistency(book.events,book.scenes);
      target.innerHTML=card('Chronologie du récit',action('edit','Ajouter un événement','events','button primary','plus')+
        '<ol class="release-items">'+[...book.events].sort((a,b)=>a.day-b.day||a.hour-b.hour).map(row=>
          '<li><div><h3>'+e(row.title)+'</h3><p>Jour '+row.day+' · '+row.hour+' h '+this.routeLink(scope,row.scene)+'</p>'+
          (row.notes?'<p>'+e(row.notes)+'</p>':'')+warnings.filter(item=>item.event.id===row.id).map(item=>'<p class="asset-warning">'+e(item.message)+'</p>').join('')+
          '</div>'+action('edit','Modifier '+row.title,'events/'+row.id,'text-button')+'</li>').join('')+'</ol>');
    }
  }

  playView(scope) {
    const {book,people}=scope;
    const {progress}=this;
    const scene=book.scenes.find(row=>row.id===(progress.scene||book.start))||book.scenes[0];
    if(!scene) return card('Essai du récit','<p>Ajoute une scène avant de commencer l’essai.</p>');
    const choices=scene.choices.map(choice=>{
      const enabled=mayChoose(choice,progress)&&scope.names[choice.target];
      const details=choice.objective?' · Objectif débloqué '+choice.objective:'';
      const reason=[choice.item?'Objet requis '+choice.item:'',choice.prior?'Un autre choix doit être effectué avant':''].filter(Boolean).join(' · ');
      return '<li><button type="button" class="button" data-game-story="play-choice" data-value="'+e(choice.id)+'" '+(enabled?'':'disabled')+'>'+
        e(choice.label)+'</button><small>'+e(enabled?details:reason||'Scène introuvable')+'</small></li>';
    }).join('');
    return card(scene.title,'<p class="small-copy">'+e(people[scene.speaker]||'Narration')+' · Chapitre '+scene.chapter+'</p><blockquote>'+e(scene.line)+'</blockquote>'+
      (scene.ending?'<p class="design-active">Fin du récit</p>':'<ul class="story-branches">'+choices+'</ul>')+
      '<div class="field-line">'+action('reset','Recommencer','','button','play')+'</div>')+
      card('Objectifs atteints',progress.objectives.length?'<ol>'+progress.objectives.map(goal=>'<li>'+e(goal)+'</li>').join('')+'</ol>':
        '<p class="small-copy">Aucun objectif débloqué à ce stade.</p>')+
      card('Objets et parcours','<p>'+(progress.items.size?e([...progress.items.values()].join(', ')):'Aucun objet obtenu')+'</p>'+
        (progress.route.length?'<ol>'+progress.route.map(row=>'<li>'+e(row)+'</li>').join('')+'</ol>':''));
  }

  editor(scope,kind,id='',choiceId='') {
    const {book,names,people}=scope;
    const scene=kind==='choices'?book.scenes.find(row=>row.id===id):null;
    const row=(scene?scene.choices.find(entry=>entry.id===choiceId):book[kind]?.find(entry=>entry.id===id))||{};
    if(kind==='choices'&&!scene) throw new Error('Choisis la scène qui contient le dialogue.');
    if(['clues','events'].includes(kind)&&!book.scenes.length) throw new Error('Ajoute au moins une scène dans Dialogues.');
    this.active={scope,kind,row,scene};
    let fields;
    if(kind==='scenes') fields=input('Nom de la scène','title',row.title,'required maxlength="130"')+
      '<div class="pref-pair">'+select('Personnage','speaker',{'':'Narration',...people},row.speaker||'')+
      input('Chapitre','chapter',row.chapter??1,'type="number" min="1" max="100" step="1" required')+'</div>'+
      area('Réplique','line',row.line)+area('Contexte pour le doublage','context',row.context,500)+
      input('Pause après la réplique (s)','pause',row.pause??0,'type="number" min="0" max="45" step="1" required')+
      '<label class="pref-check"><input name="ending" type="checkbox" value="yes"'+(row.ending?' checked':'')+'> Cette scène termine le récit</label>';
    if(kind==='choices') fields=input('Texte du choix','label',row.label,'required maxlength="130"')+
      select('Scène suivante','target',names,row.target||book.scenes[0].id)+
      input('Objet requis','item',row.item,'maxlength="80"')+
      select('Choix préalable','prior',{'':'Aucun',...Object.fromEntries(book.scenes.flatMap(current=>current.choices.filter(input=>input.id!==row.id)
        .map(choice=>[choice.id,current.title+' · '+choice.label])))},row.prior||'')+
      input('Objet obtenu','gives',row.gives,'maxlength="80"')+input('Objectif débloqué','objective',row.objective,'maxlength="190"');
    if(kind==='characters') fields=input('Nom du personnage','name',row.name,'required maxlength="130"')+
      area('Rôle dans le récit','role',row.role,400)+area('Évolution prévue','arc',row.arc,700)+area('Indication de jeu pour la voix','voice',row.voice,400);
    if(kind==='terms') fields=input('Terme de référence','title',row.title,'required maxlength="66"')+area('Définition','meaning',row.meaning,400)+
      input('Variantes séparées par des virgules','aliases',row.aliases?.join(', '),'maxlength="370"');
    if(kind==='clues') fields=input('Nom de l’indice','title',row.title,'required maxlength="130"')+
      select('Première apparition','found',names,row.found||book.scenes[0].id)+
      select('Révélation du sens','reveal',names,row.reveal||book.scenes[0].id)+
      select('Moment de résolution','solved',names,row.solved||book.scenes[0].id)+area('Notes sur l’indice','notes',row.notes,600);
    if(kind==='events') fields=input('Nom de l’événement','title',row.title,'required maxlength="130"')+select('Scène liée','scene',names,row.scene||book.scenes[0].id)+
      '<div class="pref-pair">'+input('Jour de l’histoire','day',row.day??1,'type="number" min="0" max="999" step="1" required')+
      input('Heure de l’histoire','hour',row.hour??0,'type="number" min="0" max="23" step="1" required')+'</div>'+
      select('Doit arriver après','after',{'':'Aucun préalable',...Object.fromEntries(book.events.filter(item=>item.id!==row.id).map(item=>[item.id,item.title]))},row.after||'')+
      area('Notes de chronologie','notes',row.notes,550);
    const heading={scenes:'Scène du récit',choices:'Choix du joueur',characters:'Personnage',terms:'Terme du monde',clues:'Indice narratif',events:'Événement du récit'}[kind];
    this.show('story-editor',heading,'<form class="section-stack" data-story-editor="'+kind+'">'+fields+
      '<div class="dialog-actions"><button class="button primary" type="submit">Enregistrer</button></div></form>');
  }

  async submit(form) {
    const context=this.active;
    if(!context||!this.current(context.scope)) throw new Error('Rouvre la fiche du récit.');
    const {scope,kind,row,scene}=context;
    const values=Object.fromEntries(new FormData(form)),fields={...row,...values,id:row.id||crypto.randomUUID()};
    if(kind==='scenes') fields.ending=values.ending==='yes';
    const book={...scope.book};
    const updated=makers[kind](fields);
    if(scene) {
      if(scene.choices.length>=20&&!row.id) throw new Error('Cet écran propose déjà 20 choix.');
      const choices=row.id?scene.choices.map(item=>item.id===row.id?updated:item):[...scene.choices,updated];
      book.scenes=book.scenes.map(item=>item.id===scene.id?{...item,choices}:item);
    } else {
      if(!row.id&&book[kind].length>=140) throw new Error('Ce récit contient déjà 140 fiches de ce type.');
      book[kind]=row.id?book[kind].map(item=>item.id===row.id?updated:item):[...book[kind],updated];
      if(kind==='scenes'&&!book.start) book.start=updated.id;
    }
    await this.persist(scope,book);
    if(form.isConnected&&this.active===context) this.close();
  }

  async persist(scope,book) {
    if(!this.current(scope)||scope.source.blocked||this.saving) throw new Error('Le récit contient une modification en cours.');
    this.saving=true;
    try {await this.save(scope.source,book);this.notify('Récit enregistré.');}
    finally {this.saving=false;}
  }

  click(event) {
    const button=event.target.closest('button[data-game-story]');
    if(!button||!this.current(this.scope)) return;
    void this.action(this.scope,button.dataset.gameStory,button.dataset.value).catch(error=>this.notify(error.message));
  }

  async action(scope,kind,value) {
    const {book}=scope;
    if(kind==='tab') this.showTab(scope,value);
    if(kind==='edit') this.editor(scope,...value.split('/'));
    if(kind==='scene') {
      this.showTab(scope,'graph');
      const node=document.getElementById('story-scene-'+value);
      node?.focus({preventScroll:true});
      node?.scrollIntoView({block:'nearest'});
    }
    if(kind==='start'&&scope.names[value]) await this.persist(scope,{...book,start:value});
    if(kind==='reset') {this.resetPlay();this.showTab(scope,'play');}
    if(kind==='play-choice') {
      const scene=book.scenes.find(row=>row.id===(this.progress.scene||book.start))||book.scenes[0];
      const choice=scene?.choices.find(row=>row.id===value);
      if(!choice||!mayChoose(choice,this.progress)||!scope.names[choice.target]||scene.ending) return;
      this.progress.scene=choice.target;
      this.progress.choices.add(choice.id);
      this.progress.route.push(choice.label);
      if(choice.gives) this.progress.items.set(key(choice.gives),choice.gives);
      if(choice.objective&&!this.progress.objectives.includes(choice.objective)) this.progress.objectives.push(choice.objective);
      this.showTab(scope,'play');
      scope.panel.querySelector('.game-story-content h2')?.setAttribute('tabindex','-1');
      scope.panel.querySelector('.game-story-content h2')?.focus({preventScroll:true});
    }
    if(kind==='csv') {
      if(!book.scenes.length) throw new Error('Ajoute au moins une réplique avant l’export.');
      if(await this.bridge.exportFile('csv','Répliques pour le doublage.csv',new TextEncoder().encode(voiceCsv(book)))) this.notify('Répliques exportées.');
    }
  }
}
