import test from 'node:test'
import assert from 'node:assert/strict'
import { EventEmitter } from 'node:events'
import { PassThrough } from 'node:stream'
import { readFile, readdir, stat, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { jobs } from '../native/jobs.mjs'
import { codexArgs, isolated, runClaude, runCodex, reason } from '../native/runners.mjs'
import { makeMemory, dossier } from '../renderer/memory.mjs'

const note = {path:'Cours/Optique.md',text:'Lentille',rev:'00abcd',modified:1}
const state = ()=>({root:'un',latestSnapshot:{notes:[note]},checked:async()=>true})
const envelope=(agent='claude')=>{
  const goal='Explique'
  return {agent, id:'consultation-'+agent, key:'un', goal, refs:[{path:note.path,rev:note.rev}],
    reviewed:dossier(makeMemory([note],[]),[note.path],goal,'un').prompt}
}
function stub(extra={}){
  const events=[]
  const v=state()
  const run=async({request,notify})=>{notify('thinking');return {text:request}}
  const desk=jobs({vault:()=>v,claudePath:async()=>'/fake',claudeBusy:()=>false,makePacket:dossier,emit:e=>events.push(e),
    resolveCodex:async()=>'/fake',handlers:{claude:run,codex:run},...extra})
  return {desk,v,events}
}
test('Deux agents reçoivent le même contenu approuvé et des événements indépendants',async()=>{
  const {desk,events}=stub()
  const [a,b]=await Promise.all([desk.consult(envelope()),desk.consult(envelope('codex'))])
  assert.equal(a.text,envelope().reviewed)
  assert.equal(b.text,a.text)
  for(const name of ['codex','claude'])assert.deepEqual(events.filter(e=>e.agent===name).map(e=>e.phase),['checking','starting','thinking'])
})
test('Le canal refuse les arguments non prévus, les révisions périmées, un autre coffre et le remplacement du texte',async()=>{
  const {desk,v,events}=stub()
  for(const change of [{key:'deux'},{goal:'t'.repeat(1801)},{refs:[{}]},{agent:'terminal'},{reviewed:'autre'}, {refs:[{path:'privé',rev:'x'}]}]){
    assert.ok((await desk.consult({...envelope(),...change})).error)
  }
  v.checked=async()=>{throw Error('SECRET')}
  const error=(await desk.consult(envelope())).error
  assert.match(error,/disque/)
  assert.doesNotMatch(error,/SECRET/)
  assert.ok(!events.some(e=>e.phase==='starting'))
})
test('Une annulation coupe le travail, empêche une deuxième mission et libère la place',async()=>{
  let begin
  const started=new Promise(resolve=>{begin=resolve})
  const {desk}=stub({handlers:{codex:async({signal})=>new Promise((resolve,reject)=>{
    signal.addEventListener('abort',()=>reject(Error('arrêt')),{once:true});begin()
  })}})
  const work=desk.consult(envelope('codex'))
  await started
  assert.match((await desk.consult(envelope('codex'))).error,/occupé/)
  assert.equal(desk.stop('consultation-codex'),true)
  assert.deepEqual(await work,{cancelled:true})
  assert.equal(desk.stop('consultation-codex'),false)
})
test('Une réponse tardive ne passe jamais dans le coffre suivant',async()=>{
  let v=state()
  const {desk}=stub({vault:()=>v,handlers:{claude:async()=>{v=state();return {text:'privé'}}}})
  assert.deepEqual(await desk.consult(envelope()),{cancelled:true})
})
test('Compte absent ou mission Claude existante, aucun envoi',async()=>{
  assert.match((await stub({claudeBusy:()=>true}).desk.consult(envelope())).error,/occupé/)
  assert.match((await stub({resolveCodex:async()=>null}).desk.consult(envelope('codex'))).error,/introuvable/)
})
test('Arrêt automatique si le fournisseur ne répond pas',async()=>{
  const {desk}=stub({deadline:50,handlers:{claude:async({signal})=>new Promise((_,reject)=>{
    signal.addEventListener('abort',()=>reject(Error('arrêt')),{once:true})
  })}})
  assert.match((await desk.consult(envelope())).error,/délai/)
})
test('Dossier sans coffre, sans fichier, effacé même en cas d’erreur',async()=>{
  let temp
  await assert.rejects(isolated(async dir=>{
    temp=dir
    assert.deepEqual(await readdir(dir),[])
    await writeFile(join(dir,'trace'),'exemple')
    throw Error('fin')
  }))
  await assert.rejects(stat(temp))
})
test('Claude utilise le SDK sans outils avec un tour et le budget choisi',async()=>{
  const signal=new AbortController().signal
  const params={signal,dir:'/tmp/consultation',file:'/usr/bin/claude',request:'exemple',model:'haiku',budget:.25,notify(){}}
  const out=await runClaude({...params,query:async function*({options,prompt}){
    assert.equal(prompt,'exemple')
    assert.deepEqual(options.tools,[])
    assert.equal(options.persistSession,false)
    assert.equal(options.maxBudgetUsd,.25)
    assert.equal(options.maxTurns,1)
    assert.equal((await options.canUseTool()).behavior,'deny')
    yield {type:'result',subtype:'success',result:'Texte',total_cost_usd:0.01}
  }})
  assert.deepEqual(out,{text:'Texte',cost:.01})
  await assert.rejects(runClaude({...params,query:async function*(){
    yield {type:'result',subtype:'error_max_budget_usd',is_error:true}
  }}),/Budget/)
})
function childFor(lines, code = 0) {
  return (file,args,opts)=>{
    assert.equal(opts.shell,false)
    assert.equal(args.includes('extrait privé'),false)
    assert.ok(args.includes('--ephemeral')&&args.includes('read-only'))
    const child=Object.assign(new EventEmitter(),{stdin:new PassThrough(),stdout:new PassThrough(),stderr:new PassThrough()})
    child.stdin.once('data',data=>{
      assert.equal(data.toString(),'extrait privé')
      setImmediate(()=>{child.stdout.end(lines.join('\n')+'\n');setImmediate(()=>child.emit('close',code))})
    })
    return child
  }
}
test('Codex lit une ligne JSON à la fois, sans transmettre les sorties techniques',async()=>{
  const params={signal:new AbortController().signal,dir:'/tmp/consultation',file:'/usr/bin/codex',request:'extrait privé',notify(){}}
  const result=await runCodex({...params,launch:childFor(['banner',
    '{"type":"item.completed","item":{"type":"reasoning","text":"caché"}}',
    '{"type":"item.completed","item":{"type":"agent_message","text":"réponse"}}',
    '{"type":"turn.completed","usage":{"output_tokens":43}}'])})
  assert.deepEqual(result,{text:'réponse',tokens:43})
  await assert.rejects(runCodex({...params,launch:childFor(['{"type":"turn.failed","error":{"message":"401 SECRET"}}'],1)}),/Connecte/)
  await assert.rejects(runCodex({...params,launch:childFor(['{"type":"item.completed","item":{"type":"agent_message","text":"interrompue"}}'])}))
  assert.doesNotMatch(reason('Bearer TOKEN-SECRET'),/TOKEN/)
})
