import { dayKey, escapeHtml as e, titleOf } from './model.mjs';
import { channelsReport, listLines, money, newVentureEntry, quoteText, quoteTotal, rate, updateStageNames, ventureData, ventureGroups, ventureTools } from './venture.mjs';

const button=(caption,action,value='',style='button')=>'<button class="'+style+'" type="button" data-venture="'+action+'" data-value="'+e(value)+'">'+e(caption)+'</button>';
const action=(caption,value)=>'<button class="button primary" type="submit" value="'+e(value||'')+'">'+e(caption)+'</button>';
const control=(key,label,type,attributes='')=>'<input type="'+type+'" name="'+key+'" aria-label="'+e(label)+'" '+attributes+'>';
const field=(label,content)=>'<label class="field">'+e(label)+content+'</label>';
const distinct=values=>[...new Set(values)];
const orderByDay=new Set(['invitations','interviews','phases','cohorts','prices','deals','campaigns']);
const groupKey={problems:'segment',values:'segment',suppliers:'title',products:'title',canvas:'part',campaigns:'day'};
const baseKey={test:'problems',launch:'phases',sales:'contacts',market:'campaigns'};
const note=(path,label)=>'<button type="button" class="text-button" data-note="'+e(path)+'">'+e(label)+'</button>';
const titleText=(row,tool)=>tool==='products'?row.variant:row.title;
const textarea=(key,value,max,label)=>'<textarea rows="3" name="'+key+'" aria-label="'+e(label)+'" maxlength="'+max+'">'+e(value)+'</textarea>';

export class VentureStudio {
  constructor(studio,{exportReport}) {this.studio=studio;this.exportReport=exportReport;this.group='test';this.tool=baseKey.test;this.query='';}

  open() {
    const {studio}=this;
    if(!studio.source?.book) return;
    this.source=studio.source;this.data=ventureData(this.source.book.venture);
    studio.show('venture','Développer mon activité','<div class="section-stack" data-venture-studio></div>',false);
    this.root=document.querySelector('[data-venture-studio]');
    this.root.addEventListener('click',event=>{
      const target=event.target.closest('button[data-venture]');
      if(target) void this.action(target.dataset.venture,target.dataset.value).catch(error=>this.status(error.message));
    });
    this.root.addEventListener('input',event=>{
      if(event.target.name==='venture-search') {this.query=event.target.value;this.list();}
    });
    this.render();
  }

  render() {
    const selector=(map,kind,selected)=>Object.entries(map).map(([id,title])=>'<button class="button" type="button" data-venture="'+kind+
      '" data-value="'+id+'" aria-pressed="'+(id===selected)+'">'+e(title)+'</button>').join('');
    this.root.innerHTML='<nav class="field-line" aria-label="Activité">'+selector(ventureGroups,'group',this.group)+'</nav>'+ 
      '<nav class="field-line" aria-label="Outils de cette rubrique">'+selector(Object.fromEntries(Object.entries(ventureTools).filter(([,tool])=>
        tool.group===this.group).map(([id,tool])=>[id,tool.title])),'tool',this.tool)+'</nav>'+ 
      '<div class="field-line">'+field('Chercher dans cette rubrique',control('venture-search','Chercher dans cette rubrique','search',
        'value="'+e(this.query)+'"'))+(!this.source.blocked?button(ventureTools[this.tool].add,'edit','','button primary'):'')+
      (this.tool==='deals'&&!this.source.blocked?button('Personnaliser les étapes','stages'):'')+'</div><div class="section-stack" data-venture-list></div>'+ 
      '<p class="small-copy" data-venture-status role="status"></p>';
    this.list();
  }

  list() {
    const tool=this.tool,query=this.query.trim().toLocaleLowerCase('fr');
    const rows=this.data[tool].filter(row=>Object.values(row).filter(value=>typeof value==='string').join(' ').toLocaleLowerCase('fr').includes(query));
    if(orderByDay.has(tool)) rows.sort((a,b)=>a.day.localeCompare(b.day)||a.title.localeCompare(b.title,'fr'));
    const host=this.root.querySelector('[data-venture-list]');
    if(tool==='deals') {host.innerHTML=this.pipeline(rows);return;}
    if(!rows.length) {host.innerHTML='<p class="small-copy">Aucune fiche à afficher.</p>';return;}
    let summary='';
    if(tool==='cohorts') summary=this.cohorts(rows);
    if(tool==='funnels') summary=this.funnels(rows);
    const key=groupKey[tool];
    const grouped=key?distinct(rows.map(row=>row[key])).map(value=>{
      const entries=rows.filter(row=>row[key]===value),caption=ventureTools[tool].fields[key].options?.[value]||value;
      return '<section class="venture-group"><h3>'+e(caption)+'</h3>'+ 
        (tool==='suppliers'&&distinct(entries.map(row=>row.supplier.toLocaleLowerCase('fr'))).length===1?
          '<p class="venture-alert">Un seul fournisseur déclaré</p>':'')+ 
        entries.map(row=>this.row(row,tool,key)).join('')+'</section>';
    }).join(''):rows.map(row=>this.row(row,tool)).join('');
    host.innerHTML=summary+grouped;
  }

  row(row,tool,grouped='') {
    const schema=ventureTools[tool].fields;
    const links=(field,value)=>{
      if(field.link==='notes') return value?note(value,titleOf(value)):'';
      if(field.link==='proofs') {
        const proof=this.source.book.proofs.find(item=>item.id===value);
        return proof?(proof.note?note(proof.note,proof.source):e(proof.source))+'<p>'+e(proof.detail)+'</p>':e(value);
      }
      if(field.link) return e(this.options(field).find(([id])=>id===value)?.[1]||value);
      if(field.options) return e(field.options[value]||value);
      return e(value);
    };
    const fields=Object.entries(schema).filter(([key])=>key!==grouped&&key!=='title'&&row[key]!==''&&
      !(tool==='onboarding'&&key==='tasks')&&!(tool==='products'&&key==='variant'));
    const extra=tool==='pages'?'<p>'+row.signups.length+' demandes · '+row.views+' ouvertures de la maquette</p>'+ 
      (this.source.blocked?'':button('Ouvrir la maquette','landing',row.id)):
      tool==='quotes'?this.quoteLines(row):tool==='onboarding'?this.checklist(row):'';
    return '<details class="venture-entry"'+(this.activeRow===row.id?' open':'')+'><summary>'+e(titleText(row,tool))+'</summary><dl>'+fields.map(([id,field])=>
      '<dt>'+e(field.label)+'</dt><dd>'+links(field,row[id])+'</dd>').join('')+'</dl>'+extra+
      (this.source.blocked?'':button('Modifier '+titleText(row,tool),'edit',row.id))+'</details>';
  }

  pipeline(rows) {
    return '<div class="venture-pipeline">'+this.data.stages.map(stage=>'<section><h3>'+e(stage.label)+'</h3>'+rows.filter(row=>row.stage===stage.id).map(row=>
      '<article class="venture-entry"><strong>'+e(row.title)+'</strong><p>'+e(money(row.amount,row.currency))+' · '+e(row.day)+'</p>'+ 
      (row.next?'<p>'+e(row.next)+'</p>':'')+(!this.source.blocked?button('Modifier '+row.title,'edit',row.id):'')+'</article>').join('')+'</section>').join('')+'</div>';
  }

  cohorts(rows) {
    return '<div class="forecast-table"><table><caption>Activité par cohorte</caption><thead><tr><th>Arrivée</th><th>Cohorte</th><th>Clients</th><th>Actifs à J+7</th><th>Actifs à J+30</th></tr></thead><tbody>'+ 
      rows.map(row=>'<tr><td>'+e(row.day)+'</td><th scope="row">'+e(row.title)+'</th><td>'+row.joined+'</td><td>'+rate(row.active7,row.joined)+' %</td><td>'+rate(row.active30,row.joined)+' %</td></tr>').join('')+'</tbody></table></div>';
  }

  funnels(rows) {
    return '<div class="forecast-table"><table><caption>Visites, demandes et ventes</caption><thead><tr><th>Canal</th><th>Visites</th><th>Demandes</th><th>Ventes</th><th>Visite → demande</th><th>Demande → vente</th></tr></thead><tbody>'+ 
      channelsReport(rows).map(row=>'<tr><th scope="row">'+e(row.label)+'</th><td>'+row.visits+'</td><td>'+row.requests+'</td><td>'+row.sales+'</td><td>'+rate(row.requests,row.visits)+' %</td><td>'+rate(row.sales,row.requests)+' %</td></tr>').join('')+'</tbody></table></div>';
  }

  checklist(row) {
    const entries=listLines(row.tasks);
    return '<p>'+row.done.length+' étapes terminées sur '+entries.length+'</p><ul class="venture-checks">'+entries.map((title,index)=>
      '<li>'+button((row.done.includes(title)?'✓ ':'○ ')+title,'tick',row.id+'|'+index,'text-button')+'</li>').join('')+'</ul>';
  }

  quoteLines(row) {
    const total=quoteTotal(row);
    return '<section class="venture-quote"><h4>Lignes du devis</h4><ul>'+row.lines.map(line=>'<li>'+e(line.label)+' · '+line.quantity+' × '+
      e(money(line.unit,row.currency))+' '+(this.source.blocked?'':button('Retirer '+line.label,'remove-line',row.id+'|'+line.id,'text-button'))+'</li>').join('')+'</ul>'+ 
      '<p>HT '+e(money(total.net,row.currency))+' · Taxe '+e(money(total.tax,row.currency))+'</p>'+ 
      '<p><strong>Total '+e(money(total.total,row.currency))+'</strong></p><div class="field-line">'+
      (this.source.blocked?'':button('Ajouter une ligne de devis','quote-line',row.id))+button('Exporter le devis','quote-export',row.id)+'</div></section>';
  }

  options(field) {
    if(field.link==='notes') return [...(this.studio.references||[])];
    if(field.link==='proofs') return this.source.book.proofs.map(row=>[row.id,row.source+' · '+row.detail.slice(0,75)]);
    if(field.link==='stages') return this.data.stages.map(row=>[row.id,row.label]);
    if(field.link) return this.data[field.link].map(row=>[row.id,row.title]);
    return Object.entries(field.options||{});
  }

  form(title,body,caption,onSubmit,remove=false) {
    this.studio.show('venture-form',title,'<form class="section-stack" data-venture-form>'+body+
      '<p data-venture-status class="small-copy" role="status"></p><div class="dialog-actions">'+button('Retour à l’activité','back')+
      (remove?'<button name="remove" type="submit" class="button ghost" formnovalidate>Retirer cette fiche</button>':'')+action(caption)+'</div></form>');
    this.root=document.querySelector('[data-venture-form]');
    this.root.querySelector('[data-venture=back]').addEventListener('click',()=>this.open());
    this.root.addEventListener('submit',async event=>{
      event.preventDefault();
      const node=event.currentTarget,submit=event.submitter;
      if(this.pending) return;
      submit.disabled=true;
      try {await onSubmit(Object.fromEntries(new FormData(node)),submit.name==='remove');}
      catch(error) {if(node.isConnected) this.status(error.message);}
      finally {submit.disabled=false;}
    });
    return this.root;
  }

  editor(id) {
    const tool=this.tool,config=ventureTools[tool],existing=this.data[tool].find(row=>row.id===id);
    const markup=Object.entries(config.fields).map(([key,schema])=>{
      const value=existing?.[key]??(schema.date?dayKey():(schema.min??'')),required=schema.required!==false?' required':'';
      const attrs='value="'+e(value)+'"'+required;
      let input;
      if(schema.options||schema.link) {
        const options=this.options(schema),blank=schema.link?'<option value="">Sélectionner</option>':'';
        if(existing?.[key]&&schema.link&&!options.some(([id])=>id===value)) options.push([value,'Lien archivé']);
        input='<select aria-label="'+e(schema.label)+'" name="'+key+'"'+required+'>'+blank+options.map(([id,label])=>
          '<option value="'+e(id)+'"'+(id===value?' selected':'')+'>'+e(label)+'</option>').join('')+'</select>';
      } else if(schema.multiline) input=textarea(key,value,schema.max,schema.label).replace('<textarea','<textarea'+required);
      else if(schema.min!==undefined) input=control(key,schema.label,'number',attrs+' min="'+schema.min+'" max="'+schema.max+'" step="'+schema.step+'"');
      else if(schema.date) input=control(key,schema.label,'date',attrs);
      else input=control(key,schema.label,'text',attrs+' maxlength="'+schema.max+'"');
      return field(schema.label,input);
    }).join('');
    this.form(existing?'Modifier la fiche':config.add,markup,'Enregistrer',async(values,remove)=>{
      const list=this.data[tool];
      if(!existing&&list.length>=300) throw new Error('Cette rubrique contient déjà 300 fiches.');
      const row=remove?null:newVentureEntry(tool,{...existing,...values},existing?.id||crypto.randomUUID());
      this.activeRow=row?.id;
      await this.save({...this.data,[tool]:existing?list.flatMap(prior=>prior.id===id?(row?[row]:[]):[prior]):[...list,row]});
    },!!existing);
  }

  async save(next,after=()=>this.open()) {
    const {studio,source,root}=this;
    if(this.pending) return;
    if(studio.source.key!==source.key||studio.source.path!==source.path||studio.source.rev!==source.rev||studio.source.blocked) throw new Error('Le cahier a changé. Rouvre cette fiche.');
    this.pending=true;
    try {
      await studio.save(source,{...source.book,venture:next});
      if(root?.isConnected) {
        this.source=studio.source;this.data=ventureData(studio.source.book.venture);
        after();
      }
    } finally {this.pending=false;}
  }

  update(tool,updated,after) {
    this.activeRow=updated.id;
    return this.save({...this.data,[tool]:this.data[tool].map(row=>row.id===updated.id?updated:row)},after);
  }

  async landing(row) {
    const {studio}=this;
    let current={...row,views:row.views+1};
    await this.update('pages',current,()=>{});
    if(!this.root?.isConnected) return;
    const extra=row.context?'<p>'+e(row.context)+'</p>':'';
    studio.show('venture-landing','Maquette de préinscription','<div class="venture-landing"><h3>'+e(row.title)+'</h3><p>'+e(row.promise)+'</p>'+extra+
      '<form class="section-stack" data-landing-form>'+field('Adresse de contact',control('contact','Adresse de contact','email','maxlength="200" required'))+
      '<p class="small-copy">La demande s’enregistre dans ce projet.</p>'+action(row.cta)+
      '<p data-venture-status class="small-copy" role="status"></p>'+button('Retour à l’activité','back')+'</form></div>');
    this.root=document.querySelector('[data-landing-form]');
    this.root.querySelector('[data-venture=back]').addEventListener('click',()=>this.open());
    this.root.addEventListener('submit',async event=>{
      event.preventDefault();
      const submit=event.submitter,contact=this.root.elements.contact.value.trim().toLowerCase();
      if(this.pending||!contact) return;
      submit.disabled=true;
      try {
        if(current.signups.some(row=>row.contact===contact)) throw new Error('Cette adresse a déjà laissé une demande.');
        if(current.signups.length>=300) throw new Error('Cette maquette contient déjà 300 demandes.');
        const next={...current,signups:[...current.signups,{contact,day:dayKey()}]};
        await this.update('pages',next,()=>this.status('Demande enregistrée.'));
        current=next;
      } catch(error) {this.status(error.message);}
      finally {submit.disabled=false;}
    });
  }

  line(row) {
    const variants=this.data.products.filter(product=>product.currency===row.currency);
    const picker=variants.length?field('Variante du catalogue','<select name="product" aria-label="Variante du catalogue"><option value="">Ligne libre</option>'+variants.map(item=>
      '<option value="'+e(item.id)+'">'+e(item.title)+' · '+e(item.variant)+'</option>').join('')+'</select>'):'';
    const form=this.form('Ajouter une ligne de devis',picker+field('Libellé',control('label','Libellé','text','maxlength="180" required'))+
      field('Quantité',control('quantity','Quantité','number','min="0.01" max="100000" step="0.01" value="1" required'))+
      field('Prix unitaire HT',control('unit','Prix unitaire HT','number','min="0" max="100000000" value="0" step="0.01" required')),
      'Ajouter au devis',async values=>{
        if(row.lines.length>=80) throw new Error('Ce devis contient déjà 80 lignes.');
        const next=newVentureEntry('quotes',{...row,lines:[...row.lines,{...values,id:crypto.randomUUID()}]},row.id);
        if(next.lines.length<=row.lines.length) throw new Error('Vérifie le libellé et le prix.');
        await this.update('quotes',next);
      });
    form.elements.product?.addEventListener('change',()=>{
      const item=variants.find(row=>row.id===form.elements.product.value);
      if(!item) return;
      form.elements.label.value=item.title+' · '+item.variant;
      form.elements.unit.value=item.amount;
    });
  }

  status(message) {this.root?.querySelector('[data-venture-status]')?.replaceChildren(message);}

  async action(name,id) {
    if(name==='group'&&Object.hasOwn(ventureGroups,id)) {this.group=id;this.tool=baseKey[id];this.query='';this.render();return;}
    if(name==='tool'&&ventureTools[id]?.group===this.group) {this.tool=id;this.query='';this.render();return;}
    const [identifier,value]=id.split('|'),row=this.data[this.tool].find(row=>row.id===identifier);
    if(name==='quote-export'&&row) {await this.exportReport(row.title,quoteText(row));return;}
    if(this.source.blocked||this.pending) return;
    if(name==='edit') this.editor(id);
    if(name==='stages') this.form('Personnaliser les étapes',field('Une étape par ligne',textarea('stages',this.data.stages.map(row=>row.label).join('\n'),1200,'Une étape par ligne')),
      'Enregistrer les étapes',values=>this.save(updateStageNames(this.data,values.stages,()=>crypto.randomUUID())));
    if(name==='landing'&&row) await this.landing(row);
    if(name==='quote-line'&&row) this.line(row);
    if(name==='remove-line'&&row) await this.update('quotes',{...row,lines:row.lines.filter(line=>line.id!==value)});
    if(name==='tick'&&row) {
      const title=listLines(row.tasks)[Number(value)];
      if(!title) return;
      await this.update('onboarding',{...row,done:row.done.includes(title)?row.done.filter(item=>item!==title):[...row.done,title]});
    }
  }
}
