import { escapeHtml as e } from './model.mjs';
import { callSheet, freshProduction, gearStates, lightTypes, productionBook, productionEntry } from './montage-production.mjs';

const names={days:'Rendez-vous',gear:'Matériel',locations:'Repérage photo',lights:'Élément du plan lumière'};
const action=(kind,label,id='',style='button')=>'<button type="button" class="'+style+'" data-production="'+kind+'" data-id="'+e(id)+'">'+e(label)+'</button>';
const input=(label,name,value,attrs='')=>'<label class="field">'+e(label)+'<input name="'+name+'" value="'+e(value??'')+'" '+attrs+'></label>';
const picker=(label,name,items,selected)=>'<label class="field">'+e(label)+'<select name="'+name+'" aria-label="'+e(label)+'">'+
  Object.entries(items).map(([id,title])=>'<option value="'+e(id)+'"'+(selected===id?' selected':'')+'>'+e(title)+'</option>').join('')+'</select></label>';

export const productionMarkup='<section class="card section-stack montage-track"><details id="montage-production"><summary>Préparer le tournage</summary>'+
  '<div class="field-line">'+action('add-days','Ajouter un rendez-vous')+action('add-gear','Ajouter du matériel')+
  action('add-locations','Ajouter un repérage photo')+action('add-lights','Placer un élément lumière')+'</div><div class="production-content"></div></details></section>';

export class MontageProductionStudio {
  constructor(studio) {
    this.studio=studio;
    this.modal=studio.modal;
    studio.root.addEventListener('click',event=>{
      const control=event.target.closest('button[data-production]');
      const scope=studio.scope;
      if(!control||!scope?.panel.contains(control)) return;
      void this.action(scope,control.dataset.production,control.dataset.id).catch(error=>studio.notify(error.message));
    });
    studio.root.addEventListener('change',event=>{
      if(!event.target.matches('[name=production-shot]')) return;
      const scope=studio.scope;
      if(scope?.panel.contains(event.target)) {scope.lightingShot=event.target.value;this.update(scope);}
    });
  }

  update(scope) {
    const container=scope.panel.querySelector('#montage-production'),target=container.querySelector('.production-content');
    const book=scope.book.production||freshProduction();
    const shots=Object.fromEntries(scope.book.shots.map(row=>[row.id,row.title]));
    const chosen=Object.hasOwn(shots,scope.lightingShot)?scope.lightingShot:Object.keys(shots)[0];
    const lights=book.lights.filter(row=>row.shot===chosen),days={};
    for(const row of book.days) (days[row.date]??=[]).push(row);
    const item=(kind,row,info)=>'<li><strong>'+e(row.name)+'</strong><span>'+e(info)+'</span>'+
      action('edit-'+kind,'Modifier '+row.name,row.id,'text-button')+'</li>';
    const html='<div class="production-grid"><section><h3>Feuilles de service</h3>'+
      (Object.entries(days).length?Object.entries(days).sort().map(([date,entries])=>'<div class="production-day"><time>'+e(date)+'</time>'+
        action('call-sheet','Télécharger la feuille de service',date,'text-button')+'<ul class="montage-list">'+entries.sort((a,b)=>a.time.localeCompare(b.time))
          .map(row=>item('days',row,[row.time,row.place,row.contact].filter(Boolean).join(' · '))).join('')+'</ul></div>').join(''):
        '<p class="small-copy">Ajoute les horaires et les contacts utiles.</p>')+'</section><section><h3>Matériel</h3>'+
      (book.gear.length?'<ul class="montage-list">'+book.gear.map(row=>item('gear',row,[gearStates[row.state],row.owner,row.lender,row.returner].filter(Boolean).join(' · '))).join('')+'</ul>':
        '<p class="small-copy">Prépare les prêts et indique qui rapporte le matériel.</p>')+'</section></div>'+
      '<h3>Repérages photo</h3>'+(book.locations.length?'<div class="production-grid">'+book.locations.map(row=>
        '<article class="card production-location">'+(row.image?'<img src="'+e(row.image)+'" alt="'+e(row.name)+'">':'')+
        '<strong>'+e(row.name)+'</strong><p>'+e(shots[row.shot]||'Plan retiré')+(row.access?' · '+e(row.access):'')+'</p>'+
        (row.notes?'<p>'+e(row.notes)+'</p>':'')+action('edit-locations','Modifier '+row.name,row.id,'text-button')+'</article>').join('')+'</div>':
        '<p class="small-copy">Rattache une photo et les indications d’accès à un plan.</p>')+
      '<h3>Plan lumière</h3>'+(chosen?picker('Voir le plan lumière du plan','production-shot',shots,chosen)+
        '<div class="production-light-stage" aria-label="Disposition du plateau">'+lights.map(row=>
          '<button type="button" class="button" data-production="edit-lights" data-id="'+e(row.id)+'" data-light-type="'+row.type+
          '" style="left:'+row.x+'%;top:'+row.y+'%" title="'+e(row.notes)+'">'+e(row.name)+'</button>').join('')+'</div>'+
        (lights.length?'<ul class="montage-list">'+lights.map(row=>item('lights',row,[lightTypes[row.type],row.x+' %, '+row.y+' %',row.notes].filter(Boolean).join(' · '))).join('')+'</ul>':''):
        '<p class="small-copy">Ajoute un plan dans la liste avant de placer les éclairages.</p>');
    if(target.dataset.markup!==html){target.dataset.markup=html;target.innerHTML=html;}
    for(const control of container.querySelectorAll('button[data-production]')) {
      const kind=control.dataset.production;
      control.disabled=kind!=='call-sheet'&&(scope.source.blocked||!chosen&&['add-lights','add-locations'].includes(kind));
    }
  }

  async action(scope,action,id) {
    const {book}=scope,production=book.production||freshProduction();
    if(action==='call-sheet') {
      const text=callSheet(scope.project.title,id,production);
      if(await this.studio.bridge.exportFile('md','Feuille de service '+id+'.md',new TextEncoder().encode(text))) this.studio.notify('Feuille de service exportée.');
      return;
    }
    if(scope.source.blocked||this.studio.saving) throw new Error('Attends l’enregistrement du carnet de montage.');
    const kind=action.split('-')[1];
    if(!Object.hasOwn(names,kind)) return;
    const entries=production[kind],row=entries.find(entry=>entry.id===id),rev=scope.source.rev;
    const date=production.days.map(row=>row.date).sort().at(-1)||new Date().toLocaleDateString('sv-SE');
    const shots=Object.fromEntries(scope.book.shots.map(row=>[row.id,row.title]));
    if(row?.shot&&!Object.hasOwn(shots,row.shot)) shots[row.shot]='Plan retiré';
    let markup=input('Nom','name',row?.name,'maxlength="90" required');
    if(kind==='days') markup+='<div class="field-line">'+input('Jour de tournage','date',row?.date||date,'type="date" required')+
      input('Heure du rendez-vous','time',row?.time||'09:00','type="time" required')+'</div>'+
      input('Lieu et point de rendez-vous','place',row?.place,'maxlength="120"')+
      input('Contact utile','contact',row?.contact,'maxlength="180"')+input('Consignes','notes',row?.notes,'maxlength="320"');
    if(kind==='gear') markup+=input('Apporté par','owner',row?.owner,'maxlength="105"')+input('Prêt de','lender',row?.lender,'maxlength="105"')+
      input('Rapporté par','returner',row?.returner,'maxlength="105"')+picker('État du matériel','state',gearStates,row?.state||'needed');
    if(kind==='locations'||kind==='lights') markup+=picker('Plan lié','shot',shots,row?.shot||scope.lightingShot||Object.keys(shots)[0]);
    if(kind==='locations') markup+=input('Indications d’accès','access',row?.access,'maxlength="320"')+input('Notes de repérage','notes',row?.notes,'maxlength="320"')+
      '<label class="field">Photo du lieu<input name="image" type="file" accept="image/png,image/jpeg,image/webp"></label>';
    if(kind==='lights') markup+=picker('Type d’élément','type',lightTypes,row?.type||'key')+
      '<div class="field-line">'+input('Position horizontale (%)','x',row?.x??50,'type="number" min="5" max="95" required')+
      input('Position verticale (%)','y',row?.y??50,'type="number" min="5" max="95" required')+'</div>'+
      input('Annotation','notes',row?.notes,'maxlength="200"')+
      '<div class="production-light-stage production-placement" aria-label="Positionner sur le plateau"><span aria-hidden="true">+</span></div>';
    this.studio.show('production-editor',names[kind],'<form class="section-stack" data-production-form>'+markup+
      '<p class="small-copy" role="status"></p><div class="dialog-actions">'+
      (row?'<button name="remove" class="button ghost" type="submit" formnovalidate>Retirer</button>':'')+
      '<button class="button primary" type="submit">Enregistrer</button></div></form>');
    const form=this.modal.querySelector('[data-production-form]');
    const placement=form.querySelector('.production-placement');
    if(placement) {
      const marker=placement.firstElementChild,paint=()=>{
        marker.style.left=form.elements.x.value+'%';marker.style.top=form.elements.y.value+'%';
      };
      form.addEventListener('input',paint);paint();
      placement.addEventListener('pointerdown',event=>{
        const area=placement.getBoundingClientRect();
        const percent=(offset,length)=>Math.min(95,Math.max(5,Math.round(offset/length*100)));
        form.elements.x.value=percent(event.clientX-area.left,area.width);
        form.elements.y.value=percent(event.clientY-area.top,area.height);
        paint();
      });
    }
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      if(this.studio.saving||event.submitter.disabled) return;
      const submit=event.submitter;
      submit.disabled=true;
      this.studio.saving=true;
      try {
        const data=Object.fromEntries(new FormData(form));
        let next;
        if(submit.name==='remove') next=entries.filter(item=>item!==row);
        else {
          const image=kind==='locations'&&data.image?.size?await this.photo(data.image):row?.image;
          const item=productionEntry(kind,{...data,image,id:row?.id||crypto.randomUUID()});
          next=row?entries.map(entry=>entry===row?item:entry):[...entries,item];
        }
        if(!form.isConnected||this.studio.scope!==scope||scope.source.rev!==rev||scope.source.blocked) throw new Error('Le carnet a changé. Rouvre cet élément.');
        const updated=productionBook({...production,[kind]:next});
        if(kind==='lights'&&data.shot) scope.lightingShot=data.shot;
        await this.studio.save(scope.source,{...book,production:updated});
        if(form.isConnected) this.studio.close();
      } catch(error) {form.querySelector('[role=status]').textContent=error.message;}
      finally {submit.disabled=false;this.studio.saving=false;}
    });
  }

  async photo(file) {
    if(file.size>300_000||!['image/png','image/jpeg','image/webp'].includes(file.type)) throw new Error('Choisis une photo PNG, JPEG ou WebP de moins de 300 Ko.');
    const image=await createImageBitmap(file).catch(()=>{throw new Error('Cette photo est illisible.');});
    image.close();
    const buffer=new Uint8Array(await file.arrayBuffer());
    let raw='';
    for(let i=0;i<buffer.length;i+=8192) raw+=String.fromCharCode(...buffer.subarray(i,i+8192));
    return 'data:'+file.type+';base64,'+btoa(raw);
  }
}
