import { escapeHtml as e, titleOf } from './model.mjs';
import { labFields, practiceBook, practiceDefaults, practiceItem, reformulation, rephraseFields, repetitions, words } from './homework-practice.mjs';

const names={hints:'Indice',reasons:'Étape du raisonnement',examples:'Exemple ou contre-exemple',arguments:'Partie du devoir'};
const action=(kind,label,id='',style='button')=>'<button type="button" class="'+style+'" data-practice-action="'+kind+'"' +
  ' data-practice-id="'+e(id)+'">'+e(label)+'</button>';
const input=(label,name,value,limit=140)=>'<label class="field">'+e(label)+'<input name="'+name+'" value="'+e(value||'')+
  '" maxlength="'+limit+'" required></label>';
const area=(label,name,value,limit=1250)=>'<label class="field">'+e(label)+'<textarea name="'+name+'" rows="3" maxlength="'+limit+'">'+e(value||'')+'</textarea></label>';
const select=(label,name,rows,value)=>'<label class="field">'+e(label)+'<select name="'+name+'" aria-label="'+e(label)+'">'+
  Object.entries(rows).map(([id,title])=>'<option value="'+e(id)+'"'+(id===value?' selected':'')+'>'+e(title)+'</option>').join('')+'</select></label>';

export class HomeworkPracticeStudio {
  constructor(studio,{notes}={}) {
    this.studio=studio;
    this.notes=notes||(()=>[]);
    this.shown=new Map();
    studio.root.addEventListener('click',event=>{
      const control=event.target.closest('button[data-practice-action]');
      if(!control||!studio.shell?.contains(control)) return;
      this.action(control.dataset.practiceAction,control.dataset.practiceId);
    });
  }

  panel(work,editable) {
    const current=work.practice||practiceDefaults(),key=JSON.stringify([this.studio.source.key,work.id]);
    const shown=this.shown.get(key)||0;
    const edit=(kind,label,id)=>editable?action(kind,label,id,'text-button'):'';
    const hints='<ol class="homework-practice-list">'+current.hints.slice(0,shown).map(row=>'<li><strong>'+e(row.title)+'</strong><p>'+e(row.body)+'</p>'+
      edit('hints','Modifier '+row.title,row.id)+'</li>').join('')+'</ol>';
    const reasons=current.reasons.map(row=>'<li><strong>'+e(row.title)+'</strong><small>Règle · '+e(row.rule)+'</small><p>'+e(row.body)+'</p>'+
      edit('reasons','Modifier '+row.title,row.id)+'</li>').join('');
    const examples=current.examples.map(row=>'<li><details><summary>'+e(row.title)+'</summary><p><strong>'+
      (row.type==='counter'?'Contre-exemple':'Exemple')+'</strong> · '+e(row.body)+'</p></details>'+edit('examples','Modifier '+row.title,row.id)+'</li>').join('');
    const counts=current.arguments.map(row=>words(row.draft)),total=counts.reduce((sum,n)=>sum+n,0);
    const argumentsList=current.arguments.map((row,index)=>'<li><strong>'+e(row.title)+'</strong>'+
      (row.evidence?'<p>'+e(row.evidence)+'</p>':'')+(row.source?'<button type="button" class="text-button" data-note="'+e(row.source)+'">'+
        e(titleOf(row.source))+'</button>':'')+'<p class="small-copy">'+counts[index]+' mots · '+(total?Math.round(counts[index]*100/total):0)+' % du plan</p>'+
      '<progress max="'+Math.max(1,total)+'" value="'+counts[index]+'" aria-label="'+e('Volume de texte de '+row.title)+'"></progress>'+
      edit('arguments','Modifier '+row.title,row.id)+'</li>').join('');
    const results=current.rephrase.answer?reformulation(current.rephrase):[];
    const lab=Object.entries(labFields).filter(([id])=>current.lab[id]).map(([id,label])=>
      '<dt>'+e(label)+'</dt><dd>'+e(current.lab[id])+'</dd>').join('');
    const repeats=repetitions(current.drafts.alternative||current.drafts.original);
    return '<details class="card homework-card homework-panel" data-homework-panel="practice"><summary>S’entraîner sur le devoir</summary>'+
      '<section class="homework-section"><h3>Aides progressives</h3>'+hints+'<div class="field-line">'+
      (shown<current.hints.length?action('reveal',shown?'Révéler l’indice suivant':'Révéler le premier indice'):'')+
      (shown?action('hide','Replier les indices'):'')+(editable?action('hints','Préparer un indice'):'')+'</div></section>'+
      '<section class="homework-section"><h3>Raisonnement</h3><ol class="homework-practice-list">'+reasons+'</ol>'+
      (editable?action('reasons','Relier une étape à une règle'):'')+'</section>'+
      '<section class="homework-section"><h3>Reformulation</h3>'+(results.length?'<ul class="homework-practice-list">'+results.map(row=>
        '<li><strong>'+e(row.point)+'</strong><p>'+ (row.found?'Idée repérée':'Idée à préciser')+' · '+row.present+'/'+row.total+' mots-clés retrouvés</p></li>').join('')+'</ul>':'')+
      (editable?action('rephrase','Reformuler et comparer au cours'):'')+'</section>'+
      '<section class="homework-section"><h3>Exemples et contre-exemples</h3><ul class="homework-practice-list">'+examples+'</ul>'+
      (editable?action('examples','Ajouter un cas concret'):'')+'</section>'+
      '<section class="homework-section"><h3>Fiche d’expérience</h3>'+(lab?'<dl class="homework-lab">'+lab+'</dl>':'')+
      (editable?action('lab','Renseigner l’expérience'):'')+'</section></details>'+
      '<details class="card homework-card homework-panel" data-homework-panel="writing"><summary>Construire et relire le texte</summary>'+
      '<section class="homework-section"><h3>Plan et preuves</h3>'+(total?'<p>'+total+' mots dans le plan</p>':'')+
      '<ol class="homework-practice-list">'+argumentsList+'</ol>'+(editable?action('arguments','Ajouter une partie'):'')+'</section>'+
      '<section class="homework-section"><h3>Comparer deux formulations</h3><div class="homework-variants">'+
      (current.drafts.original?'<article><h4>Texte original</h4><p>'+e(current.drafts.original)+'</p><small>'+words(current.drafts.original)+' mots</small></article>':'')+
      (current.drafts.alternative?'<article><h4>Variante</h4><p>'+e(current.drafts.alternative)+'</p><small>'+words(current.drafts.alternative)+' mots</small></article>':'')+
      '</div>'+(repeats.length?'<h4>Termes répétés dans '+(current.drafts.alternative?'la variante':'l’original')+'</h4><ul>'+
      repeats.map(([word,count])=>'<li>'+e(word)+' · '+count+' occurrences</li>').join('')+'</ul>':'')+
      (editable?action('drafts','Préparer une variante de texte'):'')+'</section></details>';
  }

  action(kind,id) {
    const {source,selected}=this.studio,work=source.book?.works.find(row=>row.id===selected);
    if(!work) return;
    if(kind==='reveal'||kind==='hide') {
      const key=JSON.stringify([source.key,work.id]);
      if(kind==='reveal') this.shown.set(key,(this.shown.get(key)||0)+1);
      else this.shown.delete(key);
      this.studio.paint();
      return;
    }
    if(source.blocked||this.studio.pending) return;
    this.editor(source,work,kind,id);
  }

  editor(source,work,kind,id) {
    const current=work.practice||practiceDefaults(),row=Array.isArray(current[kind])?current[kind].find(entry=>entry.id===id):null;
    let markup,title;
    if(Object.hasOwn(names,kind)) {
      title=names[kind];
      markup=input(kind==='arguments'?'Idée principale':'Titre','title',row?.title);
      if(kind==='hints') markup+=area('Texte de l’indice','body',row?.body);
      if(kind==='reasons') markup+=input('Règle ou notion utilisée','rule',row?.rule,220)+area('Justification du passage','body',row?.body);
      if(kind==='examples') markup+=select('Type de cas','type',{example:'Exemple',counter:'Contre-exemple'},row?.type||'example')+area('Explication','body',row?.body);
      if(kind==='arguments') {
        const notes=Object.fromEntries(this.notes().map(note=>[note.path,titleOf(note.path)]));
        if(row?.source&&!Object.hasOwn(notes,row.source)) notes[row.source]=titleOf(row.source);
        markup+=area('Exemple ou preuve','evidence',row?.evidence,1100)+
          select('Document qui appuie l’idée','source',{'':'Aucun document',...notes},row?.source||'')+
          area('Texte de cette partie','draft',row?.draft,3200);
      }
    }
    if(kind==='rephrase') {
      title='Reformuler le cours';
      markup=area('Idées essentielles, une par ligne','points',current.rephrase.points.join('\n'),2400)+
        area('Ton explication avec tes mots','answer',current.rephrase.answer,3200)+
        '<p class="small-copy">Le contrôle repère les mots-clés repris. Relis le cours pour vérifier le sens.</p>';
    }
    if(kind==='lab') {
      title='Fiche d’expérience';
      markup=Object.entries(labFields).map(([id,label])=>area(label,id,current.lab[id],1600)).join('');
    }
    if(kind==='drafts') {
      title='Comparer deux formulations';
      markup=area('Texte original','original',current.drafts.original,6000)+
        area('Variante rédigée','alternative',current.drafts.alternative,6000);
    }
    if(!markup) return;
    this.studio.show('homework-practice-editor',title,'<form class="section-stack" data-practice-form>'+markup+
      '<p class="small-copy" role="status"></p><div class="dialog-actions">'+
      (row?'<button name="remove" class="button ghost" type="submit" formnovalidate>Retirer</button>':'')+
      '<button class="button primary" type="submit">Enregistrer</button></div></form>');
    const form=document.querySelector('[data-practice-form]');
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      const studio=this.studio,control=event.submitter;
      if(studio.pending||control.disabled) return;
      studio.pending=true;control.disabled=true;
      try {
        if(source.key!==studio.source.key||source.path!==studio.source.path||source.rev!==studio.source.rev||studio.source.blocked) {
          throw new Error('Le devoir a changé. Rouvre cette fiche.');
        }
        const fields=Object.fromEntries(new FormData(form)),next={...current};
        if(Array.isArray(next[kind])) {
          const rest=next[kind].filter(item=>item!==row);
          if(control.name!=='remove') {
            const edited=practiceItem(kind,{...fields,id:row?.id||crypto.randomUUID()});
            if(row) next[kind]=current[kind].map(item=>item===row?edited:item);
            else next[kind]=[...rest,edited];
          } else next[kind]=rest;
        } else next[kind]=kind==='rephrase'?rephraseFields(fields):fields;
        await studio.save(source,{...source.book,works:source.book.works.map(item=>item.id===work.id?
          {...item,practice:practiceBook(next)}:item)});
        if(form.isConnected) studio.close();
      } catch(error) {form.querySelector('[role=status]').textContent=error.message;}
      finally {studio.pending=false;control.disabled=false;}
    });
  }
}
