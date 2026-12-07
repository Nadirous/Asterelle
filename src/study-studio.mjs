import { dayKey, escapeHtml, fromDay } from './model.mjs';
import { icon } from './icons.mjs';
import { catchUp, confidenceNames, editCard, cardQueue, examSchedule, mistakeNames, ratingInterval, ratingNames, rateCard,
  reviewSides, sameAnswer, sessionReport, studyFields, studyProgress, validIntervals } from './study.mjs';
import { importCards } from './study-import.mjs';
import { OralPreparation } from './oral-preparation.mjs';
import { studyMediaView } from './study-media.mjs';
import { StudyMediaStudio } from './study-media-studio.mjs';
import './study-studio.css';

const e=escapeHtml;
const dateFormat=new Intl.DateTimeFormat('fr-FR',{day:'numeric',month:'short',year:'numeric'});
const shortDate=day=>dateFormat.format(fromDay(day));
const button=(action,label,{value='',style='button',symbol='',disabled=false}={})=>
  '<button type="button" class="'+style+'" data-study-action="'+action+'" data-study-value="'+e(value)+'"'+
  (disabled?' disabled':'')+'>'+(symbol?icon(symbol):'')+e(label)+'</button>';
const option=(value,label)=>'<option value="'+e(value)+'">'+e(label)+'</option>';
const shuffle=items=>items.map(item=>({item,random:Math.random()})).sort((a,b)=>a.random-b.random).map(({item})=>item);

export class StudyStudio {
  constructor({root,save,show,close,exportReport,notify}) {
    Object.assign(this,{root,save,show,close,exportReport,notify});
    this.chapter='';
    this.session=null;
    this.busy=false;
    this.preparation=new OralPreparation(this);
    this.mediaStudio=new StudyMediaStudio(this);
  }

  mount(project) {
    this.unmount();
    this.project=project;
    this.chapter='';
    this.session=null;
    this.root.innerHTML='<div class="study-studio"><header class="study-heading"><div>'+
      '<button class="text-button project-back" data-action="open-project" data-value="'+e(project.path)+'">'+icon('chevron')+' Revenir au projet</button>'+
      '<h1>Révisions</h1><p>'+e(project.title)+'</p></div><div class="field-line">'+
      button('preparation','Préparer une épreuve')+button('intervals','Intervalles')+button('import','Importer des cartes')+
      button('mask-card','Cartes à image masquée')+button('audio-card','Carte audio')+
      button('new-card','Nouvelle carte',{style:'button primary',symbol:'plus'})+
      '</div></header><div class="study-layout"><aside class="card study-sidebar" aria-label="Préparer la séance">'+
      '<div class="field"><label for="study-chapter">Chapitre</label><select id="study-chapter"></select></div>'+
      '<p id="study-due" role="status"></p><div id="study-start"></div>'+
      '<details class="study-options"><summary>Préparer et suivre mes révisions</summary><div id="study-more"></div></details>'+
      '<details class="study-options"><summary>Options de séance</summary>'+
      '<label>Objectif de durée (minutes)<input id="study-timer" type="number" min="0" max="180" value="0" step="1"></label>'+
      '<label><input id="study-reverse" type="checkbox"> Inverser les questions-réponses</label>'+
      '<label><input id="study-shuffle" type="checkbox"> Mélanger les cartes</label>'+
      '<label><input id="study-alternate" type="checkbox"> Alterner les chapitres</label></details></aside>'+
      '<section class="study-content" id="study-content"><div id="study-library"></div><div id="study-session" hidden></div></section></div></div>';
    this.shell=this.root.firstElementChild;
    this.shell.addEventListener('click',event=>{
      const control=event.target.closest('button[data-study-action]');
      if(control) void this.action(control.dataset.studyAction,control.dataset.studyValue).catch(error=>this.notify(error.message));
    });
    this.element('#study-chapter').addEventListener('change',event=>{
      this.chapter=event.target.value;
      this.renderLibrary();
    });
  }

  unmount() {clearInterval(this.clock);this.session=null;}

  element(selector) {return this.shell.querySelector(selector);}

  render(project,record) {
    if(!this.shell?.isConnected || this.project.path!==project.path) this.mount(project);
    this.record=record;
    this.renderLibrary();
  }

  renderLibrary() {
    const deck=this.record?.deck;
    const cards=deck?.cards||[];
    const chapters=[...new Set(cards.map(card=>card.chapter))].sort((a,b)=>a.localeCompare(b,'fr'));
    if(this.chapter && !chapters.includes(this.chapter)) this.chapter='';
    const menu=this.element('#study-chapter');
    const choices=option('','Tous les chapitres')+chapters.map(chapter=>option(chapter,chapter)).join('');
    if(menu.dataset.options!==choices) {menu.dataset.options=choices;menu.innerHTML=choices;}
    menu.value=this.chapter;
    const selected=cards.filter(card=>!this.chapter||card.chapter===this.chapter);
    const today=dayKey();
    const due=selected.filter(card=>card.due<=today).length;
    const count=this.element('#study-due');
    const dueText=due?due+' carte'+(due===1?'':'s')+' à revoir aujourd’hui':cards.length?'À jour pour aujourd’hui':'';
    if(count.textContent!==dueText) count.textContent=dueText;
    const start=this.element('#study-start');
    const actions=button('start','Réviser aujourd’hui',{style:'button primary',symbol:'play',disabled:!due||this.busy||!!this.record.conflict})+
      button('practice','S’entraîner',{disabled:!selected.length||this.busy});
    if(start.dataset.actions!==actions) {start.dataset.actions=actions;start.innerHTML=actions;}
    this.element('.study-sidebar').inert=!!this.session;
    const additional=button('catch-up','Répartir le retard',{disabled:!selected.some(card=>card.due<today)})+
      button('exam','Planifier un examen',{disabled:!cards.length})+button('progress','Voir mes progrès',{disabled:!cards.length})+
      button('quiz','Lancer un QCM',{disabled:!selected.some(row=>row.kind==='qa'&&row.choices?.length>=2)})+
      button('match','Associer par paires',{disabled:selected.filter(row=>row.kind==='qa').length<2})+
      button('recall','Rappel libre',{disabled:!selected.length});
    const more=this.element('#study-more');
    if(more.dataset.actions!==additional){more.dataset.actions=additional;more.innerHTML=additional;}
    for(const action of ['new-card','intervals','import','mask-card','audio-card']) this.element('[data-study-action="'+action+'"]').disabled=!deck || this.busy || !!this.session || !!this.record.conflict;
    let markup='<h2>Cartes</h2>';
    if(!deck) markup+='<p>Le fichier de cartes est illisible. Ouvre-le en Markdown pour vérifier son contenu.</p>'+
      '<button type="button" class="button" data-note="'+e(this.record.path)+'">Ouvrir le fichier</button>';
    else if(this.record.conflict) markup+='<p>Une modification du fichier de cartes est en conflit. Résous le brouillon depuis les notes.</p>'+
      '<button type="button" class="button" data-note="'+e(this.record.path)+'">Ouvrir le brouillon</button>';
    if(deck && !cards.length) markup+='<p class="muted">Crée une première carte pour commencer.</p>';
    else if(deck) markup+='<ul class="study-card-list">'+selected.map(card=>
      '<li>'+button('edit-card',reviewSides(card,false).question,{value:card.id,style:'study-card-link',disabled:!!this.record.conflict})+
      '<small>'+e(card.chapter)+' · '+(card.due<=today?'À revoir':e(shortDate(card.due)))+'</small></li>').join('')+'</ul>';
    const library=this.element('#study-library');
    if(library.dataset.markup!==markup) {
      library.dataset.markup=markup;
      library.innerHTML=markup;
    }
  }

  author(card=null) {
    this.formRecord=this.record;
    const cloze=card?.kind==='cloze';
    const body='<form data-form="study-card" class="section-stack">'+
      '<input type="hidden" name="id" value="'+e(card?.id||'')+'">'+
      '<div class="field-line"><label class="field">Chapitre<input name="chapter" maxlength="80" placeholder="Général" value="'+e(card?.chapter||this.chapter)+'"></label>'+
      '<label class="field">Type<select name="kind" id="study-kind"><option value="qa"'+(cloze?'':' selected')+'>Question-réponse</option>'+
      '<option value="cloze"'+(cloze?' selected':'')+'>Texte à trous</option></select></label></div>'+
      '<label class="field"><span id="study-prompt-label">'+(cloze?'Texte à trous':'Question')+'</span>'+
      '<textarea name="prompt" rows="3" maxlength="4000" required>'+e(card?.prompt||'')+'</textarea></label>'+
      '<p class="small-copy" id="study-cloze-help"'+(cloze?'':' hidden')+'>Entoure les mots à retrouver avec des doubles accolades, par exemple La capitale est {{Paris}}.</p>'+
      '<label class="field" id="study-answer-field"'+(cloze?' hidden':'')+'>Réponse<textarea name="answer" rows="3" maxlength="4000"'+
      (cloze?' disabled':' required')+'>'+e(card?.answer||'')+'</textarea></label>'+
      '<label class="field">Indices facultatifs, un par ligne<textarea name="hints" rows="2" maxlength="4000">'+e(card?.hints.join('\n')||'')+'</textarea></label>'+
      '<label class="field">Phrase d’exemple<textarea name="context" rows="2" maxlength="500">'+e(card?.context||'')+'</textarea></label>'+
      '<details id="study-quiz-editor"'+(cloze?' hidden':'')+(card?.choices?.length?' open':'')+'><summary>Propositions pour le QCM</summary>'+
      '<label class="field">Fausses réponses avec explication<textarea name="choices" rows="4" maxlength="4000" placeholder="Lyon | Ce n’est pas la capitale.">'+
      e(card?.choices?.map(row=>row.label+' | '+row.reason).join('\n')||'')+'</textarea></label>'+
      '<p class="small-copy">Une proposition par ligne. Ajoute l’explication après une barre verticale.</p></details>'+
      '<div class="dialog-actions"><button type="submit" class="button primary">Enregistrer la carte</button></div></form>';
    this.show('study-card',card?'Modifier la carte':'Nouvelle carte',body);
  }

  changeKind(select) {
    const form=select.form;
    const cloze=select.value==='cloze';
    form.querySelector('#study-prompt-label').textContent=cloze?'Texte à trous':'Question';
    form.querySelector('#study-cloze-help').hidden=!cloze;
    form.querySelector('#study-answer-field').hidden=cloze;
    form.elements.answer.disabled=cloze;
    form.elements.answer.required=!cloze;
    form.querySelector('#study-quiz-editor').hidden=cloze;
  }

  planDialog(kind) {
    this.formRecord=this.record;
    const title=kind==='study-exam'?'Planifier un examen':'Répartir le retard';
    const exam=kind==='study-exam';
    this.show(kind,title,'<form data-form="'+kind+'" class="section-stack">'+
      (exam?'<label class="field">Date de l’examen<input type="date" name="date" min="'+dayKey()+'" required value="'+e(this.record.deck.exam?.date||dayKey())+'"></label>':'')+
      '<label class="field">Cartes par jour<input type="number" name="daily" min="1" max="100" step="1" required value="'+
      e(exam?this.record.deck.exam?.daily||6:6)+'"></label>'+
      '<div class="dialog-actions"><button class="button primary" type="submit">'+(exam?'Voir le planning':'Répartir les cartes')+'</button></div></form>');
  }

  progress() {
    const {chapters,timeline}=studyProgress(this.record.deck);
    this.show('study-progress','Progression des révisions','<section class="section-stack"><h3>Couverture et erreurs par chapitre</h3>'+
      '<div class="forecast-table"><table><thead><tr><th>Chapitre</th><th>Déjà révisées</th><th>Oublis</th><th>Confusions</th></tr></thead><tbody>'+
      chapters.map(([chapter,row])=>'<tr><th scope="row">'+e(chapter)+'</th><td><meter max="'+row.cards+'" value="'+row.recalled+'"></meter> '+
        row.recalled+'/'+row.cards+'</td>'+['forgot','confused'].map(key=>'<td data-heat="'+Math.min(3,row[key])+'">'+row[key]+'</td>').join('')+'</tr>').join('')+
      '</tbody></table></div><h3>Évolution par jour</h3>'+(timeline.length?'<ul class="study-trend">'+timeline.slice(-35).map(([date,row])=>
        '<li><time>'+e(shortDate(date))+'</time><meter aria-label="Réponses retenues" max="'+(row.ok+row.missed)+'" value="'+row.ok+'"></meter>'+
        '<span>'+row.ok+' retenues · '+row.missed+' à revoir</span></li>').join('')+'</ul>':'<p>Aucune séance enregistrée.</p>')+'</section>',false);
  }

  recall() {
    const cards=this.activeCards().slice(0,40);
    this.show('study-recall','Rappel libre','<p>Écris ce dont tu te souviens sur '+e(this.chapter||'les chapitres du paquet')+
      ', puis compare avec les repères du cours.</p><label class="field">Ce qui me revient<textarea rows="6" maxlength="4000"></textarea></label>'+
      '<details><summary>Comparer avec les cartes</summary><ol>'+cards.map(card=>'<li><strong>'+e(reviewSides(card,false).question)+
        '</strong><p>'+e(reviewSides(card,false).solution)+'</p></li>').join('')+'</ol></details>');
  }

  activeCards() {return this.record.deck.cards.filter(card=>!this.chapter||card.chapter===this.chapter);}

  match() {
    const seen=new Set(),pairs=[];
    for(const card of shuffle(this.activeCards().filter(card=>card.kind==='qa'))) {
      if(seen.has(card.answer)||pairs.length>=5) continue;
      seen.add(card.answer);pairs.push(card);
    }
    if(pairs.length<2) throw new Error('Choisis au moins deux cartes avec des réponses distinctes.');
    const choices=option('','Choisir')+shuffle(pairs).map(row=>option(row.id,row.answer)).join('');
    this.show('study-match','Associer par paires','<div class="section-stack study-match">'+pairs.map(row=>
      '<label class="field">'+e(row.prompt)+'<select data-pair="'+e(row.id)+'">'+choices+'</select></label>').join('')+
      '<button class="button primary" type="button" data-study-match-check>Vérifier mes paires</button><p role="status" id="study-match-result"></p></div>');
    const panel=document.querySelector('.study-match');
    panel.querySelector('[data-study-match-check]').addEventListener('click',()=>{
      const inputs=[...panel.querySelectorAll('select')];
      let ok=0;
      for(const field of inputs) {
        const valid=field.value===field.dataset.pair;
        if(valid) ok++;
        field.setAttribute('aria-invalid',String(!valid));
      }
      panel.querySelector('#study-match-result').textContent=ok+' bonnes paires sur '+pairs.length+'.';
    });
  }

  intervals() {
    this.formRecord=this.record;
    const {intervals}=this.record.deck;
    const fields=Object.entries(ratingNames).map(([name,label])=>
      '<label class="field">'+e(label)+'<input type="number" name="'+name+'" min="1" max="365" step="1" required value="'+intervals[name]+'"></label>').join('');
    this.show('study-intervals','Intervalles de révision','<p>Nombre de jours avant le prochain rappel. Les cartes retenues s’espacent au fil des séances.</p>'+
      '<form data-form="study-intervals"><div class="field-line">'+fields+'</div><div class="dialog-actions">'+
      '<button type="submit" class="button primary">Enregistrer les intervalles</button></div></form>');
  }

  importForm() {
    this.formRecord=this.record;
    this.show('study-import','Importer des cartes','<p>Utilise un tableau avec une question et une réponse par ligne. Ajoute, si besoin, une colonne Chapitre et une colonne Indices.</p>'+
      '<form data-form="study-import" class="section-stack"><label class="field">Fichier CSV, TSV ou TXT<input type="file" name="file" accept=".csv,.tsv,.txt,text/csv,text/tab-separated-values,text/plain"></label>'+
      '<label class="field">Ou colle le tableau<textarea name="table" rows="5"></textarea></label>'+
      '<div class="dialog-actions"><button type="submit" class="button primary">Importer le tableau</button></div></form>');
  }

  async saveForm(type,form) {
    if(this.busy) return;
    if(!this.record?.deck || this.record.conflict) throw new Error('Résous le conflit dans le fichier de cartes avant de le modifier.');
    if(this.record.path!==this.formRecord?.path || this.record.text!==this.formRecord?.text) {
      throw new Error('Le paquet a changé pendant l’édition. Rouvre ce formulaire.');
    }
    if(type==='study-import') {
      await this.importTable(form);
      return;
    }
    const next=structuredClone(this.record.deck);
    if(type==='study-catch-up'||type==='study-exam') {
      const daily=Number(form.get('daily'));
      if(!Number.isInteger(daily)||daily<1||daily>100) throw new Error('Choisis entre 1 et 100 cartes par jour.');
      const today=dayKey();
      if(type==='study-catch-up') {
        next.cards=catchUp(next.cards,today,daily,this.chapter);
        await this.persist(next);this.close();this.notify('Cartes en retard réparties.');
      } else {
        const date=form.get('date');
        if(!date||date<today||dayKey(fromDay(date))!==date) throw new Error('Choisis une date d’examen valide.');
        next.exam={date,daily};
        const plan=examSchedule(next.cards,next.history,date,daily,today);
        await this.persist(next);
        this.show('study-exam-schedule','Planning avant l’examen','<p>Examen le '+e(shortDate(date))+' · '+daily+' cartes par jour</p>'+
          '<ul class="study-calendar">'+plan.days.map(slot=>{
            const themes=new Map();
            for(const card of slot.cards) themes.set(card.chapter,(themes.get(card.chapter)||0)+1);
            return '<li><strong>'+e(shortDate(slot.date))+'</strong> · '+[...themes].map(([chapter,count])=>
              e(chapter)+' ('+count+')').join(' · ')+'</li>';
          }).join('')+'</ul>'+(plan.unplanned.length?'<p>'+plan.unplanned.length+' '+
            (plan.unplanned.length===1?'carte dépasse':'cartes dépassent')+' la capacité disponible.</p>':''));
      }
      return;
    }
    if(type==='study-card') {
      const fields=studyFields(form);
      const id=form.get('id');
      const index=next.cards.findIndex(card=>card.id===id);
      if(id && index<0) throw new Error('Cette carte a été supprimée du coffre.');
      const previous=next.cards[index];
      const card=editCard(fields,dayKey(),previous,previous?.id??crypto.randomUUID());
      if(previous) next.cards[index]=card;
      else next.cards.push(card);
    } else {
      const intervals=Object.fromEntries(Object.keys(ratingNames).map(name=>[name,Number(form.get(name))]));
      if(!validIntervals(intervals)) throw new Error('Saisis des intervalles croissants, de 1 à 365 jours.');
      next.intervals=intervals;
    }
    await this.persist(next);
    this.close();
    this.notify(type==='study-card'?'Carte enregistrée.':'Intervalles enregistrés.');
  }

  async importTable(form) {
    const source=this.record;
    const file=form.get('file');
    let text=String(form.get('table')||'');
    if(file?.size) {
      if(text.trim()) throw new Error('Choisis le fichier ou le tableau collé.');
      if(file.size>4_000_000) throw new Error('Le fichier dépasse la limite de 4 Mo du coffre.');
      text=await file.text();
    }
    if(new TextEncoder().encode(text).byteLength>4_000_000) throw new Error('Le tableau dépasse la limite de 4 Mo du coffre.');
    if(this.busy) return;
    if(this.record.path!==source.path || this.record.text!==source.text) throw new Error('Le paquet a changé pendant la lecture du tableau.');
    const deck=this.record.deck;
    const {cards,duplicate}=importCards(text,deck.cards,{chapter:this.chapter,today:dayKey(),makeId:()=>crypto.randomUUID()});
    if(cards.length) await this.persist({...deck,cards:[...deck.cards,...cards]});
    this.close();
    const imported=cards.length+' '+(cards.length>1?'cartes importées':'carte importée');
    this.notify(imported+(duplicate?' · '+duplicate+' '+(duplicate>1?'doublons ignorés':'doublon ignoré'):'')+'.');
  }

  async persist(next) {
    this.busy=true;
    const shell=this.shell;
    this.renderLibrary();
    try {await this.save(this.record,next);}
    finally {
      this.busy=false;
      if(shell===this.shell && shell.isConnected) this.renderLibrary();
    }
  }

  start(practice,only=null,mode='study') {
    clearInterval(this.clock);
    const selected=only||cardQueue(this.record.deck.cards,{today:dayKey(),chapter:this.chapter,practice,
      shuffle:this.element('#study-shuffle').checked,alternate:this.element('#study-alternate').checked});
    if(!selected.length) return;
    const minutes=Math.max(0,Math.min(180,Number(this.element('#study-timer').value)||0));
    this.session={cards:selected,index:0,results:[],practice,reverse:mode==='study'&&this.element('#study-reverse').checked,mode,
      date:dayKey(),intervals:this.record.deck.intervals,deadline:minutes?performance.now()+minutes*60_000:0};
    this.prepareCard();
    this.showSession();
    this.renderLibrary();
    this.focusCard();
    if(this.session.deadline) {
      this.clock=setInterval(()=>this.clockTick(),250);
      this.clockTick();
    }
  }

  clockTick() {
    if(!this.session||!this.shell.isConnected||this.session.index>=this.session.cards.length) {clearInterval(this.clock);return;}
    const seconds=Math.max(0,Math.ceil((this.session.deadline-performance.now())/1000));
    const label=this.element('#study-time');
    if(label) label.textContent=Math.floor(seconds/60)+':'+String(seconds%60).padStart(2,'0');
    if(!seconds&&!this.busy) {this.session.index=this.session.cards.length;clearInterval(this.clock);this.showSession();this.focusCard();}
  }

  prepareCard() {
    if(this.session.index>=this.session.cards.length) return;
    const card=this.session.cards[this.session.index];
    Object.assign(this.session,{hint:0,response:'',confidence:'',revealed:false,duration:0,started:performance.now(),
      choices:this.session.mode==='quiz'?shuffle([{label:card.answer,reason:'Réponse de référence.',correct:true},
        ...card.choices.map(row=>({...row,correct:false}))]):[]});
  }

  rememberAnswer() {
    this.session.response=this.element('#study-response').value.trim();
    this.session.confidence=this.element('#study-confidence').value;
  }

  showSession() {
    const active=this.element('#study-session');
    this.element('#study-library').hidden=!!this.session;
    active.hidden=!this.session;
    if(!this.session) {active.replaceChildren();return;}
    const {cards,index,results,reverse,practice,revealed,hint,response,confidence,intervals}=this.session;
    if(index>=cards.length) {
      const known=results.filter(item=>item.rating!=='again').length;
      const missed=results.filter(item=>item.rating==='again').length;
      active.innerHTML='<div class="study-summary"><h2>Bilan de séance</h2>'+
        '<p>'+results.length+' '+(results.length>1?'cartes évaluées':'carte évaluée')+' · '+known+' '+(known>1?'retenues':'retenue')+' · '+missed+' à revoir</p>'+
        (results.length?'<ul class="study-result-list">'+results.map(item=>'<li><span><strong>'+e(item.question)+'</strong><small>'+
          e(item.chapter)+' · '+e(ratingNames[item.rating])+' · '+Math.round(item.duration/1000)+' s'+
          (item.confidence?' · Confiance : '+e(confidenceNames[item.confidence]):'')+
          (item.due?' · Rappel '+e(shortDate(item.due)):'')+'</small></span></li>').join('')+'</ul>':'')+
        '<div class="field-line">'+(results.length?button('report','Exporter le bilan',{symbol:'download'}):'')+
        (missed?button('retry','Reprendre les erreurs',{style:'button primary'}):'')+
        button('end','Revenir aux cartes')+'</div></div>';
      return;
    }
    const card=cards[index];
    const sides=reviewSides(card,reverse);
    const progress=(index+1)+' sur '+cards.length+' · '+e(card.chapter)+(practice?' · Entraînement':'');
    const responseLine=response?'<div class="study-response-echo"><strong>Ta réponse</strong><p>'+e(response)+'</p><small>'+
      (sameAnswer(response,sides.comparison)?'Correspond à la référence.':'Compare avec la réponse de référence.')+'</small></div>':'';
    const confidenceOptions=option('','Facultatif')+Object.entries(confidenceNames).map(([value,label])=>
      '<option value="'+value+'"'+(confidence===value?' selected':'')+'>'+e(label)+'</option>').join('');
    const quiz=this.session.mode==='quiz';
    const explanation=quiz&&revealed?'<ul class="study-quiz-reasons">'+this.session.choices.map(row=>
      '<li><strong>'+e(row.label)+'</strong> · '+e(row.reason||(row.correct?'Bonne réponse':'À comparer à la réponse de référence.'))+'</li>').join('')+'</ul>':'';
    const controls=revealed?'<section class="study-answer"><h3 tabindex="-1">Réponse de référence</h3><div>'+e(sides.solution)+'</div>'+responseLine+explanation+'</section>'+
      '<label class="field">Si j’ai fait une erreur<select id="study-mistake" aria-label="Type d’erreur"><option value="">Facultatif</option>'+
      Object.entries(mistakeNames).map(([id,label])=>option(id,label)).join('')+'</select></label>'+
      '<div class="study-ratings">'+Object.entries(ratingNames).map(([key,label])=>
        button('rate',label,{value:key,style:key==='known'?'button primary':'button',disabled:this.busy})+
        (practice?'':'<small>'+ratingInterval(card,key,this.record.deck?.intervals??intervals)+' j</small>')).map(html=>'<div>'+html+'</div>').join('')+'</div>':
      quiz?'<div class="study-quiz">'+this.session.choices.map((row,index)=>button('quiz-answer',row.label,{value:String(index)})).join('')+'</div>':
      (hint?'<ol class="study-hints">'+card.hints.slice(0,hint).map(text=>'<li>'+e(text)+'</li>').join('')+'</ol>':'')+
      '<div class="field"><label for="study-response">Ta réponse (facultative)</label>'+
      (card.kind==='cloze'?'<small>Sépare les mots dans l’ordre avec un point-virgule s’il y a plusieurs trous.</small>':'')+
      '<textarea id="study-response" rows="2" maxlength="8000">'+e(response)+'</textarea></div>'+
      '<div class="study-reveal"><label class="field">Confiance<select id="study-confidence">'+confidenceOptions+'</select></label>'+
      (hint<card.hints.length?button('hint','Voir un indice'):'')+button('reveal','Voir la réponse',{style:'button primary'})+'</div>';
    active.innerHTML='<div class="study-card"><div class="study-card-top"><p>'+progress+'</p>'+
      (this.session.deadline?'<time id="study-time" aria-label="Temps restant"></time>':'')+
      button('skip','Passer la carte',{style:'text-button'})+button('end','Quitter la séance',{style:'text-button'})+'</div>'+
      '<h2>'+e(sides.question)+'</h2>'+studyMediaView(card,this.record.deck?.media,reverse,revealed)+
      (card.context?'<p class="small-copy">Exemple · '+e(card.context)+'</p>':'')+controls+'</div>';
    if(this.session.deadline) this.clockTick();
  }

  focusCard() {
    (this.element('#study-response')||this.element('#study-session h3')||this.element('[data-study-action="end"]'))?.focus({preventScroll:true});
  }

  advance() {
    this.session.index++;
    this.prepareCard();
    this.showSession();
    this.focusCard();
  }

  async rate(rating) {
    const session=this.session;
    if(!session?.revealed || this.busy || !Object.hasOwn(ratingNames,rating)) return;
    const card=session.cards[session.index];
    const question=reviewSides(card,session.reverse).question;
    const result={id:card.id,question,chapter:card.chapter,rating,duration:session.duration,confidence:session.confidence,due:null};
    const mistake=this.element('#study-mistake')?.value;
    if(rating==='again'&&Object.hasOwn(mistakeNames,mistake)) result.mistake=mistake;
    const deck=this.record?.deck;
    const history=deck?[...(deck.history||[]),{id:card.id,date:dayKey(),chapter:card.chapter,rating,...(result.mistake?{mistake:result.mistake}:{})}].slice(-3000):[];
    if(!session.practice) {
      const current=deck?.cards.find(item=>item.id===card.id);
      if(this.record?.conflict||!current||['kind','prompt','answer','due','interval'].some(key=>current[key]!==card[key])) {
        throw new Error('La carte ou son échéance a changé. Passe à la suivante ou relance la séance.');
      }
      const updated=rateCard(current,rating,deck.intervals,dayKey());
      await this.persist({...deck,history,cards:deck.cards.map(item=>item.id===card.id?updated:item)});
      result.due=updated.due;
    } else if(deck&&!this.record.conflict) await this.persist({...deck,history});
    if(this.session!==session || !this.shell.isConnected) return;
    session.results.push(result);
    this.advance();
  }

  async action(name,value) {
    if(this.busy) return;
    if(name==='preparation'&&this.record?.deck) this.preparation.open();
    else if(name==='mask-card'||name==='audio-card') this.mediaStudio.open(name==='mask-card'?'mask':'audio');
    else if(name==='new-card') this.author();
    else if(name==='edit-card') {
      const card=this.record?.deck?.cards.find(item=>item.id===value);
      if(card) this.author(card);
    }
    else if(name==='intervals') this.intervals();
    else if(name==='import') this.importForm();
    else if(name==='catch-up'||name==='exam') this.planDialog(name==='exam'?'study-exam':'study-catch-up');
    else if(name==='progress') this.progress();
    else if(name==='recall') this.recall();
    else if(name==='match') this.match();
    else if(name==='quiz') this.start(true,this.activeCards().filter(row=>row.kind==='qa'&&row.choices?.length>=2),'quiz');
    else if(name==='quiz-answer'&&this.session?.mode==='quiz'&&!this.session.revealed) {
      const choice=this.session.choices[Number(value)];
      if(!choice) return;
      this.session.response=choice.label;
      this.session.duration=performance.now()-this.session.started;
      this.session.revealed=true;
      this.showSession();this.focusCard();
    }
    else if(name==='start'||name==='practice') this.start(name==='practice');
    else if(name==='end') {
      clearInterval(this.clock);
      this.session=null;
      this.showSession();
      this.renderLibrary();
      this.element('#study-chapter').focus({preventScroll:true});
    } else if(name==='skip'&&this.session) this.advance();
    else if(name==='hint'||name==='reveal') {
      this.rememberAnswer();
      if(name==='hint') this.session.hint++;
      else {
        this.session.duration=performance.now()-this.session.started;
        this.session.revealed=true;
      }
      this.showSession();
      if(name==='hint') this.element('[data-study-action="hint"], [data-study-action="reveal"]')?.focus({preventScroll:true});
      else this.focusCard();
    } else if(name==='rate') await this.rate(value);
    else if(name==='retry') {
      const missed=new Set(this.session.results.filter(item=>item.rating==='again').map(item=>item.id));
      const cards=this.record.deck?.cards.filter(card=>missed.has(card.id))||[];
      if(cards.length) this.start(true,cards);
      else this.notify('Les cartes de cette séance ne sont plus disponibles.');
    } else if(name==='report') await this.exportReport(this.project.title,sessionReport(this.project.title,this.session.results,this.session.date));
  }
}
