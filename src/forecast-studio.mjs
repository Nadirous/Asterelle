import { dayKey, escapeHtml as e } from './model.mjs';
import { icon } from './icons.mjs';
import { assumptions, confidence, criterion, hypothesis, option, projection, rankedOptions, readForecast, risk, schedule, taskEstimate, variations } from './forecasts.mjs';
import './forecast-studio.css';

const tabs={assumptions:'Hypothèses',projection:'Scénarios',tasks:'Délais et jalons',risks:'Risques',options:'Décision'};
const labels={assumptions:'Hypothèse',tasks:'Jalon',risks:'Risque',criteria:'Critère',options:'Option'};
const number=new Intl.NumberFormat('fr',{maximumFractionDigits:2});
const money=new Intl.NumberFormat('fr',{style:'currency',currency:'EUR',maximumFractionDigits:2});
const n=value=>number.format(value);
const action=(kind,label,id='',style='button')=>'<button type="button" class="'+style+'" data-forecast="'+kind+'" data-id="'+e(id)+'">'+e(label)+'</button>';
const input=(key,label,value='',attrs='')=>'<label class="field">'+e(label)+'<input name="'+e(key)+'" value="'+e(value)+'" '+attrs+'></label>';
const num=(key,label,value,min=0,max=1e9,step='any')=>input(key,label,value,'type="number" step="'+step+'" min="'+min+'" max="'+max+'" required');
const area=(key,label,value='',max=400)=>'<label class="field">'+e(label)+'<textarea name="'+key+'" required maxlength="'+max+'" rows="3">'+e(value)+'</textarea></label>';
const select=(key,label,rows,selected)=>'<label class="field">'+e(label)+'<select name="'+key+'" aria-label="'+e(label)+'">'+
  Object.entries(rows).map(([id,title])=>'<option value="'+e(id)+'"'+(id===selected?' selected':'')+'>'+e(title)+'</option>').join('')+'</select></label>';
const empty=message=>'<p class="small-copy">'+e(message)+'</p>';
const card=(title,body)=>'<section class="card section-stack"><h2>'+e(title)+'</h2>'+body+'</section>';
const edit=(type,row)=>action(type,'Modifier '+row.name,row.id,'text-button');

function table(headers,rows) {
  return '<div class="forecast-table"><table><thead><tr>'+headers.map(title=>'<th scope="col">'+e(title)+'</th>').join('')+
    '</tr></thead><tbody>'+rows.map(row=>'<tr><th scope="row">'+row[0]+'</th>'+row.slice(1).map(cell=>'<td>'+cell+'</td>').join('')+'</tr>').join('')+'</tbody></table></div>';
}

export class ForecastStudio {
  constructor({root,modal,show,close,notify,save}) {
    Object.assign(this,{root,modal,show,close,notify,save});
    root.addEventListener('click',event=>{
      const button=event.target.closest('button[data-forecast]');
      if(!button||!this.scope?.panel.contains(button)) return;
      const {forecast:kind,id}=button.dataset;
      if(kind==='tab') this.showTab(this.scope,id);
      else this.editor(this.scope,kind,id);
    });
    root.addEventListener('input',event=>{
      if(!this.scope?.panel.contains(event.target)||!event.target.closest('.forecast-simulator')) return;
      this.schedule(this.scope);
    });
    modal.addEventListener('submit',event=>{
      if(!event.target.matches('[data-forecast-editor]')) return;
      event.preventDefault();
      void this.submit(event.target).catch(error=>this.notify(error.message));
    });
  }

  current(scope) {return this.scope===scope&&!!scope?.panel.isConnected;}

  render(project,source) {
    const key=JSON.stringify([source.key,source.path]);
    if(this.current(this.scope)&&this.scope.key===key&&this.scope.source.rev===source.rev&&
      this.scope.source.text===source.text&&this.scope.source.blocked===source.blocked) return;
    if(this.scope?.key!==key) this.tab='assumptions';
    const back='<button class="text-button project-back" data-action="open-project" data-value="'+e(project.path)+'">'+icon('chevron')+' Revenir au projet</button>';
    let book;
    try {book=readForecast(source.text);} catch(error) {
      this.root.innerHTML='<section class="forecast-studio">'+back+'<h1>Prévisions du projet</h1><p role="alert">'+e(error.message)+'</p>'+
        '<button class="button" data-note="'+e(source.path)+'">Ouvrir la note</button></section>';
      return;
    }
    this.root.innerHTML='<section class="forecast-studio">'+back+'<header class="asset-header"><div><h1>Prévisions du projet</h1><p>'+e(project.title)+'</p></div></header>'+
      (source.blocked?'<p role="alert">La note contient un brouillon non enregistré.</p>':'')+
      '<nav class="game-test-nav" aria-label="Outils de prévision">'+Object.entries(tabs).map(([id,title])=>
        '<button class="button" type="button" data-forecast="tab" data-id="'+id+'" aria-pressed="false">'+e(title)+'</button>').join('')+'</nav>'+
      '<div class="forecast-content"></div></section>';
    this.scope={key,project,source,book,panel:this.root.querySelector('.forecast-studio')};
    this.showTab(this.scope,this.tab);
  }

  showTab(scope,id) {
    this.tab=id;
    for(const button of scope.panel.querySelectorAll('[data-forecast=tab]')) button.setAttribute('aria-pressed',String(button.dataset.id===id));
    const content=scope.panel.querySelector('.forecast-content'),{book}=scope;
    if(id==='assumptions') content.innerHTML=card('Hypothèses du projet',action('assumptions','Ajouter une hypothèse','','button primary')+
      (book.assumptions.length?table(['Hypothèse','Référence','Confiance',...Object.values(variations),''],book.assumptions.map(row=>
        [e(row.name),e(row.date+' · '+row.source),e(confidence[row.confidence]),...Object.keys(variations).map(key=>n(row.values[key])),edit('assumptions',row)])):
        empty('Note les chiffres de départ, leur source et la date à laquelle tu les as relevés.')));
    if(id==='projection') {
      const outcomes=projection(book);
      content.innerHTML=card('Comparer trois scénarios',action('projection','Relier les hypothèses','','button primary')+
        (outcomes.length?table(['Scénario','Quantité','Délai (jours)','Recettes','Coûts','Marge'],
          outcomes.map(row=>[e(row.label),n(row.quantity),n(row.days),money.format(row.revenue),money.format(row.expense),money.format(row.margin)])):
          empty('Relie tes hypothèses de quantité, prix, coûts et délai pour obtenir les trois résultats.')));
    }
    if(id==='risks') {
      const ordered=[...book.risks].sort((a,b)=>b.probability*b.impact-a.probability*a.impact);
      content.innerHTML=card('Risques du projet',action('risks','Ajouter un risque','','button primary')+(ordered.length?
        table(['Risque','Probabilité / 5','Impact / 5','Priorité / 25','Effet attendu','Action prévue',''],
          ordered.map(row=>[e(row.name),n(row.probability),n(row.impact),n(row.probability*row.impact),e(row.consequence),e(row.response),edit('risks',row)])):
        empty('Indique ce qui peut arriver, sa probabilité et la réponse à préparer.')));
    }
    if(id==='options') {
      const headers=['Option',...book.criteria.map(row=>row.name+' × '+n(row.weight)),'Résultat pondéré',''];
      const rows=rankedOptions(book).map(row=>[e(row.name),...book.criteria.map(item=>Object.hasOwn(row.scores,item.id)?n(row.scores[item.id]):'À noter'),
        row.rating!==null?n(row.rating)+' / 10':'À compléter',edit('options',row)]);
      content.innerHTML=card('Comparer des options','<div class="field-line">'+action('criteria','Ajouter un critère','','button')+
        action('options','Ajouter une option','','button primary')+'</div>'+
        (book.criteria.length?'<ul class="forecast-criteria">'+book.criteria.map(row=>'<li>'+e(row.name)+' · '+n(row.weight)+' '+edit('criteria',row)+'</li>').join('')+'</ul>':'')+
        (rows.length?table(headers,rows):empty('Crée tes critères, attribue-leur un poids et note chaque option sur 10.')));
    }
    if(id==='tasks') {
      content.innerHTML=card('Jalons et dépendances',action('tasks','Ajouter un jalon','','button primary')+
        (book.tasks.length?'<div class="field-line forecast-simulator">'+
          select('delay-task','Jalon retardé',{'':'Aucun',...Object.fromEntries(book.tasks.map(row=>[row.id,row.name]))},'')+
          num('delay-days','Retard à simuler (jours)',0,0,5000)+'</div><div class="forecast-schedule" aria-live="polite"></div>':
          empty('Ajoute un jalon avec ses trois estimations et les étapes qui doivent le précéder.')));
      this.schedule(scope);
    }
    if(scope.source.blocked) for(const edit of content.querySelectorAll('button[data-forecast]')) edit.disabled=true;
  }

  schedule(scope) {
    const form=scope.panel.querySelector('.forecast-simulator');
    if(!form) return;
    const {book}=scope,target=scope.panel.querySelector('.forecast-schedule');
    const chosen=form.querySelector('[name=delay-task]').value;
    const days=Math.max(0,Math.min(5000,Number(form.querySelector('[name=delay-days]').value)||0));
    const baseline=schedule(book.tasks);
    const simulated=schedule(book.tasks,{id:chosen,days});
    const look=new Map(simulated.rows.map(row=>[row.id,row]));
    const index=new Map(book.tasks.map(row=>[row.id,row]));
    const chart='<ul class="forecast-bars" aria-label="Chronologie des jalons">'+baseline.rows.map(row=>{
      const read=look.get(row.id);
      const maximum=Math.max(1,simulated.end);
      return '<li><span>'+e(row.name)+'</span><div aria-label="'+e('Du jour '+n(read.start)+' au jour '+n(read.end))+'"><i'+
        (read.critical?' class="critical"':'')+' style="--start:'+read.start/maximum*100+'%;--span:'+read.length/maximum*100+'%"></i></div></li>';
    }).join('')+'</ul>';
    target.innerHTML='<p><strong>'+n(baseline.end)+' jours</strong> prévus'+(chosen?' · '+n(simulated.end)+' jours avec le retard':'')+'</p>'+
      table(['Jalon','Prérequis','Durée estimée','Fin prévue','Fin simulée','État',''],baseline.rows.map(row=>{
        const current=look.get(row.id),waiting=row.deps.some(id=>!index.get(id)?.done);
        return [e(row.name),e(row.deps.map(id=>index.get(id).name).join(', ')||'Aucun'),n(row.length)+' j',
          'J+'+n(row.end),'J+'+n(current.end),e(row.done?'Terminé':waiting?'Bloqué par un prérequis':current.critical?'Chemin critique':'À faire'),edit('tasks',row)];
      }))+chart;
  }

  editor(scope,kind,id) {
    if(!this.current(scope)||scope.source.blocked||this.busy) return;
    const {book}=scope;
    const row=(book[kind]?.find?.(item=>item.id===id))||{};
    const title=kind==='projection'?'Relier les hypothèses':(row.id?'Modifier':'Ajouter')+' · '+labels[kind];
    this.editing={scope,kind,row,rev:scope.source.rev};
    const name=kind==='projection'?'':input('name','Nom',row.name,'maxlength="90" required');
    let body;
    if(kind==='assumptions') body=input('date','Date de référence',row.date||dayKey(),'type="date" required')+
      select('confidence','Niveau de confiance',confidence,row.confidence||'low')+area('source','Source ou raisonnement',row.source)+
      '<div class="forecast-columns">'+Object.entries(variations).map(([id,label])=>num(id,label,row.values?.[id]??0)).join('')+'</div>';
    if(kind==='projection') {
      const choices={'':'Choisir…',...Object.fromEntries(book.assumptions.map(item=>[item.id,item.name]))};
      body=Object.entries(assumptions).map(([key,label])=>select(key,label,choices,book.projection[key]||'')).join('');
    }
    if(kind==='risks') body='<div class="forecast-columns">'+num('probability','Probabilité (1 à 5)',row.probability??3,1,5,1)+
      num('impact','Impact (1 à 5)',row.impact??3,1,5,1)+'</div>'+area('consequence','Effet attendu',row.consequence,350)+area('response','Action prévue',row.response,350);
    if(kind==='tasks') body='<div class="forecast-columns">'+[['best','Favorable'],['usual','Habituelle'],['worst','Défavorable']].map(([key,label])=>
      num(key,label+' (jours)',row[key]??1,0,5000)).join('')+'</div><fieldset class="forecast-deps"><legend>Étapes à terminer avant ce jalon</legend>'+
      (book.tasks.filter(item=>item.id!==row.id).map(item=>'<label><input type="checkbox" name="deps" value="'+e(item.id)+'"'+
        (row.deps?.includes(item.id)?' checked':'')+'> '+e(item.name)+'</label>').join('')||empty('Aucun autre jalon.'))+'</fieldset>'+
      '<label class="scene-check"><input type="checkbox" name="done"'+(row.done?' checked':'')+'> Jalon terminé</label>';
    if(kind==='criteria') body=num('weight','Poids du critère',row.weight??1,1,100,1);
    if(kind==='options') body=book.criteria.map(item=>input('score-'+item.id,item.name+' / 10',row.scores?.[item.id]??'',
      'type="number" min="0" max="10" step=".1"')).join('')||empty('Ajoute d’abord des critères pour attribuer des notes.');
    this.show('forecast-editor',title,'<form class="section-stack" data-forecast-editor>'+name+body+
      '<div class="dialog-actions"><button class="button primary" type="submit">Enregistrer</button></div></form>');
  }

  async submit(form) {
    const edit=this.editing;
    if(!edit||!this.current(edit.scope)||edit.scope.source.rev!==edit.rev||edit.scope.source.blocked||this.busy) throw new Error('Rouvre la fiche du projet actif.');
    const {scope,kind,row}=edit,book={...scope.book};
    const data=new FormData(form),fields={...Object.fromEntries(data),id:row.id||crypto.randomUUID()};
    if(kind==='projection') {
      if(Object.keys(assumptions).some(key=>!book.assumptions.some(item=>item.id===fields[key]))) throw new Error('Choisis une hypothèse pour chaque paramètre.');
      book.projection=Object.fromEntries(Object.keys(assumptions).map(key=>[key,fields[key]]));
    } else {
      if(!row.id&&book[kind].length>=100) throw new Error('Le carnet contient déjà cent éléments de ce type.');
      const serializers={assumptions:hypothesis,risks:risk,tasks:taskEstimate,criteria:criterion,options:option};
      const current=serializers[kind]({...fields,values:fields,deps:data.getAll('deps'),
        scores:Object.fromEntries(book.criteria.map(item=>[item.id,fields['score-'+item.id]]))},book.criteria);
      book[kind]=row.id?book[kind].map(item=>item.id===row.id?current:item):[...book[kind],current];
    }
    this.busy=true;
    try {
      await this.save(scope.source,book);
      if(this.editing===edit&&form.isConnected) this.close();
      this.notify('Prévisions enregistrées.');
    } finally {this.busy=false;}
  }
}
