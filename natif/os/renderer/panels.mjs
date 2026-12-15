import { esc, count, names, stamp, mapSvg } from './pieces.mjs'
import { title, search, route, nice, link, newPath, strip, MAX_FILES } from './memory.mjs'

import {itinerary,readGroup} from './matches.mjs'
const presets=[['memory','Ma mémoire','graph'],['create','Noter une idée','edit'],['day','Ma journée','calendar'],['duo','Mode Duo','split'],
  ['route','Relier deux idées','route'],['relations','Correspondances','graph'],['capture','Capture rapide','bolt'],['fresh','Créer un projet','plus'],['roblox','Créer sur Roblox','play'],
  ['courses','Réviser mes cours','book'],['timer','Me concentrer','clock'],['music','Musique','music'],['sources','Choisir mes sources','paperclip'],
  ['connect','Mission Claude Code','sparkles'],['accounts','Connecter mes IA','agents'],['share','Dossier partagé','folder'],
  ['personalize','Personnaliser le bureau','sliders'],['settings','Réglages','settings'],['export','Exporter','download'],['vault','Choisir mon coffre','box'],['bureau','Bureau','screen'],['atelier','Mon atelier','apps'],['spaces','Tous les espaces','apps'],['help','Premiers pas','help']]
export function mountPanels(os){
  const {api,sheet,app,actions:a,button:b,tool,icon,show,announce,leave}=os
  const get=id=>sheet.querySelector(id)
  const value=id=>get(id)?.value||''
  const prompt=(id,label,hint,initial='')=>`<label class="os-label" for="${id}">${esc(label)}</label><input id="${id}" class="os-field" type="search" autocomplete="off" maxlength="1800" value="${esc(initial)}" placeholder="${esc(hint)}">`
  const go=(label,symbol='arrow')=>`<button type="submit" class="os-btn os-primary">${esc(label)} ${icon(symbol)}</button>`
  const line=(...pieces)=>'<div class="os-row">'+pieces.join('')+'</div>'
  const docRow=(r,{excerpt=false,source=true,choose='note'}={})=>{
    if(!r)return ''
    const selected=os.selection.has(r.path)
    const pinned=selected?'Retirer cette source':'Ajouter aux sources'
    const detail=r.group+' · '+count(r.degree,'lien')+(r.note.modified?' · '+stamp(r.note.modified):'')
    return `<div class="os-line">
      <button type="button" class="os-result" title="${esc(r.path)}" data-os="${choose}" data-arg="${esc(r.path)}">
        <span class="os-file">${icon('file')}</span>
        <span><strong>${esc(r.title)}</strong><small>${esc(detail)}</small>${excerpt?'<span class="os-passage">'+esc(nice(r.note.text))+'</span>':''}</span>
      </button>
      ${source?tool('focus','Voir dans l’Atlas','orbit',r.path)+`<button type="button" class="os-btn os-tool" title="${pinned}" aria-label="${pinned} · ${esc(r.title)}" aria-pressed="${selected}" data-os="toggle" data-arg="${esc(r.path)}">${icon(selected?'check':'plus')}</button>`:''}
    </div>`
  }
  const pills=()=>[...os.selection].map(path=>b('toggle',title(path),'close','os-chip',path,`title="Retirer ${esc(path)}"`)).join('')
  const selectedLine=()=>`<div class="os-selection"><span>${os.selection.size} / ${MAX_FILES}</span>${pills()||'<small>Aucune note sélectionnée.</small>'}</div>`
  let filterTimer,query='',searchMode='',fromMissions=false,routeSide='A',savedFocus=null
  function results(){
    const node=get('#os-results')
    if(!node)return
    const terms=query.trim(),matches=search(os.memory,terms,searchMode==='recent'?60:18)
    const actions=searchMode==='control'?presets.filter(([,label])=>strip(label).includes(strip(terms))):[]
    const seen=matches.filter(r=>searchMode!=='sources'||!os.selection.has(r.path))
    node.innerHTML=(actions.length?'<div class="os-actions-grid">'+actions.map(([key,label,symbol])=>b(key,label,symbol)).join('')+'</div>':'')+
      (searchMode==='control'&&!terms?'':`<h3>${terms?'Dans le coffre':'Notes récentes'}</h3>`+
      (seen.length?seen.map(row=>docRow(row,{excerpt:!!terms&&searchMode!=='sources',source:searchMode!=='related',choose:searchMode==='related'?'relations':searchMode==='sources'?'toggle':'note'})).join(''):'<p>Aucune note correspondante.</p>'))
  }
  function explore(start='',mode='search'){
    query=start;searchMode=mode
    const selecting=mode==='sources'
    let intro=selecting?`<p>Choisis jusqu’à six notes. Tu pourras vérifier chaque extrait avant l’envoi.</p><div id="os-picked">${selectedLine()}</div>`:''
    const heading=({control:'Commandes',related:'Choisir la note de départ',search:'Recherche locale',recent:'À reprendre',sources:'Sources de la mission'})[mode]
    show(mode,heading,`${intro}<form data-do="first">
      ${prompt('os-find',mode==='control'?'Notes et actions':'Rechercher une note','Titre, contenu, #tag, dossier:Études…',start)}
    </form>
    <div id="os-results"></div>
    <footer class="os-footer">${selecting?
      b('clear','Tout retirer','minus')+b('source-done','Terminer','check','os-primary'):
      b('search','Recherche globale','search')+b('question','Demander à une IA','sparkles','os-primary')}</footer>`,'#os-find')
    results()
  }
  os.explore=explore
  os.pills=pills
  function groups(){
    const items=os.memory.recent.filter(row=>row.path.startsWith('Mémoire/Dossiers/'))
    if(!items.length)return ''
    return '<h3>Groupes enregistrés</h3>'+items.slice(0,5).map(row=>{
      const group=readGroup(os.memory,row.path)
      const problem=group.missing.length?' · source introuvable':''
      return `<div class="os-line">
        <button type="button" class="os-result" data-os="note" data-arg="${esc(row.path)}">${icon('folder')}<span><strong>${esc(group.title)}</strong><small>${count(group.paths.length,'source')}${problem}</small></span></button>
        ${group.valid&&!problem?b('load-group','Reprendre','paperclip','',row.path):b('note','Vérifier','edit','',row.path)}
      </div>`
    }).join('')+(items.length>5?b('folder','Tous mes groupes','folder','','Mémoire/Dossiers'):'')
  }
  function memory(){
    const m=os.memory, chosen=[...os.selection]
    const main=m.hubs.slice(0,32).map(hub=>`<div class="os-line">
      <button type="button" class="os-result" data-os="folder" data-arg="${esc(hub.name)}">${icon('folder')}<span><strong>${esc(hub.name)}</strong><small>${count(hub.count,'note')} · Pivot · ${esc(hub.pivot.title)}</small></span></button>
      ${tool('focus','Centrer sur '+hub.pivot.title,'orbit',hub.pivot.path)}
    </div>`).join('')
    show('memory','Ma mémoire',`<div class="os-overview">
      <div><strong>${count(m.byPath.size,'note')}</strong><span>${count(m.edges.length,'lien')} · ${count(m.groups.size,'dossier')}</span></div>
      ${mapSvg(m)}</div>
      ${line(b('view','Atlas','orbit','','atlas'),b('route','Relier deux idées','route'),b('relations','Correspondances','graph'),b('share','Dossier partagé','folder'))}
      <h3>Sources de travail</h3>${selectedLine()}
      ${line(b('sources','Choisir les sources','plus'),chosen.length?b('bundle','Mémoriser ce groupe','pin'):'',b('isolated','Notes isolées','file'))}
      ${groups()}
      <h3>Constellations</h3>${main||'<p>Crée ou ouvre une note pour commencer la carte.</p>'}${m.hubs.length>32?b('view','Tous les dossiers','folder','','notes'):''}
      <footer class="os-footer">${b('create','Créer une note','edit')}${b('refresh','Actualiser','clock')}</footer>`)
  }
  const anchor=(side,path)=>`<button type="button" class="os-endpoint" data-os="choose-point" data-arg="${side}" aria-pressed="${routeSide===side}">
    <small>${side==='A'?'Départ':'Arrivée'}</small><strong>${esc(path?title(path):'Choisir une note')}</strong>
  </button>`
  function choices(){
    const container=get('#os-choices')
    if(!container)return
    const q=value('#os-point-search')
    const rows=search(os.memory,q,25).filter(r=>r.path!==os[routeSide==='A'?'pathB':'pathA'])
    container.innerHTML=rows.map(r=>docRow(r,{choose:'set-point',source:false})).join('')||'<p>Aucune note disponible.</p>'
  }
  function journey(offset=0){
    const m=os.memory
    const [x,y]=[os.pathA,os.pathB].map(p=>m.byPath.has(p)?p:null)
    const chain=route(m,x,y)
    const choose=routeSide==='A'||routeSide==='B'
    const paths=chain.length?chain:[x,y].filter(Boolean)
    const page=itinerary(paths,offset)
    const text=chain.length?chain.length===2?'Ces notes sont directement reliées.':count(chain.length-1,'lien')+' pour passer d’une idée à l’autre.':'Aucun chemin entre ces notes. Une note-pont peut les rapprocher.'
    show('route','Relier deux idées',`<div class="os-endpoints">${anchor('A',x)}${icon('route')}${anchor('B',y)}</div>
      ${choose?prompt('os-point-search','Recherche','Quelle note choisir ?')+'<div id="os-choices"></div>':''}
      ${!choose&&x&&y?`<p>${esc(text)}</p>
        <div class="os-itinerary" data-connected="${!!chain.length}">${page.items.map((path,i)=>`<div class="os-stop"><span>${i+page.start+1}</span>${docRow(m.byPath.get(path))}</div>`).join('')}</div>
        ${page.before!=null||page.after!=null?line(page.before!=null?b('page-route','Précédentes','back','',page.before):'',page.after!=null?b('page-route','Suivantes','arrow','',page.after):''):''}
        <footer class="os-footer">${b('bridge','Créer une note-pont','link')+b('discuss','Examiner avec mes IA','split','os-primary')}</footer>`:''}`,choose?'#os-point-search':null)
    choices()
  }
  function capture(text='',heading='',directory='Mémoire',mode='create'){
    os.draft={key:os.key,mode,directory,text,heading}
    show('capture',mode==='bridge'?'Une note-pont':mode==='report'?'Garder la réponse':mode==='bundle'?'Garder ce groupe':'Nouvelle note',
      `<form data-do="save-note">
        <label class="os-label" for="os-title">Titre</label>
        <input id="os-title" class="os-field" maxlength="76" autocomplete="off" placeholder="Donne un nom à ton idée" value="${esc(heading)}" required>
        <label class="os-label" for="os-text">Texte Markdown</label>
        <textarea class="os-field" id="os-text" rows="10" spellcheck="true" placeholder="Écris ici…" required>${esc(text)}</textarea>
        <p>Un nouveau fichier sera créé dans <b>${esc(directory)}/</b>. Les notes existantes restent intactes.</p>
        <footer class="os-footer">${b('close','Annuler')}${go('Créer et ouvrir','check')}</footer></form>`,heading?'#os-text':'#os-title')
  }
  os.capture=capture
  async function save(){
    const draft=os.draft
    if(!draft||draft.key!==os.key||draft.saving)return
    const heading=value('#os-title').trim(),body=value('#os-text').trim()
    if(!heading||!body)throw Error('Ajoute un titre et un texte.')
    const path=newPath(heading,os.memory.byPath.keys(),draft.directory)
    const button=get('button[type="submit"]')
    draft.saving=button.disabled=true
    try{
      await api.createNote(draft.key,path,/^#\s/.test(body)?body+'\n':'# '+heading+'\n\n'+body+'\n')
      if(os.key!==draft.key)return
      if(draft.mode==='create'&&body===os.prompt)os.prompt=''
      os.draft=null;os.close();api.openNote(path)
      api.notify('Note enregistrée dans '+draft.directory+'.')
    } finally {draft.saving=button.disabled=false}
  }
  function share(){
    const s=api.state()
    show('share','Un dossier pour tes IA',`<div class="os-callout">${icon('folder')}<div><strong>${esc(s.vault)}</strong>
      <p>${s.isDesktop?esc(s.key):'Aperçu dans le navigateur. Les notes restent ici.'}</p><small id="os-git"></small></div></div>
      <h3>Travailler sur les mêmes fichiers</h3>
      <ol class="os-steps"><li>Ouvre ton dossier Markdown. Pour le retrouver sur plusieurs ordinateurs, tu peux choisir un dossier déjà synchronisé ou un clone Git privé.</li>
      <li>Prépare un point d’entrée avec les notes utiles. Ouvre ce même dossier dans Claude Code ou Codex et indique-leur la note à lire.</li>
      <li>Les modifications enregistrées dans les fichiers apparaissent dans Asterelle. Avec Git, garde tes commandes de synchronisation habituelles.</li></ol>
      <p>Asterelle ne publie pas ton coffre. Un agent lancé dans le dossier peut lire d’autres fichiers selon ses autorisations. Pour limiter le contexte aux extraits choisis, utilise le mode Duo.</p>
      ${line(s.isDesktop?b('folder-disk','Afficher le dossier','folder'):'',b('choose',s.isDesktop?'Changer de dossier':'Espace local','box'),b('refresh','Relire les fichiers','clock'))}
      <h3>Notes qui serviront de point d’entrée</h3>${selectedLine()}
      <footer class="os-footer">${b('sources','Choisir les sources','plus')+b('bundle','Créer l’index Markdown','file','os-primary')}</footer>`)
    if(api.native?.osStorage)api.native.osStorage(s.key).then(info=>{
      if(os.key===s.key&&get('#os-git'))get('#os-git').textContent=info?.git?'Dépôt Git détecté · synchronisation externe':'Dossier local · synchronisation externe éventuelle'
    }).catch(()=>{})
  }
  function personalize(){
    const p=os.prefs
    show('personalize','Mon bureau',`<form data-do="prefs">
      <label class="os-label" for="os-name">Prénom affiché à l’accueil</label>
      <input id="os-name" class="os-field" autocomplete="off" maxlength="32" placeholder="Facultatif" value="${esc(p.name)}">
      <h3>Paysage</h3><div class="os-scenes">${[['orbit','Périgée'],['dusk','Brume'],['ink','Encre']].map(([key,label])=>`<label><input type="radio" name="scenery" value="${key}" ${p.scene===key?'checked':''}><i data-sky="${key}"></i>${label}</label>`).join('')}</div>
      <h3>Widgets visibles</h3>${[['recent','À reprendre'],['day','Ma journée'],['graph','Ma mémoire']].map(([key,label])=>`<label class="os-choice"><input type="checkbox" name="widgets" value="${key}" ${p.widgets.includes(key)?'checked':''}> ${label}</label>`).join('')}
      <label class="os-choice"><input type="checkbox" id="os-still" ${p.quiet?'checked':''}> Réduire les effets du bureau</label>
      <footer class="os-footer">${b('settings','Thèmes et accessibilité','settings')}${go('Appliquer','check')}</footer>
    </form>`,'#os-name')
  }
  Object.assign(a,{
    control:()=>explore('','control'),recent:()=>explore('','recent'),memory,
    sources:()=>{fromMissions=['compose','share','memory'].includes(os.panel)?os.panel:false;explore('','sources')},
    'source-done':()=>{
      const dest=fromMissions;fromMissions=false
      if(dest==='compose')return os.compose(os.composer.mode,os.composer.goal)
      if(dest==='share')return share()
      if(dest==='memory')return memory()
      os.close()
    },
    toggle:(path,button)=>{
      const y=get('.os-sheet-body')?.scrollTop||0
      os.sourceToggle(path)
      if(os.panel==='route')journey()
      else if(os.panel==='memory')memory()
      else if(os.panel==='compose')os.compose(os.composer.mode,os.composer.goal)
      else if(os.panel==='share')share()
      else {if(get('#os-picked'))get('#os-picked').innerHTML=selectedLine();results()}
      const matching=[...sheet.querySelectorAll('[data-os="toggle"]')].find(t=>t.dataset.arg===path)
      if(button)matching?.focus({preventScroll:true})
      if(get('.os-sheet-body'))get('.os-sheet-body').scrollTop=y
    },
    clear:()=>{os.selection.clear();os.draw();os.refresh();get('#os-picked').innerHTML=selectedLine();results()},
    first:()=>{query=value('#os-find');results();get('#os-results button')?.click()},
    question:()=>os.compose('assistant',value('#os-find')||os.prompt),
    isolated:()=>explore('liens:0'),folder:label=>explore(label==='Sans dossier'?'dossier:.':'dossier:"'+label+'"'),
    'load-group':path=>{
      const group=readGroup(os.memory,path)
      if(!group?.valid||group.missing.length)throw Error('Ce groupe a changé. Vérifie ses liens.')
      os.selection=new Set(group.paths)
      os.draw();os.refresh();a.sources()
    },
    'page-route':offset=>journey(offset),
    route:()=>{
      const pair=[...os.selection]
      os.pathA=pair[0]||os.selected()||'';os.pathB=pair[1]||''
      routeSide=!os.pathA?'A':!os.pathB?'B':'';journey()
    },
    'choose-point':side=>{routeSide=side;journey()},
    'set-point':path=>{
      os['path'+routeSide]=path;routeSide=!os.pathA?'A':!os.pathB?'B':'';journey()
    },
    bridge:()=>{
      if(!os.pathA||!os.pathB)return
      capture('## Points de départ\n\n- '+link(os.pathA)+'\n- '+link(os.pathB)+'\n\n## Leur lien\n\n',title(os.pathA)+' et '+title(os.pathB),'Mémoire/Passerelles','bridge')
    },
    discuss:()=>{os.selection=new Set([os.pathA,os.pathB]);os.draw();os.compose('duo','Quel lien concret peut-on établir entre ces deux notes ? Cite chaque extrait et distingue les hypothèses.')},
    create:text=>{const pending=os.draft?.mode==='create'?os.draft:null;capture(text||pending?.text||'',text?text.split('\n')[0].slice(0,68):pending?.heading||'')},
    'save-note':save,share,bundle:()=>{
      if(!os.selection.size)throw Error('Choisis au moins une source pour le groupe.')
      capture('## Documents à consulter\n\n'+[...os.selection].map(path=>'- '+link(path)).join('\n')+'\n\n## Travail demandé\n\n'+(os.prompt||'Lire les documents liés. Identifier les faits, les décisions et les questions ouvertes. Proposer les changements avant toute écriture.'),'Dossier de travail','Mémoire/Dossiers','bundle')
    },
    'folder-disk':async()=>{if(!await api.native.osFolder(os.key))throw Error('Le dossier ne peut pas être affiché.')},
    refresh:async()=>{await api.refreshVault();os.sync();if(os.panel==='share')share();else memory();announce('Fichiers relus.')},
    personalize,prefs:()=>{
      const form=new FormData(get('form'))
      os.prefs.name=value('#os-name').trim();os.prefs.scene=form.get('scenery')
      os.prefs.widgets=form.getAll('widgets');os.prefs.quiet=get('#os-still').checked
      os.remember();os.close();os.draw();os.refresh();os.tint()
    }
  })
  os.input=el=>{
    if(el.id==='os-find'){query=el.value;clearTimeout(filterTimer);filterTimer=setTimeout(results,os.memory.byPath.size>1500?130:55)}
    if(el.id==='os-point-search'){clearTimeout(filterTimer);filterTimer=setTimeout(choices,75)}
    if(os.draft&&os.panel==='capture'){os.draft.heading=value('#os-title');os.draft.text=value('#os-text')}
  }
}
