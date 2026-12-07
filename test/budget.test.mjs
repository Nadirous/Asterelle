import test from 'node:test';
import assert from 'node:assert/strict';
import { budgetMonth, newBudget, nextDue, parseMoney, readBudget, reviseBudget, revisedAmount, showMoney, simulateMonth, writeBudget } from '../src/budget.mjs';

const form=values=>new Map(Object.entries(values));
const revise=(budget,operation,values,id)=>reviseBudget(budget,operation,form(values),{today:'2027-03-01',makeId:()=>id});
const opening={on:'2027-02-10',balance:'500',reserve:'200',currency:'EUR'};
const rent={title:'Loyer',category:'Local',amount:'100',start:'2027-01-31',frequency:'1',end:''};
const expense={title:'Fournitures',category:'Matériel',amount:'250',on:'2027-03-15',kind:'expense',state:'planned'};

test('Budget : montants décimaux exacts et révision d’une enveloppe dans un Markdown existant',()=>{
  let model=revise(newBudget(),'opening',{...opening,currency:'CHF'});
  model=revise(model,'envelope',{month:'2027-03',category:'Matériel',amount:'100,05'});
  model=revise(model,'envelope',{month:'2027-03',category:'matériel',amount:'110,12',reason:'Deux fournitures ajoutées'});
  assert.equal(model.currency,'CHF');
  assert.equal(model.envelopes.length,1);
  assert.equal(model.envelopes[0].initial,10005);
  assert.equal(revisedAmount(model.envelopes[0]),11012);
  assert.equal(model.envelopes[0].revisions[0].reason,'Deux fournitures ajoutées');
  const before='# Budget\r\n\r\nUne remarque libre.\r\n';
  const after='\r\n## À revoir\r\n';
  const edited=writeBudget(writeBudget(before,newBudget())+after,model);
  assert.ok(edited.startsWith(before)&&edited.endsWith(after));
  assert.equal(edited.replaceAll('\r\n','').includes('\n'),false);
  assert.deepEqual(readBudget(edited),model);
  assert.equal(readBudget(before+'\x60\x60\x60asterelle-budget\n{'),null);
  assert.throws(()=>writeBudget(before+'\x60\x60\x60asterelle-budget\n{',model),/inachevé/);
  assert.throws(()=>revise(model,'opening',opening),/devise est fixée/);
  assert.throws(()=>revise(model,'envelope',{month:'2027-03',category:'Matériel',amount:'100'}),/pourquoi/);
  assert.throws(()=>revise(model,'entry',{...expense,on:'2027-02-29'},'invalid'),/dates/);
  assert.equal(parseMoney('0,05')+parseMoney('10.14'),1019);
  assert.equal(parseMoney('-15,03',{signed:true}),-1503);
  assert.throws(()=>parseMoney('1,001'),/deux décimales/);
  assert.match(showMoney(7_190_000_000_000_001,'EUR'),/,01\s*€/);
});

test('Budget : une échéance du 31 ajustée en février et payée en mars est comptée une fois',()=>{
  let model=revise(newBudget(),'opening',opening);
  model=revise(model,'recurring',rent,'rent');
  const rule=model.recurring[0];
  assert.equal(nextDue(model,rule,'2027-02-01'),'2027-02-28');
  assert.deepEqual(budgetMonth(model,'2027-02').movements.map(entry=>entry.on),['2027-02-28']);
  model=revise(model,'settle',{id:'rent',due:'2027-02-28',on:'2027-03-02',amount:'95'},'payment');
  assert.equal(nextDue(model,rule,'2027-02-01'),'2027-03-31');
  assert.equal(budgetMonth(model,'2027-02').movements.length,0);
  assert.throws(()=>revise(model,'settle',{id:'rent',due:'2027-02-28',on:'2027-03-03',amount:'95'},'duplicate'),/déjà été réglée/);
  assert.throws(()=>revise(model,'recurring',{...rent,id:'rent',frequency:'3'}),/échéances déjà réglées/);
  model=revise(model,'entry',{title:'Vente non incluse',kind:'income',state:'settled',amount:'99',on:'2027-02-09'},'before-opening');
  model=revise(model,'entry',{title:'Vente',kind:'income',state:'settled',amount:'30',on:'2027-02-14'},'income');
  model=revise(model,'entry',{...expense,on:'2027-02-18',amount:'20'},'previous-expense');
  model=revise(model,'entry',expense,'purchase');
  const march=budgetMonth(model,'2027-03');
  assert.equal(march.forecast.opening,51000);
  assert.deepEqual(march.forecast.dates.map(point=>point.balance),[41500,16500,6500]);
  assert.equal(march.forecast.closing,6500);
  assert.deepEqual(march.forecast.low,{on:'2027-03-31',balance:6500});
  assert.equal(march.forecast.alert,true);
  const local=march.rows.find(row=>row.category==='Local');
  assert.deepEqual([local.settled,local.planned],[9500,10000]);
  assert.deepEqual(march.weeks[0],{monday:'2027-03-01',settled:9500,planned:0});
  assert.equal(budgetMonth(model,'2027-04').forecast.opening,6500);
});

test('Budget : l’achat simulé réparti sur deux enveloppes ne modifie pas la note',()=>{
  let model=revise(newBudget(),'opening',{...opening,on:'2027-03-01'});
  model=revise(model,'envelope',{month:'2027-03',category:'Local',amount:'120'});
  model=revise(model,'envelope',{month:'2027-03',category:'Matériel',amount:'100'});
  model=revise(model,'entry',{...expense,amount:'50',state:'settled'},'stock');
  const before=structuredClone(model);
  const simulation=simulateMonth(model,'2027-03',form({on:'2027-03-20','part-0':'15,50','part-1':'20'}));
  const result=budgetMonth(model,'2027-03',simulation);
  assert.equal(result.forecast.closing,41450);
  assert.deepEqual(result.rows.map(row=>[row.category,row.settled,row.planned]),[['Local',0,1550],['Matériel',5000,2000]]);
  assert.equal(budgetMonth(model,'2027-03').forecast.closing,45000);
  assert.deepEqual(model,before);
  assert.throws(()=>simulateMonth(model,'2027-03',form({on:'2027-04-20','part-1':'20'})),/mois affiché/);
});

test('Budget : transformer le calendrier en prévision à long terme coïncide avec les mois calculés séparément',()=>{
  let model=revise(newBudget(),'opening',{on:'2026-01-30',balance:'10000',reserve:''});
  model=revise(model,'recurring',{...rent,start:'2026-01-31',frequency:'3',end:'2028-07-29'},'quarterly');
  model=revise(model,'recurring',{...rent,start:'2026-02-28',frequency:'12'},'yearly');
  model=revise(model,'settle',{id:'quarterly',due:'2026-04-30',on:'2026-05-04',amount:'99,50'},'late');
  model=revise(model,'settle',{id:'yearly',due:'2027-02-28',on:'2027-01-25',amount:'155,60'},'early');
  for(const year of ['2026','2027','2028']) for(let index=2;index<=12;index++) {
    const current=budgetMonth(model,year+'-'+String(index).padStart(2,'0'));
    const previous=budgetMonth(model,year+'-'+String(index-1).padStart(2,'0'));
    assert.equal(current.forecast.opening,previous.forecast.closing);
  }
  assert.equal(nextDue(model,model.recurring[0],'2028-06-01'),'');
});
