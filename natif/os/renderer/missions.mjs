import { dossier, current, report, title } from './memory.mjs'
import { esc, names, count } from './pieces.mjs'

const phases={queued:'Préparation',checking:'Vérification des sources',starting:'Démarrage du client',thinking:'Demande en cours',done:'Réponse reçue',failed:'À vérifier',cancelled:'Interrompu',stopping:'Arrêt demandé'}
const services=['claude','codex','duo','assistant']
const targets=id=>id==='duo'?['claude','codex']:[id]
export function mountMissions(os){
  const {api,sheet,actions:a,button:b,tool,icon,show,announce,close}=os
  const native=api.native
  const available=!!native?.osConsult
  const get=id=>sheet.querySelector(id)
  let session=0, review=null, approved=null
  os.jobs=[]
  function forget(){
    for(const job of os.jobs)if(job.running)native?.osStop(job.id).catch(()=>{})
    session++
    os.jobs=[];os.composer=null;review=approved=null
  }
  os.clearJobs=forget
  function compose(mode,goal){
    if(os.jobs.some(job=>job.running))return live()
    mode=services.includes(mode)?mode:'assistant'
    os.composer={mode,goal:goal||''}
    show('compose',mode==='duo'?'Deux regards, un dossier':'Préparer une demande',
      `<form data-do="review">
        <div class="os-segments" role="group" aria-label="Destination">${services.map(id=>b('provider',names[id],'','',id,'aria-pressed="'+(mode===id)+'"')).join('')}</div>
        <p>${mode==='duo'?'Claude Code et Codex répondent séparément à la même question. Tu décides ce qui rejoint tes notes.':
          mode==='assistant'?'Tu pourras relire le message dans l’Assistant et choisir ton fournisseur.':
          'Consultation de '+names[mode]+' sur les seuls extraits préparés. Pour travailler dans un projet, utilise le Coworking.'}</p>
        <label class="os-label" for="os-goal">Ta demande</label>
        <textarea id="os-goal" class="os-field" rows="4" placeholder="Par exemple, compare les idées dans ces deux notes." maxlength="1800" required>${esc(goal)}</textarea>
        <h3>${count(os.selection.size,'source')}</h3>
        <div class="os-selection">${os.pills()}${b('sources','Choisir les sources','plus','os-chip')}</div>
        <div class="os-callout">${icon('lock')}<div>${available?'Rien ne part avant ta confirmation. Utilise tes propres comptes.':'Aperçu local. Tu peux préparer, copier et enregistrer le dossier ici. Les clients IA se connectent depuis l’application Windows.'}</div></div>
        <footer class="os-footer">${b('accounts','Mes connexions','agents')}
         <button type="submit" class="os-btn os-primary">Vérifier le contenu ${icon('arrow')}</button>
        </footer>
      </form>`,'#os-goal')
  }
  os.compose=compose
  function check(){
    const {mode,goal}=os.composer
    const state=api.state()
    os.sync()
    review=dossier(os.memory,[...os.selection],goal,state.key,state.drafts)
    const cost=mode==='duo'||mode==='claude'?'Claude Code utilise le profil Éco, un tour et un budget estimé de 0,25 USD. Ce montant n’est pas un plafond garanti. ':''
    const quota=mode==='duo'||mode==='codex'?'Codex utilise le quota de ton compte.':''
    const send=mode==='assistant'?b('assistant-send','Préparer dans l’Assistant','arrow','os-primary'):
      available?b('send',mode==='duo'?'Envoyer aux deux agents':'Envoyer à '+names[mode],'send','os-primary'):
      b('accounts','Connexion sur ordinateur','agents')
    show('review','Vérifier avant de continuer',`<div class="os-callout">${icon('eye')}<div>
      <strong>${esc(targets(mode).map(id=>names[id]).join(' et '))}</strong>
      <p>${count(review.sources.length,'extrait')} · ${review.prompt.length.toLocaleString('fr')} caractères</p>
      </div></div>
      <pre class="os-packet" tabindex="0">${esc(review.prompt)}</pre>
      <p>${mode==='assistant'?'L’Assistant peut aussi contenir un historique, des fichiers ou des sélections précédentes. Vérifie son contexte avant d’envoyer.':cost+quota}</p>
      ${mode!=='assistant'&&os.jobs.length?'<p>La nouvelle consultation remplacera les derniers résultats non enregistrés.</p>':''}
      <footer class="os-footer">${b('edit-request','Modifier','edit')+b('copy','Copier','copy')+b('archive-prompt','Garder','file')+send}</footer>`)
  }
  function fresh(){
    const state=api.state()
    os.sync()
    if(!current(review,state.key,os.memory,state.drafts))throw Error('Le dossier a changé. Modifie la demande pour relire les sources.')
  }
  async function send(){
    if(!available||os.jobs.some(job=>job.running))return
    fresh()
    const {mode}=os.composer
    if(!['duo','codex','claude'].includes(mode))return
    approved=review
    const number=++session
    const packet=approved
    os.jobs=targets(mode).map(agent=>({id:crypto.randomUUID(),agent,name:names[agent],phase:'queued',running:true}))
    live()
    os.stats()
    for(const job of os.jobs){
      native.osConsult({key:packet.vaultKey,agent:job.agent,id:job.id,goal:packet.goal,reviewed:packet.prompt,
        refs:packet.sources.map(({path,rev})=>({path,rev}))}).then(result=>{
          if(number!==session||api.state().key!==packet.vaultKey)return
          if(result?.cancelled||job.phase==='stopping')job.phase='cancelled'
          else if(result?.error||!result?.text){job.error=result?.error||'Aucune réponse retournée.';job.phase='failed'}
          else {job.phase='done';job.text=result.text;job.tokens=result.tokens;job.cost=result.cost}
        }).catch(()=>{
          job.phase='failed'
          job.error='La liaison avec le client a été interrompue.'
        }).finally(()=>{
          if(number!==session||api.state().key!==packet.vaultKey)return
          job.running=false
          os.stats()
          if(os.panel==='live')renderJobs()
          else api.notify(job.name+' · '+phases[job.phase])
        })
    }
  }
  function renderJobs(){
    const slot=get('#os-jobs')
    if(!slot)return
    const ready=os.jobs.some(j=>j.text)
    slot.innerHTML=os.jobs.map(job=>`<article class="os-job">
      <header><span class="os-agent-id">${job.agent==='claude'?icon('sparkles'):icon('jewel')}</span><div><h3>${esc(job.name)}</h3>
      <small aria-live="polite">${esc(phases[job.phase])}</small></div>
      ${job.running?tool('stop','Arrêter '+job.name,'stop',job.id):''}</header>
      ${job.running?'<progress aria-label="Consultation en cours"></progress>':''}
      ${job.error?`<p>${esc(job.error)}</p>${b('accounts','Mes connexions','agents')}`:''}
      ${job.text?`<pre class="os-answer" tabindex="0">${esc(job.text)}</pre>
       <small>${Number.isFinite(job.cost)?job.cost.toLocaleString('fr',{maximumFractionDigits:4})+' USD':''}${Number.isFinite(job.tokens)?count(job.tokens,'jeton')+' en sortie':''}</small>
       <div class="os-row">${b('copy-answer','Copier','copy','',job.id)}${b('respond','Faire relire','split','',job.id)}</div>`:''}
    </article>`).join('')
    const save=get('[data-os="save-answers"]')
    if(save)save.disabled=!ready||os.jobs.some(j=>j.running)
    const reset=get('[data-os="forget"]')
    if(reset)reset.disabled=os.jobs.some(j=>j.running)
  }
  function live(){
    if(!os.jobs.length||!approved)return a.view('coworking')
    show('live','Consultations',`<p class="os-mission-title">${esc(approved.goal)}</p>
      <div class="os-row">${approved.sources.map(s=>b('note',title(s.path),'file','os-chip',s.path)).join('')}</div>
      <div id="os-jobs"></div>
      <footer class="os-footer">${b('close','Réduire','minus')+b('forget','Effacer','trash')+b('save-answers','Garder dans mes notes','file','os-primary')}</footer>`)
    renderJobs()
  }
  native?.onOsState?.(event=>{
    const job=os.jobs.find(j=>j.id===event.id&&j.agent===event.agent&&j.running&&j.phase!=='stopping')
    if(job&&Object.hasOwn(phases,event.phase)){
      job.phase=event.phase
      if(os.panel==='live')renderJobs()
    }
  })
  async function accounts(){
    const origin=os.panel
    const key=os.key
    show('accounts','Mes connexions',`<p>Les comptes sont les tiens. Asterelle ne demande jamais de coller ici un mot de passe ou une clé.</p>
     <section class="os-callout">${icon('sparkles')}<div><strong>Claude Code</strong><p id="os-claude">${available?'Vérification de l’installation…':'Disponible dans l’application Windows.'}</p>
       ${b('connect','Ouvrir le Coworking','arrow')}</div></section>
     <section class="os-callout">${icon('jewel')}<div><strong>Codex CLI</strong><p id="os-codex">${available?'Vérification du client…':'Disponible dans l’application Windows avec ton propre compte.'}</p>
       <div class="os-row" id="os-auth">${available?b('codex-guide','Guide officiel','upRight'):''}</div></div></section>
     <p>Tu peux aussi passer par ton assistant habituel, y compris Ollama en local.</p>
     <footer class="os-footer">${b('view','Assistant','sparkles','','assistant')}${os.composer?b('edit-request','Reprendre ma demande','arrow','os-primary'):b('duo','Préparer un duo','split','os-primary')}</footer>`)
    if(!available)return
    try{
      const data=await native.osStatus()
      if(os.panel!=='accounts'||os.key!==key)return
      get('#os-claude').textContent=data.busy?'Une mission est en cours.':data.claude?'Client détecté. Vérifie ton compte dans le Coworking.':'Relie Claude Code pour démarrer.'
      get('#os-codex').textContent=!data.codex?'Client introuvable. Installe Codex CLI, puis redémarre Asterelle.':data.authenticated?'Connecté au client Codex.':'Client détecté. Connecte ton compte pour envoyer une demande.'
      if(data.codex&&!data.authenticated)get('#os-auth').insertAdjacentHTML('beforeend',b('signin','Se connecter','arrow','os-primary'))
      get('#os-auth').insertAdjacentHTML('beforeend',b('accounts','Actualiser','clock'))
    }catch{if(os.panel==='accounts')announce('Les clients ne répondent pas. Réessaie depuis le bureau.')}
  }
  async function copy(text) {
    if(!text)throw Error('Il n’y a rien à copier.')
    try{await navigator.clipboard.writeText(text);announce('Copié dans le presse-papiers.')}
    catch{throw Error('Copie indisponible. Sélectionne le texte pour le copier manuellement.')}
  }
  os.missionInput=el=>{if(el.id==='os-goal'&&os.composer)os.composer.goal=el.value}
  Object.assign(a,{
    duo:()=>compose('duo',os.prompt||os.composer?.goal||''),
    provider:mode=>compose(mode,os.composer?.goal||''),
    'edit-request':()=>compose(os.composer.mode,os.composer.goal),review:check,send,live,accounts,
    'assistant-send':()=>{fresh();api.assistant(review.prompt);close()},
    'archive-prompt':()=>{fresh();os.capture(review.prompt,'Mission · '+review.goal.slice(0,49),'Mémoire/Missions','report')},
    copy:()=>{fresh();return copy(review.prompt)},
    'copy-answer':id=>copy(os.jobs.find(j=>j.id===id)?.text),
    stop:async id=>{
      const job=os.jobs.find(j=>j.id===id&&j.running)
      if(!job)return
      job.phase='stopping';renderJobs()
      await native.osStop(id)
    },
    forget:()=>{if(os.jobs.some(j=>j.running))return;forget();os.stats();close()},
    'save-answers':()=>{
      if(!approved||approved.vaultKey!==os.key||os.jobs.some(j=>j.running))return
      os.capture(report(approved,os.jobs,new Date().toLocaleString('fr')),'Consultation · '+approved.goal.slice(0,54),'Mémoire/Missions','report')
    },
    respond:id=>{
      if(os.jobs.some(j=>j.running))throw Error('Attends la fin de la consultation avant de relancer un agent.')
      const job=os.jobs.find(j=>j.id===id&&j.text)
      if(!job||!approved)return
      os.selection=new Set(approved.sources.map(s=>s.path).filter(path=>os.memory.byPath.has(path)))
      os.draw()
      const answer=job.text.length>1140?job.text.slice(0,1139)+'…':job.text
      compose(job.agent==='codex'?'claude':'codex','Relis cette réponse. Indique les affirmations non étayées et propose des corrections. Demande initiale : '+approved.goal.slice(0,440)+'\n\nRéponse à vérifier :\n'+answer)
    },
    'codex-guide':()=>native.osCodexHelp(),
    signin:async(_,button)=>{
      button.disabled=true
      announce('Suis la connexion dans ton navigateur, puis reviens ici.')
      try{
        const ok=await native.osSignIn()
        if(os.panel==='accounts'){await accounts();if(!ok)announce('Connexion interrompue ou non confirmée. Réessaie depuis le client Codex.')}
      }finally{button.disabled=false}
    }
  })
}
