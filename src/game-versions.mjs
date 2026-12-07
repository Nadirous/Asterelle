import { escapeHtml as e } from './model.mjs';
import { icon } from './icons.mjs';
import './game-versions.css';

const action=(id,label,value='',kind='button',symbol='')=>'<button type="button" class="'+kind+'" data-game-version="'+id+'" data-value="'+e(value)+'">'+
  (symbol?icon(symbol):'')+e(label)+'</button>';
const time=new Intl.DateTimeFormat('fr',{dateStyle:'short',timeStyle:'short'});
const units=new Intl.NumberFormat('fr',{maximumFractionDigits:2});
const labels={test:'Version de test',published:'Version publiée',recovery:'Point avant restauration'};
const changes={new:'Ajouté depuis la version',missing:'Absent de la référence',same:'Identique',changed:'Modifié'};

export class GameVersions {
  constructor({root,modal,bridge,show,close,notify,refresh,hasDraft}) {
    Object.assign(this,{root,modal,bridge,show,close,notify,refresh,hasDraft});
    root.addEventListener('click',event=>this.click(event));
    root.addEventListener('change',event=>{
      const scope=this.scope,node=event.target;
      if(!this.current(scope)||!scope.panel.contains(node)) return;
      if(node.matches('input[data-restore-file]')) {
        if(node.checked) scope.checked.add(node.dataset.restoreFile);else scope.checked.delete(node.dataset.restoreFile);
        scope.panel.querySelector('[data-game-version=restore]').disabled=!scope.checked.size;
      }
      if(node.id==='version-reference') {scope.reference=node.value;void this.compare(scope).catch(error=>this.notify(error.message));}
    });
    modal.addEventListener('submit',event=>{
      if(!event.target.matches('[data-version-form]')) return;
      event.preventDefault();
      void this.submit(event.target).catch(error=>this.notify(error.message));
    });
  }

  current(scope) {return this.scope===scope&&!!scope?.panel.isConnected;}
  args(scope) {return [scope.key,scope.project.path];}

  render(project,key) {
    const id=JSON.stringify([key,project.path]);
    if(this.current(this.scope)&&this.scope.id===id) return;
    this.root.innerHTML='<section class="game-versions"><button class="text-button project-back" data-action="open-project" data-value="'+e(project.path)+'">'+icon('chevron')+' Revenir au projet</button>'+
      '<header class="asset-header"><div><h1>Versions du projet</h1><p>'+e(project.title)+'</p></div>'+
      (this.bridge.listSnapshots?'<div class="field-line">'+action('transfer','Vérifier un transfert','','button','check')+
        action('create','Enregistrer un point de retour','','button primary','plus')+'</div>':'')+'</header>'+
      (this.bridge.listSnapshots?'<div class="game-versions-layout"><section class="card section-stack versions-list" aria-label="Points de retour"></section>'+
        '<section class="card section-stack versions-comparison" aria-label="Comparaison des versions"></section></div>':
        '<p>La sauvegarde des versions de code et de médias est disponible dans l’application de bureau.</p>')+'</section>';
    this.scope={id,key,project,panel:this.root.querySelector('.game-versions'),versions:[],selected:'',reference:'current',checked:new Set()};
    if(this.bridge.listSnapshots) void this.load(this.scope).catch(error=>this.notify(error.message));
  }

  async load(scope) {
    const rows=await this.bridge.listSnapshots(...this.args(scope));
    if(!this.current(scope)) return;
    scope.versions=rows;
    if(!rows.some(row=>row.id===scope.selected)) scope.selected=rows[0]?.id||'';
    this.list(scope);
    await this.compare(scope);
  }

  list(scope) {
    scope.panel.querySelector('.versions-list').innerHTML='<h2>Versions</h2>'+
      (scope.versions.length?'<ul>'+scope.versions.map(row=>'<li><button type="button" class="button" data-game-version="select" data-value="'+e(row.id)+
        '" aria-pressed="'+(row.id===scope.selected)+'"><strong>'+e(row.name)+'</strong><span>'+e(labels[row.kind])+' · '+e(time.format(row.at))+
        '</span><small>'+row.count+' fichiers · '+e(units.format(row.size/1000000))+' Mo</small></button></li>').join('')+'</ul>':
        '<p class="small-copy">Aucun point de retour pour ce projet.</p>');
  }

  async compare(scope) {
    if(!this.current(scope)) return;
    const target=scope.panel.querySelector('.versions-comparison');
    const version=scope.versions.find(row=>row.id===scope.selected);
    scope.checked.clear();
    if(!version) {target.innerHTML='<h2>Comparaison</h2><p class="small-copy">Enregistre une version du projet pour comparer ses fichiers.</p>';return;}
    const reference=scope.reference===version.id?'current':scope.reference;
    scope.reference=reference;
    const stamp=Symbol();
    scope.request=stamp;
    target.innerHTML='<h2>'+e(version.name)+'</h2><p role="status">Comparaison des fichiers…</p>';
    const rows=await this.bridge.compareSnapshot(...this.args(scope),version.id,reference);
    if(!this.current(scope)||scope.request!==stamp) return;
    scope.rows=rows;
    const editable=reference==='current';
    const options='<option value="current"'+(editable?' selected':'')+'>Fichiers actuels</option>'+scope.versions.filter(row=>row.id!==version.id)
      .map(row=>'<option value="'+e(row.id)+'"'+(row.id===reference?' selected':'')+'>'+e(row.name)+'</option>').join('');
    target.innerHTML='<div class="versions-head"><div><h2>'+e(version.name)+'</h2><p class="small-copy">'+e(labels[version.kind])+'</p></div><div class="field-line">'+
      action('verify','Vérifier les copies','','button','check')+action('archive','Exporter le projet en ZIP','','button','download')+
      '</div></div><label class="field">Comparer avec<select id="version-reference" aria-label="Comparer avec">'+options+'</select></label>'+
      '<div class="field-line">'+action('refresh','Actualiser les différences','','text-button')+
      (editable?'<button type="button" class="button primary" data-game-version="restore" disabled>Restaurer les fichiers choisis</button>':'')+'</div>'+
      '<p class="small-copy">'+rows.filter(row=>row.state!=='same').length+' fichiers différents sur '+rows.length+'</p>'+
      '<div class="versions-results" aria-live="polite"></div>'+
      '<ul class="versions-changes">'+rows.map(row=>{
        const path=row.file.slice(scope.project.folder.length+1);
        const checkbox=editable&&row.before&&row.state!=='same'?'<input type="checkbox" data-restore-file="'+e(row.file)+'" aria-label="'+
          e('Restaurer '+path)+'">':'';
        return '<li>'+checkbox+'<div><strong>'+e(path)+'</strong><small>'+changes[row.state]+'</small></div>'+
          (row.state!=='same'?action('diff','Comparer '+path,row.file,'text-button','file'):'')+'</li>';
      }).join('')+'</ul>';
  }

  async showDiff(scope,path) {
    const row=scope.rows?.find(item=>item.file===path);
    if(!row) return;
    const selected=scope.selected,reference=scope.reference;
    const pair=await this.bridge.diffSnapshot(...this.args(scope),selected,path,reference);
    if(!this.current(scope)||selected!==scope.selected||reference!==scope.reference) return;
    const file=path.slice(scope.project.folder.length+1);
    const description=meta=>meta?units.format(meta.size)+' octets · SHA-256 '+meta.hash:'Fichier absent';
    this.show('version-diff',file,'<p class="small-copy">'+e(changes[row.state])+'</p><div class="versions-diff">'+
      [row.before,row.after].map((meta,index)=>'<section><h3>'+(index?'Référence de comparaison':'Version choisie')+
        '</h3><p class="small-copy">'+e(description(meta))+'</p>'+(pair?'<pre>'+e(pair[index])+'</pre>':'')+'</section>').join('')+'</div>',false);
  }

  async submit(form) {
    const context=this.dialog;
    if(!context||!this.current(context.scope)||this.saving) throw new Error('Rouvre la fenêtre des versions du projet.');
    const {scope,operation,id,selection}=context;
    this.saving=true;
    try {
      if(operation==='create') {
        const data=new FormData(form);
        scope.versions=await this.bridge.createSnapshot(...this.args(scope),data.get('name'),data.get('kind'));
        scope.selected=scope.versions[0].id;
        scope.reference='current';
        this.list(scope);
        await this.compare(scope);
        this.notify('Point de retour enregistré.');
      } else {
        const result=await this.bridge.restoreSnapshot(...this.args(scope),id,selection);
        await this.refresh();
        await this.load(scope);
        this.notify(result.restored+' fichier'+(result.restored===1?' restauré.':'s restaurés.'));
      }
      if(this.dialog===context&&form.isConnected) this.close();
    } finally {this.saving=false;}
  }

  async act(scope,id,value) {
    if(id==='select') {scope.selected=value;this.list(scope);await this.compare(scope);return;}
    if(id==='refresh') {await this.load(scope);return;}
    if(id==='diff') {await this.showDiff(scope,value);return;}
    if(id==='create') {
      this.dialog={scope,operation:id};
      this.show('version-create','Enregistrer un point de retour','<form data-version-form="create" class="section-stack">'+
        '<label class="field">Nom de la version<input name="name" maxlength="100" required></label>'+
        '<label class="field">Type de version<select name="kind" aria-label="Type de version"><option value="test">Version de test</option><option value="published">Version publiée</option></select></label>'+
        '<div class="dialog-actions"><button type="submit" class="button primary">Enregistrer la version</button></div></form>');
    }
    if(id==='restore') {
      const selection=scope.rows.filter(row=>scope.checked.has(row.file)).map(row=>({file:row.file,currentHash:row.after?.hash??null}));
      if(selection.some(row=>this.hasDraft(row.file))) throw new Error('Enregistre ou résous le brouillon des fichiers choisis avant de les restaurer.');
      this.dialog={scope,operation:id,id:scope.selected,selection};
      this.show('version-restore','Restaurer les fichiers sélectionnés','<p>Asterelle crée un point de retour juste avant le remplacement.</p>'+
        '<ul>'+selection.map(row=>'<li>'+e(row.file.slice(scope.project.folder.length+1))+'</li>').join('')+'</ul>'+
        '<form data-version-form="restore"><div class="dialog-actions"><button type="button" class="button" data-action="close">Annuler</button>'+
        '<button type="submit" class="button primary">Confirmer la restauration</button></div></form>',false);
    }
    if(id==='verify') {
      const selected=scope.selected;
      const result=await this.bridge.verifySnapshot(...this.args(scope),selected);
      if(!this.current(scope)||scope.selected!==selected) return;
      const target=scope.panel.querySelector('.versions-results');
      target.innerHTML=result.problems.length?
        '<strong>Copies à vérifier</strong><ul>'+result.problems.map(item=>'<li>'+e(item.file.slice(scope.project.folder.length+1))+' · '+e(item.message)+'</li>').join('')+'</ul>':
        '<p>'+result.checked+' fichiers vérifiés. Les empreintes correspondent.</p>';
    }
    if(id==='transfer') {
      const result=await this.bridge.verifyTransfer();
      if(!result||!this.current(scope)) return;
      this.show('version-transfer','Intégrité du transfert','<p>'+e(result.project)+' · '+result.checked+' fichiers vérifiés</p>'+
        (result.problems.length?'<ul>'+result.problems.map(row=>'<li>'+e(row.path)+' · '+(row.kind==='missing'?'Manquant':'Modifié')+'</li>').join('')+'</ul>':
        '<p>Tous les fichiers attendus correspondent au manifeste.</p>'),false);
    }
    if(id==='archive') {
      const selected=scope.selected;
      if(this.exporting) return;
      this.exporting=true;
      try {
        const [{manifest,files},{zipSync}]=await Promise.all([this.bridge.exportSnapshot(...this.args(scope),selected),
          import('three/addons/libs/fflate.module.js')]);
        if(!this.current(scope)||scope.selected!==selected) return;
        const archive=Object.fromEntries(files.map(({path,data})=>['Projet/'+path,data]));
        archive['Manifeste Asterelle.json']=new TextEncoder().encode(JSON.stringify(manifest,null,2));
        if(await this.bridge.exportFile('zip','Projet Asterelle.zip',zipSync(archive,{level:0}))) this.notify('Archive du projet exportée.');
      } finally {this.exporting=false;}
    }
  }

  click(event) {
    const button=event.target.closest('button[data-game-version]');
    const scope=this.scope;
    if(!button||!this.current(scope)) return;
    void this.act(scope,button.dataset.gameVersion,button.dataset.value).catch(error=>this.notify(error.message));
  }
}
