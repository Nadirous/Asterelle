import { dayKey, escapeHtml as e } from './model.mjs';
import { currencyOptions, showMoney } from './budget.mjs';
import { adminEntry, adminFields, adminList, allocateAnnual, availableEntries, bankDate, bankRows, currencyGroups,
  financeData, linkBank, splitBank, valueCents } from './finance.mjs';

const initialTabs={reserve:'Réserve annuelle',fx:'Plusieurs monnaies',bank:'Relevés de compte'};
const tabs={...initialTabs,...Object.fromEntries(Object.entries(adminFields).map(([key,row])=>[key,row.title]))};
const states={todo:'À faire',going:'En cours',done:'Terminé'};
const button=(caption,action,id='')=>'<button class="button" type="button" data-finance="'+action+'" data-id="'+e(id)+'">'+e(caption)+'</button>';
const field=(label,inside)=>'<label class="field">'+e(label)+inside+'</label>';
const input=(label,key,value='',type='text',attributes='')=>field(label,'<input type="'+type+'" name="'+key+'" value="'+e(value)+'" '+attributes+'>');
const area=(label,key,value='',attributes='')=>field(label,'<textarea rows="4" name="'+key+'" aria-label="'+e(label)+'" '+attributes+'>'+e(value)+'</textarea>');
const select=(label,key,options,current)=>field(label,'<select aria-label="'+e(label)+'" name="'+key+'">'+Object.entries(options).map(([id,title])=>
  '<option value="'+e(id)+'"'+(current===id?' selected':'')+'>'+e(title)+'</option>').join('')+'</select>');
const string=value=>String(value??'').trim();
const date=dayKey;
const display=value=>(value/100).toFixed(2);

export class FinanceStudio {
  constructor(studio,{exportReport,openLink}) {Object.assign(this,{studio,exportReport,openLink});this.tab='reserve';this.query='';}

  open() {
    const {studio}=this;
    if(!studio.source?.budget) return;
    this.source=studio.source;this.data=financeData(this.source.budget.finance);
    studio.show('finance','Banque et administration','<div class="section-stack" data-finance-studio></div>',false);
    this.root=document.querySelector('[data-finance-studio]');
    this.root.addEventListener('click',event=>{
      const target=event.target.closest('button[data-finance]');
      if(target) void this.action(target.dataset.finance,target.dataset.id).catch(error=>this.status(error.message));
    });
    this.root.addEventListener('input',event=>{
      if(event.target.name==='find') {this.query=event.target.value;this.list();}
    });
    this.paint();
  }

  paint() {
    const {tab}=this;
    const actions={reserve:'Préparer une réserve',fx:'Ajouter un montant en devise',bank:'Importer des transactions',...Object.fromEntries(Object.entries(adminFields).map(([id,row])=>[id,row.add]))};
    this.root.innerHTML='<nav class="field-line" aria-label="Banque et administration">'+Object.entries(tabs).map(([id,label])=>
      '<button class="button" type="button" data-finance="tab" data-id="'+id+'" aria-pressed="'+(tab===id)+'">'+e(label)+'</button>').join('')+'</nav>'+ 
      '<div class="field-line">'+input('Chercher dans cette rubrique','find',this.query,'search')+(!this.source.blocked?button(actions[tab],'edit'):'')+'</div>'+ 
      '<div class="section-stack" data-finance-list></div><p data-finance-status class="small-copy" role="status"></p>';
    this.list();
  }

  get currency() {return this.source.budget.currency;}
  money(value,code=this.currency) {return e(showMoney(value,code));}
  status(value) {this.root?.querySelector('[data-finance-status]')?.replaceChildren(value);}

  list() {
    const {tab}=this,filter=this.query.trim().toLocaleLowerCase('fr');
    const rows=this.data[tab].filter(row=>Object.values(row).filter(value=>typeof value==='string').join(' ').toLocaleLowerCase('fr').includes(filter));
    if(['deadlines','contracts','bank'].includes(tab)) rows.sort((a,b)=>a.day.localeCompare(b.day)||a.title.localeCompare(b.title,'fr'));
    const host=this.root.querySelector('[data-finance-list]');
    if(!rows.length) {host.innerHTML='<p class="small-copy">Aucune fiche à afficher.</p>';return;}
    const extra=tab==='fx'?'<div class="forecast-table"><table><caption>Totaux par devise</caption><thead><tr><th>Devise</th><th>Montant d’origine</th><th>Converti en '+e(this.currency)+'</th></tr></thead><tbody>'+ 
      currencyGroups(rows).map(row=>'<tr><th scope="row">'+e(row.currency)+'</th><td>'+this.money(row.original,row.currency)+'</td><td>'+this.money(row.converted)+'</td></tr>').join('')+'</tbody></table></div>':'';
    host.innerHTML=extra+rows.map(row=>this.row(row,tab)).join('');
  }

  row(row,tab) {
    let body='';
    if(tab==='reserve') {
      let rows=[];
      try {rows=allocateAnnual(row);} catch { /* L’éditeur permet de corriger les dates. */ }
      body='<p>Échéance '+e(row.end)+' · À mettre de côté '+this.money(row.amount-row.saved)+' sur '+this.money(row.amount)+'</p><ol>'+ 
        rows.map(item=>'<li>'+e(item.month)+' · '+this.money(item.amount)+'</li>').join('')+'</ol>';
    }
    if(tab==='fx') body='<p>'+this.money(row.amount,row.currency)+' · '+this.money(Math.round(row.amount*row.rate))+' · '+e(row.day)+'</p>'+ 
      '<p>Taux saisi · 1 '+e(row.currency)+' = '+row.rate+' '+e(this.currency)+'</p>';
    if(tab==='bank') {
      const links=this.source.budget.entries.filter(item=>row.links.includes(item.id));
      const reconciled=links.length&&links.reduce((sum,item)=>sum+item.amount,0)===Math.abs(row.amount);
      body='<p>'+e(row.day)+' · '+this.money(row.amount)+' · '+(reconciled?'Rapproché':links.length?'Rapprochement à revoir':'À rapprocher')+'</p>'+ 
        (links.length?'<ul>'+links.map(item=>'<li>'+e(item.title)+' · '+this.money(item.amount)+'</li>').join('')+'</ul>':'')+
        (row.parts.length?'<h4>Montants répartis</h4><ul>'+row.parts.map(item=>'<li>'+e(item.category)+(item.project?' · '+e(item.project):'')+' · '+this.money(item.amount)+'</li>').join('')+'</ul>':'')+
        (!this.source.blocked?'<div class="field-line">'+button('Rapprocher avec les mouvements','match',row.id)+button('Répartir la transaction','split',row.id)+'</div>':'');
    }
    if(Object.hasOwn(adminFields,tab)) {
      body='<dl>'+Object.entries(adminFields[tab].fields).filter(([key])=>key!=='title'&&key!=='pieces').map(([key,label])=>
        '<dt>'+e(label)+'</dt><dd>'+this.adminValue(key,row[key])+'</dd>').join('')+'</dl>';
      if(tab==='cases') {
        const pieces=adminList(row.pieces);
        body+='<p>'+row.done.length+' pièces prêtes sur '+pieces.length+'</p><ul>'+pieces.map((piece,index)=>'<li>'+ 
          (this.source.blocked?e(piece):button((row.done.includes(piece)?'✓ ':'○ ')+piece,'piece',row.id+'|'+index))+'</li>').join('')+'</ul>';
      }
      if(tab==='profiles') body+=button('Exporter les coordonnées','profile-export',row.id);
    }
    return '<details class="finance-entry"'+(this.active===row.id?' open':'')+'><summary>'+e(row.title)+'</summary>'+body+
      (!this.source.blocked&&tab!=='bank'?button('Modifier '+row.title,'edit',row.id):'')+'</details>';
  }

  adminValue(key,value) {
    if(key==='status') return states[value];
    if(key==='source'&&/^https:\/\/[^\s]+$/i.test(value)) return button('Ouvrir le lien','open-link',value);
    if(key==='source'&&/^[^|\r\n\\]+\.md$/i.test(value)) return '<button class="text-button" type="button" data-note="'+e(value)+'">'+e(value)+'</button>';
    return e(value);
  }

  form(title,body,caption,onSubmit,remove=false) {
    this.studio.show('finance-form',title,'<form class="section-stack" data-finance-form>'+body+
      '<p data-finance-status class="small-copy" role="status"></p><div class="dialog-actions">'+button('Retour au dossier','back')+
      (remove?'<button name="remove" type="submit" class="button ghost" formnovalidate>Retirer cette fiche</button>':'')+
      '<button type="submit" class="button primary">'+e(caption)+'</button></div></form>');
    const form=this.root=document.querySelector('[data-finance-form]');
    form.querySelector('[data-finance=back]').addEventListener('click',()=>this.open());
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      if(this.pending) return;
      const submit=event.submitter;
      submit.disabled=true;
      try {await onSubmit(new FormData(form),submit.name==='remove',form);}
      catch(error) {if(form.isConnected) this.status(error.message);}
      finally {submit.disabled=false;}
    });
    return form;
  }

  async save(data,after=()=>this.open()) {
    const {source,studio,root}=this;
    if(this.pending) return;
    if(studio.source.key!==source.key||studio.source.path!==source.path||studio.source.rev!==source.rev||studio.source.blocked)
      throw new Error('Le budget a changé. Rouvre la fiche.');
    this.pending=true;
    try {
      await studio.save(source,{...source.budget,finance:data});
      if(root?.isConnected) {
        this.source=studio.source;this.data=financeData(studio.source.budget.finance);
        after();
      }
    } finally {this.pending=false;}
  }

  async set(tab,id,item) {
    const rows=this.data[tab];
    if(item&&!id&&rows.length>=300) throw new Error('La rubrique contient déjà 300 fiches.');
    this.active=item?.id;
    await this.save({...this.data,[tab]:id?rows.flatMap(row=>row.id===id?(item?[item]:[]):[row]):[...rows,item]});
  }

  reserve(row) {
    this.form('Préparer une réserve annuelle',input('Échéance ou dépense','title',row?.title,'text','maxlength="180" required')+
      '<div class="field-line">'+input('Montant à couvrir','amount',row?display(row.amount):'','text','required inputmode="decimal"')+
      input('Déjà réservé','saved',row?display(row.saved):'0','text','required inputmode="decimal"')+'</div>'+ 
      '<div class="field-line">'+input('Premier mois','start',row?.start||date().slice(0,7),'month','required')+
      input('Dernier mois','end',row?.end||date().slice(0,7),'month','required')+'</div>',
      'Enregistrer la réserve',async(form,remove)=>{
        if(remove) {await this.set('reserve',row.id,null);return;}
        const title=string(form.get('title')),amount=valueCents(form.get('amount')),saved=valueCents(form.get('saved'));
        if(!title||!amount||saved>amount) throw new Error('Vérifie le montant et la réserve déjà disponible.');
        const next={id:row?.id||crypto.randomUUID(),title,amount,saved,start:string(form.get('start')),end:string(form.get('end'))};
        allocateAnnual(next);
        await this.set('reserve',row?.id,next);
      },!!row);
  }

  fx(row) {
    this.form('Montant en devise',input('Libellé','title',row?.title,'text','maxlength="180" required')+
      '<div class="field-line">'+input('Montant en devise','amount',row?display(row.amount):'','text','inputmode="decimal" required')+
      select('Devise du montant','currency',currencyOptions,row?.currency||'USD')+'</div>'+ 
      input('Taux vers '+this.currency,'rate',row?.rate||1,'number','min="0.000001" max="10000" step="0.000001" required')+
      input('Date du taux','day',row?.day||date(),'date','required'),
      'Enregistrer le montant',async(form,remove)=>{
        if(remove) {await this.set('fx',row.id,null);return;}
        const title=string(form.get('title')),currency=string(form.get('currency')),amount=valueCents(form.get('amount'),{signed:true}),rate=Number(form.get('rate'));
        if(!title||!Object.hasOwn(currencyOptions,currency)||rate<.000001||rate>10000||!Number.isFinite(rate)) throw new Error('Vérifie la devise et son taux.');
        await this.set('fx',row?.id,{id:row?.id||crypto.randomUUID(),title,amount,currency,rate,day:bankDate(form.get('day'))});
      },!!row);
  }

  bank() {
    let prepared=null;
    this.form('Importer un relevé CSV',field('Fichier CSV ou TSV','<input type="file" name="file" accept=".csv,.tsv,.txt,text/csv,text/tab-separated-values">')+
      area('Ou colle le relevé','table','','maxlength="2000000"')+'<div class="field-line">'+
      input('Colonne de la date','day',1,'number','min="1" max="61" required')+input('Colonne du libellé','title',2,'number','min="1" max="61" required')+
      input('Colonne du montant signé','amount',3,'number','min="1" max="61" required')+'</div>'+ 
      select('Séparateur','delimiter',{auto:'Détecter automatiquement',semicolon:'Point-virgule',comma:'Virgule',tab:'Tabulation'},'auto')+
      '<label><input name="skip" type="checkbox" checked> Le fichier commence par les noms de colonnes</label><div data-bank-preview></div>',
      'Contrôler le relevé',async(form,_remove,node)=>{
        const view=node.querySelector('[data-bank-preview]'),control=node.querySelector('button.primary');
        if(prepared) {
          if(this.data.bank.length+prepared.entries.length>2000) throw new Error('Le journal contient déjà trop de transactions.');
          await this.save({...this.data,bank:[...this.data.bank,...prepared.entries]});return;
        }
        const file=form.get('file'),typed=string(form.get('table'));
        if(file?.size>2_000_000||(file?.size&&typed)) throw new Error('Choisis un fichier de moins de 2 Mo ou le texte collé.');
        const source=file?.size?await file.text():typed;
        const found=bankRows(source,{...Object.fromEntries(form),skip:form.get('skip')==='on'},this.data.bank,()=>crypto.randomUUID());
        view.innerHTML='<p>'+found.entries.length+' transactions nouvelles · '+found.duplicates+' doublons</p><ul>'+found.entries.slice(0,8).map(row=>
          '<li>'+e(row.day)+' · '+e(row.title)+' · '+this.money(row.amount)+'</li>').join('')+'</ul>';
        if(found.entries.length) {prepared=found;control.textContent='Valider l’import';}
      }).addEventListener('input',event=>{
        const node=event.currentTarget;
        prepared=null;node.querySelector('[data-bank-preview]').replaceChildren();node.querySelector('button.primary').textContent='Contrôler le relevé';
      });
  }

  reconcile(row) {
    const choices=availableEntries(this.data.bank,row,this.source.budget.entries);
    this.form('Rapprocher une transaction','<p>'+e(row.title)+' · '+this.money(row.amount)+'</p>'+ 
      choices.map(item=>'<label class="field-line"><input type="checkbox" name="entry" value="'+e(item.id)+'"'+(row.links.includes(item.id)?' checked':'')+'>'+ 
        '<span>'+e(item.title)+' · '+e(item.on)+' · '+this.money(item.amount)+'</span></label>').join(''),
      'Enregistrer le rapprochement',form=>this.set('bank',row.id,linkBank(this.data.bank,row,this.source.budget.entries,form.getAll('entry'))));
  }

  split(row) {
    this.form('Fractionner la transaction','<p>'+e(row.title)+' · '+this.money(row.amount)+'</p>'+ 
      area('Catégorie | Projet facultatif | Montant','parts',row.parts.map(item=>item.category+' | '+(item.project||'')+' | '+display(item.amount)).join('\n'),'maxlength="3500"')+
      '<p class="small-copy">Une ligne par part. Le total doit correspondre au montant du relevé.</p>',
      'Enregistrer la répartition',form=>this.set('bank',row.id,splitBank(row,form.get('parts'))));
  }

  admin(tab,row) {
    const schema=adminFields[tab];
    const content=Object.entries(schema.fields).map(([key,label])=>{
      if(['day','end'].includes(key)) return input(label,key,row?.[key]||date(),'date','required');
      if(key==='status') return select(label,key,states,row?.[key]||'todo');
      if(['source','body','address','parties','pieces'].includes(key)) return area(label,key,row?.[key],'maxlength="3500" required');
      return input(label,key,row?.[key],key==='email'?'email':'text','maxlength="220" required');
    }).join('');
    this.form(row?'Modifier la fiche':schema.add,content,'Enregistrer la fiche',async(form,remove)=>{
      const field=remove?null:adminEntry(tab,{...row,...Object.fromEntries(form)},row?.id||crypto.randomUUID());
      await this.set(tab,row?.id,field);
    },!!row);
  }

  async action(action,id) {
    if(action==='tab'&&Object.hasOwn(tabs,id)) {this.tab=id;this.query='';this.paint();return;}
    if(action==='open-link') {await this.openLink(id);return;}
    const [identifier,index]=id.split('|'),row=this.data[this.tab].find(item=>item.id===identifier);
    if(action==='profile-export'&&row) {
      const fields=Object.entries(adminFields.profiles.fields).filter(([key])=>key!=='title');
      await this.exportReport(row.title,'# '+row.title+'\n\n'+fields.map(([id,label])=>label+' · '+row[id]).join('\n\n')+'\n');return;
    }
    if(this.source.blocked||this.pending) return;
    if(action==='edit') {
      if(this.tab==='reserve') this.reserve(row);
      else if(this.tab==='fx') this.fx(row);
      else if(this.tab==='bank') this.bank();
      else this.admin(this.tab,row);
    }
    if(action==='match'&&row) this.reconcile(row);
    if(action==='split'&&row) this.split(row);
    if(action==='piece'&&row) {
      const piece=adminList(row.pieces)[Number(index)];
      if(piece) await this.set('cases',row.id,{...row,done:row.done.includes(piece)?row.done.filter(item=>item!==piece):[...row.done,piece]});
    }
  }
}
