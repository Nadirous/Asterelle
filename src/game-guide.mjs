import { escapeHtml, markdown } from './model.mjs';
import { icon } from './icons.mjs';
import './game-guide.css';

const e=escapeHtml;
const action=(id,label,symbol='',kind='button')=>'<button type="button" class="'+kind+'" data-game-guide="'+id+'">'+(symbol?icon(symbol):'')+e(label)+'</button>';
const noteBody=text=>text.replace(/^\uFEFF?(?:---[ \t]*\r?\n(?:[^\r\n]*\r?\n)*?---[ \t]*\r?\n)?(?:#[ \t]+[^\r\n]+(?:\r?\n|$))?/,'').trim();
const guideTitle=title=>'# Guide de '+title+'\n';
export const gameGuidePath=project=>project.folder+'/Guide du jeu.md';

export function guideDraft(title,fields,notes=[]) {
  const clean=value=>typeof value==='string'?value.trim():'';
  const lines=[guideTitle(title).trim(),clean(fields.intro)];
  for(const [key,heading] of [['goal','But du jeu'],['start','Première partie'],['controls','Commandes'],['rules','Règles'],['tips','Conseils']]) {
    const text=clean(fields[key]);
    if(text) lines.push('## '+heading,text);
  }
  for(const note of notes) {
    const body=noteBody(note.text);
    if(body) lines.push('## '+note.title,body);
  }
  return lines.filter(Boolean).join('\n\n')+'\n';
}

export class GameGuide {
  constructor({root,modal,bridge,show,close,notify,save}) {
    Object.assign(this,{root,modal,bridge,show,close,notify,save});
    this.edits=new Map();
    this.choices=new Map();
    root.addEventListener('input',event=>{
      const scope=this.scope;
      if(event.target.id==='guide-draft'&&scope?.panel.contains(event.target)) {
        this.edits.set(scope.id,{text:event.target.value,rev:scope.source.rev});
        this.preview(scope,event.target.value);
      }
    });
    root.addEventListener('click',event=>this.click(event));
    modal.addEventListener('click',event=>this.click(event));
    modal.addEventListener('submit',event=>{
      if(!event.target.matches('form[data-guide-form]')) return;
      event.preventDefault();
      const scope=this.scope,form=event.target;
      if(!scope?.panel.isConnected||this.generation!==scope) return;
      const fields=Object.fromEntries(new FormData(form));
      const ordered=[...form.querySelectorAll('input[name=note]:checked')].map(input=>input.value);
      const notes=ordered.map(path=>scope.notes.find(note=>note.path===path)).filter(Boolean);
      const draft=guideDraft(scope.project.title,fields,notes);
      this.edits.set(scope.id,{text:draft,rev:scope.source.rev});
      this.choices.set(scope.id,{fields,ordered});
      scope.panel.querySelector('#guide-draft').value=draft;
      this.preview(scope,draft);
      this.close();
      scope.panel.querySelector('#guide-draft').focus({preventScroll:true});
    });
  }

  current(scope) {return this.scope===scope&&scope?.panel.isConnected;}

  render(project,source,notes) {
    const id=JSON.stringify([source.key,project.path]);
    if(this.current(this.scope)&&this.scope.id===id) {
      this.scope.notes=notes;
      if(this.scope.source.rev===source.rev&&this.scope.source.blocked===source.blocked) return;
    }
    const edit=this.edits.get(id);
    const conflict=source.blocked||edit&&edit.rev!==source.rev;
    const draft=edit?.text??source.text;
    this.root.innerHTML='<section class="game-guide">'+
      '<button class="text-button project-back" data-action="open-project" data-value="'+e(project.path)+'">'+icon('chevron')+' Revenir au projet</button>'+
      '<header class="asset-header"><div><h1>Guide du jeu</h1><p>'+e(project.title)+'</p></div><div class="field-line">'+
      action('generate','Composer avec les notes','book')+action('save','Enregistrer le guide','check','button primary')+'</div></header>'+
      (conflict?'<p role="alert">La note Guide du jeu a changé dans le coffre. Copie ton brouillon avant de rouvrir le guide.</p>':'')+
      '<div class="guide-workspace"><section class="card section-stack"><h2 id="guide-draft-label">Brouillon</h2>'+
      '<textarea id="guide-draft" aria-labelledby="guide-draft-label" class="roblox-source" rows="16" maxlength="85000">'+e(draft)+'</textarea></section>'+
      '<section class="card section-stack"><h2>Aperçu pour les joueurs</h2><article class="note-body guide-preview"></article>'+
      '<div class="field-line">'+action('markdown','Exporter en Markdown','download')+action('html','Exporter en HTML','download')+'</div></section></div></section>';
    this.scope={id,project,source,notes,conflict,panel:this.root.querySelector('.game-guide')};
    this.preview(this.scope,draft);
  }

  preview(scope,text) {
    scope.panel.querySelector('.guide-preview').innerHTML=markdown(text)||'<p class="small-copy">Le guide est vide.</p>';
  }

  compose(scope) {
    this.generation=scope;
    const last=this.choices.get(scope.id)||{fields:{},ordered:[]};
    function input(key,label,placeholder) {
      return '<label class="field">'+e(label)+'<textarea name="'+key+'" rows="2" maxlength="1200" placeholder="'+e(placeholder)+'">'+e(last.fields[key]||'')+'</textarea></label>';
    }
    const notes=[...last.ordered.map(path=>scope.notes.find(note=>note.path===path)).filter(Boolean),
      ...scope.notes.filter(note=>!last.ordered.includes(note.path))];
    this.show('guide-compose','Composer le guide','<form data-guide-form="compose" class="section-stack">'+
      input('intro','Présentation','Une phrase pour décrire le jeu')+
      input('goal','But du jeu','Ex. Allume les trois lanternes')+
      input('start','Première partie','Où démarrer et que faire en premier')+
      input('controls','Commandes','Clavier, mobile ou manette')+
      input('rules','Règles','Quand la partie prend fin, ce qui aide ou bloque')+
      input('tips','Conseils','Le point où les nouveaux joueurs hésitent')+
      (notes.length?'<fieldset class="guide-pick"><legend>Notes du projet à reprendre</legend>'+
        notes.map(note=>'<div class="guide-note-choice"><label><input type="checkbox" name="note" value="'+e(note.path)+'"'+
          (last.ordered.includes(note.path)?' checked':'')+'> '+e(note.title)+'</label>'+
          action('move-up','Monter '+note.title,'chevron-up','text-button')+
          action('move-down','Descendre '+note.title,'chevron-down','text-button')+'</div>').join('')+'</fieldset>':'')+
      '<div class="dialog-actions"><button class="button primary" type="submit">Préparer le brouillon</button></div></form>');
  }

  click(event) {
    const button=event.target.closest('button[data-game-guide]');
    if(!button||!this.current(this.scope)) return;
    const id=button.dataset.gameGuide;
    if(id==='move-up'||id==='move-down') {
      const row=button.closest('.guide-note-choice');
      const sibling=id==='move-up'?row.previousElementSibling:row.nextElementSibling;
      if(sibling?.classList.contains('guide-note-choice')) {
        if(id==='move-up') sibling.before(row); else sibling.after(row);
        button.focus({preventScroll:true});
      }
      return;
    }
    void this.action(this.scope,id).catch(error=>this.notify(error.message));
  }

  async action(scope,id) {
    if(id==='generate') {this.compose(scope);return;}
    const field=scope.panel.querySelector('#guide-draft');
    const text=field.value;
    if(!text.trim()) {field.focus();throw new Error('Écris un guide avant de continuer.');}
    if(text.length>85_000) throw new Error('Le guide dépasse 85 000 caractères. Réduis le nombre d’extraits repris.');
    if(id==='save') {
      if(scope.conflict) throw new Error('Le guide a changé sur le disque. Ton brouillon est toujours affiché.');
      if(this.saving) return;
      this.saving=true;
      field.readOnly=true;
      const draft=this.edits.get(scope.id);
      this.edits.delete(scope.id);
      try {
        await this.save(scope.source,text);
        this.notify('Guide enregistré dans le projet.');
      } catch(error) {
        if(draft) this.edits.set(scope.id,draft);
        throw error;
      } finally {field.readOnly=false;this.saving=false;}
      return;
    }
    if(id==='markdown'||id==='html') {
      const html='<!doctype html><html lang="fr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">'+
        '<title>'+e(scope.project.title)+' · Guide du jeu</title><style>body{font:1rem/1.65 system-ui,sans-serif;color:#21192c;background:#f3eef5;margin:0}'+
        'main{padding:clamp(16px,5vw,36px);max-width:70ch;margin:0 auto;background:#fff;overflow-wrap:anywhere}pre{white-space:pre-wrap;background:#f5eef7;padding:8px}'+
        'h1,h2{line-height:1.15}h1{font-size:clamp(1.7rem,6vw,2.7rem)}blockquote{margin:0;border-left:3px solid #6c4a99;padding:4px 10px}</style></head>'+
        '<body><main>'+markdown(text)+'</main></body></html>';
      const content=id==='html'?html:text;
      const ext=id==='html'?'html':'md';
      if(await this.bridge.exportFile(ext,'Guide du jeu.'+ext,new TextEncoder().encode(content))) this.notify('Guide exporté.');
    }
  }
}

export function gameGuideStarter(project) {return guideTitle(project.title);}
