import { icon } from './icons.mjs';
import { dayKey,escapeHtml,folderOf,shiftDay,titleOf } from './model.mjs';
import { projectContaining,projectFromPath,projectStyle } from './projects.mjs';
import { tasksIn } from './tasks.mjs';
import './workshop.css';

const e=escapeHtml;
export const spaces=Object.freeze({
  atlas:'Atlas',notes:'Notes',journal:'Journal',agenda:'Agenda',assistant:'Assistant',coworking:'Coworking',
});

function projectCard(project,progress) {
  const [symbol,color]=projectStyle[project.type];
  return '<button class="studio-project" data-action="open-project" data-tone="'+color+'" data-value="'+e(project.path)+'" aria-label="'+e(project.title+' '+project.label)+'">'+
    '<span class="studio-project-icon">'+icon(symbol)+'</span>'+icon('upRight')+'<strong>'+e(project.title)+'</strong><small>'+e(project.label)+'</small>'+
    (progress?.total?'<span class="studio-project-progress"><progress value="'+progress.done+'" max="'+progress.total+'" aria-label="Tâches terminées"></progress><span>'+progress.done+'/'+progress.total+'</span></span>':'')+'</button>';
}

function projectStarter(type,title) {
  const [symbol,color]=projectStyle[type];
  return '<button class="studio-project studio-starter" data-action="new-project" data-value="'+type+'" data-tone="'+color+'">'+
    '<span class="studio-project-icon">'+icon(symbol)+'</span>'+icon('plus')+'<strong>'+e(title)+'</strong></button>';
}

function todayPanel(tasks,events,date) {
  const day=dayKey(date);
  const booked=events.filter(event=>event.day===day).sort((a,b)=>(a.time||'').localeCompare(b.time||''));
  const due=tasks.filter(task=>!task.done&&task.due===day);
  const now=String(date.getHours()).padStart(2,'0')+':'+String(date.getMinutes()).padStart(2,'0');
  const next=booked.find(event=>!event.time||event.time>=now);
  const rows=[...booked.map(event=>'<button class="today-row today-event" data-action="today-agenda">'+
    '<span class="today-event-time">'+e(event.time||'Journée')+'</span><span><strong>'+e(event.title)+'</strong></span>'+
    (event===next?'<small class="today-next">Prochain</small>':'')+'</button>'),
    ...due.map(task=>'<button class="today-row" data-note="'+e(task.note.path)+'">'+icon('check')+
      '<span><strong>'+e(task.label)+'</strong><small>À faire aujourd’hui</small></span></button>')];
  const current=new Intl.DateTimeFormat('fr',{weekday:'long',month:'long'}).formatToParts(date);
  const weekday=current.find(part=>part.type==='weekday').value;
  const month=current.find(part=>part.type==='month').value;
  const dayFormatter=new Intl.DateTimeFormat('fr',{weekday:'narrow'});
  const monday=new Date(date);monday.setDate(date.getDate()-(date.getDay()+6)%7);
  const week=Array.from({length:7},(_,i)=>{
    const item=new Date(monday);item.setDate(monday.getDate()+i);
    return '<li'+(dayKey(item)===day?' aria-current="date"':'')+'><span>'+e(dayFormatter.format(item))+'</span><strong>'+item.getDate()+'</strong></li>';
  }).join('');
  return '<section class="studio-today" aria-labelledby="studio-today-title"><div class="studio-today-head"><div><h2 id="studio-today-title">Aujourd’hui</h2><p>'+e(weekday)+'</p></div>'+
    '<time datetime="'+day+'">'+date.getDate()+'<small>'+e(month)+'</small></time></div><ol class="today-week" aria-label="Semaine en cours">'+week+'</ol><div class="today-items">'+(rows.length?rows.slice(0,3).join(''):'<p class="studio-free">Aucun rendez-vous ni échéance.</p>')+'</div>'+
    '<button class="studio-inline-action" data-action="today-agenda">Voir mon agenda '+icon('arrow')+'</button></section>';
}

const shortcut=(target,symbol,label)=>'<button class="studio-shortcut" '+target+'><span>'+icon(symbol)+'</span><strong>'+e(label)+'</strong>'+icon('chevron')+'</button>';
const displayDate=new Intl.DateTimeFormat('fr',{weekday:'long',day:'numeric',month:'long'});
const counts=new Intl.NumberFormat('fr');
const variation=new Intl.NumberFormat('fr',{signDisplay:'exceptZero'});

function metric(label,total,dates,date) {
  const bins=new Map();
  for(const stamp of dates) if(Number.isFinite(stamp)&&stamp>0) {
    const day=dayKey(new Date(stamp));bins.set(day,(bins.get(day)||0)+1);
  }
  const daily=Array.from({length:14},(_,index)=>bins.get(shiftDay(dayKey(date),index-13))||0);
  const week=daily.slice(7), current=week.reduce((a,b)=>a+b,0);
  const change=current-daily.slice(0,7).reduce((a,b)=>a+b,0);
  const max=Math.max(1,...week);
  const line=week.map((value,index)=>[index*14+2,29-value/max*23].join(',')).join(' ');
  const curve='<svg viewBox="0 0 88 34" class="studio-spark" aria-hidden="true"><polygon points="2,33 '+line+' 86,33" fill="currentColor" opacity=".11"/><polyline points="'+line+'" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round" stroke-linecap="round"/></svg>';
  return {current,card:'<section class="studio-metric glass-surface"><h3>'+label+'</h3><div><strong>'+counts.format(total)+'</strong>'+curve+'</div>'+
    '<p><span>'+variation.format(change)+'</span> sur 7 jours</p></section>'};
}

export function workshopView(notes,events=[],edges=[],lastProject) {
  const sorted=[...notes].sort((a,b)=>b.modified-a.modified||a.path.localeCompare(b.path,'fr'));
  const projects=sorted.map(note=>projectFromPath(note.path)).filter(Boolean);
  const projectPaths=new Set(projects.map(project=>project.path));
  const recent=sorted.filter(note=>!projectPaths.has(note.path)).slice(0,4);
  const allTasks=tasksIn(notes);
  const progress=new Map();
  for(const task of allTasks) {
    const project=projectContaining(task.note.path);
    if(!project||!projectPaths.has(project.path)) continue;
    const value=progress.get(project.path)||{total:0,done:0};
    value.total++;
    value.done+=Number(task.done);
    progress.set(project.path,value);
  }
  const date=new Date(), now=dayKey(date), hour=date.getHours();
  const attention=events.length+allTasks.filter(task=>!task.done&&task.due&&task.due<=now).length;
  const byPath=new Map(notes.map(note=>[note.path,note]));
  const noteMetric=metric('Notes',notes.length,notes.map(note=>note.modified),date);
  const done=allTasks.filter(task=>task.done);
  const metrics=[
    metric('Projets',projects.length,projects.map(project=>byPath.get(project.path)?.created),date),
    noteMetric,
    metric('Liens',edges.length,edges.map(([from,to])=>Math.max(byPath.get(from)?.modified||0,byPath.get(to)?.modified||0)),date),
    metric('Tâches terminées',done.length,done.map(task=>task.note.modified),date),
  ];
  return '<div class="workshop"><header class="studio-greeting"><div><time datetime="'+now+'">'+e(displayDate.format(date))+'</time>'+
    '<p>'+(hour<18?'Bonjour':'Bonsoir')+'</p></div>'+
    '<p class="studio-attention">'+(attention?icon('calendar')+' '+counts.format(attention)+' '+(attention===1?'chose demande':'choses demandent')+' ton attention':'')+'</p></header>'+
    '<div class="studio-main"><section class="workshop-hero">'+
    '<div class="workshop-art" aria-hidden="true"></div><div class="workshop-welcome"><span class="studio-vault-pill"><i></i>Coffre local</span>'+
    '<h1>Mon <em>atelier</em></h1><p>Crée un projet pour regrouper tes idées, tes tâches et tes fichiers.</p>'+
    '<div class="field-line">'+(lastProject?'<button class="button primary studio-resume-project" data-action="open-project" data-value="'+e(lastProject.path)+'">'+icon('arrow')+' Reprendre '+e(lastProject.title)+'</button>':'')+
    '<button class="button'+(lastProject?'':' primary')+'" data-action="new-project">'+icon('plus')+' Nouveau projet</button><button class="button" data-action="new">'+icon('file')+' Nouvelle note</button></div></div>'+
    '<dl class="hero-metrics"><div><dt>Projets</dt><dd>'+counts.format(projects.length)+'</dd></div><div><dt>Notes cette semaine</dt><dd>'+counts.format(noteMetric.current)+'</dd></div><div><dt>Liens</dt><dd>'+counts.format(edges.length)+'</dd></div></dl></section>'+
    '<div class="studio-metrics" aria-label="Activité de l’atelier">'+metrics.map(item=>item.card).join('')+'</div>'+
    '<section class="workshop-section studio-projects" aria-labelledby="workshop-projects"><div class="studio-section-head"><h2 id="workshop-projects">Mes projets</h2>'+
    (projects.length?'<span>'+projects.length+' projet'+(projects.length>1?'s':'')+'</span>':'')+'</div><div class="studio-project-grid">'+
    (projects.length?projects.slice(0,6).map(project=>projectCard(project,progress.get(project.path))).join(''):
    projectStarter('game','Créer un jeu')+projectStarter('art','Commencer un dessin')+projectStarter('business','Tester une idée'))+'</div>'+
    (projects.length>6?'<details class="workshop-more"><summary>Tous les projets</summary><div class="studio-project-grid">'+projects.slice(6).map(project=>projectCard(project,progress.get(project.path))).join('')+'</div></details>':'')+'</section>'+
    '<section class="workshop-section studio-shortcuts" aria-labelledby="studio-shortcuts"><h2 id="studio-shortcuts">À portée de main</h2><div class="studio-shortcut-grid">'+
    shortcut('data-action="capture"','bolt','Noter une idée')+shortcut('data-action="new-project" data-value="study"','book','Réviser un cours')+
    shortcut('data-view="coworking"','agents','Ouvrir le coworking')+shortcut('data-action="team-join"','link','Ouvrir une invitation')+
    shortcut('data-action="personal-life"','home','Vie quotidienne')+shortcut('data-action="personal-progress"','target','Mon suivi')+'</div></section></div>'+
    '<div class="studio-home-side">'+todayPanel(allTasks,events,new Date())+
    '<section class="studio-recent" aria-labelledby="workshop-recent"><h2 id="workshop-recent">Notes récentes</h2><div class="studio-recent-list">'+
    (recent.length?recent.map(note=>'<button class="workshop-row" data-note="'+e(note.path)+'">'+icon('file')+
      '<span><strong>'+e(titleOf(note.path))+'</strong><small>'+e(folderOf(note.path))+'</small></span>'+icon('upRight')+'</button>').join(''):
      '<p class="muted">Tes dernières notes apparaîtront ici.</p>')+'</div><button class="studio-inline-action" data-action="note-index">Ouvrir les notes '+icon('arrow')+'</button></section></div></div>';
}
