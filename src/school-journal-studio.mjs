import { dayKey, escapeHtml as e } from './model.mjs';
import { duration } from './homework.mjs';
import { foldSchool, prerequisites, schoolEntry, schoolJournal, schoolSections, scoreSeries, studyTotals, timelineLayout } from './school-journal.mjs';

const button=(label,attribute,value='')=>'<button class="button" type="button" '+attribute+'="'+e(value)+'">'+e(label)+'</button>';
const readableYear=value=>value<0?(-value)+' av. J.-C.':String(value);
const yearRange=row=>readableYear(row.from)+(row.to!==''&&row.to!==row.from?' – '+readableYear(row.to):'');
const titles={glossary:'Définitions par matière',concepts:'Notions et prérequis',timeline:'Événements et périodes',scores:'Progression par compétence',
  meetings:'Rendez-vous scolaires',groups:'Répartition de l’exposé',sessions:'Temps par matière'};
const rowLabel=(row,section)=>row.title||row.subject+' · '+row.day+(section==='sessions'?' · '+duration(row.minutes):'');
const fieldValue=(field,value)=>field.options?.[value]||value;

export class SchoolJournalStudio {
  constructor(studio) {this.studio=studio;this.section='glossary';this.query='';}

  open() {
    const {studio}=this,source=studio.source;
    if(!source?.book) return;
    this.source=source;
    this.book=schoolJournal(source.book.school);
    studio.show('school-journal','Cahier de suivi scolaire','<div class="section-stack" data-school-journal></div>',false);
    this.area=document.querySelector('[data-school-journal]');
    this.area.addEventListener('click',event=>{
      const control=event.target.closest('button');
      if(!control) return;
      if(control.dataset.schoolSection) {this.section=control.dataset.schoolSection;this.query='';this.paint();}
      if(control.hasAttribute('data-school-edit')) this.editor(control.dataset.schoolEdit);
    });
    this.area.addEventListener('input',event=>{
      if(event.target.name==='school-search') {this.query=event.target.value;this.list();}
    });
    this.paint();
  }

  paint() {
    const section=this.section,chosen=schoolSections[section];
    this.area.innerHTML='<nav class="field-line" aria-label="Rubriques du cahier">'+Object.entries(schoolSections).map(([id,item])=>
      '<button class="button" type="button" aria-pressed="'+(id===section)+'" data-school-section="'+id+'">'+e(item.label)+'</button>').join('')+
      '</nav><h3>'+e(titles[section])+'</h3><div class="field-line"><label class="field">Chercher dans cette rubrique'+
      '<input type="search" name="school-search" value="'+e(this.query)+'"></label>'+
      (!this.source.blocked?button(chosen.action,'data-school-edit'):'')+'</div><div class="section-stack" data-school-rows></div>';
    this.list();
  }

  list() {
    const key=this.section,section=schoolSections[key],query=foldSchool(this.query),
      rows=this.book[key].filter(row=>foldSchool(Object.values(row).join(' ')).includes(query));
    const output=this.area.querySelector('[data-school-rows]');
    if(!rows.length) {output.innerHTML='<p class="small-copy">Aucune fiche dans cette rubrique.</p>';return;}
    const graphic=key==='timeline'?this.timeline(rows):key==='scores'?this.chart(rows):key==='sessions'?this.totals(rows):'';
    const visible=key==='timeline'?[...rows].sort((a,b)=>a.from-b.from):key==='groups'?[...rows].sort((a,b)=>a.rehearsal.localeCompare(b.rehearsal)):rows;
    output.innerHTML=graphic+visible.map(row=>'<details class="school-entry"><summary>'+e(rowLabel(row,key))+
      (row.subject&&row.title?' · '+e(row.subject):'')+'</summary><dl>'+Object.entries(section.fields).filter(([id])=>
        id!=='title'&&row[id]!==''&&!(key==='concepts'&&['known','expected'].includes(id))).map(([id,field])=>
          '<dt>'+e(field.label)+'</dt><dd>'+e((id==='from'||id==='to')?readableYear(row[id]):fieldValue(field,row[id]))+'</dd>').join('')+'</dl>'+
      (key==='concepts'?'<ul>'+prerequisites(row).map(item=>'<li>'+e(item.name)+' · '+(item.known?'Maîtrisé':'À revoir')+'</li>').join('')+'</ul>':'')+
      (!this.source.blocked?button('Modifier '+rowLabel(row,key),'data-school-edit',row.id):'')+'</details>').join('');
  }

  timeline(rows) {
    return '<ol class="school-timeline">'+timelineLayout(rows).map(row=>'<li><span>'+e(yearRange(row))+' · '+e(row.title)+'</span>'+
      '<div aria-hidden="true"><i style="--position:'+row.position+'%;--range:'+row.width+'%"></i></div></li>').join('')+'</ol>';
  }

  chart(rows) {
    return scoreSeries(rows).map(group=>{
      const coordinates=group.points.map((row,index)=>[18+index/Math.max(1,group.points.length-1)*284,106-row.percent*.9]);
      return '<section class="school-score"><h4>'+e(group.label)+'</h4><svg viewBox="0 0 320 120" role="img" aria-label="Graphique de progression">'+
        '<path d="M18 16V106H306" fill="none" opacity=".55" stroke="currentColor"/>'+ 
        (coordinates.length>1?'<polyline points="'+coordinates.map(row=>row.join(',')).join(' ')+'" fill="none" stroke="currentColor" stroke-width="3"/>':'')+
        coordinates.map(([x,y])=>'<circle cx="'+x+'" cy="'+y+'" r="4" fill="currentColor"/>').join('')+'</svg><ol>'+
        group.points.map(row=>'<li>'+e(row.day)+' · '+e(row.title)+' · '+row.percent+' %</li>').join('')+'</ol></section>';
    }).join('');
  }

  totals(rows) {
    return '<ul class="school-study-totals">'+studyTotals(rows).map(item=>'<li><strong>'+e(item.subject)+' · '+e(duration(item.minutes))+'</strong>'+ 
      '<small>'+item.easy+' facile(s) · '+item.medium+' moyenne(s) · '+item.hard+' difficile(s)</small></li>').join('')+'</ul>';
  }

  editor(id) {
    const {studio,section,source}=this,config=schoolSections[section],row=this.book[section].find(item=>item.id===id);
    if(source.blocked||studio.pending) return;
    const fields=Object.entries(config.fields).map(([key,field])=>{
      const value=row?.[key]??(field.date?dayKey():'');
      const required=field.required!==false?' required':'';
      const name=' name="'+key+'" id="school-field-'+key+'"';
      let input;
      if(field.options) input='<select'+name+'>'+Object.entries(field.options).map(([id,label])=>
        '<option value="'+id+'"'+(value===id?' selected':'')+'>'+e(label)+'</option>').join('')+'</select>';
      else if(field.multiline) input='<textarea rows="3"'+name+required+' maxlength="'+field.max+'">'+e(value)+'</textarea>';
      else input='<input'+name+required+' value="'+e(value)+'"'+(field.date?' type="date"':field.min!==undefined?
        ' type="number" min="'+field.min+'" max="'+field.max+'" step="'+(field.step||1)+'"':' maxlength="'+field.max+'"')+'>';
      return '<div class="field"><label for="school-field-'+key+'">'+e(field.label)+'</label>'+input+'</div>';
    }).join('');
    studio.show('school-journal-editor',row?'Modifier la fiche':config.action,'<form class="section-stack" data-school-form>'+fields+
      '<p class="small-copy" role="status"></p><div class="dialog-actions">'+button('Retour au cahier','data-school-back')+
      (row?'<button name="remove" type="submit" class="button ghost" formnovalidate>Retirer la fiche</button>':'')+
      '<button type="submit" class="button primary">Enregistrer</button></div></form>');
    const form=document.querySelector('[data-school-form]');
    form.querySelector('[data-school-back]').addEventListener('click',()=>this.open());
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      const control=event.submitter;
      if(studio.pending) return;
      studio.pending=true;control.disabled=true;
      try {
        if(source.key!==studio.source.key||source.path!==studio.source.path||source.rev!==studio.source.rev||studio.source.blocked)
          throw new Error('Le cahier a changé. Rouvre la fiche.');
        const before=this.book[section];
        if(!row&&before.length>=200) throw new Error('Cette rubrique contient déjà 200 fiches.');
        const entry=control.name==='remove'?null:schoolEntry(section,Object.fromEntries(new FormData(form)),row?.id||crypto.randomUUID());
        const entries=row?before.flatMap(item=>item===row?(entry?[entry]:[]):[item]):[...before,entry];
        await studio.save(source,{...source.book,school:{...this.book,[section]:entries}});
        if(form.isConnected) this.open();
      } catch(error) {form.querySelector('[role=status]').textContent=error.message;}
      finally {studio.pending=false;control.disabled=false;}
    });
  }
}
