import { dayKey, escapeHtml, fromDay, titleOf } from './model.mjs';
import { icon } from './icons.mjs';
import { businessReport, directions, hypothesisStates, mostRecent, proofKinds, quantity, reviseBook, signal, signalNames } from './business.mjs';
import { VentureStudio } from './venture-studio.mjs';
import './business-studio.css';

const e=escapeHtml;
const calendar=new Intl.DateTimeFormat('fr',{day:'numeric',month:'short',year:'numeric'});
const shortDate=on=>calendar.format(fromDay(on));
const actionButton=(action,label,{id='',symbol='',kind='button'}={})=>
  '<button type="button" class="'+kind+'" data-business-action="'+action+'" data-id="'+e(id)+'">'+
  (symbol?icon(symbol):'')+e(label)+'</button>';
const hidden=(key,value)=>'<input type="hidden" name="'+key+'" value="'+e(value)+'">';
const paragraph=(value,style='business-text')=>'<p class="'+style+'">'+e(value)+'</p>';
const field=(key,label,control)=>'<div class="field"><label for="business-field-'+key+'">'+e(label)+'</label>'+control+'</div>';
const control=(key,tag,attributes)=>'<'+tag+' id="business-field-'+key+'" name="'+key+'"'+attributes;
const input=(key,label,value,max=140,required=true)=>field(key,label,
  control(key,'input',' maxlength="'+max+'" value="'+e(value??'')+'"'+(required?' required':'')+'>'));
const area=(key,label,value,max=1000,required=true)=>field(key,label,
  control(key,'textarea',' rows="3" maxlength="'+max+'"'+(required?' required':'')+'>'+e(value??'')+'</textarea>'));
const select=(key,label,list,current)=>field(key,label,control(key,'select','>')+Object.entries(list).map(([id,name])=>
  '<option value="'+e(id)+'"'+(id===current?' selected':'')+'>'+e(name)+'</option>').join('')+'</select>');
const datetime=on=>field('on','Date',control('on','input',' type="date" value="'+e(on??dayKey())+'" required>'));
const numeric=(key,label,value)=>field(key,label,
  control(key,'input',' inputmode="decimal" maxlength="24" value="'+e(value==null?'':quantity(value))+'" required>'));
const find=(items,value)=>items.find(item=>item.id===value);
const time=on=>'<time datetime="'+e(on)+'">'+shortDate(on)+'</time>';
const footer=label=>'<div class="dialog-actions"><button type="submit" class="button primary">'+e(label)+'</button></div></form>';

function trialCard(trial,editable) {
  const [last,...history]=mostRecent(trial.observations);
  const outcome=signal(trial,last);
  const describeResult=result=>'<li>'+time(result.on)+'<strong>'+e(quantity(result.value,trial.unit))+'</strong>'+
    (result.comment?paragraph(result.comment):'')+'</li>';
  return '<article class="business-entry"><header><h4>'+e(trial.title)+'</h4><span class="business-signal" data-signal="'+outcome+'">'+
    signalNames[outcome]+'</span></header><dl class="business-thresholds">'+
    '<div><dt>'+e(trial.metric)+'</dt><dd>'+(last?e(quantity(last.value,trial.unit)):'En attente')+'</dd></div>'+
    '<div><dt>Arrêt</dt><dd>'+(trial.direction==='higher'?'≤ ':'≥ ')+e(quantity(trial.stop,trial.unit))+'</dd></div>'+
    '<div><dt>Poursuite</dt><dd>'+(trial.direction==='higher'?'≥ ':'≤ ')+e(quantity(trial.go,trial.unit))+'</dd></div></dl>'+
    (last?'<div class="business-latest">'+time(last.on)+(last.comment?paragraph(last.comment):'')+'</div>':'')+
    (history.length?'<details><summary>Mesures précédentes ('+history.length+')</summary>'+
      '<ul class="business-measures">'+history.map(describeResult).join('')+'</ul></details>':'')+
    (editable?'<div class="field-line">'+actionButton('measure','Noter une mesure',{id:trial.id,symbol:'plus'})+
      (!last?actionButton('trial','Modifier l’essai',{id:trial.id,kind:'text-button'}):'')+'</div>':'')+
    '</article>';
}

export class BusinessStudio {
  constructor({root,show,close,save,exportReport}) {
    Object.assign(this,{root,show,close,save,exportReport});
    this.selected='';
    this.venture=new VentureStudio(this,{exportReport});
  }

  render(project,source,references) {
    const prior=this.source;
    const projectChanged=prior?.path!==source.path||prior?.key!==source.key;
    this.project=project;
    this.source=source;
    this.references=references;
    if(projectChanged) this.selected='';
    if(!this.shell?.isConnected || projectChanged || prior.rev!==source.rev ||
        prior.text!==source.text || prior.blocked!==source.blocked) this.paint();
  }

  paint() {
    const {book,blocked}=this.source;
    const editable=!!book&&!blocked;
    const item=find(book?.hypotheses||[],this.selected)||book?.hypotheses[0];
    this.selected=item?.id||'';
    const list=book?.hypotheses.map(hypothesis=>'<li><button type="button" class="text-button business-select"'+
      ' data-business-action="select" data-id="'+e(hypothesis.id)+'" aria-pressed="'+(hypothesis===item)+'">'+
      '<span>'+e(hypothesis.title)+'</span><small>'+hypothesisStates[hypothesis.state]+'</small></button></li>').join('');
    this.root.innerHTML='<div class="business-book"><header class="business-heading"><div>'+
      '<button class="text-button project-back" type="button" data-action="open-project" data-value="'+e(this.project.path)+'">'+
      icon('chevron')+' Revenir au projet</button><h1>Cahier de tests</h1><p>'+e(this.project.title)+'</p></div>'+
      '<div class="field-line">'+(book?actionButton('venture','Développer mon activité',{symbol:'target'}):'')+
      (item?actionButton('report','Préparer le bilan',{symbol:'download'}):'')+'</div></header>'+
      (blocked?paragraph('Un brouillon du cahier est ouvert dans Notes. Enregistre-le ou récupère-le pour reprendre ici.','note-warning'):'')+
      (!book?paragraph('Le cahier ne peut pas être lu. Consulte sa note pour récupérer le contenu.','note-warning'):'')+
      (book?'<div class="business-layout"><aside class="card business-card" aria-label="Hypothèses">'+
      '<h2>Hypothèses</h2>'+(list?'<ul class="business-list">'+list+'</ul>':'')+
      (editable?actionButton('hypothesis','Ajouter une hypothèse',{symbol:'plus',kind:'button primary'}):'')+
      '</aside><div class="business-detail">'+(item?this.detail(book,item,editable):
        '<section class="card business-card business-empty"><h2>Quelle idée veux-tu tester ?</h2>'+
        '<p>Note ce que tu penses et ce qui te permettrait de le vérifier.</p></section>')+
      this.decisions(book,item,editable)+'</div></div>':'')+'</div>';
    this.shell=this.root.firstElementChild;
    this.shell.addEventListener('click',event=>{
      const button=event.target.closest('button[data-business-action]');
      if(!button) return;
      const {businessAction,id}=button.dataset;
      if(businessAction==='select') {
        this.selected=id;
        this.paint();
        this.shell.querySelector('.business-select[aria-pressed="true"]')?.focus({preventScroll:true});
      } else if(businessAction==='venture') this.venture.open();
      else this.openForm(businessAction,id);
    });
  }

  detail(book,item,editable) {
    const proofs=mostRecent(book.proofs.filter(proof=>proof.hypothesis===item.id));
    const trials=book.trials.filter(trial=>trial.hypothesis===item.id);
    return '<section class="card business-card business-hypothesis"><header class="business-row"><h2>'+e(item.title)+'</h2>'+
      (editable?actionButton('hypothesis','Modifier l’hypothèse',{id:item.id,kind:'text-button'}):'')+
      '</header><strong>Ce qui reste à prouver</strong>'+paragraph(item.missing)+'</section>'+
      '<div class="business-panes"><section class="card business-card"><header class="business-row"><h3>Éléments observés</h3>'+
      (editable?actionButton('proof','Ajouter un élément',{symbol:'plus'}):'')+'</header>'+
      (proofs.length?proofs.map(proof=>this.proofCard(proof,editable)).join(''):
        paragraph('Ajoute un retour, un essai ou un engagement.','muted'))+'</section>'+
      '<section class="card business-card"><header class="business-row"><h3>Essais</h3>'+
      (editable?actionButton('trial','Préparer un essai',{symbol:'plus'}):'')+'</header>'+
      (trials.length?trials.map(trial=>trialCard(trial,editable)).join(''):
        paragraph('Choisis ce que tu vas mesurer et les seuils avant l’essai.','muted'))+'</section></div>';
  }

  proofCard(proof,editable) {
    return '<article class="business-entry"><header><h4>'+proofKinds[proof.kind]+'</h4>'+time(proof.on)+'</header>'+
      paragraph(proof.detail)+paragraph(proof.source,'muted business-text')+
      '<div class="field-line">'+(proof.note?'<button type="button" class="text-button" data-note="'+e(proof.note)+'">'+
        icon('link')+' '+e(titleOf(proof.note))+'</button>':'')+
      (editable?actionButton('proof','Modifier l’élément',{id:proof.id,kind:'text-button'}):'')+'</div></article>';
  }

  decisions(book,item,editable) {
    if(!item&&!book.decisions.length) return '';
    return '<section class="card business-card"><header class="business-row"><h3>Décisions du projet</h3>'+
      (editable?actionButton('decision','Noter une décision',{symbol:'plus'}):'')+'</header>'+
      (book.decisions.length?mostRecent(book.decisions).map(decision=>'<article class="business-entry"><header><h4>'+
        e(decision.title)+'</h4>'+time(decision.on)+'</header>'+
        (decision.hypothesis?paragraph(find(book.hypotheses,decision.hypothesis).title,'muted'):'')+
        paragraph(decision.reason)+(decision.next?'<p class="business-text"><strong>Suite</strong> '+e(decision.next)+'</p>':'')+
        '</article>').join(''):paragraph('Garde la raison d’un changement et ce que tu vas essayer ensuite.','muted'))+'</section>';
  }

  openForm(action,target) {
    const {book,blocked}=this.source;
    if(!book || (blocked&&action!=='report')) return;
    let title,fields;
    const selectHypothesis=()=>select('hypothesis','Hypothèse liée',
      Object.fromEntries([['','Projet entier'],...book.hypotheses.map(item=>[item.id,item.title])]),this.selected);
    if(action==='hypothesis') {
      const current=find(book.hypotheses,target);
      title=current?'Modifier l’hypothèse':'Ajouter une hypothèse';
      fields=input('title','Hypothèse',current?.title)+area('missing','Ce qui reste à prouver',current?.missing,1200)+
        select('state','État',hypothesisStates,current?.state??'todo');
    } else if(action==='proof') {
      const current=find(book.proofs,target);
      const notes=[['','Aucune note liée'],...this.references];
      if(current?.note&&!notes.some(([path])=>path===current.note)) notes.push([current.note,'Note indisponible · '+titleOf(current.note)]);
      title=current?'Modifier l’élément':'Ajouter un élément observé';
      fields=select('kind','Type d’élément',proofKinds,current?.kind??'said')+
        area('detail','Ce que tu as observé',current?.detail,1600)+input('source','Source ou contexte',current?.source,180)+
        '<div class="field-line">'+datetime(current?.on)+
        select('note','Note liée',Object.fromEntries(notes),current?.note??'')+'</div>';
    } else if(action==='trial') {
      const current=find(book.trials,target);
      if(current?.observations.length) return;
      title=current?'Modifier l’essai':'Préparer un essai';
      fields=input('title','Nom de l’essai',current?.title)+
        '<div class="field-line">'+input('metric','Mesure à relever',current?.metric,80)+input('unit','Unité (facultative)',current?.unit,30,false)+'</div>'+
        select('direction','Un meilleur résultat est',directions,current?.direction??'higher')+
        '<div class="field-line">'+numeric('stop','Seuil d’arrêt',current?.stop)+numeric('go','Seuil de poursuite',current?.go)+'</div>'+
        paragraph('Entre les deux seuils, le cahier indique Ajuster. Les seuils sont fixés dès la première mesure.','small-copy');
    } else if(action==='measure') {
      const trial=find(book.trials,target);
      if(!trial) return;
      title='Noter une mesure';
      fields=paragraph(trial.title+' · '+trial.metric,'muted')+
        '<div class="field-line">'+numeric('value',trial.unit?'Résultat ('+trial.unit+')':'Résultat')+datetime()+'</div>'+
        area('comment','Contexte (facultatif)','',1000,false);
    } else if(action==='decision') {
      title='Noter une décision';
      fields=input('title','Ce que tu changes')+area('reason','Pourquoi',undefined,1800)+
        area('next','Prochaine action (facultative)','',1000,false)+'<div class="field-line">'+selectHypothesis()+datetime()+'</div>';
    } else if(action==='report') {
      title='Préparer le bilan';
      fields=area('limits','Limites observées (facultatif)','',1800,false)+area('questions','Questions à creuser (facultatif)','',1800,false)+
        paragraph('Le Markdown inclut les sources saisies, les mesures et les décisions du cahier.','small-copy');
    } else return;
    this.formSource=this.source;
    this.show('business-form',title,'<form data-form="business-form">'+hidden('operation',action)+hidden('id',target)+
      (['proof','trial'].includes(action)?hidden('hypothesis',this.selected):'')+fields+
      footer(action==='report'?'Exporter le bilan':'Enregistrer'));
  }

  async submit(form,node) {
    const submit=node.querySelector('button[type="submit"]');
    if(submit.disabled) return;
    const source=this.formSource;
    const {key,path,rev,text,book,blocked}=this.source;
    if(!source || key!==source.key || path!==source.path || rev!==source.rev || text!==source.text || blocked!==source.blocked) {
      throw new Error('Le cahier a changé. Rouvre le formulaire pour utiliser la version à jour.');
    }
    const action=form.get('operation');
    submit.disabled=true;
    try {
      if(action==='report') {
        const saved=await this.exportReport(this.project.title,businessReport(this.project.title,book,
          {on:dayKey(),limits:String(form.get('limits')||''),questions:String(form.get('questions')||'')}));
        if(saved) this.close();
        return;
      }
      if(blocked) throw new Error('Enregistre ou récupère le brouillon du cahier.');
      const next=reviseBook(book,action,form,()=>crypto.randomUUID());
      await this.save(source,next);
      this.close();
      if(action==='hypothesis'&&!form.get('id')&&this.shell?.isConnected) {
        this.selected=next.hypotheses.at(-1).id;
        this.paint();
        this.shell.querySelector('.business-select[aria-pressed="true"]')?.focus({preventScroll:true});
      }
    } finally {submit.disabled=false;}
  }
}
