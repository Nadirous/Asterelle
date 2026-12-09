import { dayKey,dayPath,escapeHtml,formatDay,fromDay,getJournal,journalQuestions,pad,shiftDay } from './model.mjs';
import { icon } from './icons.mjs';
import { store } from './storage.mjs';
import { inTaskFolder, tasksIn } from './tasks.mjs';
import { eventTimeLabel } from './calendar.mjs';
import { eventsBetween } from './calendar-series.mjs';
import { courseReminders } from './course-cards.mjs';
export { tasksIn } from './tasks.mjs';

export const moods = [
  {name:'Difficile',color:'#b76f89'},{name:'Basse',color:'#c78d8c'},{name:'Stable',color:'#c2a883'},{name:'Bonne',color:'#9dbb9c'},{name:'Excellente',color:'#89d1b3'}
];
const e = escapeHtml;
const step = (action,dir,label) => '<button class="button" data-action="'+action+'" data-value="'+dir+'" aria-label="'+label+'">'+(dir<0?'‹':'›')+'</button>';
export const newPocket = () => ({journalDate:dayKey(),phase:'morning',mood:0,agendaDate:dayKey(),month:dayKey().slice(0,7)});

export function journalView(notes,daily,pocket,drafts={}) {
  const {journalDate:key,phase,mood}=pocket;
  const byPath=new Map(notes.map(note=>[note.path,note]));
  const note=byPath.get(dayPath(key,daily));
  const record={...getJournal(note?.text),...drafts[key]};
  const fields=Object.entries(journalQuestions).filter(([id])=>phase==='morning'?['energy','focus'].includes(id):['good','tomorrow'].includes(id));
  const when=shiftDay(dayKey(),-29);
  let streak=0, start=dayKey();
  const checked = day => {
    const record = getJournal(byPath.get(dayPath(day,daily))?.text);
    return record.mood || Object.keys(journalQuestions).some(id=>record[id]?.trim());
  };
  if(!checked(start)) start=shiftDay(start,-1);
  while (checked(start) && streak<=notes.length) { streak++; start=shiftDay(start,-1); }
  const graph=Array.from({length:30},(_,i)=>{
    const date=shiftDay(when,i), score=getJournal(byPath.get(dayPath(date,daily))?.text).mood;
    return '<button data-action="journal-date" data-value="'+date+'" style="--mood:'+(moods[score-1]?.color||'var(--bg)')+'" aria-label="'+e(formatDay(date)+(score?' · '+moods[score-1]?.name:''))+'" title="'+e(formatDay(date))+'"></button>';
  }).join('');
  return '<div class="journal-surface"><header class="diary-header workspace-hero" data-surface="journal"><div><p class="workspace-eyebrow">Mon journal</p><h1>'+e(formatDay(key))+'</h1><p>'+e(dayPath(key,daily))+'</p></div><div class="calendar-nav">'+
    step('journal-shift',-1,'Jour précédent')+'<button class="text-button" type="button" data-action="journal-date" data-value="'+dayKey()+'">Aujourd’hui</button>'+
    step('journal-shift',1,'Jour suivant')+'</div></header>'+
    '<div class="journal-grid"><form data-form="journal" class="card diary-sheet section-stack"><div class="segmented" role="group" aria-label="Moment de la journée">'+
    ['morning','evening'].map(id=>'<button type="button" data-action="journal-phase" data-value="'+id+'" aria-pressed="'+(phase===id)+'">'+(id==='morning'?'Matin':'Soir')+'</button>').join('')+
    '</div><div><h3>Comment vous sentez-vous ?</h3><div class="moods">'+moods.map(({name},i)=>'<button type="button" class="button" data-action="mood" data-value="'+(i+1)+'" aria-pressed="'+(mood===i+1)+'">'+name+'</button>').join('')+'</div></div>'+
    fields.map(([id,label])=>'<label class="field">'+label+'<textarea name="'+id+'" rows="3">'+e(record[id]||'')+'</textarea></label>').join('')+
    '<div class="field-line"><button class="button primary" type="submit">Enregistrer dans la note du jour</button>'+(note?'<button class="button ghost" type="button" data-note="'+e(note.path)+'">Ouvrir la note</button>':'')+'</div></form>'+
    '<aside class="diary-overview" aria-label="Historique du journal"><section class="card diary-streak"><h3>Jours consécutifs</h3><div class="stat-number">'+streak+'</div><p class="small-copy">Une réponse ou une humeur compte comme un jour.</p></section>'+
    '<section class="card"><h3>Humeur · 30 derniers jours</h3><div class="mood-bars">'+graph+'</div></section></aside></div></div>';
}

export function itemsFor(key) { return store.read('events:'+key,[]); }
export function agendaView(notes,vault,pocket,project,planner,simple=false) {
  const allTasks=tasksIn(notes);
  const tasks=allTasks.filter(task=>inTaskFolder(task,project));
  const rawEvents=itemsFor(vault);
  const first=fromDay(pocket.month+'-01');
  const blanks=(first.getDay()+6)%7;
  const length=new Date(first.getFullYear(),first.getMonth()+1,0).getDate();
  const month=new Intl.DateTimeFormat('fr',{month:'long',year:'numeric'}).format(first);
  const events=eventsBetween(rawEvents,pocket.month+'-01',pocket.month+'-'+pad(length));
  const filtered=events.filter(row=>row.day===pocket.agendaDate);
  const taskLink=event=>{
    if(!event.task) return '';
    const task=allTasks.find(task=>task.id===event.task.id);
    const path=task?.note.path??notes.find(note=>note.path===event.task.path)?.path;
    return path?'<button type="button" class="wiki-link planner-event-link" data-note="'+e(path)+'">Ouvrir la tâche</button>':'';
  };
  const rows=filtered.map(row=>'<div class="event-row"><button data-action="event-delete" data-value="'+e(row.id)+'" class="icon-button" aria-label="Supprimer le rendez-vous">'+icon('close')+'</button><span>'+e(row.title)+'</span><small>'+e(eventTimeLabel(row))+
    (row.category?' · '+e(row.category):'')+taskLink(row)+(row.occurrence?'<button type="button" class="text-button" data-action="event-exception" data-value="'+
      e(row.id)+'">Décaler cette occurrence</button> <button type="button" class="text-button" data-action="event-delete" data-value="'+e(row.baseId)+'">Supprimer la série</button>':'')+'</small></div>').join('');
  const newEvent='<form data-form="event" class="section-stack"><label class="field">Rendez-vous<input name="title" maxlength="160" required placeholder="Intitulé"></label><div class="field-line"><label class="field">Heure<input type="time" name="time"></label><button class="button primary" type="submit">Ajouter</button></div></form>';
  const dayHeading='<h2 class="capitalize">'+e(formatDay(pocket.agendaDate))+'</h2>';
  const empty='<p class="small-copy">Aucun rendez-vous ce jour.</p>';
  const reviews=project?[]:courseReminders(pocket.agendaDate);
  const reviewPanel=reviews.length?'<section class="agenda-reviews" aria-labelledby="agenda-reviews-title"><h3 id="agenda-reviews-title">Cours à réviser</h3>'+reviews.map(({path,title,count})=>
    '<button type="button" class="text-button" data-action="course-reminder" data-value="'+e(path)+'">'+icon('book')+'<span>'+e(title)+'</span><small>'+count+' carte'+(count===1?'':'s')+'</small></button>').join('')+'</section>':'';
  const heading='<div class="agenda-surface"><header class="agenda-heading workspace-hero" data-surface="agenda"><div><h1>Agenda</h1><p class="capitalize">'+e(formatDay(pocket.agendaDate))+'</p></div>';
  const tools='<div class="field-line"><button class="button primary" type="button" data-action="event-advanced">Rendez-vous détaillé</button>'+
    '<button class="button ghost" type="button" data-action="agenda-week">Emploi du temps</button></div>'+
    '<details class="notes-utilities"><summary>Importer et relier un agenda</summary><div class="field-line">'+
    '<button class="button" type="button" data-action="calendar-import">Importer un agenda</button>'+ 
    '<button class="button" type="button" data-action="calendar-link">Relier Google Agenda</button></div></details>';
  if(simple) {
    const due=tasks.filter(task=>task.due===pocket.agendaDate&&!task.done);
    return heading+'<button type="button" class="text-button" data-action="toggle-simple-agenda">Afficher l’agenda complet</button></header>'+
      '<section class="card agenda-day agenda-simple section-stack"><div class="field-line">'+dayHeading+step('agenda-shift',-1,'Jour précédent')+step('agenda-shift',1,'Jour suivant')+
      '<button class="button" type="button" data-action="today-agenda">Aujourd’hui</button></div>'+
      (rows||empty)+reviewPanel+'<h3>Tâches du jour</h3>'+(due.length?'<ul>'+due.map(task=>
        '<li><button type="button" class="text-button" data-note="'+e(task.note.path)+'">'+e(task.label)+'</button></li>').join('')+'</ul>':'<p class="small-copy">Aucune tâche à faire ce jour.</p>')+
      newEvent+tools+'</section></div>';
  }
  return heading+'<div class="field-line"><button type="button" class="text-button" data-action="toggle-simple-agenda">Vue journée</button>'+tools+'</div></header>'+
    '<div class="agenda-columns"><section class="card agenda-calendar"><header><h2 class="capitalize">'+e(month)+'</h2><div class="calendar-nav">'+
    step('month-shift',-1,'Mois précédent')+step('month-shift',1,'Mois suivant')+'</div></header><div class="calendar-grid">'+['Lun','Mar','Mer','Jeu','Ven','Sam','Dim'].map(day=>'<span>'+day+'</span>').join('')+
    '<span></span>'.repeat(blanks)+Array.from({length},(_,i)=>{
      const date=pocket.month+'-'+pad(i+1);
      const marked=events.some(row=>row.day===date) || tasks.some(task=>task.due===date);
      return '<button aria-label="'+e(formatDay(date))+'" class="'+(marked?'has-event':'')+'" data-action="agenda-date" data-value="'+date+'" aria-pressed="'+(pocket.agendaDate===date)+'">'+(i+1)+'</button>';
    }).join('')+'</div></section><section class="card agenda-day section-stack">'+dayHeading+(rows||empty)+reviewPanel+newEvent+
    (rawEvents.length?'<button class="text-button" type="button" data-action="export-calendar">'+icon('download')+' Exporter les rendez-vous (.ics)</button>':'')+'</section></div>'+
    planner.panel(tasks,notes,project)+'</div>';
}
