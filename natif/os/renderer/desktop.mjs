import { makeMemory, intent, newPath, MAX_FILES } from './memory.mjs'
import { esc, elements, star, names } from './pieces.mjs'
import { desktopBody, dailyList } from './home.mjs'
import { paintSky } from './sky.mjs'
import { mountRelations } from './relations.mjs'
import { mountPanels } from './panels.mjs'
import { mountMissions } from './missions.mjs'

const $=s=>document.querySelector(s)
const modes=['local','assistant','duo','claude','codex']
const defaults={name:'',desk:true,widgets:['recent','day','graph'],scene:'orbit',quiet:false}
function preferences(stored) {
  const values=stored||{}
  const widgets=[...new Set((Array.isArray(values.widgets)?values.widgets:defaults.widgets).filter(w=>defaults.widgets.includes(w)))]
  return {name:String(values.name||'').trim().slice(0,32),desk:values.desk!==false,widgets,scene:['orbit','dusk','ink'].includes(values.scene)?values.scene:'orbit',quiet:!!values.quiet}
}
function setText(node,value){if(node&&node.textContent!==value)node.textContent=value}

export function mountDesktop(api){
  const app=$('#app'), main=$('#content-view'), tools=$('.top-actions')
  const cover=document.createElement('div')
  cover.id='os-horizon'
  cover.setAttribute('aria-hidden','true')
  cover.innerHTML='<canvas></canvas><i></i><i></i><i></i>'
  app.prepend(cover)
  const canvas=cover.querySelector('canvas')
  const surface=document.createElement('section')
  surface.id='os-bureau'
  surface.setAttribute('aria-label','Bureau')
  const sheet=document.createElement('dialog')
  sheet.id='os-sheet'
  sheet.setAttribute('aria-labelledby','os-heading')
  document.body.append(sheet)
  const {icon,button,tool}=elements(api)
  const os={api,app,sheet,main,surface,button,tool,icon,prefs:preferences(api.readPreference('prefs',defaults)),key:null,mode:'local',prompt:'',selection:new Set(),panel:'',actions:{},memory:null,day:null}
  const actions=os.actions
  let vaultKey, notes, rendered=false, resizeId, cache='', dayId, desktopFocused=false
  const canPaint=()=>app.dataset.bureau==='on'&&!document.hidden
  function tint(){
    app.dataset.scenery=os.prefs.scene
    app.dataset.osQuiet=String(os.prefs.quiet||api.state().reduced)
    if(canPaint()&&os.prefs.scene!=='ink')paintSky(canvas,os.prefs.quiet||api.state().reduced)
  }
  function announce(message){
    const status=sheet.open?sheet.querySelector('.os-alert'):null
    if(status){status.hidden=false;status.textContent=message}
    else api.notify(message)
  }
  const run=async(name,value='',target)=>{
    try{
      if(!Object.hasOwn(actions,name))throw Error('Commande indisponible.')
      await actions[name](value,target)
    }catch(error){announce(error.message||'Cette action n’a pas abouti.')}
  }
  function close(){
    os.panel=''
    if(sheet.open)sheet.close()
  }
  function show(id,heading,body,focus){
    if($('#modal')?.open)return
    const oldFocus=sheet.querySelector(':focus')
    os.panel=id;sheet.dataset.panel=id
    sheet.innerHTML=`<div class="os-sheet-head">
        <span class="os-hmark">${star(22)}</span><h2 id="os-heading" tabindex="-1">${esc(heading)}</h2>
        ${id!=='control'?tool('control','Retour aux commandes','apps'):''}${tool('close','Fermer','close')}
      </div>
      <div class="os-alert" role="status" hidden></div>
      <div class="os-sheet-body">${body}</div>`
    if(!sheet.open)sheet.showModal()
    const active=focus&&sheet.querySelector(focus)||oldFocus?.id&&sheet.querySelector('#'+CSS.escape(oldFocus.id))||sheet.querySelector('#os-heading')
    active?.focus({preventScroll:true})
  }
  const leave=fn=>(...args)=>{close();return fn(...args)}
  function remember(){
    api.setPreference('prefs',os.prefs)
  }
  function loadDay(){os.day=api.day()}
  function sync(){
    const state=api.state()
    if(!state.key)return
    if(vaultKey!==state.key){
      if(vaultKey)close()
      os.clearJobs?.()
      vaultKey=os.key=state.key
      os.prompt='';os.mode='local';os.selection.clear();os.draft=null;os.pathA=os.pathB=''
      os.presets=null;notes=null;rendered=false
    }
    if(notes!==state.notes){
      notes=state.notes;os.memory=makeMemory(notes,state.edges)
      for(const path of os.selection)if(!os.memory.byPath.has(path))os.selection.delete(path)
      rendered=false
    }
  }
  function draw(){
    if(!os.key)return
    const focused=$('#os-prompt')===document.activeElement||desktopFocused
    const cursor=$('#os-prompt')?.selectionStart
    loadDay()
    surface.innerHTML=desktopBody(os)
    rendered=true
    if(focused&&surface.isConnected&&!sheet.open){
      const field=$('#os-prompt')
      field.focus({preventScroll:true})
      if(Number.isInteger(cursor))field.setSelectionRange(cursor,cursor)
    }
  }
  function stats(){
    const state=api.state()
    const active=state.agents.filter(a=>['working','tool','permission'].includes(a.phase)).length
    const jobs=(os.jobs||[]).filter(job=>job.running).length
    const activity=$('.os-activity')
    if(!activity)return
    activity.hidden=!(jobs||active||os.jobs?.length)
    activity.dataset.active=String(!!(active||jobs))
    setText(activity.querySelector('span'),jobs+active?String(jobs+active)+' en cours':'Résultats')
  }
  function contextLinks(){
    const add=(selector,html)=>{
      const host=main.querySelector(selector)
      if(!host||host.querySelector('.os-context-links'))return
      host.insertAdjacentHTML('beforeend','<div class="os-context-links">'+html+'</div>')
    }
    const view=api.state().view
    if(view==='notes'){
      add('.note-index-head .field-line',button('memory','Mémoire','graph')+button('route','Relier','route'))
      add('.note-toolbar',tool('relations','Chercher des correspondances','graph')+button('ask-current','Interroger','sparkles'))
    }
    if(view==='assistant'||view==='coworking'){
      add('.'+(view==='assistant'?'assistant':'cowork')+'-heading',button('duo','Mode Duo','split')+button('accounts','Mes connexions','agents'))
    }
    if(view==='project'&&os.memory?.byPath.has(selected()))add('.project-heading',button('ask-current','Préparer un brief','sparkles'))
  }
  function atlasLinks(){
    const host=$('#inspector .atlas-note-preview')
    if(!host||host.querySelector('[data-os]'))return
    const path=host.querySelector('[data-note]')?.dataset.note
    if(path)host.insertAdjacentHTML('beforeend',button('source-path','Sources','paperclip','',path))
  }
  const inspector=$('#inspector')
  if(inspector)new MutationObserver(atlasLinks).observe(inspector,{childList:true})
  function refresh(){
    sync()
    const state=api.state()
    const home=state.view==='home'&&!!state.key
    const desktop=home&&os.prefs.desk
    const previous=app.dataset.bureau
    app.dataset.bureau=desktop?'on':home?'atelier':'off'
    app.dataset.osQuiet=String(os.prefs.quiet||state.reduced)
    const workshop=main.querySelector('.workshop.dashboard')
    if(workshop)workshop.hidden=desktop
    if(desktop){
      if(!rendered||previous!=='on'||!surface.isConnected)draw()
      if(!surface.isConnected){
        if(workshop)workshop.before(surface)
        else main.append(surface)
      }
      if(previous!=='on')requestAnimationFrame(tint)
    }else surface.remove()
    document.querySelectorAll('.os-switch [data-os]').forEach(el=>el.setAttribute('aria-pressed',String(el.dataset.os===(desktop?'bureau':'atelier'))))
    for(const el of document.querySelectorAll('[data-os="pin-current"]')){
      const path=selected()
      el.hidden=!path
      el.setAttribute('aria-pressed',String(os.selection.has(path)))
      el.title=el.ariaLabel=(os.selection.has(path)?'Retirer des sources':'Ajouter aux sources')+(path?' · '+path:'')
    }
    contextLinks();stats();tick()
  }
  function selected(){
    const s=api.state()
    return s.view==='notes'?s.selection:s.view==='atlas'?s.atlas:s.view==='project'?s.project:null
  }
  function tick(){
    if(document.hidden)return
    const date=new Date(), id=date.toDateString()+'-'+date.getHours()
    setText($('.os-watch'),date.toLocaleTimeString('fr',{hour:'2-digit',minute:'2-digit'}))
    if(dayId&&id!==dayId&&canPaint()&&document.activeElement!==$('#os-prompt'))draw()
    dayId=id
  }
  function changeHome(desk){
    close();os.prefs.desk=desk;remember()
    if(api.state().view!=='home')api.navigate('home')
    else {main.scrollTop=0;refresh()}
  }
  function sourceToggle(path) {
    if(!os.memory.byPath.has(path))throw Error('Cette note n’est plus disponible.')
    if(os.selection.has(path))os.selection.delete(path)
    else if(os.selection.size>=MAX_FILES)throw Error('Six sources au maximum. Retire une autre note.')
    else os.selection.add(path)
    rendered=false
    if(canPaint())draw()
    refresh()
  }
  Object.assign(os,{sync,draw,refresh,stats,remember,announce,close,show,run,leave,loadDay,tint,selected,sourceToggle})
  Object.assign(actions,{
    close,bureau:()=>changeHome(true),atelier:()=>changeHome(false),
    view:leave(view=>api.navigate(view)),note:leave(path=>api.openNote(path)),
    project:leave(path=>api.openProject(path)),focus:leave(path=>api.focusNote(path)),
    filter:leave(q=>api.atlasQuery(q)),date:leave(day=>api.action('agenda-open-day',day)),
    choose:leave(()=>api.action(api.state().isDesktop?'choose':'personal')),
    day:()=>{loadDay();show('day','Ma journée',dailyList(os))},
    check:async i=>{
      const task=os.day.tasks[Number(i)]
      if(!task||task.done)return
      await api.complete(task,os.key)
      rendered=false;refresh()
      if(os.panel==='day')actions.day()
      announce('Tâche terminée.')
    },
    'pin-current':()=>{sourceToggle(selected());actions.sources()},
    'source-path':path=>{if(!os.selection.has(path))sourceToggle(path);actions.sources()},
    'ask-current':()=>{
      const path=selected()
      if(!os.selection.has(path))sourceToggle(path)
      os.compose('assistant',api.state().view==='project'?'Formule un brief avec les objectifs, les contraintes et la prochaine étape pour ce projet.':'')
    },
    modes:()=>show('modes','Choisir une destination',modes.map(m=>`<button type="button" class="os-result os-option" data-os="mode" data-arg="${m}">${icon(m==='local'?'search':m==='duo'?'split':'sparkles')}<span><strong>${names[m]}</strong><small>${{
      local:'Retrouve tes notes hors ligne. Aucun envoi.',assistant:'Prépare un message dans ton assistant habituel.',
      duo:'Compare deux réponses à partir des mêmes sources.',claude:'Interroge Claude Code en lecture seule.',codex:'Interroge Codex CLI en lecture seule.'
    }[m]}</small></span>${os.mode===m?icon('check'):''}</button>`).join('')),
    mode:value=>{
      if(!modes.includes(value))return
      os.mode=value;close();draw();$('#os-prompt')?.focus()
    }
  })
  for(const [alias,id] of Object.entries({capture:'capture',new:'new',fresh:'new-project',settings:'settings',vault:'vault-menu',plan:'today-plan',agenda:'today-agenda',timer:'focus-clock',music:'music',search:'search',spaces:'spaces',overview:'note-index',connect:'claude-mission',layout:'dashboard-layout',help:'getting-started',tools:'workspace-menu',export:'export',courses:'courses',roblox:'new-roblox',restore:'recovery-mode'})){
    actions[alias]=leave(()=>api.action(id))
  }
  mountPanels(os)
  mountRelations(os)
  mountMissions(os)
  function submit(){
    const q=os.prompt.trim()
    if(!q)return actions.control()
    if(os.mode!=='local')return os.compose(os.mode,q)
    const {action,query}=intent(q)
    if(['notes','atlas','agenda','journal','assistant','coworking'].includes(action)&&!query)return actions.view(action)
    if(['duo','claude','codex','assistant'].includes(action))return os.compose(action,query)
    if(['note','capture'].includes(action))return actions.create(query)
    if(action==='carte'&&query)return actions.filter(query)
    if(action==='chercher')return os.explore(query)
    const local={jour:'day',taches:'day',musique:'music',memoire:'memory',projets:'atelier',projet:'fresh',reglages:'settings',lier:'route',aide:'control',sources:'sources'}
    return run(Object.hasOwn(local,action)?local[action]:'control')
  }
  actions.submit=submit
  $('.station-rail .brand')?.insertAdjacentHTML('afterbegin',star(32))
  $('.map-shortcuts')?.insertAdjacentHTML('beforeend',tool('route','Relier deux idées','route'))
  $('.topbar').insertAdjacentHTML('afterbegin',`<button type="button" class="os-wordmark" data-os="bureau" aria-label="Retour au bureau">${star(32)}<strong>Asterelle</strong></button>
    <div class="os-switch" role="group" aria-label="Accueil">${button('bureau','Bureau','screen')+button('atelier','Atelier','apps')}</div>`)
  tools.insertAdjacentHTML('afterbegin',`<button type="button" class="os-activity os-btn" data-os="live" hidden><i></i><span></span></button>${tool('pin-current','Ajouter aux sources','paperclip','', 'os-pin')}${tool('control','Commandes du bureau · Ctrl + J','apps','','os-open')}`)
  tools.insertAdjacentHTML('beforeend',`${tool('personalize','Personnaliser le bureau','sliders','','os-style')}<time class="os-watch"></time>`)
  document.addEventListener('click',e=>{
    const button=e.target.closest('button[data-os]')
    if(button&&!button.disabled)run(button.dataset.os,button.dataset.arg||'',button)
  })
  sheet.addEventListener('close',()=>{if(!sheet.open){os.panel='';sheet.replaceChildren()}})
  sheet.addEventListener('click',e=>{
    if(e.target===sheet){const r=sheet.getBoundingClientRect();if(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom)close()}
  })
  surface.addEventListener('input',e=>{if(e.target.id==='os-prompt')os.prompt=e.target.value})
  surface.addEventListener('submit',e=>{e.preventDefault();os.prompt=$('#os-prompt').value;run('submit')})
  sheet.addEventListener('input',e=>{e.stopPropagation();os.input?.(e.target);os.missionInput?.(e.target)})
  sheet.addEventListener('change',e=>e.stopPropagation())
  sheet.addEventListener('submit',e=>{e.preventDefault();e.stopPropagation();run(e.target.dataset.do||'control')})
  sheet.addEventListener('keydown',e=>{e.stopPropagation();if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='k'){e.preventDefault();actions.search()}})
  document.addEventListener('keydown',e=>{
    if(!os.key||e.isComposing||e.defaultPrevented||$('#modal')?.open||sheet.open)return
    if((e.ctrlKey||e.metaKey)&&!e.altKey&&e.key.toLowerCase()==='j'){e.preventDefault();run('control');return}
    if(canPaint()&&e.key==='/'&&!e.target.matches('input,textarea,select,[contenteditable=true]')){
      e.preventDefault();$('#os-prompt')?.focus();actions.control()
    }
  },true)
  const old=$('#modal')
  new MutationObserver(()=>{if(old.open&&sheet.open)close()}).observe(old,{attributes:true,attributeFilter:['open']})
  new ResizeObserver(()=>{
    clearTimeout(resizeId);resizeId=setTimeout(()=>{if(canPaint())tint()},145)
  }).observe(cover)
  document.addEventListener('visibilitychange',()=>{if(!document.hidden){tick();if(canPaint())tint()}})
  api.native?.onAgents?.(()=>queueMicrotask(stats))
  setInterval(tick,20000)
  app.classList.add('os-shell')
  return os
}
