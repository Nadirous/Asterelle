import { escapeHtml as e, folderOf, noteTags, titleOf } from './model.mjs';
import { blockSections, noteBlocks, tagNoteBlock } from './note-blocks.mjs';
import { savedVersions } from './note-versions.mjs';

const normalized=value=>String(value??'').normalize('NFD').replace(/\p{M}/gu,'').trim().toLocaleLowerCase('fr');
const library='Bibliothèque de sections.md';
const fence=/^```asterelle-sections\r?\n([\s\S]*?)^\x60{3}[ \t]*(?=\r?$)/m;
const button=(caption,action,id='')=>'<button class="button" type="button" data-notes-tool="'+action+'" data-id="'+e(id)+'">'+e(caption)+'</button>';
const openNote=(path,label=titleOf(path),block='')=>'<button class="text-button" type="button" data-note="'+e(path)+'"'+(block?' data-note-block="'+block+'"':'')+'>'+e(label)+'</button>';
const titleText=(note)=>titleOf(note.path);
const unmark=line=>line.replace(/^\s*[#>*-]+\s*/, '').replace(/`|\*{1,2}|\[|\]/g,'');
const ref=(path,id)=>'[['+path.replace(/\.md$/i,'')+'#^'+id+']]';
const when=new Intl.DateTimeFormat('fr',{dateStyle:'medium',timeStyle:'short'});

export function twoHop(index,origin) {
  const graph=new Map();
  for(const [a,b] of index.edges) {
    if(!graph.has(a)) graph.set(a,new Set());
    if(!graph.has(b)) graph.set(b,new Set());
    graph.get(a).add(b);graph.get(b).add(a);
  }
  const first=new Set(graph.get(origin)||[]),second=new Set();
  for(const path of first) for(const neighbour of graph.get(path)||[]) if(neighbour!==origin&&!first.has(neighbour)) second.add(neighbour);
  return new Map([[origin,0],...[...first].map(path=>[path,1]),...[...second].map(path=>[path,2])]);
}

export function notesByFilter(notes,query) {
  const keywords=normalized(query.text).split(/\s+/).filter(Boolean),tag=normalized(query.tag).replace(/^#/,'');
  return notes.filter(note=>(!query.folder||folderOf(note.path)===query.folder||note.path.startsWith(query.folder+'/'))&&
    (!tag||noteTags(note.text).some(value=>normalized(value)===tag))&&keywords.every(word=>normalized(note.path+' '+note.text).includes(word)));
}

export function duplicateNotes(notes) {
  const buckets=new Map();
  for(const note of notes) {
    const title=normalized(titleOf(note.path)).replace(/\s*[(-]?(?:copie|copy)(?:\s*\d+)?\)?$/i,'');
    const body=normalized(note.text.replace(/^\uFEFF?---[\s\S]*?^---\s*$/m,'').replace(/^#.*\n/,'')).replace(/\s+/g,' ');
    for(const [type,key] of [['Titre proche',title],['Texte identique',body.length>35?body:'']]) {
      if(!key) continue;
      const handle=JSON.stringify([type,key]);
      if(!buckets.has(handle)) buckets.set(handle,{type,notes:[]});
      buckets.get(handle).notes.push(note);
    }
  }
  const result=[],seen=new Set();
  for(const row of buckets.values()) {
    if(row.notes.length<2) continue;
    const key=JSON.stringify(row.notes.map(note=>note.path).sort());
    if(seen.has(key)) continue;
    seen.add(key);result.push(row);
  }
  return result;
}

function sectionsFrom(note) {
  const match=note?.text.match(fence);
  if(!match) return [];
  try {return JSON.parse(match[1]).filter(item=>typeof item?.id==='string'&&typeof item.title==='string'&&typeof item.body==='string').slice(0,100);}
  catch {throw new Error('La bibliothèque des sections ne peut pas être lue.');}
}

export class NoteOrganizer {
  constructor({modal,show,close,context,getNote,getNotes,getIndex,save,focusGraph,openMap,store,copy}) {
    Object.assign(this,{modal,show,close,context,getNote,getNotes,getIndex,save,focusGraph,openMap,store,copy});
  }

  open(path='') {
    this.path=path;this.key=this.context();
    if(!this.key) return;
    this.show('note-organizer',path?'Outils de cette note':'Outils des notes','<div class="section-stack" data-note-organizer></div>',false);
    this.panel=this.modal.querySelector('[data-note-organizer]');
    this.panel.innerHTML='<div class="field-line">'+(path?button('Historique des versions','history')+button('Blocs adressables','blocks')+
      button('Chercher dans les notes liées','linked')+button('Voir les voisins à deux liens','neighbors'):'')+
      button('Bibliothèque de sections','sections')+button('Grouper les doublons','duplicates')+button('Cartes filtrées de l’atlas','maps')+'</div>'+ 
      '<section class="section-stack" data-note-tool-panel></section><p role="status" class="small-copy"></p>';
    this.out=this.panel.querySelector('[data-note-tool-panel]');
    this.panel.addEventListener('click',event=>{
      const target=event.target.closest('button[data-notes-tool]');
      if(target) void this.action(target.dataset.notesTool,target.dataset.id).catch(error=>this.status(error.message));
    });
    this.action(path?'blocks':'maps','').catch(error=>this.status(error.message));
  }

  status(value) {this.panel?.querySelector('[role=status]')?.replaceChildren(value);}
  scope() {if(this.context()!==this.key) throw new Error('Le coffre actif a changé.');}

  async action(action,id) {
    this.scope();
    const note=this.getNote(this.path);
    if(action==='history'&&note) await this.history(note,id);
    if(action==='restore'&&note) await this.restore(note,id);
    if(action==='blocks'&&note) this.blocks(note);
    if(action==='tag-block'&&note) {
      const tagged=tagNoteBlock(note.text,Number(id),'bloc-'+crypto.randomUUID().slice(0,8));
      await this.save(note.path,tagged.text,note.rev);
      if(this.panel.isConnected) {this.blocks(this.getNote(note.path));this.status('Bloc adressable enregistré.');}
    }
    if(action==='copy-block'&&note) {
      const link=ref(note.path,id);
      const code=this.out.querySelector('[name=block-reference]');
      code.value=link;code.hidden=false;code.focus();code.select();
      try {await this.copy(link);this.status('Lien du bloc copié.');} catch {this.status('Le lien peut être copié depuis le champ sélectionné.');}
    }
    if(action==='linked'&&note) this.linked(note);
    if(action==='neighbors'&&note) {this.close();this.focusGraph(note.path,twoHop(this.getIndex(),note.path));}
    if(action==='duplicates') this.duplicates();
    if(action==='maps') this.maps();
    if(action==='map-open'||action==='map-remove') {
      const key='atlas-maps:'+this.key,maps=this.store.read(key,[]);
      const row=maps.find(entry=>entry.id===id);
      if(action==='map-open'&&row) {this.close();this.openMap(row);}
      if(action==='map-remove') {this.store.write(key,maps.filter(entry=>entry.id!==id));this.maps();}
    }
    if(action==='sections') this.sections();
    if(action==='save-section'&&note) await this.keepSection(note,Number(id));
    if(action==='append-section'&&note) await this.addSection(note,id);
  }

  async history(note,id) {
    const scope=this.panel;
    const rows=await savedVersions(this.key,note.path);
    if(!scope.isConnected) return;
    const selected=rows.find(item=>item.rev===id)||rows[0];
    this.out.innerHTML='<h3>Historique des versions</h3>'+(rows.length?'<ol class="notes-version-list">'+rows.map(row=>
      '<li>'+button('Ouvrir la version du '+when.format(new Date(row.recorded)),'history',row.rev)+'</li>').join('')+'</ol>':
      '<p>Aucune ancienne version enregistrée pour cette note.</p>')+(selected?
      '<div class="notes-version-compare"><label class="field">Ancienne version<textarea readonly rows="8">'+e(selected.text)+'</textarea></label>'+ 
      '<label class="field">Version actuelle<textarea readonly rows="8">'+e(note.text)+'</textarea></label></div>'+ 
      button('Reprendre cette version','restore',selected.rev):'');
  }

  async restore(note,rev) {
    const version=(await savedVersions(this.key,note.path)).find(row=>row.rev===rev);
    if(!version) throw new Error('Cette version n’est plus disponible.');
    this.out.innerHTML='<h3>Reprendre cette version</h3><p>Le texte actuel sera conservé dans l’historique.</p>'+ 
      '<button class="button primary" type="button" data-confirm-version>Reprendre le texte enregistré</button>'+button('Revenir à l’historique','history');
    this.out.querySelector('[data-confirm-version]').addEventListener('click',async event=>{
      const control=event.currentTarget;if(control.disabled) return;
      control.disabled=true;
      try {this.scope();await this.save(note.path,version.text,note.rev);if(this.panel.isConnected) await this.history(this.getNote(note.path),'');}
      catch(error) {this.status(error.message);}
      finally {control.disabled=false;}
    });
  }

  blocks(note) {
    const rows=noteBlocks(note.text).slice(0,150);
    this.out.innerHTML='<h3>Blocs adressables</h3><label class="field">Lien Markdown du bloc<input name="block-reference" readonly hidden></label>'+ 
      '<ol class="notes-version-list">'+rows.map(row=>'<li><span>'+e(unmark(row.value).slice(0,160))+'</span><div class="field-line">'+
      (row.id?openNote(note.path,'Aller au bloc',row.id)+button('Copier le lien du bloc','copy-block',row.id):button('Créer un lien vers ce bloc','tag-block',String(row.index)))+'</div></li>').join('')+'</ol>';
  }

  linked(note) {
    const index=this.getIndex(),notes=[...(index.links.get(note.path)||[]).map(row=>row.to).filter(Boolean),...(index.incoming.get(note.path)||[])];
    const distinct=[...new Map(notes.filter(row=>row.path!==note.path).map(row=>[row.path,row])).values()];
    this.out.innerHTML='<h3>Chercher dans les notes liées</h3><label class="field">Texte à retrouver<input type="search" name="linked-q"></label><ol class="notes-version-list" data-link-results></ol>';
    const paint=()=>{
      const terms=normalized(this.out.querySelector('[name=linked-q]').value).split(/\s+/).filter(Boolean);
      const matches=distinct.flatMap(row=>{
        const line=row.text.split(/\r?\n/).find(line=>terms.every(term=>normalized(line).includes(term)));
        return line!==undefined?[{row,line}]:[];
      });
      this.out.querySelector('[data-link-results]').innerHTML=matches.length?matches.map(({row,line})=>
        '<li>'+openNote(row.path)+'<span>'+e(line.slice(0,200))+'</span></li>').join(''):'<li>Aucun résultat dans les notes liées.</li>';
    };
    this.out.querySelector('[name=linked-q]').addEventListener('input',paint);paint();
  }

  duplicates() {
    const groups=duplicateNotes(this.getNotes());
    this.out.innerHTML='<h3>Doublons possibles</h3>'+(groups.length?groups.map(group=>'<article class="notes-duplicate"><h4>'+e(group.type)+'</h4><ul>'+group.notes.map(note=>
      '<li>'+openNote(note.path)+'<small>'+e(folderOf(note.path))+'</small></li>').join('')+'</ul></article>').join(''):'<p>Aucun groupe de doublons trouvé.</p>');
  }

  maps() {
    const key='atlas-maps:'+this.key,maps=this.store.read(key,[]);
    const folders=[...new Set(this.getNotes().map(note=>folderOf(note.path)))];
    this.out.innerHTML='<h3>Cartes filtrées de l’atlas</h3><form class="section-stack">'+ 
      '<label class="field">Nom de la carte<input name="name" maxlength="90" required></label><div class="field-line">'+ 
      '<label class="field">Mots à chercher<input name="text" maxlength="140"></label><label class="field">Étiquette<input name="tag" maxlength="70"></label>'+ 
      '<label class="field">Dossier<select name="folder" aria-label="Dossier"><option value="">Tous les dossiers</option>'+folders.map(folder=>
        '<option value="'+e(folder)+'">'+e(folder)+'</option>').join('')+'</select></label></div><p data-atlas-count></p>'+ 
      '<button type="submit" class="button primary">Créer la carte</button></form><ul class="notes-version-list">'+maps.map(row=>
        '<li>'+button(row.name,'map-open',row.id)+button('Retirer la carte','map-remove',row.id)+'</li>').join('')+'</ul>';
    const form=this.out.querySelector('form');
    const contents=()=>Object.fromEntries(new FormData(form));
    const paint=()=>form.querySelector('[data-atlas-count]').textContent=notesByFilter(this.getNotes(),contents()).length+' notes dans la carte.';
    form.addEventListener('input',paint);paint();
    form.addEventListener('submit',event=>{
      event.preventDefault();this.scope();
      const values=contents();
      if(!values.name.trim()||!notesByFilter(this.getNotes(),values).length||maps.length>=30) {this.status('Nomme la carte et choisis un filtre avec des notes.');return;}
      const map={id:crypto.randomUUID(),...values};
      this.store.write(key,[...maps,map]);this.close();this.openMap(map);
    });
  }

  sections() {
    const current=this.getNote(this.path),items=sectionsFrom(this.getNote(library));
    const available=current?blockSections(current.text):[];
    this.out.innerHTML='<h3>Bibliothèque de sections</h3>'+(available.length?'<h4>Sections de cette note</h4><ul class="notes-version-list">'+available.map(row=>
      '<li>'+e(row.title)+' '+button('Garder '+row.title,'save-section',String(row.start))+'</li>').join('')+'</ul>':'')+ 
      '<h4>Sections disponibles</h4><ol class="notes-version-list">'+items.map(row=>'<li><strong>'+e(row.title)+'</strong><span>'+e(row.body.slice(0,160))+'</span>'+ 
        (current?button('Ajouter '+row.title+' à la note','append-section',row.id):'')+'</li>').join('')+'</ol>';
  }

  async keepSection(note,line) {
    const row=blockSections(note.text).find(item=>item.start===line),current=this.getNote(library),items=sectionsFrom(current);
    if(!row||row.body.length>30_000||items.length>=100) throw new Error('Choisis une section de moins de 30 000 caractères.');
    if(items.some(item=>item.title===row.title&&item.body===row.body)) throw new Error('Cette section est déjà dans la bibliothèque.');
    const next='```asterelle-sections\n'+JSON.stringify([...items,{id:crypto.randomUUID(),title:row.title,body:row.body}])+'\n```';
    const source=current?.text||'# Bibliothèque de sections';
    await this.save(library,fence.test(source)?source.replace(fence,()=>next):source.trimEnd()+'\n\n'+next+'\n',current?.rev??null);
    if(this.panel.isConnected) this.sections();
  }

  async addSection(note,id) {
    const row=sectionsFrom(this.getNote(library)).find(item=>item.id===id);
    if(!row) throw new Error('Cette section ne se trouve plus dans la bibliothèque.');
    await this.save(note.path,note.text.trimEnd()+'\n\n## '+row.title+'\n\n'+row.body+'\n',note.rev);
    if(this.panel.isConnected) {this.sections();this.status('Section ajoutée à cette note.');}
  }
}
