import { escapeHtml as e, titleOf } from './model.mjs';
import { store } from './storage.mjs';
import { candidateClaims, manuscriptSections, moveChapter, namesInManuscript } from './manuscript.mjs';

const tabs={outline:'Plan',versions:'Variantes',checks:'Vérifications',exports:'Exports'};
const action=(kind,label,id='',style='button')=>'<button type="button" class="'+style+'" data-manuscript="'+kind+'" data-value="'+e(id)+'">'+e(label)+'</button>';
const input=(label,name,value,attrs='')=>'<label class="field">'+e(label)+'<input name="'+name+'" value="'+e(value??'')+'" '+attrs+'></label>';
const area=(label,name,value,rows=4)=>'<label class="field">'+e(label)+'<textarea name="'+name+'" rows="'+rows+'">'+e(value??'')+'</textarea></label>';
const validUrl=value=>{
  const url=new URL(value);
  if(!['https:','http:'].includes(url.protocol)||url.username||url.password) throw new Error('Choisis un lien de source HTTP ou HTTPS.');
  return url.href;
};

export class ManuscriptStudio {
  constructor({modal,show,bridge,get,save}) {
    Object.assign(this,{modal,show,bridge,get,save});
    modal.addEventListener('click',event=>{
      const control=event.target.closest('button[data-manuscript]');
      if(!control||!this.editor?.panel.contains(control)) return;
      const {manuscript:kind,value}=control.dataset;
      void this.action(kind,value).catch(error=>this.feedback(error.message));
    });
  }

  open() {
    const source=this.get();
    if(!source) return;
    this.show('manuscript','Atelier du manuscrit','<div data-manuscript-panel class="section-stack"><nav class="field-line" aria-label="Outils du manuscrit">'+
      Object.entries(tabs).map(([id,label])=>action('tab',label,id)).join('')+'</nav><div data-manuscript-view></div><p role="status" data-manuscript-status></p></div>',false);
    this.editor={source,tab:'outline',panel:this.modal.querySelector('[data-manuscript-panel]'),chapter:0,busy:false};
    this.paint();
  }

  key() {
    const {source}=this.editor;
    return 'manuscript:'+JSON.stringify([source.key,source.path]);
  }

  metadata() {
    return store.read(this.key(),{versions:[],names:[],claims:{}});
  }

  feedback(message) {
    this.editor?.panel.querySelector('[data-manuscript-status]').replaceChildren(message);
  }

  paint() {
    const edit=this.editor;
    if(!edit.panel.isConnected) return;
    for(const node of edit.panel.querySelectorAll('button[data-manuscript="tab"]')) node.setAttribute('aria-pressed',String(node.dataset.value===edit.tab));
    const {source,tab}=edit,sections=manuscriptSections(source.text),meta=this.metadata();
    const target=edit.panel.querySelector('[data-manuscript-view]');
    if(tab==='outline') target.innerHTML=sections.length?'<ol class="manuscript-outline">'+sections.map((section,index)=>{
      const peers=sections.filter(row=>row.parent===section.parent),position=peers.indexOf(section);
      return '<li style="--outline-depth:'+section.level+'"><strong>'+e(section.title)+'</strong><div class="field-line">'+
        (position?action('up','Monter '+section.title,index,'text-button'):'')+
        (position<peers.length-1?action('down','Descendre '+section.title,index,'text-button'):'')+'</div></li>';
    }).join('')+'</ol>':'<p class="small-copy">Ajoute des titres Markdown pour organiser le manuscrit.</p>';
    if(tab==='versions') {
      if(!sections.length) {target.innerHTML='<p class="small-copy">Ajoute d’abord un titre de chapitre dans ta note.</p>';return;}
      if(!sections[edit.chapter]) edit.chapter=0;
      const active=sections[edit.chapter],body=source.text.slice(active.body,active.end);
      const original=body.trim();
      const versions=meta.versions.filter(row=>row.chapter===active.title);
      target.innerHTML='<label class="field">Chapitre<select data-manuscript-chapter aria-label="Chapitre">'+sections.map(row=>
        '<option value="'+row.index+'"'+(active.index===row.index?' selected':'')+'>'+e(row.title)+'</option>').join('')+'</select></label>'+
        '<div class="manuscript-compare"><section class="card"><h3>Texte dans la note</h3><p>'+e(original)+'</p></section>'+
        '<form class="card section-stack" data-variant-form>'+input('Nom de la variante','name','','maxlength="80" required')+
        area('Texte de la variante','text',edit.variantText??original,6)+'</form></div>'+
        '<div class="field-line">'+action('save-variant','Enregistrer la variante')+'</div>'+
        (versions.length?'<ul class="manuscript-outline">'+versions.map(row=>'<li><strong>'+e(row.name)+'</strong><div class="field-line">'+
          action('load-version','Relire '+row.name,row.id,'text-button')+action('use-version','Insérer '+row.name+' dans la note',row.id,'text-button')+
          '</div></li>').join('')+'</ul>':'');
      target.querySelector('[data-manuscript-chapter]').addEventListener('change',event=>{
        edit.chapter=Number(event.target.value);edit.variantText=null;this.paint();
      });
    }
    if(tab==='checks') {
      const claims=candidateClaims(source.text),aliases=namesInManuscript(source.text,meta.names);
      target.innerHTML='<section class="section-stack"><h3>Affirmations à vérifier</h3>'+
        (claims.length?'<ol class="manuscript-outline">'+claims.map((row,index)=>{
          const check=meta.claims[row.key];
          return '<li><div><strong>'+e(row.sentence)+'</strong><small>'+e(row.section)+(check?' · Source notée':' · À vérifier')+'</small>'+
            (check?'<p>'+e(check)+'</p>':'')+'</div>'+action('claim',check?'Modifier la source':'Noter une source',index,'text-button')+'</li>';
        }).join('')+'</ol>':'<p class="small-copy">Aucune affirmation chiffrée ou sans référence repérée.</p>')+
        (edit.claim!==undefined?'<form class="section-stack" data-claim-form>'+input('Lien de vérification','link',meta.claims[claims[edit.claim]?.key],
          'type="url" required maxlength="250"')+action('save-claim','Enregistrer la source')+'</form>':'')+
        '</section><section class="section-stack"><h3>Noms et appellations</h3>'+
        '<form class="field-line" data-names-form>'+input('Nom à conserver','preferred','','required maxlength="100"')+
        input('Variantes à repérer, séparées par une virgule','variants','','required maxlength="500"')+
        action('add-name','Vérifier ces noms')+'</form>'+
        (aliases.length?'<ul class="manuscript-outline">'+aliases.map(row=>'<li><span>'+e(row.variant)+' → '+e(row.preferred)+
          '</span><small>'+e(row.section)+'</small></li>').join('')+'</ul>':
          '<p class="small-copy">'+(meta.names.length?'Aucune occurrence des variantes enregistrées.':'Indique le nom de référence et les autres appellations à rechercher.')+'</p>')+
        '</section>';
    }
    if(tab==='exports') target.innerHTML='<div class="field-line">'+action('epub','Exporter en EPUB')+action('docx','Exporter en DOCX')+'</div>'+
      '<p class="small-copy">Les exports reprennent la version enregistrée de la note, avec ses titres, ses citations et ses notes.</p>';
  }

  async write(text) {
    const edit=this.editor;
    if(edit.busy) return;
    edit.busy=true;
    try {
      await this.save(edit.source,text);
      const next=this.get();
      if(this.editor===edit&&next?.path===edit.source.path) {
        edit.source=next;this.paint();this.feedback('Manuscrit enregistré.');
      }
    } finally {edit.busy=false;}
  }

  async action(kind,value) {
    const edit=this.editor,{source,panel}=edit;
    if(edit.busy) return;
    const sections=manuscriptSections(source.text),meta=this.metadata();
    if(kind==='tab'){edit.tab=value;edit.claim=undefined;this.feedback('');this.paint();return;}
    if(kind==='up'||kind==='down') {
      await this.write(moveChapter(source.text,Number(value),kind==='up'?-1:1));
      return;
    }
    if(kind==='save-variant') {
      const data=new FormData(panel.querySelector('[data-variant-form]'));
      const name=String(data.get('name')).trim().slice(0,80),text=String(data.get('text')).trim();
      if(!name||!text||text.length>22000) throw new Error('Donne un nom à la variante et limite son texte à 22 000 caractères.');
      const chapter=sections[edit.chapter]?.title;
      if(!chapter) throw new Error('Choisis un chapitre.');
      const saved={id:crypto.randomUUID(),chapter,name,text};
      meta.versions=[saved,...meta.versions.filter(row=>row.chapter!==chapter||row.name!==name)].slice(0,30);
      store.write(this.key(),meta);edit.variantText=text;this.paint();this.feedback('Variante enregistrée dans l’atelier.');
    }
    if(kind==='load-version'||kind==='use-version') {
      const row=meta.versions.find(item=>item.id===value),chapter=sections[edit.chapter];
      if(!row||!chapter||row.chapter!==chapter.title) return;
      if(kind==='load-version') {edit.variantText=row.text;this.paint();}
      else {
        const nl=source.text.includes('\r\n')?'\r\n':'\n';
        const content=row.text.replace(/\r?\n/g,nl);
        const previous=source.text.slice(chapter.body,chapter.end).trim();
        if(previous&&previous!==content.trim()&&!meta.versions.some(entry=>entry.chapter===chapter.title&&entry.text===previous)) {
          meta.versions=[{id:crypto.randomUUID(),chapter:chapter.title,name:'Avant '+row.name,text:previous},...meta.versions].slice(0,30);
          store.write(this.key(),meta);
        }
        await this.write(source.text.slice(0,chapter.body)+content+nl+nl+source.text.slice(chapter.end));
      }
    }
    if(kind==='claim') {edit.claim=Number(value);this.paint();}
    if(kind==='save-claim') {
      const row=candidateClaims(source.text)[edit.claim];
      if(!row) throw new Error('Retrouve cette affirmation dans la version actuelle.');
      const data=new FormData(panel.querySelector('[data-claim-form]'));
      meta.claims[row.key]=validUrl(data.get('link'));
      store.write(this.key(),meta);edit.claim=undefined;this.paint();this.feedback('Source enregistrée.');
    }
    if(kind==='add-name') {
      const data=new FormData(panel.querySelector('[data-names-form]'));
      const preferred=String(data.get('preferred')).trim().slice(0,100);
      const variants=String(data.get('variants')).split(',').map(line=>line.trim()).filter(line=>line&&line.toLowerCase()!==preferred.toLowerCase()).slice(0,12);
      if(!preferred||!variants.length) throw new Error('Indique le nom à retenir et au moins une variante.');
      meta.names=[{preferred,variants},...meta.names.filter(row=>row.preferred!==preferred)].slice(0,20);
      store.write(this.key(),meta);this.paint();
    }
    if(kind==='epub'||kind==='docx') {
      edit.busy=true;
      try {
        const {makeDocx,makeEpub}=await import('./manuscript-export.mjs');
        const title=titleOf(source.path);
        const file=await (kind==='epub'?makeEpub(title,source.text):makeDocx(title,source.text));
        if(await this.bridge.exportFile(kind,title+'.'+kind,file)) this.feedback('Manuscrit '+kind.toUpperCase()+' exporté.');
      } finally {edit.busy=false;}
    }
  }
}
