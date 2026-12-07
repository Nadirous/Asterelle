import { dayKey, escapeHtml as e, fromDay } from './model.mjs';
import { addProjectEdge, capacityWeeks, portfolioItem, readPortfolio, roleNote, roleTemplate } from './portfolio.mjs';

const period=new Intl.DateTimeFormat('fr',{day:'numeric',month:'short'});
const tabs={goals:'Par objectif',capacity:'Capacité par semaine',edges:'Dépendances',roles:'Modèles de rôles'};
const states={planned:'Prévu',active:'En cours',done:'Terminé'};
const button=(caption,action,id='')=>'<button class="button" type="button" data-portfolio="'+action+'" data-id="'+e(id)+'">'+e(caption)+'</button>';
const field=(label,inside)=>'<label class="field">'+e(label)+inside+'</label>';
const input=(label,key,value='',type='text',extra='')=>field(label,'<input type="'+type+'" name="'+key+'" value="'+e(value)+'" '+extra+'>');
const select=(label,key,options,value)=>field(label,'<select aria-label="'+e(label)+'" name="'+key+'">'+options.map(([id,text])=>
  '<option value="'+e(id)+'"'+(id===value?' selected':'')+'>'+e(text)+'</option>').join('')+'</select>');
const projectButton=(path,title)=>'<button class="text-button" type="button" data-action="open-project" data-value="'+e(path)+'" data-project-jump>'+e(title)+'</button>';

export class PortfolioStudio {
  constructor({modal,show,close,source,save,choices,apply}) {Object.assign(this,{modal,show,close,source,save,choices,apply});this.tab='goals';this.week=dayKey();}

  open(project) {
    this.project=project;this.current=this.source(project);this.book=readPortfolio(this.current.text);
    this.show('portfolio','Portefeuille de projets','<div class="section-stack" data-project-portfolio></div>',false);
    this.root=this.modal.querySelector('[data-project-portfolio]');
    this.root.addEventListener('click',event=>{
      if(event.target.closest('[data-project-jump]')) {this.close();return;}
      const target=event.target.closest('button[data-portfolio]');
      if(target) void this.action(target.dataset.portfolio,target.dataset.id).catch(error=>this.status(error.message));
    });
    this.paint();
  }

  title(path) {return this.choices().find(row=>row.path===path)?.title||path.split('/').at(-1).replace(/\.md$/,'');}
  status(value) {this.root?.querySelector('[role=status]')?.replaceChildren(value);}

  paint() {
    const tab=this.tab,editable=!this.current.blocked;
    const screen={goals:()=>this.goals(),capacity:()=>this.capacity(),edges:()=>this.edges(),roles:()=>this.roles()};
    this.root.innerHTML='<nav class="field-line" aria-label="Vues du portefeuille">'+Object.entries(tabs).map(([id,title])=>
      '<button class="button" type="button" data-portfolio="tab" data-id="'+id+'" aria-pressed="'+(tab===id)+'">'+e(title)+'</button>').join('')+'</nav>'+ 
      (editable?'':'<p class="note-warning">Enregistre le brouillon du portefeuille pour le modifier.</p>')+screen[tab]()+
      '<p class="small-copy" role="status"></p>';
    this.root.querySelector('[name=week]')?.addEventListener('change',event=>{this.week=event.target.value||dayKey();this.paint();});
  }

  goals() {
    const groups=[...new Set(this.book.items.map(row=>row.goal))];
    return (!this.current.blocked?button('Ajouter un projet au portefeuille','item'):'')+groups.map(goal=>
      '<section class="portfolio-group"><h3>'+e(goal)+'</h3><ul>'+this.book.items.filter(row=>row.goal===goal).map(row=>
        '<li><div>'+projectButton(row.path,this.title(row.path))+'<small>'+e(states[row.state])+' · '+row.effort+' h/semaine</small></div>'+ 
        (!this.current.blocked?button('Modifier '+this.title(row.path),'item',row.path):'')+'</li>').join('')+'</ul></section>').join('');
  }

  capacity() {
    return '<div class="field-line">'+input('Semaine à consulter','week',this.week,'date')+'<p>Capacité · '+this.book.capacity+' h par semaine</p>'+ 
      (!this.current.blocked?button('Régler la capacité','limit'):'')+'</div><div class="forecast-table"><table><caption>Six semaines de charge</caption>'+ 
      '<thead><tr><th>Semaine</th><th>Projets en parallèle</th><th>Charge</th><th>Dépassement</th></tr></thead><tbody>'+ 
      capacityWeeks(this.book,this.week).map(row=>'<tr><th scope="row">'+e(period.format(fromDay(row.day)))+' – '+e(period.format(fromDay(row.last)))+'</th><td>'+ 
        row.active.map(item=>e(this.title(item.path))).join(', ')+'</td><td>'+row.sum+' h</td><td>'+(row.extra?row.extra+' h':'—')+'</td></tr>').join('')+
      '</tbody></table></div>';
  }

  edges() {
    return (!this.current.blocked?button('Relier deux projets','edge'):'')+'<ul class="portfolio-links">'+this.book.edges.map((row,index)=>{
      const previous=this.book.items.find(item=>item.path===row.before);
      return '<li><div>'+projectButton(row.before,this.title(row.before))+' → '+projectButton(row.after,this.title(row.after))+
        '<small>'+e(previous?.state==='done'?'Prérequis terminé':'Prérequis à terminer')+(row.reason?' · '+e(row.reason):'')+'</small></div>'+ 
        (!this.current.blocked?button('Retirer le lien','remove-edge',String(index)):'')+'</li>';
    }).join('')+'</ul>';
  }

  roles() {
    return (!this.current.blocked?button('Créer un modèle de rôles','role'):'')+this.book.roles.map(row=>'<details class="portfolio-group"'+(row.id===this.selected?' open':'')+ 
      '><summary>'+e(row.name)+'</summary><ul>'+row.roles.map(item=>'<li>'+e(item.role)+' · '+e(item.person)+(item.detail?' · '+e(item.detail):'')+'</li>').join('')+'</ul>'+ 
      '<div class="field-line">'+button('Utiliser dans un projet','apply',row.id)+(!this.current.blocked?button('Modifier le modèle','role',row.id):'')+'</div></details>').join('');
  }

  form(title,body,caption,submit,remove=false) {
    this.show('portfolio-form',title,'<form class="section-stack" data-portfolio-form>'+body+'<p class="small-copy" role="status"></p>'+ 
      '<div class="dialog-actions">'+button('Revenir au portefeuille','back')+(remove?'<button class="button ghost" type="submit" name="remove" formnovalidate>Retirer</button>':'')+
      '<button class="button primary" type="submit">'+e(caption)+'</button></div></form>');
    const form=this.root=this.modal.querySelector('[data-portfolio-form]');
    form.querySelector('[data-portfolio=back]').addEventListener('click',()=>this.open(this.project));
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      const control=event.submitter;
      if(control.disabled) return;
      control.disabled=true;
      try {await submit(Object.fromEntries(new FormData(form)),control.name==='remove');}
      catch(error) {if(form.isConnected) this.status(error.message);}
      finally {control.disabled=false;}
    });
  }

  async persist(book) {
    const root=this.root,project=this.project;
    if(this.current.blocked) throw new Error('Le portefeuille a un brouillon en cours.');
    await this.save(this.current,book);
    if(root.isConnected) this.open(project);
  }

  async action(action,id) {
    const options=this.choices().map(row=>[row.path,row.title]);
    if(action==='tab'&&Object.hasOwn(tabs,id)) {this.tab=id;this.paint();return;}
    if(action==='item') {
      const row=this.book.items.find(item=>item.path===id);
      this.form(row?'Modifier un projet suivi':'Ajouter un projet',select('Projet suivi','path',options,row?.path)+
        input('Objectif commun','goal',row?.goal,'text','maxlength="180" required')+ 
        '<div class="field-line">'+input('Début prévu','start',row?.start||dayKey(),'date','required')+input('Fin prévue','end',row?.end||dayKey(),'date','required')+'</div>'+ 
        input('Heures par semaine','effort',row?.effort||5,'number','min="0.1" max="140" step="0.1" required')+
        select('État du projet','state',Object.entries(states),row?.state||'planned'),'Enregistrer le projet',async(values,remove)=>{
          const entries=this.book.items.filter(item=>item.path!==id);
          if(remove) {await this.persist({...this.book,items:entries});return;}
          const next=portfolioItem(values);
          if(entries.some(item=>item.path===next.path)) throw new Error('Ce projet est déjà dans le portefeuille.');
          await this.persist({...this.book,items:[...entries,next]});
        },!!row);
    }
    if(action==='limit') this.form('Capacité de la semaine',input('Heures disponibles par semaine','capacity',this.book.capacity,'number','min="0" max="280" step="0.1" required'),
      'Enregistrer la capacité',values=>this.persist({...this.book,capacity:Number(values.capacity)}));
    if(action==='edge') this.form('Dépendance entre projets',select('Projet à finir en premier','before',options)+
      select('Projet qui en dépend','after',options)+input('Raison du lien','reason','','text','maxlength="420"'),'Enregistrer la dépendance',
      values=>this.persist(addProjectEdge(this.book,values.before,values.after,values.reason)));
    if(action==='remove-edge') await this.persist({...this.book,edges:this.book.edges.filter((_,index)=>index!==Number(id))});
    if(action==='role') {
      const row=this.book.roles.find(item=>item.id===id);
      const content=row?.roles.map(item=>[item.role,item.person,item.detail].join(' | ')).join('\n')||'';
      this.form(row?'Modifier le modèle':'Créer un modèle de rôles',input('Nom du modèle','name',row?.name,'text','maxlength="180" required')+
        field('Rôle | Personne | Mission','<textarea name="roles" aria-label="Rôle | Personne | Mission" rows="6" maxlength="12000" required>'+e(content)+'</textarea>'),
        'Enregistrer le modèle',async(values,remove)=>{
          const roles=this.book.roles.filter(item=>item.id!==id);
          if(remove) {await this.persist({...this.book,roles});return;}
          const next=roleTemplate(values,row?.id||crypto.randomUUID());
          this.selected=next.id;await this.persist({...this.book,roles:[...roles,next]});
        },!!row);
    }
    if(action==='apply') {
      const row=this.book.roles.find(item=>item.id===id);
      if(!row) return;
      this.form('Utiliser le modèle de rôles',select('Projet destinataire','target',options),
        'Créer la fiche de rôles',async values=>{
          await this.apply(this.current,values.target,row.name,roleNote(row));
          this.status('Fiche de rôles créée dans le projet.');
        });
    }
  }
}
