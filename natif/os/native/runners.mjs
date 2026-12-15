// Un dossier temporaire vide par consultation. Les documents ne sont jamais passés en arguments.
import { spawn, execFile } from 'node:child_process'
import { constants } from 'node:fs'
import { access, realpath, stat, mkdtemp, rm } from 'node:fs/promises'
import { homedir, tmpdir } from 'node:os'
import { join, delimiter, isAbsolute, resolve } from 'node:path'
import { createInterface } from 'node:readline'
import { promisify } from 'node:util'
const runFile = promisify(execFile)
const MAX_OUTPUT = 48000
const MAX_STREAM = 2*1024*1024
const CONNECTION_ERROR = 'Connecte ton compte dans le logiciel de l’agent, puis réessaie.'
const LIMIT = 'Le fournisseur indique que la limite d’utilisation a été atteinte.'
const GENERIC = 'L’agent n’a pas pu terminer. Vérifie sa connexion et sa version.'
export function reason(value) {
  const s = String(value?.message||value||'')
  if(/authentication|401\b|unauth|log(ged)?[ -]?in|api[_ ]key|sign[ -]?in/i.test(s))return CONNECTION_ERROR
  if(/too many requests|quota|rate[_ -]?limit|429\b/i.test(s))return LIMIT
  if(/unknown (argument|option)|unexpected argument|unrecognized|invalid value/i.test(s))return 'Mets à jour le client de l’agent. Cette version ne prend pas en charge les options requises.'
  if(/fetch failed|ECONN|ENOTFOUND|network|timed? out/i.test(s))return 'Connexion interrompue. Vérifie ton réseau puis réessaie.'
  return GENERIC
}

export function candidates({platform=process.platform,arch=process.arch,env=process.env,home=homedir()}={}) {
  const win=platform==='win32'
  const dirs=[join(home,'.local','bin'),...(env.PATH||'').split(delimiter).filter(isAbsolute)]
  if(win&&env.APPDATA&&isAbsolute(env.APPDATA))dirs.push(join(env.APPDATA,'npm'))
  if(win&&env.LOCALAPPDATA&&isAbsolute(env.LOCALAPPDATA))dirs.push(join(env.LOCALAPPDATA,'Microsoft','WinGet','Links'))
  const list=[]
  for(const dir of new Set(dirs)){
    list.push(join(dir,win?'codex.exe':'codex'))
    if(!win)continue
    const triple=(arch==='arm64'?'aarch64':'x86_64')+'-pc-windows-msvc'
    const pkg='codex-win32-'+(arch==='arm64'?'arm64':'x64')
    const modules=join(dir,'node_modules','@openai')
    for(const root of [join(modules,'codex','node_modules','@openai',pkg),join(modules,pkg),join(modules,'codex')]) {
      list.push(join(root,'vendor',triple,'codex','codex.exe'))
    }
  }
  return list
}
export async function findCodex(blockedRoot) {
  for(const candidate of candidates()){
    try{
      const path=await realpath(candidate)
      const root=blockedRoot&&resolve(blockedRoot)
      if(root&&(path===root||path.startsWith(root+(process.platform==='win32'?'\\':'/'))))continue
      if(!(await stat(path)).isFile())continue
      await access(path,process.platform==='win32'?constants.F_OK:constants.X_OK)
      return path
    }catch{ /* Dossier absent ou non exécutable. */ }
  }
  return null
}

export const codexArgs=Object.freeze([
  'exec','--json','--ephemeral','--ignore-user-config','--sandbox','read-only',
  '--skip-git-repo-check','--color','never',
  '-c','features.shell_tool=false','-c','features.unified_exec=false','-c','features.shell_snapshot=false',
  '-c','features.multi_agent=false','-c','features.plugins=false','-c','features.enable_mcp_apps=false',
  '-c','web_search="disabled"','-c','project_doc_max_bytes=0','-c','model_reasoning_effort="low"','-'
])

export async function codexLogin(file,signal,interactive=false) {
  if(!file) return false
  try {
    await runFile(file, interactive?['login']:['login','status'], {
      cwd:tmpdir(), windowsHide:true, signal, timeout:interactive?180000:8000, maxBuffer:65536
    })
    return true
  } catch { return false }
}

export function runCodex({file,request,dir,signal,notify,launch=spawn}) {
  return new Promise((resolve,reject)=>{
    signal.throwIfAborted()
    const child=launch(file,codexArgs,{cwd:dir,shell:false,windowsHide:true,signal,stdio:['pipe','pipe','pipe']})
    let error='', stderr='', answer='', bytes=0, completed=false, usage=null
    const abort = problem=>{error=problem;child.kill()}
    child.on('error',err=>reject(new Error(reason(err))))
    child.stdin.on('error',()=>{ /* La fermeture et le code de sortie décident du résultat. */ })
    child.stderr.on('data',data=>{stderr=(stderr+data.toString()).slice(-4000)})
    child.stdout.on('data',data=>{bytes+=data.length;if(bytes>MAX_STREAM)abort('Le flux de réponse est trop long.')})
    const lines=createInterface({input:child.stdout,crlfDelay:Infinity})
    lines.on('line',line=>{
      if(error)return
      let event
      try{event=JSON.parse(line)}catch{return}
      if(event.type==='turn.started')notify('thinking')
      if(event.type==='item.started'&&event.item?.type==='command_execution')abort('Une commande a été refusée pendant la consultation.')
      if(event.type==='item.completed'&&event.item?.type==='agent_message'&&typeof event.item.text==='string'){
        answer=event.item.text
        if(answer.length>MAX_OUTPUT)abort('La réponse dépasse la limite de lecture.')
      }
      if(event.type==='turn.completed'){
        completed=true
        if(Number.isSafeInteger(event.usage?.output_tokens))usage=event.usage.output_tokens
      }
      if(event.type==='turn.failed')error=reason(event.error)
      if(event.type==='error')stderr=String(event.message||'').slice(-4000)
    })
    child.once('close',code=>{
      lines.close()
      if(signal.aborted||error||code!==0||!completed||!answer.trim())reject(new Error(error||reason(stderr)))
      else resolve({text:answer,tokens:usage})
    })
    child.stdin.end(request,'utf8')
  })
}

export async function runClaude({file,request,dir,signal,notify,query,budget,model}) {
  signal.throwIfAborted()
  const abortController=new AbortController()
  const abort=()=>abortController.abort()
  signal.addEventListener('abort',abort,{once:true})
  let result='', lastText='', cost=null
  try{
    const session=query({prompt:request, options:{
      cwd:dir, pathToClaudeCodeExecutable:file, model, tools:[], settingSources:[],
      mcpServers:{},strictMcpConfig:true, permissionMode:'dontAsk',
      canUseTool:async()=>({behavior:'deny',message:'Consultation sans outils.'}),
      maxTurns:1, maxBudgetUsd:budget, persistSession:false, abortController,
      env:{...process.env,CLAUDE_CODE_DISABLE_BACKGROUND_TASKS:'1'}
    }})
    for await(const msg of session){
      signal.throwIfAborted()
      if(msg.type==='system'&&msg.subtype==='init')notify('thinking')
      if(msg.type==='assistant'){
        const blocks=msg.message?.content||[]
        if(blocks.some(b=>b.type==='tool_use'))throw Error('Une demande d’outil a été refusée.')
        lastText=blocks.filter(b=>b.type==='text').map(b=>b.text).join('\n\n')
      }
      if(msg.type==='result'){
        if(msg.subtype==='error_max_budget_usd')throw Error('Budget estimé de Claude Code atteint.')
        if(msg.is_error||msg.subtype!=='success')throw Error(reason(msg.result||msg.errors?.join(' ')))
        if(Number.isFinite(msg.total_cost_usd))cost=msg.total_cost_usd
        result=msg.result||lastText
      }
    }
    if(!String(result).trim()||result.length>MAX_OUTPUT)throw Error('Pas de réponse exploitable de Claude Code.')
    return {text:result,cost}
  }finally{signal.removeEventListener('abort',abort);abort()}
}

export async function isolated(callback){
  const dir=await mkdtemp(join(tmpdir(),'asterelle-consultation-'))
  try{return await callback(dir)}
  finally{await rm(dir,{recursive:true,force:true,maxRetries:3}).catch(()=>{})}
}
