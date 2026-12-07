import { dayKey, escapeHtml as e } from './model.mjs';
import { icon } from './icons.mjs';
import { balances, readInventory, stockItem, stockMove, stockPlace } from './inventory.mjs';
import './stock-studio.css';

const control=(key,label,id='',type='button')=>'<button type="button" class="'+type+'" data-stock="'+key+'" data-id="'+e(id)+'">'+e(label)+'</button>';
const input=(key,label,value='',attrs='')=>'<label class="field">'+e(label)+'<input name="'+key+'" '+attrs+' value="'+e(value)+'"></label>';
const picker=(key,label,map,selected)=>'<label class="field">'+e(label)+'<select name="'+key+'" aria-label="'+e(label)+'">'+Object.entries(map).map(([id,name])=>
  '<option value="'+e(id)+'"'+(selected===id?' selected':'')+'>'+e(name)+'</option>').join('')+'</select></label>';
const types={incoming:'Entrée',outgoing:'Sortie',transfer:'Transfert'};
const table=(heads,rows)=>'<div class="forecast-table"><table><thead><tr>'+heads.map(label=>'<th scope="col">'+e(label)+'</th>').join('')+
  '</tr></thead><tbody>'+rows.map(row=>'<tr><th scope="row">'+row[0]+'</th>'+row.slice(1).map(cell=>'<td>'+cell+'</td>').join('')+'</tr>').join('')+'</tbody></table></div>';

export class StockStudio {
  constructor({root,modal,show,close,notify,save}) {
    Object.assign(this,{root,modal,show,close,notify,save});
    root.addEventListener('click',event=>{
      const button=event.target.closest('button[data-stock]');
      if(button&&this.scope?.panel.contains(button)) this.editor(this.scope,button.dataset.stock,button.dataset.id);
    });
    root.addEventListener('input',event=>{
      const scope=this.scope;
      if(scope?.panel.contains(event.target)&&event.target.matches('#stock-place,#stock-search')) this.paint(scope);
    });
    modal.addEventListener('submit',event=>{
      if(!event.target.matches('[data-stock-editor]')) return;
      event.preventDefault();
      void this.submit(event.target).catch(error=>this.notify(error.message));
    });
    modal.addEventListener('change',event=>{
      const form=event.target.form;
      if(form?.matches('[data-stock-editor="move"]')&&event.target.name==='direction') this.moveFields(form);
    });
  }

  current(scope) {return scope===this.scope&&scope?.panel.isConnected;}

  render(project,source) {
    const key=JSON.stringify([source.key,source.path]);
    if(this.current(this.scope)&&this.scope.key===key&&this.scope.source.rev===source.rev&&
      this.scope.source.text===source.text&&this.scope.source.blocked===source.blocked) return;
    const back='<button class="text-button project-back" data-action="open-project" data-value="'+e(project.path)+'">'+icon('chevron')+' Revenir au projet</button>';
    let book;
    try {book=readInventory(source.text);} catch(error) {
      this.root.innerHTML='<section class="stock-studio">'+back+'<h1>Stocks</h1><p role="alert">'+e(error.message)+'</p>'+
        '<button class="button" data-note="'+e(source.path)+'">Ouvrir la note</button></section>';
      return;
    }
    const selected=this.scope?.key===key?this.scope.panel.querySelector('#stock-place').value:'';
    this.root.innerHTML='<section class="stock-studio">'+back+'<header class="asset-header"><div><h1>Stocks</h1><p>'+e(project.title)+'</p></div>'+
      '<div class="field-line">'+control('item','Ajouter un article','','button primary')+control('place','Ajouter un emplacement')+'</div></header>'+
      (source.blocked?'<p role="alert">La note de stock contient un brouillon non enregistré.</p>':'')+
      '<section class="card section-stack"><div class="field-line"><label class="field">Emplacement<select id="stock-place" aria-label="Emplacement">'+
      '<option value="">Tous les emplacements</option>'+book.places.map(row=>'<option value="'+e(row.id)+'"'+(row.id===selected?' selected':'')+'>'+e(row.name)+'</option>').join('')+
      '</select></label><label class="field">Rechercher un article<input type="search" id="stock-search"></label></div>'+
      '<div id="stock-items" aria-live="polite"></div></section><section class="card section-stack"><h2>Journal des mouvements</h2><div id="stock-journal"></div></section></section>';
    this.scope={key,project,source,book,panel:this.root.querySelector('.stock-studio')};
    this.paint(this.scope);
  }

  paint(scope) {
    const {book,panel}=scope;
    const tableBalance=balances(book),place=panel.querySelector('#stock-place').value;
    const query=panel.querySelector('#stock-search').value.trim().toLocaleLowerCase('fr');
    const names=new Map(book.places.map(place=>[place.id,place.name]));
    const items=book.items.filter(row=>(row.name+' '+row.reference).toLocaleLowerCase('fr').includes(query));
    panel.querySelector('#stock-items').innerHTML=items.length?table(['Article','Quantité sur place','Stock total','Minimum',''],items.map(row=>{
      const levels=tableBalance.get(row.id),total=[...levels.values()].reduce((sum,qty)=>sum+qty,0);
      const local=place?levels.get(place):total;
      const title=e(row.name)+(row.reference?'<small>'+e(row.reference)+'</small>':'')+
        (total<row.minimum?'<span class="stock-low">Stock bas</span>':'');
      return [title,e(local+' '+row.unit),String(total),String(row.minimum),'<div class="field-line">'+control('move','Noter un mouvement',row.id)+
        control('item','Modifier '+row.name,row.id,'text-button')+'</div>'];
    })):'<p class="small-copy">Aucun article à afficher.</p>';
    const moves=book.moves.filter(row=>items.some(item=>item.id===row.item)&&(!place||row.from===place||row.to===place)).slice(-150).reverse();
    panel.querySelector('#stock-journal').innerHTML=moves.length?table(['Article','Date','Mouvement','Quantité','Raison'],moves.map(row=>
      [e(book.items.find(item=>item.id===row.item).name),e(row.date),e(row.from&&row.to?names.get(row.from)+' → '+names.get(row.to):
        row.from?'Sortie · '+names.get(row.from):'Entrée · '+names.get(row.to)),String(row.quantity),e(row.reason)])):
      '<p class="small-copy">Aucun mouvement enregistré pour cette vue.</p>';
    if(scope.source.blocked) for(const node of panel.querySelectorAll('button[data-stock]')) node.disabled=true;
  }

  editor(scope,kind,id) {
    if(!this.current(scope)||scope.source.blocked||this.busy) return;
    const item=scope.book.items.find(row=>row.id===id);
    const names=Object.fromEntries(scope.book.places.map(place=>[place.id,place.name]));
    const active=scope.panel.querySelector('#stock-place').value||scope.book.places[0].id;
    let title,body;
    if(kind==='item') {
      title=item?'Modifier l’article':'Ajouter un article';
      body=input('name','Nom de l’article',item?.name,'maxlength="90" required')+
        input('reference','Référence',item?.reference,'maxlength="48"')+input('unit','Unité',item?.unit||'pièces','maxlength="35"')+
        input('minimum','Quantité minimale',item?.minimum??0,'type="number" min="0" max="10000000" step="1" required');
    } else if(kind==='place') {
      title='Ajouter un emplacement';
      body=input('name','Nom de l’emplacement','','maxlength="90" required');
    } else if(item) {
      title='Mouvement · '+item.name;
      body=picker('direction','Type de mouvement',types,'incoming')+
        '<div data-from hidden>'+picker('from','Emplacement de départ',names,active)+'</div><div data-to>'+
        picker('to','Emplacement d’arrivée',names,active)+'</div>'+
        input('quantity','Quantité',1,'type="number" min="1" max="10000000" step="1" required')+
        input('date','Date',dayKey(),'type="date" required')+input('reason','Raison','','maxlength="300" required');
    } else return;
    this.editing={scope,kind,item};
    this.show('stock-editor',title,'<form class="section-stack" data-stock-editor="'+kind+'">'+body+
      '<div class="dialog-actions"><button class="button primary" type="submit">Enregistrer</button></div></form>');
  }

  moveFields(form) {
    form.querySelector('[data-from]').hidden=form.elements.direction.value==='incoming';
    form.querySelector('[data-to]').hidden=form.elements.direction.value==='outgoing';
  }

  async submit(form) {
    const context=this.editing;
    if(!context||!this.current(context.scope)||context.scope.source.blocked||this.busy) throw new Error('Rouvre la fiche du stock actif.');
    const {scope,kind,item}=context;
    const fields={...Object.fromEntries(new FormData(form)),id:item&&kind==='item'?item.id:crypto.randomUUID()};
    const book={...scope.book};
    if(kind==='item') {
      const entry=stockItem(fields);
      if(!item&&book.items.length>=300) throw new Error('Ce projet contient déjà 300 articles.');
      book.items=item?book.items.map(row=>row.id===item.id?entry:row):[...book.items,entry];
    } else if(kind==='place') book.places=[...book.places,stockPlace(fields)];
    else {
      const entry=stockMove({...fields,item:item.id,from:fields.direction==='incoming'?'':fields.from,to:fields.direction==='outgoing'?'':fields.to});
      book.moves=[...book.moves,entry];
      balances(book);
    }
    this.busy=true;
    try {await this.save(scope.source,book);if(form.isConnected&&this.editing===context) this.close();this.notify('Stock enregistré.');}
    finally {this.busy=false;}
  }
}
