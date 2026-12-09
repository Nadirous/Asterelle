import { escapeHtml, searchFolders, searchNotes, searchTags, titleOf } from './model.mjs';
import { icon } from './icons.mjs';
import { projectFromPath } from './projects.mjs';
import { store } from './storage.mjs';
import './search-palette.css';

const e=escapeHtml;
const empty=()=>({saved:[],history:[],opened:[]});
const defaults=()=>({query:'',folder:'',from:'',to:'',tags:'',exact:false,order:'relevance'});
const button=(name,label,kind='text-button')=>'<button type="button" class="'+kind+'" data-search="'+name+'">'+e(label)+'</button>';
const option=(value,label)=>'<option value="'+e(value)+'">'+e(label)+'</option>';
const categories={all:'Tout',notes:'Notes',projects:'Projets',commands:'Commandes'};

function noteRow(note,snippet='') {
  const project=projectFromPath(note.path);
  return project?{title:titleOf(note.path),snippet:snippet?'Projet · '+snippet:note.path,symbol:'folder',
    path:note.path,action:'open-project',value:note.path}:
    {title:titleOf(note.path),snippet:snippet||note.path,symbol:'file',path:note.path};
}

function attributes(row) {
  const tracked=row.path?' data-search-note="'+e(row.path)+'"':'';
  return tracked+(row.action?' data-action="'+e(row.action)+'" data-value="'+e(row.value||'')+'"':
    ' data-note="'+e(row.path)+'"');
}

function validatedCriteria(source) {
  const str=key=>typeof source?.[key]==='string'?source[key]:'';
  const date=key=>/^\d{4}-\d{2}-\d{2}$/.test(str(key))?str(key):'';
  return {query:str('query').slice(0,2000),folder:str('folder'),from:date('from'),to:date('to'),tags:str('tags').slice(0,240),
    exact:source?.exact===true,order:source?.order==='recent'?'recent':'relevance'};
}

const paths=(items,limit)=>Array.isArray(items)?[...new Set(items.filter(value=>typeof value==='string'))].slice(0,limit):[];
const hasFilters=criteria=>!!(criteria.folder||criteria.from||criteria.to||criteria.tags.trim()||criteria.exact||criteria.order==='recent');

export class SearchPalette {
  constructor({modal,show,getVault,getNotes,nativeSearch,supplemental,notify}) {
    Object.assign(this,{modal,show,getVault,getNotes,nativeSearch,supplemental,notify});
    this.data=empty();
    this.position=0;
    this.searchTick=0;
  }

  scope() {
    const key=this.getVault()?.key;
    if(key===this.key) return;
    this.key=key;
    const saved=key?store.read('search:'+key,{}):{};
    this.data={
      opened:paths(saved.opened,200),
      history:paths(saved.history,24),
      saved:Array.isArray(saved.saved)?saved.saved.filter(item=>item&&typeof item.id==='string'&&
        /^[a-z\d-]{1,60}$/i.test(item.id)&&typeof item.title==='string'&&item.title.trim())
        .slice(0,24).map(item=>({id:item.id,title:item.title.slice(0,60),criteria:validatedCriteria(item.criteria)})):[],
    };
  }

  persist() {
    if(!this.key) return;
    try{store.write('search:'+this.key,this.data);}
    catch{this.notify('Le stockage local est plein. Les recherches récentes restent disponibles dans cette fenêtre.');}
  }

  opened(path) {
    this.scope();
    if(this.data.opened[0]===path) return;
    this.data.opened=[path,...this.data.opened.filter(current=>current!==path)].slice(0,200);
    this.persist();
  }

  recentPaths() {this.scope();return this.data.opened;}

  open({title='Rechercher',exclude='',onPick}={}) {
    this.scope();
    this.position=0;
    this.category='all';
    this.exclude=exclude;this.onPick=onPick;
    this.show('search',title,'<div id="search-palette"><div class="search-input">'+icon('search')+
      '<input id="query" autofocus aria-label="'+(onPick?'Chercher une note':'Chercher des notes, des projets ou des commandes')+'" role="combobox" aria-autocomplete="list"'+
      ' aria-controls="search-results" aria-expanded="true" maxlength="2000" placeholder="'+(onPick?'Le titre ou le contenu d’une note…':'Une note, un projet, une commande…')+'" autocomplete="off"></div>'+
      (!onPick?'<div class="search-categories" role="group" aria-label="Afficher les résultats de type">'+Object.entries(categories).map(([id,label])=>
        '<button type="button" class="text-button" data-search="category" data-search-id="'+id+'" aria-pressed="'+(id==='all')+'">'+label+'</button>').join('')+'</div>':'')+
      '<details class="search-details" id="search-filters"><summary>Filtres <span id="search-filter-count" class="muted"></span></summary>'+
      '<div class="search-fields"><div class="field"><label for="search-folder">Dossier</label><select id="search-folder"></select></div>'+
      '<div class="field"><label for="search-order">Trier par</label><select id="search-order">'+option('relevance','Pertinence')+
      option('recent','Dernière lecture')+'</select></div>'+
      '<div class="field"><label for="search-from">Modifiée à partir du</label><input id="search-from" type="date"></div>'+
      '<div class="field"><label for="search-to">Modifiée jusqu’au</label><input id="search-to" type="date"></div>'+
      '<div class="field search-tag-field"><label for="search-tags">Tags</label><input id="search-tags" maxlength="240" placeholder="Ex. atlas, optique">'+
      '<small class="muted">Sépare les tags par des virgules.</small></div>'+
      '<label class="search-exact"><input id="search-exact" type="checkbox"> Expression exacte</label>'+
      button('reset','Effacer les filtres')+'</div></details>'+
      '<div class="search-results" id="search-results" role="listbox" aria-label="Résultats"></div>'+
      '<p id="search-info" role="status" class="small-copy" hidden></p>'+
      '<details class="search-details"><summary>Recherches enregistrées</summary><div id="search-saved"></div>'+
      '<form id="search-save"><div class="field"><label for="search-name">Nom de la recherche</label>'+
      '<input id="search-name" maxlength="60" required></div><button class="button" type="submit">Enregistrer cette recherche</button></form></details>'+
      '<details class="search-details"><summary>Derniers résultats ouverts</summary><div id="search-history"></div></details>'+
      '<p class="search-keys small-copy"><kbd>↑</kbd> <kbd>↓</kbd> Naviguer &nbsp; <kbd>Entrée</kbd> Ouvrir &nbsp; <kbd>Échap</kbd> Fermer</p></div>');
    this.root=this.modal.querySelector('#search-palette');
    this.root.addEventListener('input',event=>{
      if(event.target.id==='query'||event.target.id==='search-tags') this.redraw();
    });
    this.root.addEventListener('change',event=>{
      if(['search-folder','search-order','search-from','search-to','search-exact'].includes(event.target.id)) this.redraw();
    });
    this.root.addEventListener('keydown',event=>this.keyboard(event));
    this.root.addEventListener('click',event=>this.click(event));
    this.query('#search-save').addEventListener('submit',event=>{
      event.preventDefault();
      this.saveCriteria();
    });
    this.refresh();
  }

  query(selector){return this.root.querySelector(selector);}

  criteria() {
    return validatedCriteria({
      query:this.query('#query').value,
      folder:this.query('#search-folder').value,
      from:this.query('#search-from').value,
      to:this.query('#search-to').value,
      tags:this.query('#search-tags').value,
      exact:this.query('#search-exact').checked,
      order:this.query('#search-order').value,
    });
  }

  folders(selected) {
    const select=this.query('#search-folder');
    const folders=searchFolders(this.getNotes());
    const missing=selected&&selected!=='/'&&!folders.includes(selected);
    if(missing) folders.push(selected);
    const markup=option('','Tous les dossiers')+option('/','À la racine')+
      folders.map(folder=>option(folder,missing&&folder===selected?folder+' (introuvable)':folder)).join('');
    if(select.dataset.options!==markup) {
      select.innerHTML=markup;
      select.dataset.options=markup;
    }
    select.value=selected;
  }

  refresh() {
    if(!this.root?.isConnected||!this.modal.open||this.modal.dataset.mode!=='search') return;
    this.scope();
    this.folders(this.query('#search-folder').value);
    this.drawSaved();
    this.drawHistory();
    this.draw();
  }

  apply(criteria) {
    this.query('#query').value=criteria.query;
    this.folders(criteria.folder);
    for(const key of ['from','to','tags','order']) this.query('#search-'+key).value=criteria[key];
    this.query('#search-exact').checked=criteria.exact;
    this.query('#search-filters').open=hasFilters(criteria);
    this.redraw();
    this.query('#query').focus();
  }

  redraw() {
    this.position=0;
    this.draw();
  }

  async draw() {
    const root=this.root, tick=++this.searchTick;
    const criteria=this.criteria();
    const commandsOnly=this.category==='commands';
    const tags=searchTags(criteria.tags,{strict:true});
    const invalid=!commandsOnly&&criteria.from&&criteria.to&&criteria.from>criteria.to;
    const invalidTags=!commandsOnly&&criteria.tags.trim()&&!tags?.length;
    const allNotes=this.getNotes();
    const vault=this.getVault();
    const result=this.query('#search-results'),info=this.query('#search-info');
    this.query('#search-filters').hidden=commandsOnly;
    let hits=null;
    if(!commandsOnly&&!invalid&&!invalidTags&&!criteria.exact&&criteria.query.trim()&&vault?.revision&&this.nativeSearch) {
      result.replaceChildren();
      delete result.dataset.markup;
      result.setAttribute('aria-busy','true');
      this.highlight();
      info.hidden=false;
      info.textContent='Recherche dans le coffre…';
      hits=await this.nativeSearch(vault.key,vault.revision,criteria.query).catch(()=>null);
      if(root!==this.root||tick!==this.searchTick||!this.modal.open||this.modal.dataset.mode!=='search') return;
    }
    result.removeAttribute('aria-busy');
    result.dataset.engine=hits?'rust':'javascript';
    const order=this.category!=='all'&&!criteria.query.trim()?'recent':criteria.order;
    const notes=invalid||invalidTags||commandsOnly?[]:searchNotes(allNotes,criteria.query,{...criteria,order,tags,opened:this.data.opened,exclude:this.exclude,hits})
      .filter(({note})=>this.category==='projects'?!!projectFromPath(note.path):this.category==='notes'?!projectFromPath(note.path):true);
    const rows=notes.slice(0,35).map(({note,snippet})=>noteRow(note,snippet));
    if(!this.onPick&&(commandsOnly||this.category==='all'&&!hasFilters(criteria))) rows.push(...this.supplemental(criteria.query,commandsOnly));
    this.position=Math.max(0,Math.min(this.position,rows.length-1));
    const markup=rows.map((row,index)=>'<button type="button" id="search-result-'+index+
      '" class="result-row" role="option" aria-selected="false"'+attributes(row)+'>'+icon(row.symbol)+
      '<span><strong>'+e(row.title)+'</strong><small>'+e(row.snippet)+'</small></span>'+icon('arrow')+'</button>').join('');
    if(result.dataset.markup!==markup) {
      result.innerHTML=markup;
      result.dataset.markup=markup;
    }
    this.query('#search-filter-count').textContent=hasFilters(criteria)?' · actifs':'';
    const message=invalid?'La date de début doit précéder la date de fin.':invalidTags?'Saisis un tag comme « atlas » ou « projets/jeu ».':
      !rows.length?'Aucun résultat.':notes.length>35?'35 résultats affichés sur '+notes.length+'.':'';
    info.textContent=message;
    info.hidden=!message;
    this.highlight();
  }

  highlight(scroll=false) {
    const results=this.query('#search-results');
    results.querySelector('[aria-selected="true"]')?.setAttribute('aria-selected','false');
    const row=results.children[this.position];
    const query=this.query('#query');
    if(!row){query.removeAttribute('aria-activedescendant');return;}
    row.setAttribute('aria-selected','true');
    query.setAttribute('aria-activedescendant',row.id);
    if(scroll) row.scrollIntoView({block:'nearest'});
  }

  keyboard(event) {
    if(event.target.id!=='query'||event.isComposing) return;
    const rows=this.query('#search-results').children;
    if(!rows.length) return;
    if(event.key==='ArrowDown'||event.key==='ArrowUp') {
      event.preventDefault();
      this.position=Math.max(0,Math.min(rows.length-1,this.position+(event.key==='ArrowDown'?1:-1)));
      this.highlight(true);
    } else if(event.key==='Enter') {
      event.preventDefault();
      rows[this.position]?.click();
    }
  }

  click(event) {
    const node=event.target.closest('button');
    if(!node) return;
    const {search,searchId,searchNote}=node.dataset;
    if(searchNote&&this.onPick) {
      event.stopPropagation();
      if(searchNote!==this.exclude) this.onPick(searchNote);
      return;
    }
    if(searchNote&&this.getNotes().some(note=>note.path===searchNote)) {
      this.scope();
      if(this.data.history[0]!==searchNote) {
        this.data.history=[searchNote,...this.data.history.filter(path=>path!==searchNote)].slice(0,24);
        this.persist();
      }
    } else if(search==='category'&&Object.hasOwn(categories,searchId)) {
      this.category=searchId;
      for(const field of this.root.querySelectorAll('[data-search="category"]')) field.setAttribute('aria-pressed',String(field===node));
      this.redraw();
    } else if(search==='reset') this.apply({...defaults(),query:this.query('#query').value});
    else if(search==='load') {
      this.scope();
      const saved=this.data.saved.find(item=>item.id===searchId);
      if(saved) this.apply(saved.criteria);
    } else if(search==='remove') {
      this.scope();
      this.data.saved=this.data.saved.filter(item=>item.id!==searchId);
      this.persist();
      this.drawSaved();
      this.query('#search-name').focus();
    }
  }

  saveCriteria() {
    this.scope();
    if(!this.key) {this.notify('Ouvre un coffre pour enregistrer la recherche.');return;}
    const field=this.query('#search-name');
    const title=field.value.trim();
    const criteria=this.criteria();
    if(!title||(!criteria.query.trim()&&!hasFilters({...criteria,exact:false}))) {
      this.notify('Ajoute un nom et au moins un critère de recherche.');
      return;
    }
    if(criteria.from&&criteria.to&&criteria.from>criteria.to) {
      this.notify('Vérifie les dates de la recherche.');
      return;
    }
    if(criteria.tags.trim()&&!searchTags(criteria.tags,{strict:true})?.length) {
      this.notify('Vérifie les tags de la recherche.');
      return;
    }
    const previous=this.data.saved.find(item=>item.title.toLocaleLowerCase('fr')===title.toLocaleLowerCase('fr'));
    if(!previous&&this.data.saved.length>=24) {
      this.notify('Supprime une recherche enregistrée pour pouvoir en ajouter une.');
      return;
    }
    const item={id:previous?.id??crypto.randomUUID(),title,criteria};
    this.data.saved=[item,...this.data.saved.filter(old=>old.id!==item.id)];
    this.persist();
    this.drawSaved();
    field.value='';
    this.notify(previous?'Recherche mise à jour.':'Recherche enregistrée.');
  }

  drawSaved() {
    const root=this.query('#search-saved');
    const markup=this.data.saved.length?'<ul class="search-mini-list">'+this.data.saved.map(item=>'<li>'+
      '<button class="text-button" type="button" data-search="load" data-search-id="'+e(item.id)+'">'+e(item.title)+'</button>'+
      '<button class="text-button" type="button" data-search="remove" data-search-id="'+e(item.id)+'" aria-label="Oublier '+e(item.title)+
      '">'+icon('close')+'</button></li>').join('')+'</ul>':'';
    if(root.dataset.markup!==markup) {root.innerHTML=markup;root.dataset.markup=markup;}
  }

  drawHistory() {
    const root=this.query('#search-history');
    const notes=new Map(this.getNotes().map(note=>[note.path,note]));
    const markup=this.data.history.filter(path=>notes.has(path)).map(path=>{
      const row=noteRow(notes.get(path));
      return '<button class="result-row" type="button"'+attributes(row)+'>'+icon(row.symbol)+'<span><strong>'+e(row.title)+
        '</strong><small>'+e(row.snippet)+'</small></span></button>';
    }).join('');
    const content=markup||'<p class="small-copy">Aucun résultat ouvert dans ce coffre.</p>';
    if(root.dataset.markup!==content) {root.innerHTML=content;root.dataset.markup=content;}
  }
}
