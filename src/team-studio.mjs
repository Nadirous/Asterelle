import { dayKey, escapeHtml as e, titleOf } from './model.mjs';
import { noteBlocks } from './note-blocks.mjs';
import { teamBook, teamEntry, teamList, teamThread, teamTools } from './team-space.mjs';

const tabs={threads:'Commentaires',...Object.fromEntries(Object.entries(teamTools).map(([id,row])=>[id,row.label]))};
const button=(caption,action,id='')=>'<button class="button" type="button" data-team="'+action+'" data-id="'+e(id)+'">'+e(caption)+'</button>';
const label=(title,body)=>'<label class="field">'+e(title)+body+'</label>';
const input=(title,name,value='',type='text',extra='')=>label(title,'<input type="'+type+'" name="'+name+'" value="'+e(value)+'" '+extra+'>');
const area=(title,name,value='',required=true)=>label(title,'<textarea name="'+name+'" aria-label="'+e(title)+'" rows="4" maxlength="3000"'+
  (required?' required':'')+'>'+e(value)+'</textarea>');
const select=(title,name,options,value,required=true)=>label(title,'<select name="'+name+'" aria-label="'+e(title)+'"'+(required?' required':'')+'>'+ 
  options.map(([key,label])=>'<option value="'+e(key)+'"'+(key===value?' selected':'')+'>'+e(label)+'</option>').join('')+'</select>');
const link=(path,caption,id='')=>'<button class="text-button" type="button" data-note="'+e(path)+'"'+(id?' data-note-block="'+e(id)+'"':'')+'>'+e(caption)+'</button>';
const priority={high:0,medium:1,low:2};

export class TeamStudio {
  constructor({modal,show,source,notes,save}) {Object.assign(this,{modal,show,source,notes,save});this.tab='threads';}

  open(project) {
    this.project=project;this.current=this.source(project);this.book=teamBook(this.current.text);
    this.show('team-studio','Travail d’équipe','<div class="section-stack" data-team-studio></div>',false);
    this.root=this.modal.querySelector('[data-team-studio]');
    this.root.addEventListener('click',event=>{
      const target=event.target.closest('button[data-team]');
      if(target) void this.action(target.dataset.team,target.dataset.id).catch(error=>this.status(error.message));
    });
    this.paint();
  }

  status(value) {this.root?.querySelector('[role=status]')?.replaceChildren(value);}

  paint() {
    const {book,tab}=this;
    const title=teamTools[tab]?.add||'Commenter un bloc';
    const rows=[...book[tab]];
    if(['agenda','meetings'].includes(tab)) rows.sort((a,b)=>a.day.localeCompare(b.day));
    if(tab==='requests') rows.sort((a,b)=>(a.state==='done')-(b.state==='done')||priority[a.priority]-priority[b.priority]||a.day.localeCompare(b.day));
    if(tab==='faq') rows.sort((a,b)=>(a.state==='draft')-(b.state==='draft')||a.title.localeCompare(b.title,'fr'));
    const byDay=tab==='agenda'?[...new Set(rows.map(row=>row.day))].map(day=>'<section><h3>'+e(day)+' · '+rows.filter(row=>row.day===day).reduce((sum,item)=>sum+item.duration,0)+' min</h3>'+ 
      rows.filter(row=>row.day===day).map(row=>this.row(row,tab)).join('')+'</section>').join(''):null;
    const matrix=tab==='responsibility'&&rows.length?'<div class="forecast-table"><table><caption>Responsabilités des livrables</caption>'+ 
      '<thead><tr><th>Livrable</th><th>Responsable</th><th>Validation</th><th>Consultés</th><th>Informés</th><th></th></tr></thead><tbody>'+ 
      rows.map(row=>'<tr><th scope="row">'+e(row.title)+(row.note?' '+link(row.note,'Ouvrir la note'):'')+'</th><td>'+e(row.driver)+'</td><td>'+e(row.approver)+
        '</td><td>'+e(row.consulted)+'</td><td>'+e(row.informed)+'</td><td>'+(!this.current.blocked?button('Modifier '+row.title,'add',row.id):'')+'</td></tr>').join('')+'</tbody></table></div>':null;
    this.root.innerHTML='<nav class="field-line" aria-label="Outils d’équipe">'+Object.entries(tabs).map(([id,label])=>
      '<button class="button" type="button" data-team="tab" data-id="'+id+'" aria-pressed="'+(tab===id)+'">'+e(label)+'</button>').join('')+'</nav>'+ 
      (this.current.blocked?'<p class="note-warning">Enregistre le brouillon de l’équipe pour le modifier.</p>':button(title,'add'))+
      (rows.length?matrix||byDay||rows.map(row=>tab==='threads'?this.thread(row):this.row(row,tab)).join(''):'<p class="small-copy">Aucune fiche dans cette rubrique.</p>')+
      '<p class="small-copy" role="status"></p>';
  }

  row(row,section) {
    const {fields}=teamTools[section];
    const display=Object.entries(fields).filter(([id])=>id!=='title'&&row[id]!==''&&!(id==='list'&&section==='onboarding'));
    return '<details class="team-row"'+(row.id===this.active?' open':'')+'><summary>'+e(row.title)+(section==='faq'?' · '+(row.state==='approved'?'Validée':'Brouillon'):'')+ '</summary>'+ 
      '<dl>'+display.map(([id,field])=>'<dt>'+e(field.label)+'</dt><dd>'+(field.note?link(row[id],titleOf(row[id])):
        e(field.options?.[row[id]]||row[id]))+'</dd>').join('')+'</dl>'+ 
      (section==='agenda'?'<p>'+row.votes.length+' vote(s)'+(row.votes.length?' · '+e(row.votes.join(', ')):'')+'</p>'+button('Voter pour ce sujet','vote',row.id):'')+
      (section==='onboarding'?'<p>'+row.done.length+' étapes terminées</p><ul>'+teamList(row.list).map((text,index)=>
        '<li>'+button((row.done.includes(text)?'✓ ':'○ ')+text,'step',row.id+'|'+index)+'</li>').join('')+'</ul>':'')+
      (!this.current.blocked?button('Modifier '+row.title,'add',row.id):'')+'</details>';
  }

  thread(row) {
    const comments=[row,...row.replies];
    return '<details class="team-row"'+(row.id===this.active?' open':'')+'><summary>'+e(titleOf(row.path))+' · '+e(row.author)+' · '+(row.closed?'Résolu':'Ouvert')+'</summary>'+ 
      link(row.path,'Voir le bloc commenté',row.block)+'<ol class="team-comments">'+comments.map(item=>'<li><strong>'+e(item.author)+'</strong><p>'+e(item.body)+'</p></li>').join('')+'</ol>'+ 
      (!this.current.blocked?'<div class="field-line">'+(!row.closed?button('Répondre au fil','reply',row.id):'')+
        button(row.closed?'Rouvrir le fil':'Résoudre le fil','resolve',row.id)+'</div>':'')+'</details>';
  }

  form(title,body,caption,submit) {
    this.show('team-form',title,'<form class="section-stack" data-team-form>'+body+'<p class="small-copy" role="status"></p>'+ 
      '<div class="dialog-actions">'+button('Retour à l’équipe','back')+'<button type="submit" class="button primary">'+e(caption)+'</button></div></form>');
    const form=this.root=this.modal.querySelector('[data-team-form]');
    form.querySelector('[data-team=back]').addEventListener('click',()=>this.open(this.project));
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      const control=event.submitter;
      if(control.disabled) return;
      control.disabled=true;
      try {await submit(Object.fromEntries(new FormData(form)));}
      catch(error) {if(form.isConnected) this.status(error.message);}
      finally {control.disabled=false;}
    });
    return form;
  }

  async persist(section,row) {
    const list=this.book[section],exists=list.some(item=>item.id===row.id);
    if(!exists&&list.length>=200) throw new Error('Cette rubrique contient déjà 200 fiches.');
    const root=this.root;
    this.active=row.id;
    await this.save(this.current,{...this.book,[section]:exists?list.map(item=>item.id===row.id?row:item):[...list,row]});
    if(root.isConnected) this.open(this.project);
  }

  editor(row) {
    const key=this.tab,schema=teamTools[key];
    const content=Object.entries(schema.fields).map(([name,field])=>{
      const value=row?.[name]??(field.date?dayKey():'');
      if(field.date) return input(field.label,name,value,'date','required');
      if(field.options) return select(field.label,name,Object.entries(field.options),value);
      if(field.note) return select(field.label,name,[['','Aucune note'],...this.notes(this.project).map(note=>[note.path,titleOf(note.path)])],value,false);
      if(field.multiline) return area(field.label,name,value,field.required);
      return input(field.label,name,value,'text','maxlength="'+field.max+'"'+(field.required?' required':''));
    }).join('');
    this.form(row?'Modifier la fiche':schema.add,content,'Enregistrer la fiche',values=>
      this.persist(key,teamEntry(key,{...row,...values},row?.id||crypto.randomUUID())));
  }

  addThread() {
    const notes=this.notes(this.project).filter(note=>noteBlocks(note.text).some(row=>row.id));
    if(!notes.length) {this.status('Dans une note du projet, crée d’abord un lien vers un bloc depuis Outils de cette note.');return;}
    const form=this.form('Commenter un bloc',select('Note du projet','path',notes.map(note=>[note.path,titleOf(note.path)]),notes[0].path)+ 
      label('Bloc de texte','<select name="block" aria-label="Bloc de texte" required></select>')+input('Ton nom','author','','text','maxlength="160" required')+
      area('Commentaire','body'),'Ouvrir le fil',values=>{
        const note=notes.find(note=>note.path===values.path);
        if(!noteBlocks(note?.text).some(row=>row.id===values.block)) throw new Error('Le bloc a changé.');
        return this.persist('threads',teamThread(values,crypto.randomUUID()));
      });
    const update=()=>form.elements.block.innerHTML=noteBlocks(notes.find(note=>note.path===form.elements.path.value)?.text).filter(row=>row.id).map(row=>
      '<option value="'+e(row.id)+'">'+e(row.value.slice(0,150))+'</option>').join('');
    form.elements.path.addEventListener('change',update);update();
  }

  async action(action,id) {
    if(action==='tab'&&Object.hasOwn(tabs,id)) {this.tab=id;this.paint();return;}
    if(this.current.blocked) return;
    const [identifier,index]=id.split('|'),row=this.book[this.tab].find(row=>row.id===identifier);
    if(action==='add') {if(this.tab==='threads') this.addThread();else this.editor(row);}
    if(action==='resolve'&&row) await this.persist('threads',{...row,closed:!row.closed});
    if(action==='reply'&&row&&!row.closed) this.form('Répondre au fil',input('Ton nom','author','','text','maxlength="160" required')+
      area('Réponse','body'),'Enregistrer la réponse',values=>{
      if(row.replies.length>=100) throw new Error('Ce fil contient déjà 100 réponses.');
      const author=values.author.trim(),body=values.body.trim();
      if(!author||!body) throw new Error('Indique un nom et une réponse.');
      return this.persist('threads',{...row,replies:[...row.replies,{author,body,at:Date.now()}]});
    });
    if(action==='vote'&&row) this.form('Voter pour ce sujet',input('Ton nom','author','','text','maxlength="160" required'),
      'Enregistrer mon vote',values=>{
        const author=values.author.trim();
        if(!author||row.votes.some(value=>value.toLocaleLowerCase('fr')===author.toLocaleLowerCase('fr'))) throw new Error('Cette personne a déjà voté ou son nom est vide.');
        return this.persist('agenda',{...row,votes:[...row.votes,author]});
      });
    if(action==='step'&&row) {
      const step=teamList(row.list)[Number(index)];
      if(step) await this.persist('onboarding',{...row,done:row.done.includes(step)?row.done.filter(item=>item!==step):[...row.done,step]});
    }
  }
}
