import { escapeHtml as e } from './model.mjs';
import { icon } from './icons.mjs';
import { anchors,controlBox,createControl,devices,inspectScreens,languages,readScreens,shownText } from './game-screens.mjs';
import './game-screen-studio.css';

const action=(id,label,value='',kind='button',symbol='')=>'<button type="button" class="'+kind+'" data-game-screen="'+id+'" data-value="'+e(value)+'">'+
  (symbol?icon(symbol):'')+e(label)+'</button>';
const option=(id,label,selected)=>'<option value="'+e(id)+'"'+(selected===id?' selected':'')+'>'+e(label)+'</option>';
const select=(label,key,items,selected)=>'<label class="field">'+e(label)+'<select name="'+key+'" aria-label="'+e(label)+'">'+
  Object.entries(items).map(([id,title])=>option(id,title,selected)).join('')+'</select></label>';
const input=(label,key,value='',options='')=>'<label class="field">'+e(label)+'<input name="'+e(key)+'" value="'+e(value)+'" '+options+'></label>';
const surfaceIssues={offscreen:'hors de l’écran',clipped:'texte coupé',small:'cible sous 44 px',reach:'en dehors de la zone facile à toucher',close:'trop proche d’un autre contrôle'};
const percent=(coordinate,dimension)=>coordinate/dimension*100+'%';

export class GameScreenStudio {
  constructor({root,modal,show,close,notify,save}) {
    Object.assign(this,{root,modal,show,close,notify,save});
    this.context=document.createElement('canvas').getContext('2d');
    root.addEventListener('click',event=>this.click(event));
    modal.addEventListener('click',event=>this.click(event));
    root.addEventListener('change',event=>{
      const scope=this.scope,node=event.target;
      if(!this.current(scope)||!scope.panel.contains(node)) return;
      if(node.name==='screen-device'){this.device=node.value;this.paint(scope);}
      if(node.name==='screen-lang'){this.language=node.value;this.paint(scope);}
    });
    modal.addEventListener('submit',event=>{
      if(!event.target.matches('[data-screen-form]')) return;
      event.preventDefault();
      void this.submit(event.target).catch(error=>this.notify(error.message));
    });
  }

  current(scope) {return this.scope===scope&&scope?.panel.isConnected;}
  render(project,source) {
    const id=JSON.stringify([source.key,project.path]);
    if(this.current(this.scope)&&this.scope.id===id&&this.scope.source.rev===source.rev&&this.scope.source.blocked===source.blocked) return;
    if(this.scope?.id!==id) Object.assign(this,{device:'pc',language:'fr',screen:'title',play:false,zones:false});
    const back='<button class="text-button project-back" data-action="open-project" data-value="'+e(project.path)+'">'+icon('chevron')+' Revenir au projet</button>';
    let book;
    try {book=readScreens(source.text);} catch(error) {
      this.root.innerHTML='<section class="game-screens">'+back+'<h1>Interfaces du jeu</h1><p role="alert">'+e(error.message)+'</p>'+
        '<button class="button" data-note="'+e(source.path)+'">Ouvrir la note</button></section>';
      return;
    }
    const active=book.screens.find(screen=>screen.id===this.screen)||book.screens[0];
    this.screen=active.id;
    if(this.language!=='fr'&&this.language!=='pseudo'&&!book.translations.includes(this.language)) this.language='fr';
    this.root.innerHTML='<section class="game-screens">'+back+'<header class="asset-header"><div><h1>Interfaces du jeu</h1><p>'+e(project.title)+'</p></div><div class="field-line">'+
      action('matrix','Traductions','','button','file')+action('new-screen','Ajouter un écran','','button','plus')+'</div></header>'+
      (source.blocked?'<p role="alert">La note des interfaces contient un brouillon non enregistré.</p>':'')+
      '<nav class="game-screen-nav" aria-label="Écrans du jeu"></nav>'+
      '<div class="game-screen-grid"><section class="card section-stack"><div class="game-screen-options field-line">'+
      select('Taille de l’aperçu','screen-device',Object.fromEntries(Object.entries(devices).map(([id,value])=>[id,value.label])),this.device)+
      select('Texte dans l’aperçu','screen-lang',{fr:'Français',pseudo:'Pseudo-traduction',...Object.fromEntries(book.translations.map(id=>[id,languages[id]]))},this.language)+
      action('play',this.play?'Quitter l’essai':'Essayer les écrans','','button primary','play')+action('zones','Zones tactiles','','button','target')+'</div>'+
      '<div class="screen-preview-root"></div></section><aside class="card section-stack screen-details"></aside></div></section>';
    this.scope={id,source,book,project,panel:this.root.querySelector('.game-screens')};
    this.paint(this.scope);
  }

  paint(scope) {
    const active=scope.book.screens.find(row=>row.id===this.screen);
    const device=devices[this.device];
    const nav=scope.panel.querySelector('.game-screen-nav');
    nav.innerHTML=scope.book.screens.map(screen=>'<button type="button" class="button" data-game-screen="select" data-value="'+e(screen.id)+'" aria-pressed="'+
      (screen.id===active.id)+'">'+e(screen.title)+'</button>').join('');
    const preview=scope.panel.querySelector('.screen-preview-root');
    scope.panel.querySelector('[data-game-screen=play]').textContent=this.play?'Quitter l’essai':'Essayer les écrans';
    scope.panel.querySelector('[data-game-screen=play]').setAttribute('aria-pressed',String(this.play));
    scope.panel.querySelector('[data-game-screen=zones]').setAttribute('aria-pressed',String(this.zones));
    preview.innerHTML='<div class="game-preview-frame" role="group" aria-label="'+e('Aperçu de '+active.title)+'" data-touch="'+(this.zones&&device.width<800)+'" style="--screen-ratio:'+
      device.width+'/'+device.height+';--frame-limit:'+(device.width>1000?'820px':device.width>500?'420px':'310px')+'">'+
      active.controls.map(item=>{
        const box=controlBox(item,device);
        const style='left:'+percent(box.left,device.width)+';top:'+percent(box.top,device.height)+';width:'+percent(box.width,device.width)+
          ';height:'+percent(box.height,device.height)+';font-size:'+item.size/device.width*100+'cqw';
        const label=shownText(item,this.language);
        if(item.kind==='text') return '<p class="game-preview-control" style="'+style+'">'+e(label)+'</p>';
        return '<button type="button" class="game-preview-control" data-game-screen="preview" data-value="'+e(item.id)+'" style="'+style+'"><span>'+e(label)+'</span></button>';
      }).join('')+'</div>';
    const side=scope.panel.querySelector('.screen-details');
    const warnings=inspectScreens(active,device,this.language,(text,size)=>{
      if(!this.context) return text.length*size*.6;
      this.context.font='650 '+size+'px Arial';
      return this.context.measureText(text).width;
    });
    side.innerHTML='<div><h2>'+e(active.title)+'</h2><p class="small-copy">'+e(device.label)+'</p></div>'+
      '<div class="field-line">'+action('edit-screen','Renommer',active.id,'text-button')+
      action('edit-control','Ajouter un contrôle','','button','plus')+'</div>'+
      '<ul class="screen-control-list">'+active.controls.map(item=>'<li><span><strong>'+e(item.label)+'</strong><small>'+
        e(anchors[item.anchor])+' · '+item.width+' × '+item.height+' px</small></span>'+action('edit-control','Modifier '+item.label,item.id,'text-button')+'</li>').join('')+'</ul>'+
      '<h3>À vérifier dans cet aperçu</h3>'+(warnings.length?'<ul class="screen-warnings">'+warnings.map(row=>
        '<li><button type="button" class="text-button" data-game-screen="edit-control" data-value="'+e(row.id)+'">'+e(row.title)+' · '+surfaceIssues[row.kind]+'</button></li>').join('')+'</ul>':
        '<p class="small-copy">Aucun problème détecté par les contrôles de taille et de position.</p>');
  }

  editor(scope,kind,id) {
    const current=scope.book.screens.find(screen=>screen.id===this.screen);
    const selected=kind==='control'?current.controls.find(item=>item.id===id):scope.book.screens.find(item=>item.id===id);
    this.editing={scope,kind,current,selected};
    let body;
    if(kind==='screen') body=input('Nom de l’écran','title',selected?.title,'required maxlength="75"');
    if(kind==='control') {
      const row=selected||{width:180,height:48,x:0,y:0,size:18,anchor:'mc',kind:'button'};
      const dimensions=[['x','Décalage horizontal (px)',-1200,1200],['y','Décalage vertical (px)',-1200,1200],
        ['width','Largeur (px)',16,480],['height','Hauteur (px)',16,220],['size','Taille du texte (px)',10,78]];
      body=input('Texte du contrôle','label',row.label,'required maxlength="120"')+
        '<div class="pref-pair">'+select('Type de contrôle','kind',{button:'Bouton',text:'Texte'},row.kind)+select('Ancrage','anchor',anchors,row.anchor)+
        dimensions.map(([key,label,min,max])=>input(label,key,row[key],'type="number" step="1" min="'+min+'" max="'+max+'" required')).join('')+
        select('Écran ouvert par le bouton','target',{'':'Aucun',...Object.fromEntries(scope.book.screens.map(item=>[item.id,item.title]))},row.target||'')+'</div>';
    }
    if(kind==='matrix') {
      const {book}=scope;
      const all=book.screens.flatMap(screen=>screen.controls.map(item=>[screen.title,item]));
      body='<fieldset class="screen-language-picker"><legend>Langues à livrer</legend>'+Object.entries(languages)
        .map(([id,title])=>'<label><input type="checkbox" name="languages" value="'+id+'" '+(book.translations.includes(id)?'checked':'')+'> '+title+'</label>').join('')+
        '</fieldset><div class="screen-matrix"><table><caption>Textes de chaque écran</caption><thead><tr><th scope="col">Écran et texte d’origine</th>'+
        Object.values(languages).map(label=>'<th scope="col">'+label+'</th>').join('')+'</tr></thead><tbody>'+
        all.map(([screen,item])=>'<tr><th scope="row"><small>'+e(screen)+'</small><br>'+e(item.label)+'</th>'+
          Object.entries(languages).map(([id,label])=>'<td><input aria-label="'+e(item.label+' · '+label)+'" name="'+e(item.id+'/'+id)+'" maxlength="150" value="'+
            e(item.translation[id]||'')+'" placeholder="À traduire"></td>').join('')+'</tr>').join('')+'</tbody></table></div>';
    }
    const title={screen:selected?'Renommer l’écran':'Nouvel écran',control:selected?'Modifier le contrôle':'Nouveau contrôle',matrix:'Traductions des écrans'}[kind];
    this.show('screen-'+kind,title,'<form class="section-stack" data-screen-form="'+kind+'">'+body+
      '<div class="dialog-actions"><button class="button primary" type="submit">Enregistrer</button></div></form>');
  }

  async submit(form) {
    const edit=this.editing;
    if(!edit||!this.current(edit.scope)||edit.scope.source.blocked||this.saving) throw new Error('Rouvre l’interface de jeu depuis le projet actif.');
    const {scope,kind,current,selected}=edit;
    const data=new FormData(form),fields=Object.fromEntries(data);
    const book={...scope.book,screens:scope.book.screens.slice()};
    let selectedScreen=this.screen;
    if(kind==='screen') {
      const title=fields.title.trim();
      if(!title) throw new Error('Donne un nom à l’écran.');
      if(!selected&&book.screens.length>=24) throw new Error('Ce prototype contient déjà 24 écrans.');
      if(book.screens.some(screen=>screen.id!==selected?.id&&screen.title.toLocaleLowerCase()===title.toLocaleLowerCase())) {
        throw new Error('Ce nom est déjà utilisé.');
      }
      const row={...selected,id:selected?.id||crypto.randomUUID(),title,controls:selected?.controls||[]};
      book.screens=selected?book.screens.map(screen=>screen.id===row.id?row:screen):[...book.screens,row];
      selectedScreen=row.id;
    }
    if(kind==='control') {
      if(!selected&&current.controls.length>=48) throw new Error('Cet écran contient déjà 48 contrôles.');
      const control=createControl({...fields,id:selected?.id||crypto.randomUUID(),translation:selected?.translation});
      const controls=selected?current.controls.map(item=>item.id===control.id?control:item):[...current.controls,control];
      book.screens=book.screens.map(screen=>screen.id===current.id?{...screen,controls}:screen);
    }
    if(kind==='matrix') {
      book.translations=Object.keys(languages).filter(id=>data.getAll('languages').includes(id));
      book.screens=book.screens.map(screen=>({...screen,controls:screen.controls.map(item=>createControl({...item,
        translation:Object.fromEntries(Object.keys(languages).map(id=>[id,fields[item.id+'/'+id]]))}))}));
    }
    this.saving=true;
    try {
      await this.save(scope.source,book);
      if(this.editing===edit&&form.isConnected) this.close();
      if(this.scope?.id===scope.id) {this.screen=selectedScreen;this.paint(this.scope);}
      this.notify('Interfaces enregistrées.');
    } finally {this.saving=false;}
  }

  click(event) {
    const button=event.target.closest('button[data-game-screen]');
    const scope=this.scope;
    if(!button||!this.current(scope)) return;
    const {gameScreen:kind,value}=button.dataset;
    const selected=()=>{this.paint(scope);scope.panel.querySelector('[data-game-screen=select][aria-pressed=true]')?.focus();};
    if(kind==='select'&&scope.book.screens.some(screen=>screen.id===value)) {this.screen=value;selected();}
    if(kind==='play'){this.play=!this.play;this.paint(scope);}
    if(kind==='zones'){this.zones=!this.zones;this.paint(scope);}
    if(kind==='new-screen'||kind==='edit-screen') this.editor(scope,'screen',value);
    if(kind==='edit-control') this.editor(scope,'control',value);
    if(kind==='matrix') this.editor(scope,'matrix');
    if(kind==='preview') {
      const screen=scope.book.screens.find(item=>item.id===this.screen);
      const item=screen.controls.find(control=>control.id===value);
      if(!item) return;
      if(this.play&&item.target) {this.screen=item.target;this.paint(scope);scope.panel.querySelector('.game-preview-frame button')?.focus();}
      if(!this.play) this.editor(scope,'control',value);
    }
  }
}
