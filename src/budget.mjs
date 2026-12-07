import { dayKey, fromDay, shiftDay } from './model.mjs';

const block=/^```asterelle-budget[ \t]*\r?\n([\s\S]*?)^\x60{3}[ \t]*(?=\r?$)/m;
const marker=/^```asterelle-budget(?:[ \t]|\r?$)/m;
const maxMoney=9_999_999_999;
export const currencyOptions=Object.freeze({EUR:'Euro (EUR)',CAD:'Dollar canadien (CAD)',USD:'Dollar américain (USD)',CHF:'Franc suisse (CHF)',GBP:'Livre sterling (GBP)'});
export const frequencies=Object.freeze({1:'Tous les mois',3:'Tous les trimestres',12:'Tous les ans'});
export const budgetPath=project=>project.folder+'/Budget.md';
export const newBudget=()=>({version:1,currency:'EUR',opening:null,envelopes:[],entries:[],recurring:[]});
const trimmed=value=>typeof value==='string'?value.trim():'';
const label=(value,max=120)=>typeof value==='string' && value.trim()===value && value.length>0 && value.length<=max && !/[\r\n]/.test(value);
const money=(value,min=0)=>Number.isSafeInteger(value)&&value>=min&&value<=maxMoney;
const id=value=>typeof value==='string'&&/^[a-zA-Z0-9_-]{1,80}$/.test(value);
export const validMonth=value=>typeof value==='string'&&/^(19\d{2}|20\d{2}|21\d{2})-(0[1-9]|1[0-2])$/.test(value);
const date=value=>typeof value==='string'&&/^\d{4}-\d{2}-\d{2}$/.test(value)&&validMonth(value.slice(0,7))&&dayKey(fromDay(value))===value;
export const categoryKey=value=>value.normalize('NFC').toLocaleLowerCase('fr');
const find=(items,value)=>items.find(item=>item.id===value);
const assignedKey=(series,due)=>series+'@'+due;

export function parseMoney(value,{signed=false,optional=false}={}) {
  const clean=trimmed(value);
  if(!clean&&optional) return null;
  const match=/^(-?)(\d{1,8})(?:[,.](\d{1,2}))?$/.exec(clean);
  if(!match || (!signed&&match[1])) throw new Error('Saisis un montant avec deux décimales au maximum.');
  const cents=(Number(match[2])*100+Number((match[3]||'').padEnd(2,'0')))*(match[1]?-1:1);
  if(!money(cents,signed?-maxMoney:0)) throw new Error('Le montant dépasse la limite de 99 999 999,99.');
  return cents||0;
}

const monthIndex=value=>Number(value.slice(0,4))*12+Number(value.slice(5,7))-1;
const monthLabel=index=>Math.floor(index/12)+'-'+String(index%12+1).padStart(2,'0');
export const shiftMonth=(month,offset)=>monthLabel(monthIndex(month)+offset);
const monthEnd=month=>dayKey(new Date(Number(month.slice(0,4)),Number(month.slice(5,7)),0,12));
const firstOf=month=>month+'-01';

function occurrence(rule,index) {
  const month=shiftMonth(rule.start,index*rule.frequency);
  return month+'-'+String(Math.min(Number(rule.start.slice(8,10)),Number(monthEnd(month).slice(8,10)))).padStart(2,'0');
}

function range(rule,from,to) {
  if(rule.end && rule.end<to) to=rule.end;
  if(from>to || rule.start>to) return [0,-1];
  let first=Math.max(0,Math.ceil((monthIndex(from)-monthIndex(rule.start))/rule.frequency));
  let last=Math.floor((monthIndex(to)-monthIndex(rule.start))/rule.frequency);
  if(occurrence(rule,first)<from) first++;
  if(occurrence(rule,last)>to) last--;
  return [first,last];
}

export function nextDue(budget,rule,from) {
  const [first,last]=range(rule,from,'2199-12-31');
  const settled=new Set(budget.entries.filter(entry=>entry.series===rule.id).map(entry=>entry.due));
  for(let index=first;index<=last;index++) {
    const due=occurrence(rule,index);
    if(!settled.has(due)) return due;
  }
  return '';
}

function unique(items,max,key,check) {
  return Array.isArray(items)&&items.length<=max&&items.every(item=>item&&check(item))&&
    new Set(items.map(key)).size===items.length;
}

function validBudget(budget) {
  if(budget?.version!==1||!Object.hasOwn(currencyOptions,budget.currency)) return false;
  const opening=budget.opening;
  if(opening!==null&&(!opening||!date(opening.on)||!money(opening.balance,-maxMoney)||
    (opening.reserve!==null&&!money(opening.reserve)))) return false;
  if(!unique(budget.envelopes,2400,item=>item.month+'@'+categoryKey(item.category),item=>validMonth(item.month)&&
      label(item.category,80)&&money(item.initial)&&Array.isArray(item.revisions)&&item.revisions.length<=300&&
      item.revisions.every(change=>change&&date(change.on)&&money(change.amount)&&label(change.reason,240)))) return false;
  if(!unique(budget.recurring,200,item=>item.id,item=>id(item.id)&&label(item.title)&&label(item.category,80)&&
      money(item.amount,1)&&date(item.start)&&Number.isInteger(item.frequency)&&Object.hasOwn(frequencies,item.frequency)&&
      (item.end===''||(date(item.end)&&item.end>=item.start)))) return false;
  const rules=new Map(budget.recurring.map(rule=>[rule.id,rule]));
  if(!unique(budget.entries,8000,item=>item.id,item=>id(item.id)&&label(item.title)&&date(item.on)&&money(item.amount,1)&&
      ['income','expense'].includes(item.kind)&&['settled','planned'].includes(item.state)&&
      (item.kind==='income'?item.category==='':label(item.category,80))&&
      (item.series===''?item.due==='':item.kind==='expense'&&item.state==='settled'&&rules.has(item.series)&&date(item.due)))) return false;
  const seen=new Set();
  for(const entry of budget.entries) {
    if(!entry.series) continue;
    const [first,last]=range(rules.get(entry.series),entry.due,entry.due);
    const key=assignedKey(entry.series,entry.due);
    if(first>last||seen.has(key)) return false;
    seen.add(key);
  }
  return true;
}

export function readBudget(markdown) {
  const match=block.exec(markdown);
  if(!match) return marker.test(markdown)?null:newBudget();
  try {
    const budget=JSON.parse(match[1]);
    return validBudget(budget)?budget:null;
  } catch {return null;}
}

export function writeBudget(markdown,budget) {
  if(!validBudget(budget)) throw new Error('Les données du budget sont invalides.');
  const newline=markdown.includes('\r\n')?'\r\n':'\n';
  const lines=['```asterelle-budget',JSON.stringify(budget),'```'].join(newline);
  if(block.test(markdown)) return markdown.replace(block,()=>lines);
  if(marker.test(markdown)) throw new Error('Le bloc du budget est inachevé.');
  return markdown+(markdown.endsWith(newline)?newline:newline+newline)+lines+newline;
}

export function budgetCategories(budget) {
  const names=[...budget.envelopes,...budget.entries,...budget.recurring].map(item=>item.category).filter(Boolean);
  return [...new Map(names.map(name=>[categoryKey(name),name])).values()].sort((a,b)=>a.localeCompare(b,'fr'));
}

export function revisedAmount(envelope) {
  return envelope.revisions.at(-1)?.amount??envelope.initial;
}

const put=(items,item)=>find(items,item.id)?items.map(prior=>prior.id===item.id?item:prior):[...items,item];

export function reviseBudget(budget,operation,form,{today=dayKey(),makeId}={}) {
  const get=key=>trimmed(form.get(key));
  const canonical=name=>budgetCategories(budget).find(item=>categoryKey(item)===categoryKey(name))??name;
  const category=canonical(get('category'));
  const target=get('id');
  let next;
  if(operation==='opening') {
    const currency=get('currency')||budget.currency;
    if(currency!==budget.currency&&(budget.entries.length||budget.recurring.length||budget.envelopes.length)) {
      throw new Error('La devise est fixée par les montants déjà saisis.');
    }
    const opening={on:get('on'),balance:parseMoney(form.get('balance'),{signed:true}),reserve:parseMoney(form.get('reserve'),{optional:true})};
    next={...budget,currency,opening};
  } else if(operation==='envelope') {
    const month=get('month');
    const before=budget.envelopes.find(item=>item.month===month&&categoryKey(item.category)===categoryKey(category));
    const amount=parseMoney(form.get('amount'));
    const reason=get('reason');
    if(before&&amount===revisedAmount(before)) return budget;
    if(before&&!reason) throw new Error('Indique pourquoi le montant prévu change.');
    const envelope=before?{...before,revisions:[...before.revisions,{on:today,amount,reason}]}:
      {month,category,initial:amount,revisions:[]};
    next={...budget,envelopes:before?budget.envelopes.map(item=>item===before?envelope:item):[...budget.envelopes,envelope]};
  } else if(operation==='entry'||operation==='settle') {
    const prior=operation==='entry'?find(budget.entries,target):null;
    const rule=operation==='settle'?find(budget.recurring,target):null;
    if(target&&!prior&&!rule) throw new Error('Ce mouvement n’est plus disponible.');
    const kind=rule?'expense':get('kind');
    const state=rule||prior?.series?'settled':get('state');
    const entry={id:prior?.id??makeId(),title:rule?.title??get('title'),on:get('on'),
      kind,category:kind==='expense'?(rule?.category??category):'',amount:parseMoney(form.get('amount')),state,
      series:rule?.id??prior?.series??'',due:prior?.due??(rule?get('due'):'')};
    if(prior?.series && kind!=='expense') throw new Error('Une échéance réglée reste une dépense.');
    if(rule && budget.entries.some(item=>item.series===rule.id&&item.due===entry.due)) throw new Error('Cette échéance a déjà été réglée.');
    next={...budget,entries:put(budget.entries,entry)};
  } else if(operation==='recurring') {
    const prior=find(budget.recurring,target);
    if(target&&!prior) throw new Error('Cette dépense récurrente n’est plus disponible.');
    const rule={id:prior?.id??makeId(),title:get('title'),category,amount:parseMoney(form.get('amount')),
      start:get('start'),end:get('end'),frequency:Number(get('frequency'))};
    if(prior&&budget.entries.some(entry=>entry.series===prior.id)) {
      if(rule.start!==prior.start||rule.frequency!==prior.frequency) throw new Error('Le rythme et la date de départ sont fixés par les échéances déjà réglées.');
      if(rule.end&&budget.entries.some(entry=>entry.series===prior.id&&entry.due>rule.end)) {
        throw new Error('La fin doit inclure les échéances déjà réglées.');
      }
    }
    next={...budget,recurring:put(budget.recurring,rule)};
  } else throw new Error('Cette commande du budget est inconnue.');
  if(!validBudget(next)) throw new Error('Vérifie les montants, les catégories et les dates du budget.');
  return next;
}

function recurringInMonth(budget,month) {
  const from=firstOf(month),to=monthEnd(month);
  const settled=new Set(budget.entries.filter(entry=>entry.series).map(entry=>assignedKey(entry.series,entry.due)));
  const entries=[];
  for(const rule of budget.recurring) {
    const [first,last]=range(rule,from,to);
    if(first>last) continue;
    const due=occurrence(rule,first);
    if(!settled.has(assignedKey(rule.id,due))) entries.push({title:rule.title,category:rule.category,amount:rule.amount,on:due,due,
      series:rule.id,kind:'expense',state:'planned'});
  }
  return entries;
}

export function simulateMonth(budget,month,form) {
  const on=trimmed(form.get('on'));
  if(!date(on) || !on.startsWith(month+'-')) throw new Error('Choisis une date dans le mois affiché.');
  const parts=[];
  for(const [index,envelope] of budget.envelopes.filter(item=>item.month===month).entries()) {
    const amount=parseMoney(form.get('part-'+index),{optional:true});
    if(amount) parts.push({title:'Achat simulé',category:envelope.category,amount,on,kind:'expense',state:'planned',simulated:true});
  }
  if(!parts.length) throw new Error('Saisis une dépense dans au moins une enveloppe.');
  return parts;
}

function balanceBefore(budget,from,until) {
  const rules=new Map(budget.recurring.map(rule=>[rule.id,rule]));
  let balance=0;
  for(const entry of budget.entries) {
    if(entry.on>=from&&entry.on<until) balance+=entry.kind==='income'?entry.amount:-entry.amount;
    if(entry.series&&entry.due>=from&&entry.due<until) balance+=rules.get(entry.series).amount;
  }
  for(const rule of budget.recurring) {
    const [first,last]=range(rule,from,shiftDay(until,-1));
    if(first<=last) balance-=(last-first+1)*rule.amount;
  }
  return balance;
}

function forecast(budget,month,movements) {
  const opening=budget.opening;
  if(!opening||opening.on>monthEnd(month)) return null;
  const start=opening.on>firstOf(month)?opening.on:firstOf(month);
  const quantity=opening.balance+balanceBefore(budget,opening.on,start);
  const changes=new Map();
  for(const movement of movements) {
    if(movement.on>=start) changes.set(movement.on,(changes.get(movement.on)||0)+
      (movement.kind==='income'?movement.amount:-movement.amount));
  }
  let balance=quantity;
  let low={on:start,balance};
  const dates=[];
  for(const [on,amount] of [...changes].sort(([a],[b])=>a.localeCompare(b))) {
    balance+=amount;
    dates.push({on,balance});
    if(balance<low.balance) low={on,balance};
  }
  return {start,opening:quantity,closing:balance,low,dates,reserve:opening.reserve,alert:opening.reserve!==null&&low.balance<opening.reserve};
}

export function budgetMonth(budget,month,simulation=[]) {
  const movements=[...budget.entries.filter(entry=>entry.on.startsWith(month+'-')),...recurringInMonth(budget,month),...simulation]
    .sort((a,b)=>a.on.localeCompare(b.on)||a.title.localeCompare(b.title,'fr'));
  const envelopes=new Map();
  for(const item of budget.envelopes) if(item.month===month) {
    envelopes.set(categoryKey(item.category),{category:item.category,envelope:item,settled:0,planned:0});
  }
  const weeks=new Map();
  for(const entry of movements) {
    if(entry.kind==='income') continue;
    const key=categoryKey(entry.category);
    if(!envelopes.has(key)) envelopes.set(key,{category:entry.category,envelope:null,settled:0,planned:0});
    envelopes.get(key)[entry.state]+=entry.amount;
    const monday=shiftDay(entry.on,-((fromDay(entry.on).getDay()+6)%7));
    const week=weeks.get(monday)??{monday,settled:0,planned:0};
    week[entry.state]+=entry.amount;
    weeks.set(monday,week);
  }
  return {movements,rows:[...envelopes.values()].sort((a,b)=>a.category.localeCompare(b.category,'fr')),
    weeks:[...weeks.values()],forecast:forecast(budget,month,movements)};
}

const formats=new Map();
export function showMoney(cents,currency) {
  if(!formats.has(currency)) formats.set(currency,new Intl.NumberFormat('fr-FR',{style:'currency',currency}));
  const absolute=Math.abs(cents);
  const decimal=(cents<0?'-':'')+Math.floor(absolute/100)+'.'+String(absolute%100).padStart(2,'0');
  return formats.get(currency).format(decimal);
}
