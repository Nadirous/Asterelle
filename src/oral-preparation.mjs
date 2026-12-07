import { escapeHtml as e } from './model.mjs';

const short=(input,max)=>String(input??'').trim().slice(0,max);
const time=(input,max)=>Math.min(max,Math.max(0,Math.floor(Number(input)||0)));
export function oralPreparation(input) {
  const list=(key,adjust)=>Array.isArray(input?.[key])?input[key].slice(0,30).flatMap(row=>{
    const title=short(row?.title,240);
    if(!title) return [];
    return [{title,...adjust(row)}];
  }):[];
  return {limit:time(input?.limit,720),parts:list('parts',row=>({seconds:time(row.seconds,3600),actual:time(row.actual,36_000),note:short(row.note,650)})),
    questions:list('questions',row=>({answer:short(row.answer,1400),ready:row.ready===true})),
    exercises:list('exercises',row=>({minutes:time(row.minutes,720),priority:short(row.priority,140)}))};
}

const button=(label,action,index='')=>'<button type="button" class="button" data-oral="'+action+'" data-index="'+index+'">'+e(label)+'</button>';
const label=(title,id,value,max=240)=>'<label class="field">'+e(title)+'<input name="'+id+'" maxlength="'+max+'" value="'+e(value)+'" required></label>';
const minutes=(title,id,value,max)=>'<label class="field">'+e(title)+'<input type="number" name="'+id+'" value="'+value+'" min="1" max="'+max+'" required></label>';
const area=(title,id,value,max=650)=>'<label class="field">'+e(title)+'<textarea name="'+id+'" maxlength="'+max+'" rows="3">'+e(value)+'</textarea></label>';
const clock=seconds=>String(Math.floor(seconds/60)).padStart(2,'0')+':'+String(seconds%60).padStart(2,'0');
const tabs={parts:'Simulation d’oral',questions:'Questions du jury',exercises:'Temps par exercice'};
const addLabels={parts:'Ajouter un passage',questions:'Préparer une question',exercises:'Ajouter un exercice'};

export class OralPreparation {
  constructor(studio) {this.studio=studio;this.tab='parts';}

  open() {
    clearInterval(this.interval);
    this.source=this.studio.record;
    this.preparation=oralPreparation(this.source.deck?.oral);
    this.studio.show('oral-preparation','Préparer une épreuve','<div class="section-stack" data-oral-preparation></div>',false);
    this.host=document.querySelector('[data-oral-preparation]');
    this.host.addEventListener('click',event=>{
      const target=event.target.closest('button[data-oral]');
      if(target) this.action(target.dataset.oral,Number(target.dataset.index));
    });
    this.host.addEventListener('submit',event=>{
      event.preventDefault();
      const value=Number(new FormData(event.target).get('limit'));
      if(value>=1&&value<=720) void this.save({...this.preparation,limit:value},()=>this.open());
    });
    this.render();
  }

  render() {
    const {tab,preparation:p}=this,entries=p[tab],editable=!this.source.conflict;
    this.host.innerHTML='<nav class="field-line" aria-label="Préparation de l’épreuve">'+Object.entries(tabs).map(([id,title])=>
      '<button class="button" type="button" data-oral="'+id+'" aria-pressed="'+(tab===id)+'">'+e(title)+'</button>').join('')+'</nav>'+
      (tab==='exercises'?this.budget(editable):'')+'<ul class="oral-list">'+entries.map((row,index)=>{
        let content;
        if(tab==='parts') content='<small>Prévu '+clock(row.seconds)+(row.actual?' · Réel '+clock(row.actual):'')+'</small>'+
          (row.actual>row.seconds?'<strong class="oral-over">'+clock(row.actual-row.seconds)+' à raccourcir</strong>':'')+(row.note?'<p>'+e(row.note)+'</p>':'')+
          (editable?button('Chronométrer '+row.title,'run',index):'');
        if(tab==='questions') content='<small>'+(row.ready?'Réponse prête':'À préparer')+'</small>'+(row.answer?'<details><summary>Voir ma réponse</summary><p>'+e(row.answer)+'</p></details>':'');
        if(tab==='exercises') content='<small>'+row.minutes+' min</small>'+(row.priority?'<p>'+e(row.priority)+'</p>':'');
        return '<li><div><h3>'+e(row.title)+'</h3>'+content+'</div>'+(editable?button('Modifier '+row.title,'edit',index):'')+'</li>';
      }).join('')+'</ul>'+(editable?button(addLabels[tab],'add'):'')+
      '<p class="small-copy" data-oral-status role="status"></p>';
  }

  budget(editable) {
    const {exercises,limit}=this.preparation,total=exercises.reduce((sum,row)=>sum+row.minutes,0);
    const difference=limit-total;
    return (editable?'<form class="field-line">'+minutes('Durée totale de l’épreuve (min)','limit',limit||90,720)+
      '<button class="button" type="submit">Appliquer la durée</button></form>':'')+
      '<p>'+total+' min réparties'+(limit?(difference>=0?' · '+difference+' min de réserve':' · '+Math.abs(difference)+' min au-delà de la durée'):'')+'</p>'+
      (limit?'<progress max="'+limit+'" value="'+Math.min(total,limit)+'" aria-label="Temps prévu par rapport à la durée totale"></progress>':'');
  }

  action(name,index) {
    if(Object.hasOwn(tabs,name)) {this.tab=name;this.render();return;}
    if(this.source.conflict||this.studio.busy) return;
    if(name==='edit'||name==='add') this.editor(name==='add'?-1:index);
    if(name==='run') this.timer(index);
  }

  editor(index) {
    const tab=this.tab,existing=this.preparation[tab][index],row=existing||{title:''};
    let fields=label(tab==='questions'?'Question ou relance':tab==='parts'?'Nom du passage':'Exercice','title',row.title);
    if(tab==='parts') fields+=minutes('Objectif en secondes','seconds',row.seconds||60,3600)+area('Point à retravailler','note',row.note||'');
    if(tab==='questions') fields+=area('Réponse à préparer','answer',row.answer||'',1400)+
      '<label><input type="checkbox" name="ready"'+(row.ready?' checked':'')+'> Réponse prête</label>';
    if(tab==='exercises') fields+=minutes('Temps prévu en minutes','minutes',row.minutes||10,720)+
      '<label class="field">Priorité ou stratégie<input name="priority" maxlength="140" value="'+e(row.priority||'')+'"></label>';
    this.studio.show('oral-edit',existing?'Modifier la préparation':addLabels[tab],'<form class="section-stack" data-oral-edit>'+fields+
      '<p class="small-copy" data-oral-status role="status"></p><div class="dialog-actions">'+button('Retour','back')+
      (existing?'<button class="button ghost" name="remove" type="submit" formnovalidate>Retirer</button>':'')+
      '<button class="button primary" type="submit">Enregistrer</button></div></form>');
    this.host=document.querySelector('[data-oral-edit]');
    this.host.querySelector('[data-oral=back]').addEventListener('click',()=>this.open());
    this.host.addEventListener('submit',event=>{
      event.preventDefault();
      const data=Object.fromEntries(new FormData(event.currentTarget));
      const entries=[...this.preparation[tab]];
      if(event.submitter?.name==='remove') entries.splice(index,1);
      else {
        const updated={...row,...data,ready:data.ready==='on'};
        if(index<0) {
          if(entries.length>=30) {this.status('Tu peux préparer jusqu’à 30 éléments par rubrique.');return;}
          entries.push(updated);
        } else entries[index]=updated;
      }
      void this.save({...this.preparation,[tab]:entries},()=>this.open());
    });
  }

  timer(index) {
    const row=this.preparation.parts[index];
    if(!row) return;
    this.studio.show('oral-timer',row.title,'<div class="section-stack" data-oral-timer>'+ 
      '<p>Objectif · '+clock(row.seconds)+'</p><output class="oral-time" aria-label="Temps écoulé">00:00</output>'+ 
      '<div class="field-line">'+button('Démarrer','start')+button('Mettre en pause','pause')+button('Repartir de zéro','reset')+'</div>'+ 
      area('Note de répétition','note',row.note)+
      '<p class="small-copy" data-oral-status role="status"></p><div class="dialog-actions">'+button('Retour','back')+
      button('Garder cet essai','keep')+'</div></div>',false);
    const root=this.host=document.querySelector('[data-oral-timer]');
    let elapsed=0,started=null;
    const measure=()=>elapsed+(started===null?0:performance.now()-started);
    const paint=()=>{
      if(!root.isConnected||!root.closest('dialog')?.open) {clearInterval(this.interval);return;}
      root.querySelector('output').textContent=clock(Math.floor(measure()/1000));
      root.querySelector('[data-oral=start]').disabled=started!==null;
      root.querySelector('[data-oral=pause]').disabled=started===null;
      root.querySelector('[data-oral=keep]').disabled=measure()<1000;
      root.classList.toggle('oral-late',measure()>=row.seconds*1000);
    };
    root.addEventListener('click',event=>{
      const action=event.target.closest('button')?.dataset.oral;
      if(action==='start'&&started===null) started=performance.now();
      if(action==='pause') {elapsed=measure();started=null;}
      if(action==='reset') {elapsed=0;started=null;}
      if(action==='back') this.open();
      if(action==='keep'&&measure()>=1000) {
        elapsed=measure();started=null;
        const parts=this.preparation.parts.map((part,i)=>i===index?{...part,actual:Math.floor(elapsed/1000),note:root.querySelector('[name=note]').value}:part);
        void this.save({...this.preparation,parts},()=>this.open());
      }
      paint();
    });
    clearInterval(this.interval);
    this.interval=setInterval(paint,200);
    paint();
  }

  status(message) {const element=this.host.querySelector('[data-oral-status]');if(element) element.textContent=message;}

  async save(next,done) {
    const {studio,source,host}=this;
    if(studio.busy) return;
    try {
      if(source.path!==studio.record?.path||source.text!==studio.record?.text||studio.record?.conflict) throw new Error('Le dossier a changé. Rouvre la préparation.');
      await studio.persist({...source.deck,oral:oralPreparation(next)});
      if(host.isConnected) done();
    } catch(error) {if(host.isConnected) this.status(error.message);}
  }
}
