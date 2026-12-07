import { dayKey, escapeHtml as e, fromDay, shiftDay, titleOf } from './model.mjs';

export const personalPath='Vie quotidienne/Carnet.md';
const block=/^```asterelle-life\r?\n([\s\S]*?)^\x60{3}[ \t]*(?=\r?$)/m;
const text=(label,required=true)=>({label,required});
const date=label=>({label,date:true});
const choice=(label,options)=>({label,options});
const note={label:'Note liée',note:true,required:false};
const tools={
  home:{title:'Matériel à la maison',add:'Ajouter un objet',fields:{title:text('Objet'),where:text('Pièce ou emplacement'),count:{label:'Quantité',number:true},detail:text('Précision',false),note}},
  meals:{title:'Repas de la semaine',add:'Planifier un repas',fields:{title:text('Recette ou repas'),day:date('Jour'),slot:choice('Moment',{am:'Matin',midday:'Midi',pm:'Soir'}),detail:text('Préparation',false),note}},
  trip:{title:'Itinéraire de voyage',add:'Ajouter une étape',fields:{title:text('Destination ou étape'),day:date('Arrivée'),end:date('Départ'),transport:text('Trajet prévu'),stay:text('Hébergement'),activity:text('Activités prévues'),note}},
  books:{title:'Livres',add:'Ajouter un livre',fields:{title:text('Titre du livre'),author:text('Auteur',false),status:choice('Avancement',{todo:'À lire',reading:'En cours',done:'Terminé'}),page:{label:'Page atteinte',number:true},note}},
};
const safe=(value,max=600)=>String(value??'').trim().slice(0,max);
const identity=value=>typeof value==='string'&&/^[a-zA-Z0-9_-]{1,80}$/.test(value);
const isDay=value=>/^\d{4}-\d{2}-\d{2}$/.test(value)&&dayKey(fromDay(value))===value;
const week=day=>shiftDay(day,-((fromDay(day).getDay()+6)%7));
const dateFormat=new Intl.DateTimeFormat('fr',{weekday:'short',day:'numeric',month:'short'});
const button=(caption,action,id='')=>'<button class="button" type="button" data-personal="'+action+'" data-id="'+e(id)+'">'+e(caption)+'</button>';
const field=(label,body)=>'<label class="field">'+e(label)+body+'</label>';
const options=(choices,current)=>Object.entries(choices).map(([id,label])=>'<option value="'+e(id)+'"'+(current===id?' selected':'')+'>'+e(label)+'</option>').join('');

function entry(tab,raw,id) {
  const row={id};
  if(!identity(id)||!Object.hasOwn(tools,tab)) throw new Error('Choisis une rubrique du carnet.');
  for(const [key,field] of Object.entries(tools[tab].fields)) {
    const value=safe(raw[key]);
    if(!value&&field.required!==false) throw new Error('Renseigne « '+field.label+' ».');
    if(field.date&&!isDay(value)) throw new Error('Vérifie la date.');
    if(field.options&&!Object.hasOwn(field.options,value)) throw new Error('Choisis « '+field.label+' ».');
    if(field.number&&(!/^\d+$/.test(value)||Number(value)>100000)) throw new Error('Saisis une quantité entière.');
    row[key]=field.number?Number(value):value;
  }
  if(tab==='trip'&&row.end<row.day) throw new Error('Le départ doit suivre l’arrivée.');
  return row;
}

function lifeFrom(text) {
  const found=block.exec(text);
  let parsed={};
  if(found) try {parsed=JSON.parse(found[1]);} catch {throw new Error('Le carnet de vie quotidienne est illisible.');}
  return Object.fromEntries(Object.keys(tools).map(id=>[id,(Array.isArray(parsed[id])?parsed[id]:[]).slice(0,200).flatMap(row=>{
    try {return [entry(id,row,row.id)];}catch{return [];}
  })]));
}

export class PersonalLife {
  constructor({modal,show,getNote,notes,save,vault}) {Object.assign(this,{modal,show,getNote,notes,save,vault});this.tab='home';this.day=dayKey();}

  open() {
    this.key=this.vault();this.source=this.getNote(personalPath);this.book=lifeFrom(this.source?.text||'');
    if(!this.key) return;
    this.show('personal-life','Vie quotidienne','<div class="section-stack" data-personal-life></div>',false);
    this.root=this.modal.querySelector('[data-personal-life]');
    this.root.addEventListener('click',event=>{
      const target=event.target.closest('button[data-personal]');
      if(target) this.action(target.dataset.personal,target.dataset.id);
    });
    this.paint();
  }

  get rows() {return this.book[this.tab];}
  paint() {
    const rows=this.rows;
    let body;
    if(this.tab==='home'||this.tab==='books') {
      const key=this.tab==='home'?'where':'status',groups=this.tab==='home'?[...new Set(rows.map(row=>row.where))]:['reading','todo','done'];
      body=groups.map(group=>rows.some(row=>row[key]===group)?'<section><h3>'+e(tools[this.tab].fields[key].options?.[group]||group)+'</h3>'+ 
        rows.filter(row=>row[key]===group).map(row=>this.row(row,key)).join('')+'</section>':'').join('');
    }
    if(this.tab==='trip') body=[...rows].sort((a,b)=>a.day.localeCompare(b.day)||a.end.localeCompare(b.end)).map(row=>this.row(row)).join('');
    if(this.tab==='meals') {
      const first=week(this.day);
      body='<div class="field-line">'+button('Semaine précédente','week','-7')+'<strong>'+e(dateFormat.format(fromDay(first)))+' – '+e(dateFormat.format(fromDay(shiftDay(first,6))))+'</strong>'+button('Semaine suivante','week','7')+'</div>'+ 
        '<div class="calendar-week-grid">'+Array.from({length:7},(_,i)=>{
          const day=shiftDay(first,i),meals=rows.filter(row=>row.day===day).sort((a,b)=>['am','midday','pm'].indexOf(a.slot)-['am','midday','pm'].indexOf(b.slot));
          return '<section><h3>'+e(dateFormat.format(fromDay(day)))+'</h3>'+meals.map(row=>this.row(row,'day')).join('')+'</section>';
        }).join('')+'</div>';
    }
    this.root.innerHTML='<nav class="field-line" aria-label="Vie quotidienne">'+Object.entries(tools).map(([key,row])=>
      '<button class="button" type="button" data-personal="tab" data-id="'+key+'" aria-pressed="'+(this.tab===key)+'">'+e(row.title)+'</button>').join('')+'</nav>'+ 
      button(tools[this.tab].add,'edit')+body+'<p class="small-copy" role="status"></p>';
  }

  row(row,group='') {
    return '<details class="team-row"'+(this.active===row.id?' open':'')+'><summary>'+e(row.title)+(this.tab==='home'?' · '+row.count:'')+'</summary><dl>'+ 
      Object.entries(tools[this.tab].fields).filter(([id])=>id!==group&&id!=='title'&&row[id]!=='').map(([id,field])=>
        '<dt>'+e(field.label)+'</dt><dd>'+(field.note?'<button class="text-button" type="button" data-note="'+e(row[id])+'">'+e(titleOf(row[id]))+'</button>':e(field.options?.[row[id]]||row[id]))+'</dd>').join('')+
      '</dl>'+button('Modifier '+row.title,'edit',row.id)+'</details>';
  }

  edit(row) {
    const tab=this.tab,tool=tools[tab];
    const content=Object.entries(tool.fields).map(([id,fieldSpec])=>{
      const value=row?.[id]??(fieldSpec.date?this.day:fieldSpec.number?id==='count'?1:0:'');
      const attrs='name="'+id+'"'+(fieldSpec.required!==false?' required':'')+' aria-label="'+e(fieldSpec.label)+'"';
      const choices=fieldSpec.options||(fieldSpec.note?{'':'Aucune note',...Object.fromEntries(this.notes().map(note=>[note.path,titleOf(note.path)]))}:null);
      return field(fieldSpec.label,choices?'<select '+attrs+'>'+options(choices,value)+'</select>':
        '<input '+attrs+' value="'+e(value)+'"'+(fieldSpec.date?' type="date"':fieldSpec.number?' type="number" min="0" max="100000"':' maxlength="600"')+'>');
    }).join('');
    this.show('personal-edit',row?'Modifier la fiche':tool.add,'<form class="section-stack" data-personal-form>'+content+
      '<p class="small-copy" role="status"></p><div class="dialog-actions">'+button('Retour au carnet','back')+
      (row?'<button class="button ghost" name="remove" type="submit" formnovalidate>Retirer la fiche</button>':'')+
      '<button class="button primary" type="submit">Enregistrer</button></div></form>');
    const form=this.root=this.modal.querySelector('[data-personal-form]');
    form.querySelector('[data-personal=back]').addEventListener('click',()=>this.open());
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      const control=event.submitter;
      if(control.disabled) return;
      control.disabled=true;
      try {
        if(this.vault()!==this.key) throw new Error('Le coffre actif a changé.');
        const rows=this.book[tab].filter(item=>item.id!==row?.id);
        if(rows.length>=200) throw new Error('Cette rubrique contient déjà 200 fiches.');
        if(control.name!=='remove') {const next=entry(tab,Object.fromEntries(new FormData(form)),row?.id||crypto.randomUUID());rows.push(next);this.active=next.id;if(tab==='meals') this.day=next.day;}
        const data='```asterelle-life\n'+JSON.stringify({...this.book,[tab]:rows})+'\n```';
        const original=this.source?.text||'# Vie quotidienne';
        await this.save(personalPath,block.test(original)?original.replace(block,()=>data):original.trimEnd()+'\n\n'+data+'\n',this.source?.rev??null);
        if(form.isConnected) this.open();
      } catch(error) {if(form.isConnected) form.querySelector('[role=status]').textContent=error.message;}
      finally {control.disabled=false;}
    });
  }

  action(action,id) {
    if(action==='tab'&&Object.hasOwn(tools,id)) {this.tab=id;this.paint();}
    if(action==='edit') this.edit(this.rows.find(row=>row.id===id));
    if(action==='week') {this.day=shiftDay(this.day,Number(id));this.paint();}
  }
}
