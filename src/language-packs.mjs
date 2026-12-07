import { escapeHtml as e } from './model.mjs';

const sample={locale:'en',name:'English',strings:{Accueil:'Home',Notes:'Notes',Atlas:'Atlas',Agenda:'Calendar',Journal:'Journal',Coworking:'Coworking',
  Assistant:'Assistant',Espaces:'Spaces',Rechercher:'Search',Réglages:'Settings',Exporter:'Export',Fermer:'Close',Annuler:'Cancel',
  'Créer un projet':'Create a project','Nouveau projet':'New project','Nouvelle note':'New note','Mon atelier':'My workshop','Mes projets':'My projects',
  'À portée de main':'Quick actions','Notes récentes':'Recent notes','Ouvrir les notes':'Open notes','Coffre local':'Local vault',
  'Revenir à l’atelier':'Back to the workshop','Premiers pas':'Getting started','Choisir un coffre':'Choose a vault','Modifier':'Edit',Aperçu:'Preview',
  'Ouvrir un dossier Markdown':'Open a Markdown folder','Capture rapide':'Quick capture','Personnaliser Asterelle':'Customize Asterelle',
  'Fichiers':'Files','Revenir au projet':'Back to the project','Sauvegardes chiffrées':'Encrypted backups','Récupérer le travail en cours':'Recover your work',
  'Enregistrer':'Save','Supprimer':'Delete','Créer mon projet':'Create my project',Suivant:'Next',Précédent:'Previous',Terminer:'Finish',
  'Navigation au clavier':'Keyboard navigation','Découvrir la mise à jour':'Explore the update','Table de données':'Data table',
  'Outils des notes':'Note tools','Revoir le guide pas à pas':'Open the step-by-step guide','Vie quotidienne':'Everyday life','Mon suivi':'My progress',
  'Atelier 2D':'2D workshop','Ouvrir la scène 3D':'Open the 3D scene','Travail d’équipe':'Team workspace','Mise en page':'Page layout'}};
const protect='textarea,input,[contenteditable=true],code,pre,.note-body,[data-note],.note-header h1,.project-heading h1,.studio-project-title,.ellipsis,.toast';
const labels='button,label,legend,summary,h1,h2,h3,option';
const attrs=['title','aria-label','placeholder'];
const permitted=/^[A-Za-z]{2,3}(?:-[A-Za-z0-9]{2,8}){0,3}$/;
const known=(dictionary,key)=>Object.hasOwn(dictionary,key);
const clean=value=>String(value??'').trim();
const size=1800;

export function languagePack(raw) {
  if(!raw||!permitted.test(raw.locale)||typeof raw.name!=='string'||!clean(raw.name)||typeof raw.strings!=='object'||Array.isArray(raw.strings)||!raw.strings) {
    throw new Error('Choisis un fichier JSON avec locale, name et strings.');
  }
  const entries=Object.entries(raw.strings);
  if(entries.length>10_000||entries.some(([key,value])=>!key.trim()||key.length>size||typeof value!=='string'||value.length>size)) throw new Error('Le fichier contient des libellés invalides.');
  return {locale:raw.locale,name:clean(raw.name).slice(0,100),strings:Object.fromEntries(entries)};
}

export class LanguagePacks {
  constructor({store,modal,show,exportFile}) {
    Object.assign(this,{store,modal,show,exportFile});
    const stored=store.read('language-packs',[]);
    this.packs=Array.isArray(stored)?stored.filter(row=>row?.locale&&row.strings):[];
    this.active=store.read('language-current','fr');
    this.origins=new WeakMap();this.visited=new Set();this.pending=new Set();
  }

  get dictionary() {return (this.packs.find(row=>row.locale===this.active)|| (this.active==='en'?sample:null))?.strings||{};}

  start(root) {
    this.root=root;
    this.observe=new MutationObserver(changes=>{
      for(const row of changes) this.pending.add(row.target.nodeType===3?row.target.parentElement:row.target);
      if(!this.frame) this.frame=requestAnimationFrame(()=>{
        this.frame=0;const items=[...this.pending];this.pending.clear();
        for(const target of items) if(target?.isConnected) this.scan(target);
      });
    });
    this.observe.observe(root,{childList:true,subtree:true,characterData:true,attributes:true,attributeFilter:attrs});
    this.apply();
  }

  apply() {
    document.documentElement.lang=this.active;
    if(this.root) this.scan(this.root);
  }

  translate(node,key,value,write) {
    const fields=this.origins.get(node)||new Map();
    let previous=fields.get(key);
    if(!previous||previous.last!==value) previous={original:value,last:value};
    const original=previous.original,trimmed=clean(original);
    if(trimmed&&trimmed.length<=size) this.visited.add(trimmed);
    const same=this.dictionary[trimmed];
    const next=trimmed&&known(this.dictionary,trimmed)&&same?original.replace(trimmed,()=>same):original;
    previous.last=next;fields.set(key,previous);this.origins.set(node,fields);
    if(next!==value) write(next);
  }

  scan(root) {
    const elements=(root.matches?.(labels)?[root]:[]).concat([...root.querySelectorAll(labels)]);
    for(const element of elements) {
      if(element.closest(protect)||element.closest('[data-language-panel]')) continue;
      for(const node of element.childNodes) {
        if(node.nodeType===3) this.translate(node,'text',node.nodeValue,value=>node.nodeValue=value);
        if(node.nodeType===1&&node.tagName==='SPAN'&&!node.closest(protect)&&node.childNodes.length===1&&node.firstChild?.nodeType===3) {
          const text=node.firstChild;this.translate(text,'text',text.nodeValue,value=>text.nodeValue=value);
        }
      }
      for(const attr of attrs) if(element.hasAttribute(attr)) this.translate(element,attr,element.getAttribute(attr),value=>element.setAttribute(attr,value));
    }
  }

  open() {
    const translations=this.dictionary;
    const names=[{locale:'fr',name:'Français'},sample,...this.packs.filter(row=>row.locale!=='en')];
    const total=this.visited.size,translated=this.active==='fr'?total:[...this.visited].filter(key=>known(translations,key)&&translations[key]).length;
    const missing=[...this.visited].filter(key=>this.active!=='fr'&&!(known(translations,key)&&translations[key])).sort((a,b)=>a.localeCompare(b,'fr'));
    this.show('language-packs','Langue de l’interface','<div class="section-stack" data-language-panel>'+ 
      '<label class="field">Langue affichée<select name="locale" aria-label="Langue affichée">'+names.map(row=>
        '<option value="'+e(row.locale)+'"'+(row.locale===this.active?' selected':'')+'>'+e(row.name)+'</option>').join('')+'</select></label>'+ 
      '<p>'+translated+' libellés traduits sur '+total+' rencontrés dans les écrans ouverts.</p>'+ 
      '<label class="field">Importer un fichier de langue JSON<input name="pack" type="file" accept=".json,application/json"></label>'+ 
      '<button class="button" type="button" data-locale-export>Exporter les libellés à traduire</button>'+ 
      (missing.length?'<details><summary>Libellés restant à traduire</summary><ul>'+missing.slice(0,80).map(value=>'<li>'+e(value)+'</li>').join('')+'</ul></details>':'')+
      '<p class="small-copy" role="status"></p></div>');
    const panel=this.modal.querySelector('[data-language-panel]'),status=panel.querySelector('[role=status]');
    const select=locale=>{
      this.active=locale;this.store.write('language-current',locale);this.apply();this.open();
    };
    panel.querySelector('[name=locale]').addEventListener('change',event=>select(event.target.value));
    panel.querySelector('[name=pack]').addEventListener('change',async event=>{
      try {
        const file=event.target.files[0];
        if(!file?.size||file.size>2_000_000) throw new Error('Choisis un fichier JSON de moins de 2 Mo.');
        const pack=languagePack(JSON.parse(await file.text()));
        if(pack.locale==='fr') throw new Error('Le français est la langue source. Choisis un autre code de langue.');
        this.packs=[...this.packs.filter(row=>row.locale!==pack.locale),pack].slice(-20);
        this.store.write('language-packs',this.packs);select(pack.locale);
      } catch(error) {if(panel.isConnected) status.textContent=error.message;}
    });
    panel.querySelector('[data-locale-export]').addEventListener('click',async()=>{
      try {
        const values=[...this.visited].sort((a,b)=>a.localeCompare(b,'fr'));
        await this.exportFile('Asterelle-langue',JSON.stringify({name:'Langue à traduire',locale:'xx',strings:Object.fromEntries(values.map(key=>[key,this.dictionary[key]||'']))},null,2));
      } catch(error) {if(panel.isConnected) status.textContent=error.message;}
    });
  }
}
