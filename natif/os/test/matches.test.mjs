import test from 'node:test'
import assert from 'node:assert/strict'
import {makeMemory,search} from '../renderer/memory.mjs'
import {readGroup,suggestions,itinerary} from '../renderer/matches.mjs'

const p='Cours/Éclipse.md',q='Jeu/Cartes.md',r='Sciences/Distance.md',group='Mémoire/Dossiers/Optique.md'
const m=makeMemory([
  {path:p,text:'Ombres de la lentille. [[Jeu/Cartes]]'},
  {path:q,text:'Les ombres éclairent le plateau.'},
  {path:r,text:'Lentille et astronomie.'},
  {path:group,text:'## Documents à consulter\r\n\r\n- [[Cours/Éclipse]]\r\n- [[Jeu/Cartes]]\r\n\r\n## Travail demandé\r\n- [[Autre]]'},
  {path:'Studio/Montage.md',text:'film'},
  {path:'Budget.md',text:'Prix'}
],[[p,r]])

test('Correspondances locales justifiées, sans les notes déjà liées',async()=>{
  const results=await suggestions(m,p)
  assert.deepEqual(results.map(x=>x.row.path),[q])
  assert.deepEqual(results[0].reasons,['ombre'])
  assert.deepEqual(await suggestions(m,p,{stop:()=>true}),[])
  assert.deepEqual(await suggestions(m,'inconnu'),[])
})
test('Groupe relu à partir des liens Markdown explicites, sans lien dans les consignes',()=>{
  const entry=readGroup(m,group)
  assert.deepEqual(entry.paths,[p,q])
  assert.equal(entry.valid,true)
  assert.deepEqual(entry.missing,[])
  assert.equal(readGroup(m,p),null)
  assert.deepEqual(readGroup(makeMemory([m.byPath.get(group).note],[]),group).missing,[p,q])
})
test('Dix mille étapes restent accessibles par pages bornées',()=>{
  const list=Array.from({length:10000},(_,i)=>'Étape '+i)
  const page=itinerary(list,160)
  assert.equal(page.items.length,16)
  assert.equal(page.before,144)
  assert.equal(page.after,176)
  assert.equal(page.items[0],'Étape 160')
  assert.equal(itinerary(list,1e9).after,null)
  assert.equal(itinerary(list,-1).before,null)
})
test('Les filtres distinguent les fichiers à la racine et un mot grammatical sans résultat',()=>{
  assert.deepEqual(search(m,'dossier:.').map(x=>x.path),['Budget.md'])
  assert.deepEqual(search(m,'questceque'),[])
  assert.deepEqual(search(m,'explique'),[])
})
