import { dayKey, escapeHtml, fromDay } from './model.mjs';
import { icon } from './icons.mjs';
import { budgetCategories, budgetMonth, categoryKey, currencyOptions, frequencies, nextDue,
  reviseBudget, revisedAmount, shiftMonth, showMoney, simulateMonth, validMonth } from './budget.mjs';
import { FinanceStudio } from './finance-studio.mjs';
import './budget-studio.css';

const e=escapeHtml;
const dayLocale=new Intl.DateTimeFormat('fr-FR',{day:'numeric',month:'short'});
const monthLocale=new Intl.DateTimeFormat('fr-FR',{month:'long',year:'numeric'});
const short=on=>dayLocale.format(fromDay(on));
const time=on=>'<time datetime="'+e(on)+'">'+short(on)+'</time>';
const value=cents=>cents==null?'':(cents/100).toFixed(2).replace('.',',');
const hidden=(key,content)=>'<input type="hidden" name="'+key+'" value="'+e(content)+'">';
const field=(key,label,control)=>'<div class="field"><label for="budget-field-'+key+'">'+e(label)+'</label>'+control+'</div>';
const input=(key,label,content,attributes='')=>field(key,label,
  '<input id="budget-field-'+key+'" name="'+key+'" value="'+e(content??'')+'" '+attributes+'>');
const number=(key,label,content,required=true)=>input(key,label,value(content),'inputmode="decimal" maxlength="12"'+(required?' required':''));
const text=(key,label,content,max=120)=>input(key,label,content,'maxlength="'+max+'" required');
const date=(key,label,content,required=true)=>input(key,label,content,
  'type="date" min="1900-01-01" max="2199-12-31"'+(required?' required':''));
const options=(items,selected)=>Object.entries(items).map(([key,name])=>
  '<option value="'+e(key)+'"'+(String(selected)===key?' selected':'')+'>'+e(name)+'</option>').join('');
const select=(key,label,items,selected)=>field(key,label,
  '<select id="budget-field-'+key+'" name="'+key+'">'+options(items,selected)+'</select>');
const action=(operation,label,{id='',due='',kind='button',symbol='',aria='',disabled=false}={})=>
  '<button class="'+kind+'" type="button" data-budget-action="'+operation+'" data-id="'+e(id)+'" data-due="'+e(due)+'"'+
  (aria?' aria-label="'+e(aria)+'"':'')+(disabled?' disabled':'')+'>'+(symbol?icon(symbol):'')+e(label)+'</button>';
const actions=(label)=>'<div class="dialog-actions"><button type="submit" class="button primary">'+e(label)+'</button></div></form>';

function cashBox(model,visible,amount) {
  const projection=visible.forecast;
  if(!projection) {
    return '<p class="muted">'+(model.opening?'Le solde de départ est daté du '+e(short(model.opening.on))+'.':
      'Renseigne ton solde de départ pour estimer ce qu’il te restera.')+'</p>';
  }
  const metrics=[['Au '+short(projection.start),projection.opening],['Fin de mois estimée',projection.closing],
    ['Plus bas · '+short(projection.low.on),projection.low.balance]];
  return '<dl class="budget-metrics">'+metrics.map(([label,value])=>'<div><dt>'+e(label)+'</dt><dd>'+amount(value)+'</dd></div>').join('')+'</dl>'+
    (projection.reserve===null?'':projection.alert?'<p role="status" class="budget-alert">Sous la réserve de '+amount(projection.reserve)+' le '+time(projection.low.on)+'.</p>':
      '<p class="muted budget-reserve">Réserve respectée · '+amount(projection.reserve)+'</p>')+
    (projection.dates.length?'<details data-budget-panel="projection"><summary>Solde par date</summary><ul class="budget-lines">'+
      projection.dates.map(point=>'<li>'+time(point.on)+'<strong>'+amount(point.balance)+'</strong></li>').join('')+'</ul></details>':'');
}

function envelopeRow(row,amount,editable) {
  const target=row.envelope?revisedAmount(row.envelope):null;
  const left=target===null?null:target-row.settled-row.planned;
  return '<tr><th scope="row">'+e(row.category)+(row.envelope?.revisions.length?
    '<small>Initial '+amount(row.envelope.initial)+'</small>':'')+'</th><td>'+(target===null?'—':amount(target))+'</td>'+
    '<td>'+amount(row.settled)+'</td><td>'+amount(row.planned)+'</td><td data-negative="'+(left!==null&&left<0)+'">'+
    (left===null?'—':amount(left))+'</td>'+(editable?'<td>'+
      action('envelope',row.envelope?'Modifier':'Fixer', {id:row.category,kind:'text-button',
        aria:(row.envelope?'Modifier':'Fixer')+' l’enveloppe '+row.category})+'</td>':'')+'</tr>';
}

function movementRow(entry,amount,editable) {
  const status=entry.simulated?'Simulation':entry.state==='planned'?'Prévu':entry.kind==='income'?'Reçu':'Réglé';
  return '<li class="budget-movement"><div><strong>'+e(entry.title)+'</strong>'+
    '<small>'+time(entry.on)+(entry.category?' · '+e(entry.category):'')+' · '+status+'</small></div>'+
    '<strong class="budget-value" data-kind="'+entry.kind+'">'+(entry.kind==='expense'?'−':'+')+amount(entry.amount)+'</strong>'+
    (editable&&!entry.simulated?(entry.id?action('entry','Modifier',{id:entry.id,kind:'text-button',aria:'Modifier '+entry.title}):
      action('settle','Pointer',{id:entry.series,due:entry.due,kind:'text-button',aria:'Pointer '+entry.title})): '')+'</li>';
}

export class BudgetStudio {
  constructor({root,show,close,save,exportReport,openLink}) {
    Object.assign(this,{root,show,close,save});
    this.month=dayKey().slice(0,7);
    this.simulation=[];
    this.finance=new FinanceStudio(this,{exportReport,openLink});
  }

  render(project,source) {
    const prior=this.source;
    const changedProject=prior?.path!==source.path||prior?.key!==source.key;
    this.project=project;
    this.source=source;
    if(changedProject) this.month=dayKey().slice(0,7);
    const changed=changedProject||prior.rev!==source.rev||prior.text!==source.text||prior.blocked!==source.blocked;
    if(changed) this.simulation=[];
    if(changed||!this.shell?.isConnected) this.paint(!changedProject);
  }

  changeMonth(month) {
    if(!validMonth(month)||month===this.month) return;
    this.month=month;
    this.simulation=[];
    this.paint();
    this.shell.querySelector('#budget-month')?.focus({preventScroll:true});
  }

  paint(keepPanels=true) {
    const opened=keepPanels&&this.shell?.isConnected?
      new Set([...this.shell.querySelectorAll('details[open]')].map(node=>node.dataset.budgetPanel)):new Set();
    const {budget,blocked}=this.source;
    const editable=!!budget&&!blocked;
    const amount=cents=>e(showMoney(cents,budget.currency));
    this.root.innerHTML='<div class="budget-book"><header class="budget-heading"><div>'+
      '<button class="text-button project-back" type="button" data-action="open-project" data-value="'+e(this.project.path)+'">'+
      icon('chevron')+' Revenir au projet</button><h1>Budget</h1><p>'+e(this.project.title)+'</p></div>'+
      '<div class="field-line">'+(budget?action('finance','Banque et administration',{symbol:'book'}):'')+
      (editable?action('entry','Ajouter un mouvement',{kind:'button primary',symbol:'plus'}):'')+'</div></header>'+
      (blocked?'<p class="note-warning">Enregistre le brouillon dans Notes pour reprendre les modifications ici.</p>':'')+
      (!budget?'<p class="note-warning">Ouvre Budget.md dans Notes pour récupérer le contenu du budget.</p>':
        this.content(budget,editable,amount))+'</div>';
    this.shell=this.root.firstElementChild;
    for(const detail of this.shell.querySelectorAll('details')) detail.open=opened.has(detail.dataset.budgetPanel);
    this.shell.addEventListener('change',event=>{
      if(event.target.id==='budget-month') this.changeMonth(event.target.value);
    });
    this.shell.addEventListener('click',event=>{
      const button=event.target.closest('button[data-budget-action]');
      if(!button) return;
      const {budgetAction,id,due}=button.dataset;
      if(budgetAction==='previous'||budgetAction==='next') this.changeMonth(shiftMonth(this.month,budgetAction==='next'?1:-1));
      else if(budgetAction==='clear'){this.simulation=[];this.paint();}
      else if(budgetAction==='finance') this.finance.open();
      else this.openForm(budgetAction,id,due);
    });
  }

  content(budget,editable,amount) {
    const visible=budgetMonth(budget,this.month,this.simulation);
    const monthlyEnvelopes=budget.envelopes.some(item=>item.month===this.month);
    const today=dayKey();
    const from=this.month+'-01'>today?this.month+'-01':today;
    return '<div class="budget-month"><label for="budget-month">Mois</label>'+
      action('previous','‹',{aria:'Mois précédent',disabled:!validMonth(shiftMonth(this.month,-1))})+
      '<input class="control" id="budget-month" lang="fr" type="month" min="1900-01" max="2199-12" value="'+e(this.month)+'">'+
      action('next','›',{aria:'Mois suivant',disabled:!validMonth(shiftMonth(this.month,1))})+'</div>'+
      (this.simulation.length?'<div class="field-line budget-simulation" role="status"><span>Simulation active · '+
        amount(this.simulation.reduce((sum,item)=>sum+item.amount,0))+'</span>'+
        action('clear','Effacer la simulation',{kind:'text-button'})+'</div>':'')+
      '<section class="card budget-card budget-cash"><header><h2>Trésorerie</h2>'+
      (editable?action('opening',budget.opening?'Modifier le solde de départ':'Définir le solde de départ'):'')+
      '</header>'+cashBox(budget,visible,amount)+'</section>'+
      '<div class="budget-columns"><div>'+
      '<section class="card budget-card"><header><h2>Enveloppes</h2><div class="field-line">'+
      (editable?action('envelope','Fixer une enveloppe',{symbol:'plus'})+
        (monthlyEnvelopes?action('simulate','Simuler un achat'):''):'')+'</div></header>'+
      (visible.rows.length?'<div class="budget-scroll" tabindex="0" role="region" aria-label="Tableau des enveloppes"><table><thead>'+
        '<tr><th scope="col">Catégorie</th><th scope="col">Budget</th><th scope="col">Réglé</th><th scope="col">Prévu</th>'+
        '<th scope="col">Restant</th>'+(editable?'<th scope="col" aria-label="Actions"></th>':'')+'</tr></thead><tbody>'+
        visible.rows.map(row=>envelopeRow(row,amount,editable)).join('')+'</tbody></table></div>':
        '<p class="muted">Alloue un montant à chaque catégorie de dépenses.</p>')+'</section>'+
      '<section class="card budget-card"><header><h2>Mouvements du mois</h2></header>'+
      (visible.movements.length?'<ul class="budget-movements">'+visible.movements.map(entry=>movementRow(entry,amount,editable)).join('')+'</ul>':
        '<p class="muted">Ajoute une entrée d’argent ou une dépense.</p>')+'</section></div><div>'+
      '<section class="card budget-card"><header><h2>Dépenses récurrentes</h2>'+
      (editable?action('recurring','Ajouter une récurrence',{symbol:'plus'}):'')+'</header>'+
      (budget.recurring.length?'<ul class="budget-movements">'+budget.recurring.map(rule=>{
        const due=nextDue(budget,rule,from);
        return '<li class="budget-movement"><div><strong>'+e(rule.title)+'</strong><small>'+
          frequencies[rule.frequency]+' · '+(due?'Prochaine '+time(due):'Terminée')+'</small></div>'+
          '<strong class="budget-value">'+amount(rule.amount)+'</strong>'+
          (editable?action('recurring','Modifier',{id:rule.id,kind:'text-button',aria:'Modifier la récurrence '+rule.title}):'')+'</li>';
      }).join('')+'</ul>':'<p class="muted">Prévois un loyer, un abonnement ou une échéance annuelle.</p>')+'</section>'+
      '<section class="card budget-card"><header><h2>Sorties par semaine</h2></header>'+
      (visible.weeks.length?'<ul class="budget-weeks">'+visible.weeks.map(week=>'<li><strong>Semaine du '+time(week.monday)+'</strong>'+
        (week.settled&&week.planned?'<small>'+amount(week.settled)+' réglés · '+amount(week.planned)+' prévus</small>':'')+
        '<strong>'+amount(week.settled+week.planned)+(week.settled?'':' prévus')+'</strong></li>').join('')+'</ul>':
        '<p class="muted">Les dépenses datées apparaissent ici.</p>')+'</section></div></div>';
  }

  category(name='',required=true,readonly=false) {
    return input('category','Catégorie',name,'maxlength="80" list="budget-categories"'+(readonly?' readonly':'')+(required?' required':''))+
      '<datalist id="budget-categories">'+budgetCategories(this.source.budget).map(label=>'<option value="'+e(label)+'">').join('')+'</datalist>';
  }

  openForm(operation,target,due) {
    if(this.source.blocked||!this.source.budget) return;
    const budget=this.source.budget;
    const chooseDate=dayKey().slice(0,7)===this.month?dayKey():this.month+'-01';
    let title,fields,submit='Enregistrer';
    if(operation==='opening') {
      title='Solde de départ';
      const fixed=budget.entries.length||budget.envelopes.length||budget.recurring.length;
      fields=(fixed?'<p class="muted">'+e(currencyOptions[budget.currency])+'</p>':select('currency','Devise',currencyOptions,budget.currency))+
        date('on','Date de départ',budget.opening?.on??chooseDate)+
        '<div class="field-line">'+number('balance','Solde au début de cette date',budget.opening?.balance??0)+
        number('reserve','Seuil de réserve (facultatif)',budget.opening?.reserve,false)+'</div>'+
        '<p class="small-copy">Les mouvements du jour de départ sont inclus dans la prévision.</p>';
    } else if(operation==='envelope') {
      const current=budget.envelopes.find(item=>item.month===this.month&&categoryKey(item.category)===categoryKey(target));
      title=current?'Modifier l’enveloppe':'Fixer une enveloppe';
      fields='<p class="muted">'+e(monthLocale.format(fromDay(this.month+'-01')))+'</p>'+
        this.category(current?.category??target,true,!!current)+number('amount','Montant prévu',current?revisedAmount(current):null)+
        (current?text('reason','Raison du changement','',240):'');
      if(current?.revisions.length) fields+='<details><summary>Historique depuis '+e(showMoney(current.initial,budget.currency))+
        '</summary><ul class="budget-lines">'+current.revisions.map(change=>'<li>'+time(change.on)+'<strong>'+
          e(showMoney(change.amount,budget.currency))+'</strong><span>'+e(change.reason)+'</span></li>').join('')+'</ul></details>';
    } else if(operation==='entry') {
      const current=budget.entries.find(item=>item.id===target);
      title=current?'Modifier le mouvement':'Ajouter un mouvement';
      fields=text('title','Libellé',current?.title)+
        '<div class="field-line">'+(current?.series?hidden('kind','expense'):
          select('kind','Type',{expense:'Dépense',income:'Entrée d’argent'},current?.kind??'expense'))+
        date('on','Date du mouvement',current?.on??chooseDate)+'</div>'+
        '<div class="field-line">'+number('amount','Montant',current?.amount)+
        (current?.series?hidden('state','settled'):select('state','État',{planned:'Prévu',settled:'Confirmé'},current?.state??'planned'))+'</div>'+
        this.category(current?.category??'',false)+'<p class="small-copy">La catégorie est requise pour une dépense.</p>';
    } else if(operation==='recurring') {
      const current=budget.recurring.find(item=>item.id===target);
      const locked=current&&budget.entries.some(entry=>entry.series===current.id);
      title=current?'Modifier la récurrence':'Ajouter une dépense récurrente';
      fields=text('title','Libellé',current?.title)+'<div class="field-line">'+number('amount','Montant',current?.amount)+
        this.category(current?.category)+'</div>'+
        (locked?hidden('start',current.start)+hidden('frequency',current.frequency)+
          '<p class="small-copy">'+frequencies[current.frequency]+' depuis le '+time(current.start)+'</p>':
          '<div class="field-line">'+select('frequency','Rythme',frequencies,current?.frequency??1)+
            date('start','Première échéance',current?.start??chooseDate)+'</div>')+
        date('end','Date de fin (facultative)',current?.end,false);
    } else if(operation==='settle') {
      const rule=budget.recurring.find(item=>item.id===target);
      if(!rule) return;
      title='Pointer une échéance';
      fields='<p class="muted">'+e(rule.title)+' · Échéance du '+time(due)+'</p>'+
        '<div class="field-line">'+date('on','Date du paiement',due)+number('amount','Montant réglé',rule.amount)+'</div>';
    } else if(operation==='simulate') {
      title='Simuler un achat';
      fields=date('on','Date de l’achat',chooseDate)+'<div class="budget-splits">'+budget.envelopes.filter(item=>item.month===this.month)
        .map((item,index)=>number('part-'+index,item.category,null,false)).join('')+'</div>';
      submit='Simuler';
    } else return;
    this.formSource=this.source;
    this.show('budget-form',title,'<form data-form="budget-form">'+hidden('operation',operation)+hidden('id',target)+
      hidden('month',this.month)+hidden('due',due)+fields+actions(submit));
  }

  async submit(form,node) {
    const submit=node.querySelector('button[type="submit"]');
    if(submit.disabled) return;
    const current=this.source,origin=this.formSource;
    if(!origin||current.path!==origin.path||current.key!==origin.key||current.rev!==origin.rev||current.text!==origin.text||
      current.blocked||!current.budget) throw new Error('Le budget a changé. Rouvre le formulaire.');
    const operation=form.get('operation');
    if(operation==='simulate') {
      this.simulation=simulateMonth(current.budget,this.month,form);
      this.close();
      this.paint();
      return;
    }
    const next=reviseBudget(current.budget,operation,form,{makeId:()=>crypto.randomUUID()});
    submit.disabled=true;
    try {
      if(next!==current.budget) await this.save(current,next);
      this.close();
      const on=form.get('on');
      if(['entry','settle'].includes(operation) && typeof on==='string' && this.shell?.isConnected) this.changeMonth(on.slice(0,7));
    } finally {submit.disabled=false;}
  }
}
