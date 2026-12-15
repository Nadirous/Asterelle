// Aucun chemin, exécutable ni argument système arbitraire ne vient du rendu.
import { realpath, lstat } from 'node:fs/promises'
import { join } from 'node:path'
import { findCodex, codexLogin, runClaude, runCodex, isolated, reason } from './runners.mjs'
const TTL = 180000
const validId = id=>typeof id==='string' && /^[a-z0-9-]{8,70}$/i.test(id)
export function jobs({vault, query, claudePath, claudeBusy, profile, makePacket, emit, resolveCodex=findCodex, handlers={claude:runClaude,codex:runCodex}, deadline=TTL}) {
  const running=new Map()
  let login=null
  const stop = id=>{
    if(!validId(id))return false
    const job=running.get(id)
    if(!job)return false
    job.controller.abort()
    return true
  }
  function stopAll(){
    for(const entry of running.values())entry.controller.abort()
    login?.abort()
  }
  const status=async()=>{
    const [claude,codex]=await Promise.all([
      Promise.resolve().then(claudePath).catch(()=>null),
      resolveCodex(vault()?.root).catch(()=>null)
    ])
    return {claude:!!claude, codex:!!codex, busy:!!claudeBusy(), authenticated:codex?await codexLogin(codex,new AbortController().signal):false}
  }
  const signIn=async()=>{
    if(login||[...running.values()].some(t=>t.agent==='codex'))return false
    login=new AbortController()
    try{return await codexLogin(await resolveCodex(vault()?.root),login.signal,true)}
    finally{login=null}
  }
  async function consult(data) {
    const {id,key,agent,goal,refs,reviewed}=data||{}
    const opened=vault()
    if(!opened||key!==opened.root||!validId(id)||!['codex','claude'].includes(agent)||
      typeof goal!=='string'||!goal.trim()||goal.length>1800||typeof reviewed!=='string'||reviewed.length>10000||
      !Array.isArray(refs)||refs.length>6||refs.some(ref=>typeof ref?.path!=='string'||ref.path.length>800||typeof ref.rev!=='string')) {
      return {error:'Demande invalide ou coffre modifié. Reviens à la sélection des sources.'}
    }
    if(running.has(id)||[...running.values()].some(t=>t.agent===agent)||(agent==='claude'?claudeBusy():!!login)) {
      return {error:'Cet agent est déjà occupé. Termine le travail en cours ou arrête-le.'}
    }
    const controller=new AbortController(), {signal}=controller
    const job={controller,agent}
    running.set(id,job)
    let expired=false
    const timer=setTimeout(()=>{expired=true;controller.abort()},deadline)
    const notify=phase=>{if(!signal.aborted&&vault()===opened)emit({id,agent,phase})}
    try {
      notify('checking')
      const file=await (agent==='claude'?Promise.resolve().then(claudePath):resolveCodex(key)).catch(()=>null)
      if(!file)return {error:agent==='claude'?'Relie Claude Code dans le Coworking.':'Codex CLI est introuvable. Installe-le puis reconnecte-toi.'}
      // Relire seulement les fichiers approuvés. Ne jamais supposer que le watcher est à jour.
      const snapshot=opened.latestSnapshot
      const checked=[]
      for(const ref of refs){
        const note=snapshot?.notes?.find(note=>note.path===ref.path&&note.rev===ref.rev)
        if(!note)return {error:'Une source a changé. Vérifie de nouveau le dossier.'}
        try{await opened.checked(ref.path,ref.rev)}
        catch{return {error:'Une source a changé sur le disque. Vérifie de nouveau le dossier.'}}
        checked.push(note)
      }
      const packet=makePacket({byPath:new Map(checked.map(note=>[note.path,{note}]))},checked.map(n=>n.path),goal,key)
      if(packet.prompt!==reviewed)return {error:'Le contenu à envoyer a changé. Relis le dossier.'}
      if(agent==='claude'&&claudeBusy())return {error:'Une mission Claude Code vient de démarrer.'}
      const result=await isolated(async dir=>{
        signal.throwIfAborted()
        if(vault()!==opened)throw Error('Changement de coffre')
        notify('starting')
        return handlers[agent]({file,request:reviewed,dir,signal,notify,query,...profile})
      })
      signal.throwIfAborted()
      if(vault()!==opened)return {cancelled:true}
      return result
    } catch (error) {
      if(expired)return {error:'Le délai de trois minutes est dépassé. La consultation est arrêtée.'}
      if(signal.aborted||vault()!==opened)return {cancelled:true}
      const message=error?.message||''
      return {error:/^(Budget estimé|Pas de réponse exploitable|Une commande a été refusée|La réponse dépasse|Mets à jour le client|Connecte ton compte|Le fournisseur indique|Connexion interrompue|Le flux de réponse)/.test(message)?message:reason(error)}
    } finally {clearTimeout(timer);running.delete(id)}
  }
  return {status,signIn,consult,stop,stopAll}
}

export function register({listen,notify,app,shell,vault,claudePath,claudeBusy,model,budget,query,makePacket}) {
  const desk=jobs({vault,query,claudePath,claudeBusy,profile:{model,budget},makePacket,emit:data=>notify('os:state',data)})
  listen('os:status',desk.status)
  listen('os:signin',desk.signIn)
  listen('os:consult',desk.consult)
  listen('os:stop',desk.stop)
  listen('os:codex-help',()=>shell.openExternal('https://developers.openai.com/codex/cli/'))
  listen('os:folder',async key=>{
    const current=vault()
    if(!current||key!==current.root||await realpath(key)!==key||!(await lstat(key)).isDirectory()||current!==vault())throw Error('Le dossier a changé.')
    return !(await shell.openPath(key))
  })
  listen('os:storage',async key=>{
    const current=vault()
    if(!current||key!==current.root||await realpath(key)!==key||current!==vault())return null
    const git=await lstat(join(key,'.git')).then(s=>!s.isSymbolicLink()&&(s.isDirectory()||s.isFile())).catch(()=>false)
    return {git}
  })
  app.on('will-quit',desk.stopAll)
  return desk
}
