import { dayKey, escapeHtml as e, markdown } from './model.mjs';
import { icon } from './icons.mjs';
import { accessAreas, availability, availabilityText, normalizeAccess, normalizeKit, normalizePlatform, normalizeUpdate, readRelease, thumbnailModes, updateAnnouncement } from './game-release.mjs';
import { paintRelease, pngBytes, titleContrast } from './game-release-art.mjs';
import { auditBuildAssets } from './game-assets.mjs';
import { store } from './storage.mjs';
import './game-release-studio.css';

const action=(id,label,value='',kind='button',symbol='')=>'<button type="button" class="'+kind+'" data-game-release="'+id+'" data-value="'+e(value)+'">'+
  (symbol?icon(symbol):'')+e(label)+'</button>';
const input=(label,key,value='',options='')=>'<label class="field">'+e(label)+'<input name="'+key+'" value="'+e(value)+'" '+options+'></label>';
const area=(label,key,value='',length=1500)=>'<label class="field">'+e(label)+'<textarea name="'+key+'" rows="3" maxlength="'+length+'">'+e(value)+'</textarea></label>';
const select=(label,key,items,selected)=>'<label class="field">'+e(label)+'<select name="'+key+'" aria-label="'+e(label)+'">'+
  Object.entries(items).map(([id,title])=>'<option value="'+e(id)+'"'+(id===selected?' selected':'')+'>'+e(title)+'</option>').join('')+'</select></label>';
const card=(title,body)=>'<section class="card section-stack"><h2>'+e(title)+'</h2>'+body+'</section>';
const tabs={kit:'Fiche de sortie',steam:'Steam',platforms:'Plateformes',updates:'Mises à jour',access:'Accessibilité'};
const steamGuides={
  release:'https://partner.steamgames.com/doc/store/releasing?language=french',
  upload:'https://partner.steamgames.com/doc/sdk/uploading?language=french',
};
const steamSteps=[
  ['app','Créer l’application dans Steamworks','Termine Steam Direct et ouvre l’application de ton jeu.'],
  ['store','Préparer la page boutique','Rassemble la description, les captures et les visuels demandés par Steamworks.'],
  ['build','Compiler une version du jeu','Génère un exécutable avec Unity, Unreal ou le moteur du projet et lance-le localement. Un ZIP de l’Atelier 2D ouvre le jeu dans un navigateur.'],
  ['depot','Déposer le build sur SteamPipe','Prépare les dépôts et associe le build à une branche de test.'],
  ['test','Tester depuis Steam','Installe le build avec un compte de test et vérifie le lancement, les commandes et les sauvegardes.'],
  ['review','Faire valider la page et le build','Soumets le contenu à Valve, puis termine la publication dans Steamworks après validation.'],
];
const serializers={platforms:normalizePlatform,updates:normalizeUpdate,access:normalizeAccess};
const bytes=text=>new TextEncoder().encode(text);

export class GameReleaseStudio {
  constructor({root,modal,bridge,show,close,notify,save,openLink}) {
    Object.assign(this,{root,modal,bridge,show,close,notify,save,openLink});
    root.addEventListener('click',event=>this.click(event));
    root.addEventListener('change',event=>{
      const field=event.target;
      const scope=this.scope;
      if(!field.matches('[data-steam-step]')||!this.current(scope)||!scope.panel.contains(field)) return;
      const checked=[...scope.panel.querySelectorAll('[data-steam-step]:checked')].map(input=>input.dataset.steamStep);
      scope.steam=checked;
      try {store.write('release-steam:'+scope.id,checked);}
      catch {this.notify('La progression reste disponible dans cette fenêtre.');}
      this.steamProgress(scope);
    });
    modal.addEventListener('click',event=>this.click(event));
    modal.addEventListener('close',()=>{
      const id=this.announcement?.plan?.id;
      this.announcement=null;
      if(id) void this.bridge.discordCancel?.(id).catch(()=>{});
    });
    modal.addEventListener('submit',event=>{
      if(event.target.matches('[data-release-announcement]')) {
        event.preventDefault();
        void this.announce(event.target).catch(error=>this.notify(error.message));
        return;
      }
      if(!event.target.matches('[data-release-editor]')) return;
      event.preventDefault();
      void this.submit(event.target).catch(error=>this.notify(error.message));
    });
    this.tab='kit';
  }

  current(scope) {return this.scope===scope&&scope?.panel.isConnected;}
  args(scope) {return [scope.source.key,scope.project.path];}

  render(project,source,assets) {
    const id=JSON.stringify([source.key,project.path]);
    if(this.current(this.scope)&&this.scope.id===id&&this.scope.source.rev===source.rev&&this.scope.source.blocked===source.blocked&&
      JSON.stringify(this.scope.assets)===JSON.stringify(assets)) return;
    if(this.scope?.id!==id) this.tab='kit';
    const old=this.scope?.id===id?this.scope:null;
    const back='<button class="text-button project-back" data-action="open-project" data-value="'+e(project.path)+'">'+icon('chevron')+' Revenir au projet</button>';
    let book;
    try {book=readRelease(source.text);} catch(error) {
      this.root.innerHTML='<section class="game-release">'+back+'<h1>Sortie du jeu</h1><p role="alert">'+e(error.message)+'</p>'+
        '<button class="button" data-note="'+e(source.path)+'">Ouvrir la note</button></section>';
      return;
    }
    this.root.innerHTML='<section class="game-release">'+back+'<header class="asset-header"><div><h1>Sortie du jeu</h1><p>'+e(project.title)+'</p></div>'+
      action('form','Préparer la présentation','kit','button primary','file')+'</header>'+
      (source.blocked?'<p role="alert">La note de sortie contient un brouillon non enregistré.</p>':'')+
      '<nav class="game-test-nav" aria-label="Préparer la sortie">'+Object.entries(tabs).map(([key,title])=>
        '<button type="button" class="button" data-game-release="tab" data-value="'+key+'" aria-pressed="'+(key===this.tab)+'">'+title+'</button>').join('')+'</nav>'+
      '<div class="game-release-content"></div></section>';
    const images=assets.items.filter(item=>item.type==='image'&&item.rights&&item.path.startsWith(project.folder+'/'));
    const savedSteam=store.read('release-steam:'+id,[]);
    this.scope={id,source,book,assets,images,project,panel:this.root.querySelector('.game-release'),files:old?.files||[],pictures:new Map(),
      steam:old?.steam||(Array.isArray(savedSteam)?savedSteam.filter(key=>steamSteps.some(row=>row[0]===key)):[])};
    this.showTab(this.scope,this.tab);
    void this.listBuilds(this.scope);
  }

  async listBuilds(scope) {
    if(!this.bridge.listBuilds) return;
    try {
      const files=await this.bridge.listBuilds(...this.args(scope));
      if(this.current(scope)) scope.files=files;
    } catch(error) {if(this.current(scope)) this.notify(error.message);}
  }

  showTab(scope,id) {
    this.tab=id;
    for(const button of scope.panel.querySelectorAll('[data-game-release=tab]')) button.setAttribute('aria-pressed',String(button.dataset.value===id));
    const {book}=scope;
    const target=scope.panel.querySelector('.game-release-content');
    if(id==='kit') {
      const {kit}=book;
      const checklist=[
        [!!(kit.build||kit.url),'Version jouable'],
        [!!kit.commands,'Commandes'],
        [scope.images.some(image=>image.id===kit.thumbnail),'Image pour la miniature'],
        [scope.images.some(image=>image.id===kit.icon),'Image pour l’icône'],
        [!!kit.notes&&!!kit.version,'Note de version'],
      ];
      target.innerHTML=card('Présentation',kit.title?'<article class="note-body release-copy">'+markdown(availabilityText(kit,book.platforms))+'</article>':
        '<p class="small-copy">Prépare le texte et les fichiers à remettre avec ton jeu.</p>')+
        card('Éléments à livrer','<ul class="release-checklist">'+checklist.map(([done,label])=>'<li>'+icon(done?'check':'clock')+
          '<span>'+e(label)+'</span><strong>'+(done?'Prêt':'À ajouter')+'</strong></li>').join('')+'</ul>'+
          '<div class="field-line">'+action('audit','Vérifier l’accessibilité de la fiche','','button','check')+
          action('audit-files','Vérifier les fichiers et licences','','button','check')+
          action('availability','Exporter la fiche de disponibilité','','button','download')+
          (this.bridge.assetPreview?action('package','Exporter le kit de sortie ZIP','','button primary','download'):'')+'</div>'+
          (!this.bridge.assetPreview?'<p class="small-copy">Le kit ZIP avec les visuels du projet se prépare dans l’application Windows.</p>':''))+
        card('Comparer les miniatures','<div class="release-variants"></div>');
      void this.variants(scope);
    }
    if(id==='steam') {
      target.innerHTML=card('Préparer une sortie Steam','<p>Fais le point sur le build et la page boutique avant de publier dans Steamworks.</p>'+
        '<p class="release-steam-progress" role="status"></p><progress class="release-steam-meter" aria-label="Préparation Steam" max="'+steamSteps.length+'"></progress>'+
        '<ol class="release-items release-steam-list">'+steamSteps.map(([key,title,detail])=>'<li><label><input type="checkbox" data-steam-step="'+key+
          '"'+(scope.steam.includes(key)?' checked':'')+'><span><strong>'+title+'</strong><small>'+detail+'</small></span></label></li>').join('')+'</ol>'+
        '<div class="field-line">'+action('steam-export','Exporter la checklist','','button','download')+
        action('steam-link','Guide de sortie Steamworks','release','button ghost','upRight')+
        action('steam-link','Guide SteamPipe','upload','button ghost','upRight')+'</div>');
      this.steamProgress(scope);
    }
    if(id==='platforms') target.innerHTML=card('Plateformes visées',action('form','Ajouter une plateforme',id,'button primary','plus')+
      (book.platforms.length?'<div class="release-table"><table><thead><tr><th>Plateforme</th><th>Contrôles</th><th>Résolution</th><th>Format de distribution</th><th>État</th><th><span class="sr-only">Action</span></th></tr></thead><tbody>'+
        book.platforms.map(row=>'<tr><th scope="row">'+e(row.name)+'</th><td>'+e(row.input)+'</td><td>'+e(row.resolution)+'</td><td>'+
          e(row.distribution)+'</td><td>'+e(availability[row.state])+'</td><td>'+action('form','Modifier '+row.name,id+'/'+row.id,'text-button')+
          '</td></tr>').join('')+'</tbody></table></div>':'<p class="small-copy">Ajoute les appareils sur lesquels tu veux vérifier le jeu.</p>'));
    if(id==='updates') target.innerHTML=card('Calendrier des mises à jour',action('form','Programmer une mise à jour',id,'button primary','plus')+
      (book.updates.length?'<ol class="release-items">'+[...book.updates].sort((a,b)=>a.date.localeCompare(b.date)).map(row=>
        '<li><div><h3>'+e(row.version)+'</h3><time datetime="'+e(row.date)+'">'+e(row.date)+'</time><p>'+e(row.changes)+'</p>'+
        (row.announcement?'<details><summary>Brouillon d’annonce</summary><p>'+e(row.announcement)+'</p></details>':'')+'</div>'+
        '<div class="field-line">'+action('announcement','Préparer l’annonce',row.id,'button','send')+
        action('form','Modifier '+row.version,id+'/'+row.id,'text-button')+'</div></li>').join('')+'</ol>':'<p class="small-copy">Aucune mise à jour programmée.</p>'));
    if(id==='access') target.innerHTML=card('Plan d’accessibilité du jeu',action('form','Ajouter un contrôle d’accessibilité',id,'button primary','plus')+
      (book.access.length?'<ul class="release-items">'+book.access.map(row=>'<li><div><h3>'+e(accessAreas[row.area])+'</h3><p>'+
        e(row.needs)+'</p><p><strong>Essai</strong> · '+e(row.test)+'</p><p class="small-copy">'+e(availability[row.state])+'</p></div>'+
        action('form','Modifier '+accessAreas[row.area],id+'/'+row.id,'text-button')+'</li>').join('')+'</ul>':'<p class="small-copy">Prépare les besoins à vérifier pendant les essais du jeu.</p>'));
  }

  steamProgress(scope) {
    const next=steamSteps.find(([key])=>!scope.steam.includes(key));
    scope.panel.querySelector('.release-steam-progress').textContent=next?scope.steam.length+' sur '+steamSteps.length+' · '+next[1]:
      'Toutes les étapes sont cochées.';
    scope.panel.querySelector('.release-steam-meter').value=scope.steam.length;
  }

  async picture(scope,id) {
    const asset=scope.images.find(image=>image.id===id);
    if(!asset||!this.bridge.assetPreview) throw new Error('Choisis une image locale dont les droits sont renseignés dans Ressources du jeu.');
    if(!scope.pictures.has(id)) {
      const load=(async()=>{
        const local=await this.bridge.assetPreview(...this.args(scope),asset.path);
        const bitmap=await createImageBitmap(new Blob([local.bytes],{type:local.mime}));
        return {asset,bitmap};
      })();
      scope.pictures.set(id,load);
      load.catch(()=>scope.pictures.delete(id));
    }
    return scope.pictures.get(id);
  }

  async variants(scope) {
    const target=scope.panel.querySelector('.release-variants');
    const {kit}=scope.book;
    if(!kit.thumbnail||!this.bridge.assetPreview) {
      target.innerHTML='<p class="small-copy">Sélectionne la capture à utiliser dans la présentation du jeu.</p>';
      return;
    }
    target.textContent='Préparation des aperçus…';
    try {
      const {bitmap}=await this.picture(scope,kit.thumbnail);
      if(!this.current(scope)||!target.isConnected) return;
      target.replaceChildren();
      for(const [id,title] of Object.entries(thumbnailModes)) {
        const card=document.createElement('figure');
        const canvas=paintRelease(bitmap,kit.title||scope.project.title,id,480,270);
        canvas.setAttribute('role','img');
        canvas.setAttribute('aria-label',title+(kit.alternative?' · '+kit.alternative:''));
        card.append(canvas);
        card.insertAdjacentHTML('beforeend','<figcaption>'+e(title)+'</figcaption>'+
          (kit.mode===id?'<span class="design-active">Sélectionnée</span>':action('variant','Choisir '+title,id,'button')));
        target.append(card);
      }
    } catch(error) {if(target.isConnected) target.textContent=error.message;}
  }

  async editor(scope,kind,id) {
    const entry=kind==='kit'?scope.book.kit:scope.book[kind].find(row=>row.id===id)||{};
    this.active={scope,kind,entry};
    let fields;
    if(kind==='kit') {
      const images={'':'Choisir une image',...Object.fromEntries(scope.images.map(item=>[item.id,item.title]))};
      const known=Object.fromEntries(scope.files.map(file=>[file.path,file.path.slice(scope.project.folder.length+1)]));
      if(entry.build&&!known[entry.build]) known[entry.build]='Fichier actuel · '+entry.build.split('/').at(-1);
      fields=input('Titre du jeu','title',entry.title||scope.project.title,'maxlength="80" required')+
        area('Description courte','summary',entry.summary,340)+input('Nom de la version','version',entry.version,'maxlength="72"')+
        input('Lien vers la version jouable','url',entry.url,'type="url" maxlength="500"')+
        (this.bridge.listBuilds?select('Fichier jouable local','build',{'':'Aucun',...known},entry.build):'')+
        area('Instructions de prise en main','instructions',entry.instructions,2000)+area('Commandes','commands',entry.commands,1200)+
        area('Note de version','notes',entry.notes,2300)+
        select('Capture pour la miniature','thumbnail',images,entry.thumbnail)+
        input('Description de la miniature','alternative',entry.alternative,'maxlength="230"')+
        select('Image pour l’icône','icon',images,entry.icon)+input('Description de l’icône','iconAlternative',entry.iconAlternative,'maxlength="230"');
    }
    if(kind==='platforms') fields=input('Plateforme','name',entry.name,'required maxlength="80"')+
      input('Commandes ou contrôleur','input',entry.input,'required maxlength="100"')+
      input('Résolution visée','resolution',entry.resolution,'required maxlength="90"')+
      input('Format de distribution','distribution',entry.distribution,'required maxlength="140"')+
      select('Compatibilité','state',availability,entry.state||'todo');
    if(kind==='updates') fields=input('Version','version',entry.version,'required maxlength="72"')+
      input('Date prévue','date',entry.date||dayKey(),'type="date" required')+area('Changements et correctifs','changes',entry.changes)+
      area('Brouillon d’annonce','announcement',entry.announcement,1200);
    if(kind==='access') fields=select('Domaine','area',accessAreas,entry.area||'controls')+
      area('Besoin à couvrir','needs',entry.needs,450)+area('Essai à effectuer','test',entry.test,600)+
      select('Résultat du contrôle','state',availability,entry.state||'todo');
    this.show('release-editor',kind==='kit'?'Présentation du jeu':{platforms:'Plateforme',updates:'Mise à jour',access:'Contrôle d’accessibilité'}[kind],
      '<form class="section-stack" data-release-editor="'+kind+'">'+fields+
      '<div class="dialog-actions"><button class="button primary" type="submit">Enregistrer</button></div></form>');
  }

  async submit(form) {
    const context=this.active;
    if(!context||!this.current(context.scope)) throw new Error('Rouvre la fiche du projet actif.');
    const {scope,kind,entry}=context;
    const fields=Object.fromEntries(new FormData(form)),book={...scope.book};
    if(kind==='kit') book.kit=normalizeKit({...entry,...fields});
    else {
      const list=book[kind];
      if(!entry.id&&list.length>=120) throw new Error('Ce projet contient déjà 120 fiches de ce type.');
      const row=serializers[kind]({...fields,id:entry.id||crypto.randomUUID()});
      book[kind]=entry.id?list.map(item=>item.id===entry.id?row:item):[...list,row];
    }
    await this.persist(scope,book);
    if(this.active===context&&form.isConnected) this.close();
  }

  async persist(scope,book) {
    if(!this.current(scope)||scope.source.blocked||this.saving) throw new Error('La fiche de sortie contient une modification en cours.');
    this.saving=true;
    try {await this.save(scope.source,book);this.notify('Fiche de sortie enregistrée.');}
    finally {this.saving=false;}
  }

  announcementDialog(scope,row) {
    const text=updateAnnouncement(scope.project.title,scope.book.kit,row);
    this.show('release-announcement','Annonce de mise à jour','<form data-release-announcement="draft" class="section-stack">'+
      '<label class="field">Message de l’annonce<textarea name="message" rows="8" maxlength="2000" required>'+e(text)+'</textarea></label>'+
      (this.bridge.discordPrepare?'<label class="field">Webhook du salon Discord<input name="webhook" type="password" maxlength="240" autocomplete="off"></label>'+
        '<p class="small-copy">Dans Discord, crée un webhook dans les intégrations du salon choisi, puis colle son URL ici.</p>':
        '<p class="small-copy">Exporte le brouillon ou ouvre l’application de bureau pour le publier dans Discord.</p>')+
      '<div class="dialog-actions">'+action('announcement-export','Exporter le texte','','button','download')+
      (this.bridge.discordPrepare?'<button class="button primary" type="submit">Vérifier le salon Discord</button>':'')+'</div></form>');
    this.announcement={scope,row};
  }

  async announce(form) {
    const context=this.announcement;
    if(!context||!this.current(context.scope)||this.announcing) return;
    const {scope}=context;
    this.announcing=true;
    const button=form.querySelector('button[type=submit]');
    button.disabled=true;
    try {
      if(form.dataset.releaseAnnouncement==='confirm') {
        const result=await this.bridge.discordSend(...this.args(scope),context.plan.id);
        if(this.announcement!==context||!form.isConnected) return;
        this.show('release-announcement','Annonce publiée','<p>Le message est arrivé dans le salon confirmé.</p>'+
          action('announcement-link','Voir le message dans Discord',result.url,'button','link'),false);
        this.announcement=null;
        return;
      }
      const data=new FormData(form);
      const message=data.get('message');
      const plan=await this.bridge.discordPrepare(...this.args(scope),data.get('webhook'),message);
      if(this.announcement!==context||!form.isConnected) {await this.bridge.discordCancel(plan.id);return;}
      this.show('release-announcement','Confirmer la publication','<form data-release-announcement="confirm" class="section-stack">'+
        '<p><strong>'+e(plan.name)+'</strong> · Salon Discord '+e(plan.channel)+'</p><pre class="release-announcement-preview">'+e(message)+'</pre>'+
        '<div class="dialog-actions"><button class="button primary" type="submit">Publier dans ce salon</button></div></form>');
      this.announcement={...context,plan};
    } finally {this.announcing=false;button.disabled=false;}
  }

  async package(scope) {
    const {kit}=scope.book;
    if(!kit.title||!kit.summary||!kit.version||!kit.notes||!kit.commands||!kit.build&&!kit.url) {
      throw new Error('Renseigne le titre, la description, la version jouable, les commandes et la note de version.');
    }
    if(this.exporting) return;
    this.exporting=true;
    try {
      const [thumb,iconArt,{zipSync}]=await Promise.all([this.picture(scope,kit.thumbnail),this.picture(scope,kit.icon),
        import('three/addons/libs/fflate.module.js')]);
      const [thumbnail,iconBytes]=await Promise.all([pngBytes(paintRelease(thumb.bitmap,kit.title,kit.mode)),
        pngBytes(paintRelease(iconArt.bitmap,kit.title,'icon',512,512))]);
      const lines=[availabilityText(kit,scope.book.platforms),'## Visuels','![ '+kit.alternative+' ](Miniature.png)',
        '![ '+kit.iconAlternative+' ](Icône.png)'];
      const credits=scope.assets.items.map(row=>['## '+row.title,row.author,row.rights||'Licence à renseigner',row.source,row.proof]
        .filter(Boolean).join('\n\n')).join('\n\n');
      const list={'Présentation.md':bytes(lines.join('\n\n')),'Miniature.png':thumbnail,'Icône.png':iconBytes,
        'Crédits.md':bytes('# Crédits\n\n'+credits),'Note de version.md':bytes('# '+kit.version+'\n\n'+kit.notes)};
      if(kit.build) {
        const filename=kit.build.split('/').at(-1);
        list['Version jouable/'+filename]=await this.bridge.readBuild(...this.args(scope),kit.build);
      }
      if(!this.current(scope)) return;
      const zip=zipSync(list,{level:0});
      if(await this.bridge.exportFile('zip','Kit de sortie du jeu.zip',zip)) this.notify('Kit de sortie exporté.');
    } finally {this.exporting=false;}
  }

  async auditFiles(scope) {
    if(scope.assets.error) throw new Error(scope.assets.error);
    const {items}=scope.assets,{build}=scope.book.kit;
    const paths=[build,...items.map(item=>item.path)].filter(Boolean);
    const local=this.bridge.checkReleaseFiles?await this.bridge.checkReleaseFiles(...this.args(scope),paths):null;
    if(!this.current(scope)) return;
    const report=auditBuildAssets(items,build,local);
    this.show('release-file-audit','Fichiers et licences','<div class="section-stack">'+
      '<p class="small-copy">'+(report.localChecked?'Contrôle réalisé dans le dossier du projet.':'Ouvre l’application de bureau pour vérifier les fichiers sur ton ordinateur.')+'</p>'+
      '<h3>Fichiers manquants</h3>'+(report.missing.length?'<ul class="release-checklist">'+report.missing.map(row=>
        '<li><strong>'+e(row.title)+'</strong><span>'+e(row.detail)+'</span></li>').join('')+'</ul>':
        '<p>'+(!paths.length?'Aucun fichier enregistré dans la fiche.':report.localChecked?'Tous les fichiers indiqués sont présents.':'Présence des fichiers locaux à vérifier.')+'</p>')+
      '<h3>Licences à joindre au build</h3>'+(report.licenses.length?'<ul class="release-checklist">'+report.licenses.map(row=>
        '<li><strong>'+e(row.title)+'</strong><span>'+e(row.rights||'Licence manquante')+
        (row.author?' · '+e(row.author):'')+'</span>'+
        (row.proof?action('announcement-link','Voir le justificatif',row.proof,'text-button','link'):'')+'</li>').join('')+'</ul>':
        '<p>Ajoute tes ressources au projet pour préparer leurs crédits.</p>')+'</div>');
  }

  click(event) {
    const button=event.target.closest('button[data-game-release]');
    const scope=this.scope;
    if(!button||!this.current(scope)) return;
    const {gameRelease:kind,value}=button.dataset;
    void this.action(scope,kind,value).catch(error=>this.notify(error.message));
  }

  async action(scope,kind,value) {
    if(kind==='tab') this.showTab(scope,value);
    if(kind==='form') {
      if(value==='kit') await this.listBuilds(scope);
      if(this.current(scope)) await this.editor(scope,...value.split('/'));
    }
    if(kind==='announcement') {
      const row=scope.book.updates.find(row=>row.id===value);
      if(row) this.announcementDialog(scope,row);
    }
    if(kind==='announcement-export'&&this.announcement?.scope===scope) {
      const message=this.modal.querySelector('[data-release-announcement] textarea').value.trim();
      if(!message) throw new Error('Écris l’annonce avant de l’exporter.');
      if(await this.bridge.exportFile('md','Annonce de mise à jour.md',bytes(message))) this.notify('Annonce exportée.');
    }
    if(kind==='announcement-link') await this.bridge.openAssetLink(value);
    if(kind==='variant'&&Object.hasOwn(thumbnailModes,value)) await this.persist(scope,{...scope.book,kit:{...scope.book.kit,mode:value}});
    if(kind==='package') await this.package(scope);
    if(kind==='steam-link'&&Object.hasOwn(steamGuides,value)) await this.openLink(steamGuides[value]);
    if(kind==='steam-export') {
      const text='# Préparer la sortie Steam\n\n'+steamSteps.map(([key,title,detail])=>'- ['+(scope.steam.includes(key)?'x':' ')+'] '+title+'\n  '+detail).join('\n');
      if(await this.bridge.exportFile('md','Préparation Steam.md',bytes(text))) this.notify('Checklist Steam exportée.');
    }
    if(kind==='audit-files') await this.auditFiles(scope);
    if(kind==='audit') {
      const {kit,platforms}=scope.book;
      const document=new DOMParser().parseFromString(markdown(availabilityText(kit,platforms)),'text/html');
      const headings=[...document.querySelectorAll('h1,h2,h3,h4,h5,h6')].map(node=>Number(node.tagName[1]));
      const hierarchy=headings[0]===1&&headings.slice(1).every((level,i)=>level>1&&level<=headings[i]+1);
      const ratio=titleContrast(kit.mode);
      const foundThumb=scope.images.some(image=>image.id===kit.thumbnail);
      const foundIcon=scope.images.some(image=>image.id===kit.icon);
      const issues=[
        ['Description de la miniature',foundThumb&&kit.alternative?'Renseignée':'À renseigner pour la miniature choisie.'],
        ['Description de l’icône',foundIcon&&kit.iconAlternative?'Renseignée':'À renseigner pour l’image choisie.'],
        ['Ordre de lecture',hierarchy?'Un titre principal suivi de sections dans l’ordre.':'Vérifie la hiérarchie des titres dans le texte de présentation.'],
        ['Contraste du titre sur la miniature',ratio===null?'Aucun texte ajouté dans cette variante.':
          new Intl.NumberFormat('fr',{maximumFractionDigits:1}).format(ratio)+' pour 1 · '+(ratio>=4.5?'Contraste suffisant':'À renforcer')],
      ];
      this.show('release-access','Contrôle d’accessibilité de la fiche','<dl class="release-audit">'+issues.map(([label,info])=>
        '<div><dt>'+e(label)+'</dt><dd>'+e(info)+'</dd></div>').join('')+'</dl>',false);
    }
    if(kind==='availability'&&await this.bridge.exportFile('md','Fiche de disponibilité du jeu.md',
      bytes(availabilityText(scope.book.kit,scope.book.platforms)))) this.notify('Fiche de disponibilité exportée.');
  }
}
