import { escapeHtml as e } from './model.mjs';
import { icon } from './icons.mjs';
import './preferences.css';

const settingsKey='personalisation-v1';
const number=(value,fallback,min,max)=>typeof value==='number'&&Number.isFinite(value)?Math.min(max,Math.max(min,value)):fallback;
const name=value=>typeof value==='string'?value.trim().slice(0,30):'';
const choice=(value,options,fallback)=>options.includes(value)?value:fallback;
const color=value=>typeof value==='string'&&/^#[a-f0-9]{6}$/i.test(value)?value.toLowerCase():'';
const time=value=>typeof value==='string'&&/^(?:[01]\d|2[0-3]):[0-5]\d$/.test(value)?value:'';
const object=value=>value&&typeof value==='object'&&!Array.isArray(value)?value:{};
const ordered=(ids,order)=>[...new Set([...(Array.isArray(order)?order.filter(id=>ids.includes(id)):[]),...ids])];
const fonts={default:'Police de l’atelier',serif:'Georgia',human:'Verdana',mono:'JetBrains Mono'};
const surfaces={solid:'Uni',grid:'Quadrillé',dots:'Pointillé'};
const vision={off:'Vue habituelle',deuter:'Deutéranopie',protan:'Protanopie',tritan:'Tritanopie',mono:'Niveaux de gris'};
const sounds={soft:'Note douce',clear:'Note aiguë',low:'Note grave'};
const marks={circle:'Cercle',diamond:'Losange',square:'Carré',triangle:'Triangle'};
const outlines={circle:'inset(0 round 50%)',diamond:'polygon(50% 0,100% 50%,50% 100%,0 50%)',
  square:'inset(0 round 12%)',triangle:'polygon(50% 0,100% 100%,0 100%)'};
const palettes={Spectrum:'Spectrum',Mono:'Mono',Aurora:'Aurora',Gold:'Gold',Ice:'Ice',Velours:'Velours'};
const shortcuts={search:'Ouvrir la recherche',capture:'Ouvrir la capture rapide',new:'Créer une note',preferences:'Ouvrir la personnalisation'};
const modifiers=['Ctrl','Alt','Shift'];
const reserved=new Set(['Ctrl+Alt+N','Ctrl+Shift+N']);

export function shortcutCode(input='') {
  const parts=input.split('+').map(part=>part.trim().toLowerCase());
  const key=parts.pop()?.toUpperCase();
  const keys=modifiers.filter(modifier=>parts.includes(modifier.toLowerCase()));
  return keys.length>=2&&keys.length===parts.length&&/^[A-Z]$/.test(key||'')?[...keys,key].join('+'):'';
}

function validShortcuts(value) {
  const result={};
  const used=new Set();
  for(const [command,key] of Object.entries(object(value))) {
    if(!Object.hasOwn(shortcuts,command)||typeof key!=='string') continue;
    const code=shortcutCode(key);
    if(!code||used.has(code)||reserved.has(code)) continue;
    used.add(code);
    result[command]=code;
  }
  return result;
}

export function cleanPreferences(value,spaceIds,viewIds) {
  const raw=object(value);
  return {
    scale:Object.fromEntries(viewIds.map(id=>[id,number(object(raw.scale)[id],100,80,150)])),
    names:Object.fromEntries(spaceIds.map(id=>[id,name(object(raw.names)[id])])),
    tints:Object.fromEntries(viewIds.map(id=>[id,color(object(raw.tints)[id])])),
    shortcuts:Object.fromEntries(viewIds.map(id=>[id,validShortcuts(object(raw.shortcuts)[id])])),
    order:ordered(spaceIds,raw.order),
    pins:Array.isArray(raw.pins)?raw.pins.filter((id,index,pins)=>spaceIds.includes(id)&&pins.indexOf(id)===index):[...spaceIds],
    start:choice(raw.start,['home',...spaceIds],'home'),
    libraryWidth:number(raw.libraryWidth,214,180,342),
    inspectorWidth:number(raw.inspectorWidth,235,174,320),
    librarySide:choice(raw.librarySide,['left','right'],'left'),
    inspectorSide:choice(raw.inspectorSide,['left','right'],'right'),
    panels:Object.fromEntries(viewIds.map(id=>{
      const {library,inspector}=object(object(raw.panels)[id]);
      return [id,{library:typeof library==='boolean'?library:null,inspector:typeof inspector==='boolean'?inspector:null}];
    })),
    accent:color(raw.accent),
    appearance:choice(raw.appearance,['day','night'],'day'),
    palette:choice(raw.palette,Object.keys(palettes),'Spectrum'),
    surface:choice(raw.surface,Object.keys(surfaces),'solid'),
    density:choice(raw.density,['standard','compact','large'],'standard'),
    contrast:raw.contrast===true,
    targets:raw.targets===true,
    touch:raw.touch===true,
    detail:choice(raw.detail,['brief','full'],'full'),
    workMark:choice(raw.workMark,Object.keys(marks),'circle'),
    waitMark:choice(raw.waitMark,Object.keys(marks),'diamond'),
    doneMark:choice(raw.doneMark,Object.keys(marks),'square'),
    motion:choice(raw.motion,['system','reduced','full'],'system'),
    font:choice(raw.font,Object.keys(fonts),'default'),
    leading:number(raw.leading,1.65,1.25,2.4),
    width:number(raw.width,75,38,100),
    margin:number(raw.margin,24,8,66),
    guide:raw.guide===true,
    sections:raw.sections===true,
    pages:choice(raw.pages,['continuous','section'],'continuous'),
    day:raw.day===true,
    sound:raw.sound===true,
    soundTone:choice(raw.soundTone,Object.keys(sounds),'soft'),
    feedback:raw.feedback!==false,
    keepDraft:raw.keepDraft===true,
    confirmDelete:raw.confirmDelete===true,
    quietFrom:time(raw.quietFrom),
    quietTo:time(raw.quietTo),
    vision:choice(raw.vision,Object.keys(vision),'off'),
  };
}

export function inQuietPeriod(prefs,date=new Date()) {
  const {quietFrom:from,quietTo:to}=prefs;
  if(!from||!to||from===to) return false;
  const now=String(date.getHours()).padStart(2,'0')+':'+String(date.getMinutes()).padStart(2,'0');
  return from<to?now>=from&&now<to:now>=from||now<to;
}

const controls=(key,label,value,options)=>'<label class="field">'+e(label)+'<select data-preference="'+key+'">'+Object.entries(options)
  .map(([id,title])=>'<option value="'+e(id)+'"'+(id===value?' selected':'')+'>'+e(title)+'</option>').join('')+'</select></label>';
const checkbox=(key,label,checked)=>'<label class="pref-check"><input type="checkbox" data-preference="'+key+'"'+(checked?' checked':'')+'> '+e(label)+'</label>';
const range=(key,label,value,min,max,step,suffix='')=>'<label class="field pref-range">'+e(label)+'<span class="pref-value" aria-hidden="true">'+e(value+suffix)+'</span>'+
  '<input type="range" min="'+min+'" max="'+max+'" step="'+step+'" value="'+value+'" data-preference="'+key+'" data-suffix="'+e(suffix)+'"></label>';
const btn=(action,label,symbol='',kind='button',value='')=>'<button type="button" class="'+kind+'" data-preference-action="'+action+'" data-value="'+e(value)+'">'+
  (symbol?icon(symbol):'')+e(label)+'</button>';
const swatch=(key,label,value,fallback)=>'<div class="pref-color"><label class="field">'+e(label)+'<input type="color" data-preference="'+key+'" value="'+e(value||fallback)+'"></label>'+
  btn('reset-color','Couleur du thème','','text-button',key)+'</div>';

export class Preferences {
  constructor({store,modal,show,bridge,labels,nav,getView,globalShortcut,refresh,applyVisual,notify,playSound}) {
    Object.assign(this,{store,modal,show,bridge,labels,nav,getView,globalShortcut,refresh,applyVisual,notify,playSound});
    this.system=matchMedia('(prefers-reduced-motion: reduce)');
    this.views=Object.keys(labels);
    const saved=object(store.read(settingsKey,{}));
    this.values=cleanPreferences({appearance:store.read('appearance','day'),palette:store.read('theme','Spectrum'),
      ...saved,pins:saved.pins??store.read('pinned-spaces',null)},nav,this.views);
    this.profiles=Object.entries(object(store.read('personalisation-profils',{}))).filter(([id])=>name(id)===id).slice(0,20);
    this.space='home';
    this.system.addEventListener('change',()=>this.apply());
    modal.addEventListener('input',event=>this.field(event.target));
    modal.addEventListener('change',event=>{
      const input=event.target;
      if(input.id==='pref-space') {this.space=input.value;this.open('spaces','pref-space');}
      if(input.id==='pref-import') void this.importFile(input.files?.[0]);
      if(input.dataset.shortcut) this.saveShortcut(input);
    });
    modal.addEventListener('click',event=>{
      const button=event.target.closest('button[data-preference-action]');
      if(button) void this.action(button).catch(error=>this.notify(error.message));
    });
  }

  get reduced() {return this.values.motion==='reduced'||(this.values.motion==='system'&&this.system.matches);}
  get quiet() {return inQuietPeriod(this.values);}
  get tone() {return {soft:440,clear:660,low:330}[this.values.soundTone];}
  getTitle(id) {return this.values.names[id]||this.labels[id];}
  save() { this.store.write(settingsKey,this.values); }
  set(key,value) {
    this.values=cleanPreferences({...this.values,[key]:value},this.nav,this.views);
    this.save();
    this.apply();
  }

  setPanel(panel,open) {
    const view=this.getView();
    this.values.panels[view][panel]=open;
    this.save();
    this.apply();
  }

  systemCode() {return shortcutCode((this.globalShortcut()||'').replace('CommandOrControl','Ctrl').replace('Control','Ctrl'));}

  shortcut(event) {
    if(event.repeat||event.isComposing||event.getModifierState('AltGraph')) return '';
    const key=event.key.length===1?event.key.toUpperCase():event.code.replace(/^Key/,'');
    const code=shortcutCode([...(event.ctrlKey||event.metaKey?['Ctrl']:[]),...(event.altKey?['Alt']:[]),
      ...(event.shiftKey?['Shift']:[]),key].join('+'));
    if(!code||this.systemCode()===code) return '';
    return Object.entries(this.values.shortcuts[this.getView()]).find(([,binding])=>binding===code)?.[0]||'';
  }

  saveShortcut(input) {
    const command=input.dataset.shortcut;
    if(!Object.hasOwn(shortcuts,command)) return;
    const current=this.values.shortcuts[this.space];
    const code=shortcutCode(input.value.trim());
    const live=this.modal.querySelector('#pref-binding-status');
    if(input.value.trim()&&(!code||reserved.has(code)||this.systemCode()===code||
      Object.entries(current).some(([id,value])=>id!==command&&value===code))) {
      input.setAttribute('aria-invalid','true');
      live.textContent=!code?'Saisis deux modificateurs et une lettre, par exemple Alt+Shift+J.':'Cette combinaison est déjà utilisée dans cet espace ou par Asterelle.';
      return;
    }
    if(code) current[command]=code; else delete current[command];
    input.removeAttribute('aria-invalid');
    input.value=code;
    this.save();
    live.textContent=code?'Raccourci enregistré.':'Raccourci retiré.';
  }
  setPin(id,value) {
    if(!this.nav.includes(id)) return;
    this.values.pins=this.nav.filter(item=>item===id?value:this.values.pins.includes(item));
    this.save();
    this.apply();
  }

  apply() {
    const values=this.values;
    const root=document.documentElement;
    const style=root.style;
    const view=this.getView();
    const local=values.tints[view];
    const palette=local||values.accent;
    const variables={'--space-scale':values.scale[view]/100,'--reading-leading':values.leading,
      '--reading-width':values.width+'ch','--reading-padding':values.margin+'px',
      '--library-width':values.libraryWidth+'px','--inspector-width':values.inspectorWidth+'px',
      '--marker-work':outlines[values.workMark],'--marker-wait':outlines[values.waitMark],'--marker-done':outlines[values.doneMark],
      '--reading-font':{default:'var(--ui)',serif:'Georgia, serif',human:'Verdana, sans-serif',mono:'var(--mono)'}[values.font]};
    for(const [key,value] of Object.entries(variables)) style.setProperty(key,value);
    style.setProperty('--custom-accent',palette||'');
    if(palette) {
      const rgb=palette.slice(1).match(/.{2}/g).map(value=>parseInt(value,16)/255)
        .map(value=>value<=.04045?value/12.92:((value+.055)/1.055)**2.4);
      const luminance=rgb[0]*.2126+rgb[1]*.7152+rgb[2]*.0722;
      style.setProperty('--custom-ink',luminance>.179?'#000000':'#ffffff');
    } else style.removeProperty('--custom-ink');
    Object.assign(root.dataset,{customAccent:palette?'true':'false',contrast:String(values.contrast),
      targets:String(values.targets),density:values.density,surface:values.surface,motion:this.reduced?'reduced':'full',vision:values.vision,
      librarySide:values.librarySide,inspectorSide:values.inspectorSide,touch:String(values.touch),detail:values.detail,
      workMark:values.workMark,waitMark:values.waitMark,doneMark:values.doneMark});
    const tabs=document.querySelector('.tabs');
    const before=tabs.querySelector('[data-action=spaces]');
    for(const id of values.order) {
      const button=tabs.querySelector('[data-view="'+id+'"]');
      const label=this.getTitle(id);
      if(button.getAttribute('aria-label')!==label) {
        button.setAttribute('aria-label',label);
        button.title=label;
        button.querySelector('span').textContent=label;
      }
      button.hidden=!values.pins.includes(id);
    }
    const actualOrder=[...tabs.querySelectorAll('[data-view]')].map(button=>button.dataset.view).filter(id=>id!=='home');
    if(actualOrder.join()!==values.order.join()) {
      for(const id of values.order) tabs.insertBefore(tabs.querySelector('[data-view="'+id+'"]'),before);
    }
    this.applyVisual(this.reduced,values.appearance,values.palette,values.panels[view]);
  }

  field(input) {
    if(this.modal.dataset.mode!=='preferences'||!input.dataset.preference) return;
    const key=input.dataset.preference;
    const old=this.values;
    const value=input.type==='checkbox'?input.checked:input.type==='range'?Number(input.value):input.value;
    if(input.type==='range') input.parentElement.querySelector('.pref-value').textContent=value+(input.dataset.suffix||'');
    if(key==='spaceScale') this.values={...old,scale:{...old.scale,[this.space]:value}};
    else if(key==='spaceName') this.values={...old,names:{...old.names,[this.space]:value}};
    else if(key==='spaceTint') this.values={...old,tints:{...old.tints,[this.space]:value}};
    else if(key.startsWith('pin-')) {
      this.setPin(key.slice(4),value);
      return;
    } else this.values={...old,[key]:value};
    this.values=cleanPreferences(this.values,this.nav,this.views);
    this.save();
    this.apply();
    if(['sections','guide','day','pages','spaceName','keepDraft','detail'].includes(key)) this.refresh();
  }

  open(panel='style',focus='') {
    this.panel=panel;
    const prefs=this.values;
    const sections={style:'Apparence',spaces:'Espaces',layout:'Disposition',read:'Lecture',comfort:'Confort',profiles:'Profils'};
    const tabs='<nav class="pref-tabs" aria-label="Réglages de personnalisation">'+Object.entries(sections)
      .map(([id,label])=>'<button type="button" class="button" data-preference-action="tab" data-value="'+id+'" aria-pressed="'+(id===panel)+'">'+label+'</button>').join('')+'</nav>';
    const heading='<div class="pref-intro"><p>Les changements s’appliquent au fur et à mesure.</p></div>';
    let fields;
    if(panel==='spaces') fields=
      '<label class="field">Espace à personnaliser<select id="pref-space">'+this.views.map(id=>'<option value="'+id+'"'+(this.space===id?' selected':'')+'>'+e(this.labels[id])+'</option>').join('')+'</select></label>'+
      '<div class="pref-pair">'+range('spaceScale','Taille dans cet espace',prefs.scale[this.space],80,150,5,' %')+
      swatch('spaceTint','Couleur de cet espace',prefs.tints[this.space],prefs.accent||'#6d4aa7')+'</div>'+
      (this.nav.includes(this.space)?'<label class="field">Nom affiché dans le menu<input type="text" maxlength="30" data-preference="spaceName" value="'+e(prefs.names[this.space])+'" placeholder="'+e(this.labels[this.space])+'"></label>':'')+
      '<details class="pref-order"><summary>Raccourcis dans cet espace</summary><p class="small-copy">Utilise deux modificateurs et une lettre, par exemple Alt+Shift+J. Vide le champ pour retirer le raccourci.</p>'+
      '<div class="pref-pair">'+Object.entries(shortcuts).map(([id,label])=>'<label class="field">'+e(label)+
        '<input type="text" maxlength="26" autocomplete="off" spellcheck="false" data-shortcut="'+id+'" value="'+e(prefs.shortcuts[this.space][id]||'')+'"></label>').join('')+
      '</div><p id="pref-binding-status" role="status"></p></details>'+
      controls('start','Espace à l’ouverture',prefs.start,Object.fromEntries(['home',...this.nav].map(id=>[id,this.getTitle(id)])))+
      '<fieldset class="pref-order"><legend>Ordre et visibilité du menu</legend>'+prefs.order.map((id,index)=>{
        const title=this.getTitle(id);
        const move=(dir,label,symbol,disabled)=>'<button type="button" class="icon-button" data-preference-action="'+dir+'" data-value="'+id+'" title="'+e(label)+'" aria-label="'+e(label)+'" '+(disabled?'disabled':'')+'>'+icon(symbol)+'</button>';
        return '<div>'+checkbox('pin-'+id,title,prefs.pins.includes(id))+move('up','Monter '+title,'chevron-up',index===0)+
          move('down','Descendre '+title,'chevron-down',index===prefs.order.length-1)+'</div>';
      }).join('')+'</fieldset>';
    if(panel==='style') fields='<div class="pref-pair">'+
      controls('appearance','Mode clair ou nuit',prefs.appearance,{day:'Atelier clair',night:'Atelier de nuit'})+
      controls('palette','Palette',prefs.palette,palettes)+swatch('accent','Couleur principale',prefs.accent,'#6d4aa7')+
      controls('surface','Fond des espaces',prefs.surface,surfaces)+
      controls('density','Espacement des commandes',prefs.density,{standard:'Standard',compact:'Compact',large:'Aéré'})+
      controls('vision','Simuler la perception des couleurs',prefs.vision,vision)+'</div>'+
      '<div class="pref-checks">'+checkbox('contrast','Contraste renforcé',prefs.contrast)+checkbox('targets','Grandes zones de clic et de toucher',prefs.targets)+
      checkbox('touch','Disposition tactile avec navigation en bas',prefs.touch)+'</div>'+
      '<fieldset class="pref-order"><legend>Repères d’état</legend><div class="pref-mark-pair">'+
      controls('workMark','En cours',prefs.workMark,marks)+controls('waitMark','En attente',prefs.waitMark,marks)+controls('doneMark','Terminé',prefs.doneMark,marks)+
      '</div></fieldset><div class="pref-sample"><span><i class="state-mark" data-mark="done" aria-hidden="true"></i> Terminé</span>'+
      '<span><i class="state-mark" data-mark="wait" aria-hidden="true"></i> En attente</span><span><i class="state-mark" data-mark="work" aria-hidden="true"></i> En cours</span></div>';
    if(panel==='read') fields=
      controls('font','Police de lecture',prefs.font,fonts)+
      '<div class="pref-pair">'+range('leading','Interligne',prefs.leading,1.25,2.4,.05)+range('width','Largeur du texte',prefs.width,38,100,1,' caractères')+
      range('margin','Marge intérieure',prefs.margin,8,66,2,' px')+controls('pages','Lecture d’une note',prefs.pages,{continuous:'Défilement continu',section:'Une section à la fois'})+'</div>'+
      '<div class="pref-checks">'+checkbox('guide','Ajouter une ligne-guide mobile',prefs.guide)+checkbox('sections','Afficher un aperçu de chaque section',prefs.sections)+
      checkbox('keepDraft','Garder mes notes en brouillon jusqu’à enregistrement',prefs.keepDraft)+'</div>'+
      '<p class="pref-reading-sample">Les premières lucioles sortent à la tombée du jour. Le sentier longe une clairière où l’on peut s’arrêter et regarder les points lumineux.</p>';
    if(panel==='layout') fields='<div class="pref-pair">'+
      controls('librarySide','Côté du coffre Markdown',prefs.librarySide,{left:'Gauche',right:'Droite'})+
      controls('inspectorSide','Côté du panneau d’informations',prefs.inspectorSide,{left:'Gauche',right:'Droite'})+
      range('libraryWidth','Largeur du coffre',prefs.libraryWidth,180,342,1,' px')+
      range('inspectorWidth','Largeur des informations',prefs.inspectorWidth,174,320,1,' px')+
      controls('detail','Présentation des projets',prefs.detail,{full:'Détaillée',brief:'Courte'})+'</div>'+
      '<p class="small-copy">Asterelle retient les panneaux que tu ouvres et fermes dans chaque espace.</p>'+
      '<div class="pref-actions">'+btn('panel-default','Rétablir l’ouverture automatique des panneaux')+'</div>';
    if(panel==='comfort') fields=
      controls('motion','Animations et mouvements de caméra',prefs.motion,{system:'Suivre le système',reduced:'Réduire',full:'Standard'})+
      '<div class="pref-checks">'+checkbox('day','Agenda simplifié',prefs.day)+checkbox('feedback','Confirmation visuelle après enregistrement',prefs.feedback)+
      checkbox('sound','Son bref pour les alertes',prefs.sound)+checkbox('confirmDelete','Confirmer la suppression des rendez-vous',prefs.confirmDelete)+'</div>'+
      '<div class="pref-pair">'+controls('soundTone','Signal des alertes',prefs.soundTone,sounds)+btn('play-sound','Écouter le signal','volume')+'</div>'+
      '<fieldset class="pref-times"><legend>Horaires silencieux chaque jour</legend><div class="pref-pair">'+
      ['quietFrom','quietTo'].map((key,i)=>'<label class="field">'+(i?'Fin':'Début')+'<input type="time" data-preference="'+key+'" value="'+prefs[key]+'"></label>').join('')+
      '</div>'+btn('quiet-clear','Effacer les horaires','','text-button')+'</fieldset>';
    if(panel==='profiles') fields=
      '<label class="field">Nom de la configuration<input id="pref-profile" maxlength="30" placeholder="Ex. Lecture du soir"></label>'+
      '<div class="pref-actions">'+btn('profile-save','Enregistrer la configuration','check')+'</div>'+
      this.profiles.map(([id])=>'<div class="pref-profile"><strong>'+e(id)+'</strong>'+btn('profile-use','Appliquer','','button',id)+
      btn('profile-delete','Retirer','','text-button',id)+'</div>').join('')+
      '<div class="pref-actions">'+btn('export','Exporter les préférences','download')+btn('import','Importer les préférences','file')+
      '<input id="pref-import" type="file" accept=".json,application/json" hidden></div>';
    this.show('preferences','Personnaliser Asterelle',heading+tabs+'<div class="pref-panel">'+fields+'</div>',false);
    if(focus) {
      const target=focus==='pref-space'?this.modal.querySelector('#pref-space'):
        [...this.modal.querySelectorAll('[data-preference-action]')].find(item=>item.dataset.preferenceAction+'-'+item.dataset.value===focus&&!item.disabled);
      (target||this.modal.querySelector('.pref-tabs [aria-pressed=true]'))?.focus({preventScroll:true});
    }
  }

  async importFile(file) {
    if(!file) return;
    try {
      if(file.size>96_000) throw new Error('Choisis un fichier de préférences Asterelle de moins de 96 Ko.');
      const data=JSON.parse(await file.text());
      if(data?.format!=='asterelle-preferences'||data.version!==1||!data.values||Array.isArray(data.values)||typeof data.values!=='object') {
        throw new Error('Ce fichier ne contient pas de préférences Asterelle compatibles.');
      }
      this.values=cleanPreferences(data.values,this.nav,this.views);
      this.save();
      this.apply();
      this.refresh();
      this.open('profiles','import-');
      this.notify('Préférences importées.');
    } catch(error) {this.notify(error.message);}
  }

  async action(button) {
    const {preferenceAction:action,value}=button.dataset;
    if(action==='tab') {this.open(value,'tab-'+value);return;}
    if(action==='play-sound') {await this.playSound();return;}
    if(action==='reset-color') {
      if(value==='spaceTint') this.values.tints[this.space]=''; else this.values.accent='';
    }
    if(action==='quiet-clear') Object.assign(this.values,{quietFrom:'',quietTo:''});
    if(action==='panel-default') this.values.panels[this.getView()]={library:null,inspector:null};
    if(action==='up'||action==='down') {
      const sequence=this.values.order;
      const from=sequence.indexOf(value),to=from+(action==='up'?-1:1);
      if(from<0||to<0||to>=sequence.length) return;
      [sequence[from],sequence[to]]=[sequence[to],sequence[from]];
    }
    if(action==='export') {
      const json=JSON.stringify({format:'asterelle-preferences',version:1,values:this.values},null,2);
      if(await this.bridge.exportFile('json','Préférences Asterelle.json',new TextEncoder().encode(json))) this.notify('Préférences exportées.');
      return;
    }
    if(action==='import') {this.modal.querySelector('#pref-import').click();return;}
    if(action==='profile-save') {
      const input=this.modal.querySelector('#pref-profile'),title=name(input.value);
      if(!title) {input.focus();throw new Error('Donne un nom à cette configuration.');}
      const count=this.profiles.filter(([id])=>id!==title);
      if(count.length>=20) throw new Error('Retire un profil avant d’en ajouter un autre.');
      this.profiles=[...count,[title,structuredClone(this.values)]];
      this.notify('Configuration enregistrée.');
    }
    if(action==='profile-use') {
      const profile=this.profiles.find(([id])=>id===value);
      if(!profile) return;
      this.values=cleanPreferences(profile[1],this.nav,this.views);
      this.refresh();
      this.notify('Configuration appliquée.');
    }
    if(action==='profile-delete') this.profiles=this.profiles.filter(([id])=>id!==value);
    if(action.startsWith('profile-')) this.store.write('personalisation-profils',Object.fromEntries(this.profiles));
    this.save();
    this.apply();
    this.refresh();
    this.open(this.panel,action+'-'+value);
  }
}
