import test from 'node:test'
import assert from 'node:assert/strict'
import {makeMemory, search, route, newPath, dossier, current, report, intent, passage, link, plain} from '../renderer/memory.mjs'

const paths = ['Cours/Optique.md','Cours/Lumière.md','Créa/Éclairage.md','Studio/Lac.md','Finance.md']
const [a,b,c,d,e] = paths
const notes = paths.map((path,i)=>({ path,rev:'d'+i,modified:i+1,text:['# Lentille\n#physique','## La lumière\nDeux miroirs. #physique','L’éclairage dans les jeux','Brume et miroirs #jeu','Un budget'][i] }))
const m = makeMemory(notes,[[a,b],[b,c],[d,c],[c,d],[b,b],[a,'effacée']])

test('Les groupes et chemins reposent sur de vrais liens, sans double comptage',()=>{
  assert.equal(m.hubs[0].name,'Cours')
  assert.equal(m.uniqueLinks,3)
  assert.deepEqual(route(m,a,d),[a,b,c,d])
  assert.deepEqual(route(m,c,a),[c,b,a])
  assert.deepEqual(route(m,a,a),[a])
  assert.deepEqual(route(m,b,e),[])
  assert.deepEqual(route(m,a,'inconnue'),[])
  assert.equal(link(a),'[[Cours/Optique]]')
})
test('Recherche française locale, filtre de dossier, expression, tag et note isolée',()=>{
  for (const [q,p] of [['explique-moi la lumiere',b],['#physique -miroirs',a],['dossier:crea',c],['"brume et miroirs"',d],['liens:0',e],['optique',a]]) {
    assert.equal(search(m,q)[0]?.path,p,q)
  }
  assert.deepEqual(search(m,'inconnu'),[])
  assert.equal(search(m,'#phys').length,0)
  assert.equal(search(m,'',2).length,2)
})
test('Dossier partagé uniquement avec les extraits choisis et verrouillé au coffre et à la révision',()=>{
  const packet=dossier(m,[b,a,a],'Pourquoi un miroir ?','mon coffre')
  assert.equal(packet.sources.length,2)
  assert.match(packet.prompt,/\[1\] Cours\/Lumière.md/)
  assert.doesNotMatch(packet.prompt,/Un budget|studio|mon coffre|d1/i)
  assert.equal(current(packet,'mon coffre',m),true)
  assert.equal(current(packet,'autre',m),false)
  assert.equal(current(packet,'mon coffre',m,new Set([a])),false)
  assert.equal(current(packet,'mon coffre',makeMemory(notes.slice(1),[])),false)
  assert.equal(current(packet,'mon coffre',makeMemory(notes.map(n=>({...n,text:'Autre'})),[])),false)
  assert.throws(()=>dossier(m,[e],'un texte','a',new Set([e])))
  assert.throws(()=>dossier(m,['supprimée'],'un texte','a'))
  assert.throws(()=>dossier(m,[],'  ','a'))
  assert.throws(()=>dossier(m,Array.from({length:7},(_,i)=>i),'texte','a'))
  const md=report(packet,[{name:'Analyse',text:'Résultat'}],'Aujourd’hui')
  assert.match(md,/\[\[Cours\/Lumière\]\]/)
  assert.doesNotMatch(md,/mon coffre/)
})
test('Le budget de contexte extrait le passage pertinent et ignore le reste',()=>{
  const text='a'.repeat(8000)+'\nUn chat gris\n'+'b'.repeat(10000)
  const part=passage(text,'chat gris')
  assert.ok(part.length<=1204)
  assert.match(part,/chat gris/)
})
test('Une nouvelle note n’écrase jamais le fichier d’origine, y compris sur Windows',()=>{
  assert.equal(newPath('../CON',[]),'Mémoire/Note CON.md')
  assert.equal(newPath('idée',['MÉMOIRE/Idée.md']),'Mémoire/idée (2).md')
  assert.equal(newPath('A | B',[]),'Mémoire/A B.md')
  assert.equal(plain('# Bonjour\n[[Notes|Belle]]'),'Bonjour Belle')
})
test('Commandes explicites et phrases en français',()=>{
  assert.deepEqual(intent('ouvre mon agenda'),{action:'agenda',query:''})
  assert.deepEqual(intent('Note : Voir le lac'),{action:'note',query:'Voir le lac'})
  assert.deepEqual(intent('/duo Étudier la lumière'),{action:'duo',query:'Étudier la lumière'})
  assert.equal(intent('Organise ma journée').action,'jour')
  assert.equal(intent('mes cours sur les nuages').action,'chercher')
})
test('Dix mille notes en chaîne se parcourent sans récursion',()=>{
  const notes=Array.from({length:10000},(_,i)=>({path:i+'.md',text:'Texte '+i,modified:i}))
  const big=makeMemory(notes,notes.slice(1).map((n,i)=>[i+'.md',n.path]))
  assert.equal(route(big,'0.md','9999.md').length,10000)
  assert.equal(search(big,'9999')[0].path,'9999.md')
})
