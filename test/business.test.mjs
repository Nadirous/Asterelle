import test from 'node:test';
import assert from 'node:assert/strict';
import { businessReport, mostRecent, newBook, quantity, readBook, reviseBook, signal, writeBook } from '../src/business.mjs';

const start='# Cahier de tests\r\n\r\nUne remarque libre.\r\n';
const end='\r\n## Un texte après le bloc\r\n';
const form=values=>new Map(Object.entries(values));
const revise=(book,action,fields,id)=>reviseBook(book,action,form(fields),()=>id);
const hypothesis={title:'Marché du samedi',missing:'Des commandes réelles',state:'testing'};
const setup={hypothesis:'market',title:'Un panier d’essai',metric:'Commandes',unit:'commandes',
  stop:'2',go:'6',direction:'higher'};

test('Le cahier conserve le texte Markdown autour des données et garde ses liens',()=>{
  let model=revise(newBook(),'hypothesis',hypothesis,'market');
  model=revise(model,'proof',{hypothesis:'market',kind:'tried',source:'Marché du Pont',on:'2026-03-01',
    detail:'Trois participants ont essayé.',note:'Projets/Business/Paniers/Entretien.md'},'reply');
  model=revise(model,'trial',setup,'trial');
  const actual=writeBook(writeBook(start,newBook())+end,model);
  assert.ok(actual.startsWith(start));
  assert.ok(actual.endsWith(end));
  assert.equal(actual.replaceAll('\r\n','').includes('\n'),false);
  assert.deepEqual(readBook(actual),model);
  assert.equal(readBook(actual.replace('"hypothesis":"market"','"hypothesis":"introuvable"')),null);
  assert.equal(readBook(start+'\x60\x60\x60asterelle-business\n{'),null);
  assert.throws(()=>writeBook(start+'\x60\x60\x60asterelle-business\n{',model),/inachevé/);
  assert.deepEqual(readBook(start),newBook());
});

test('Les seuils sont inclusifs dans les deux sens et se figent à la première mesure',()=>{
  const base=revise(newBook(),'hypothesis',hypothesis,'market');
  const initial=revise(base,'trial',setup,'trial');
  const trial=initial.trials[0];
  assert.deepEqual([undefined,2,3.5,6].map(value=>signal(trial,value==null?undefined:{value})),['wait','stop','adjust','go']);
  const lower=revise(base,'trial',{...setup,stop:'12',go:'5',direction:'lower'},'other').trials[0];
  assert.deepEqual([12,10,5].map(value=>signal(lower,{value})),['stop','adjust','go']);
  assert.throws(()=>revise(base,'trial',{...setup,stop:'6'},'trial'),/deux seuils/);
  assert.throws(()=>revise(initial,'measure',{id:'trial',on:'2026-03-01',value:''},'bad'),/mesure numérique/);
  assert.throws(()=>revise(initial,'measure',{id:'trial',on:'2026-02-31',value:'3,5'},'bad'),/date/);
  const measured=revise(initial,'measure',{id:'trial',on:'2026-03-02',value:'3,5',comment:'Lancer l’essai à 9 h.'},'sample');
  assert.equal(measured.trials[0].observations[0].value,3.5);
  assert.equal(quantity(1e-13),'0,0000000000001');
  assert.throws(()=>revise(measured,'trial',{...setup,id:'absent'},'unexpected'),/plus disponible/);
  assert.throws(()=>revise(measured,'trial',{...setup,go:'7',id:'trial'},'unexpected'),/déjà des mesures/);
  assert.deepEqual(mostRecent([{on:'2026-03-03',value:1},{on:'2026-03-03',value:2},{on:'2026-03-01',value:3}])
    .map(result=>result.value),[2,1,3]);
});

test('Le bilan associe le résultat, les preuves, une décision et les limites saisies',()=>{
  let model=revise(newBook(),'hypothesis',hypothesis,'market');
  model=revise(model,'proof',{hypothesis:'market',kind:'committed',source:'Rendez-vous du samedi',on:'2026-03-01',
    detail:'Deux personnes ont réservé.',note:''},'booking');
  model=revise(model,'trial',setup,'trial');
  model=revise(model,'measure',{id:'trial',on:'2026-03-01',value:'6',comment:'Six commandes.'},'march');
  model=revise(model,'decision',{hypothesis:'market',title:'Élargir le retrait',reason:'Les six commandes sont confirmées.',
    next:'Tester un second horaire',on:'2026-03-02'},'change');
  const report=businessReport('Paniers du samedi',model,{on:'2026-03-02',limits:'Un seul samedi.',questions:'Quel horaire ?'});
  for(const item of ['Engagement','Rendez-vous du samedi','≥ 6 commandes','Poursuivre','Élargir le retrait',
    'Tester un second horaire','Un seul samedi.','Quel horaire ?']) assert.ok(report.includes(item),item);
});
