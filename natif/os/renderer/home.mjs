import { esc, count, names, stamp, star, mapSvg } from './pieces.mjs'
import { title } from './memory.mjs'

const dateFormatter = new Intl.DateTimeFormat('fr',{weekday:'long',day:'numeric',month:'long'})
export function dayItems(day){
  const events=day.events.filter(x=>x.day===day.today).sort((a,b)=>(a.time||'').localeCompare(b.time||''))
  const tasks=day.tasks.filter(t=>!t.done).sort((a,b)=>(a.due||'9999').localeCompare(b.due||'9999'))
  return {events, tasks}
}

export function desktopBody(os) {
  const {api,memory:m,button,tool,icon,prefs,day}=os
  const {tasks,events}=dayItems(day)
  const open=(action,label)=>tool(action,label,'upRight')
  const history=api.recent().map(p=>m.byPath.get(p)).filter(Boolean)
  const rows=history.slice(0,3), groups=new Set(rows.map(r=>r.group))
  // Garder les ouvertures réelles. En complément, proposer un exemple par dossier.
  for(const list of [m.recent.filter(r=>!groups.has(r.group)),m.recent]){
    for(const row of list){
      if(rows.length>=3)break
      if(rows.includes(row)||(groups.has(row.group)&&groups.size<m.groups.size))continue
      rows.push(row);groups.add(row.group)
    }
  }
  const now=new Date(), hour=now.getHours()
  const welcome=hour>=18||hour<5?'Bonsoir':'Bonjour'
  const firstName=String(prefs.name||'').trim().slice(0,32)
  const greeting=firstName?`${welcome}, <em>${esc(firstName)}</em>`:`${welcome}`
  const items=events.slice(0,3).map(e=>`<button type="button" class="os-entry" data-os="day"><time>${esc(e.time||'Jour')}</time><strong>${esc(e.title)}</strong></button>`)
  for(const t of tasks.slice(0,3-items.length)){
    const index=day.tasks.indexOf(t)
    items.push(`<div class="os-entry"><button type="button" class="os-check" data-os="check" data-arg="${index}" aria-label="Terminer la tâche ${esc(t.label)}" title="Marquer comme terminée"></button><button type="button" data-os="note" data-arg="${esc(t.note.path)}" title="${esc(t.label)}"><strong>${esc(t.label)}</strong></button>${t.due?'<time class="'+(t.due<day.today?'os-late':'')+'">'+esc(t.due===day.today?'Ce jour':t.due.slice(8)+'/'+t.due.slice(5,7))+'</time>':''}</div>`)
  }
  const repeated=!events.length&&tasks.length>1&&tasks.every(t=>t.label===tasks[0].label&&!t.due)
  if(repeated)items.splice(0,items.length,`<button type="button" class="os-task-group" data-os="day">
    ${icon('layers')}<span><strong>${esc(tasks[0].label)}</strong><small>${count(tasks.length,'tâche')} dans ${count(new Set(tasks.map(t=>t.note.path)).size,'note')}</small></span>${icon('chevronRight')}</button>`)
  const done=day.tasks.length-tasks.length
  const completion=repeated?`<div class="os-day-summary"><progress max="${day.tasks.length}" value="${done}" aria-label="Progression des tâches"></progress>${done} / ${day.tasks.length} terminées</div>`:''
  const sources=count(os.selection.size,'source')
  const dayTitle=events.length||tasks.some(t=>t.due&&t.due<=day.today)?'Aujourd’hui':'À faire'
  const widgets={
    recent:`<article class="os-widget os-glass os-recent" data-os-widget="recent">
        <header>${icon('clock')}<h2>À reprendre</h2>${open('recent','Toutes les notes')}</header>
        <div class="os-entries">${rows.map((r,i)=>{
          const project=api.project(r.path)
          const art=m.hubs.findIndex(g=>g.name===r.group)%5
          return `<button type="button" data-os="${project?'project':'note'}" data-arg="${esc(r.path)}" class="os-entry" title="${esc(r.path)}">
            <span class="os-file os-file-${art}">${icon(project?'folder':'file')}</span>
            <strong>${esc(project?.title||r.title)}</strong><small>${esc(r.group==='Sans dossier'?stamp(r.note.modified):r.group)}</small>
          </button>`
        }).join('')||`<div class="os-welcome">${button('create','Écrire ma première note','edit')}${button('choose','Ouvrir mon coffre','folder')}</div>`}</div>
      </article>`,
    day:`<article class="os-widget os-glass os-day" data-os-widget="day">
        <header>${icon('calendar')}<h2>${dayTitle}</h2>${tool('plan','Ajouter un rendez-vous','plus')}${open('day','Voir ma journée')}</header>
        <div class="os-entries">${items.join('')||`<div class="os-welcome"><p>Ta journée est libre.</p>${button('capture','Noter une idée','edit')}</div>`}</div>${completion}
      </article>`,
    graph:`<article class="os-widget os-glass os-links" data-os-widget="graph">
        <header>${icon('graph')}<h2>Ma mémoire</h2>${open('memory','Explorer la mémoire')}</header>
        <button type="button" class="os-graph" data-os="view" data-arg="atlas" aria-label="Ouvrir l’Atlas des notes">
          <span><b>${m.byPath.size.toLocaleString('fr')}</b> ${m.byPath.size>1?'notes':'note'}<small>${count(m.edges.length,'lien')}</small></span>
          ${m.byPath.size?mapSvg(m):icon('orbit')}
        </button>
      </article>`
  }
  return `<div class="os-scene">
    <div class="os-hero">
      <div class="os-date"><span aria-hidden="true"></span><time datetime="${esc(day.today)}">${esc(dateFormatter.format(now))}</time></div>
      <h1 class="${firstName.length>13?'os-long-name':''}">${greeting}<span class="os-period">.</span></h1>
      <form class="os-console os-glass" id="os-command">
        <div class="os-input-line">${star(27)}<input type="text" autocomplete="off" spellcheck="true" maxlength="1800" id="os-prompt" aria-label="Que veux-tu faire ?" placeholder="Que veux-tu faire aujourd’hui ?" value="${esc(os.prompt)}"></div>
        <div class="os-console-tools">
          ${button('sources',os.selection.size?sources:'Sources','paperclip','os-small-btn')}
          <button type="button" data-os="modes" class="os-btn os-mode">${icon(os.mode==='local'?'search':os.mode==='duo'?'split':'sparkles')}<span>${names[os.mode]}</span>${icon('down')}</button>
          <button type="submit" class="os-launch" aria-label="Continuer" title="Continuer · Entrée">${icon('north')}</button>
        </div>
      </form>
      <div class="os-intents">${button('day','Ma journée','calendar')+button('route','Relier deux idées','route')+button('duo','Mode Duo','split')}</div>
    </div>
    <div class="os-widgets">${prefs.widgets.map(k=>widgets[k]||'').join('')}</div>
  </div>`
}
export function dailyList(os){
  const {button,icon,day:d}=os
  const {tasks,events}=dayItems(d)
  const list=rows=>rows.map(t=>`<div class="os-line">
    <button type="button" class="os-check" data-os="check" data-arg="${d.tasks.indexOf(t)}" title="Marquer comme terminée" aria-label="Terminer ${esc(t.label)}"></button>
    <button type="button" class="os-result" data-os="note" data-arg="${esc(t.note.path)}">
      <span><strong>${esc(t.label)}</strong><small>${esc(title(t.note.path))}${t.due?' · '+esc(t.due):''}${t.minutes?' · '+esc(t.minutes)+' min':''}</small></span>${icon('upRight')}
    </button>
  </div>`).join('')
  const upcoming=d.events.filter(e=>e.day>d.today).slice(0,7)
  const older=tasks.filter(t=>t.due&&t.due<d.today)
  const today=tasks.filter(t=>t.due===d.today)
  const later=tasks.filter(t=>!t.due||t.due>d.today)
  const appointments=items=>items.map(e=>button('date',[e.day!==d.today?e.day:'',e.time,e.title].filter(Boolean).join(' · '),'calendar','os-full',e.day)).join('')
  return `<div class="os-row">${button('agenda','Agenda','calendar')+button('plan','Ajouter un rendez-vous','plus')+button('timer','Minuteur','clock')}</div>
    <h3>${esc(dateFormatter.format(new Date()))}</h3>
    ${appointments(events)}${list(today)}${!events.length&&!today.length?'<p>Pas de rendez-vous ni d’échéance aujourd’hui.</p>':''}
    ${older.length?'<h3>En retard · '+older.length+'</h3>'+list(older.slice(0,20)):''}
    ${upcoming.length?'<h3>Prochains rendez-vous</h3>'+appointments(upcoming):''}
    ${later.length?'<h3>À venir ou sans date · '+later.length+'</h3>'+list(later.slice(0,20)):''}
    ${older.length>20||later.length>20?'<p>Aperçu limité aux 20 premières tâches par groupe.</p>':''}`
}
