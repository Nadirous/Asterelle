import { escapeHtml as e } from './model.mjs';
import { freshSprites, readSprites, spriteClip, spriteLabels, spriteSheet, spriteStates } from './level-sprites.mjs';
import { logicComparisons } from './level-logic.mjs';

const button=(kind,label)=>'<button type="button" class="button" data-sprite="'+kind+'">'+label+'</button>';
const input=(name,label,value,options='')=>'<label class="field">'+label+'<input name="'+name+'" value="'+e(value)+'" '+options+'></label>';
const num=(name,label,value,min,max)=>input(name,label,value,'type="number" min="'+min+'" max="'+max+'" required');
const options=(rows,value)=>rows.map(([id,label])=>'<option value="'+e(id)+'"'+(String(id)===String(value)?' selected':'')+'>'+e(label)+'</option>').join('');
const picker=(name,label,rows,value)=>'<label class="field">'+label+'<select name="'+name+'" aria-label="'+e(label)+'">'+options(rows,value)+'</select></label>';

export const spritePanel='<details class="level-checks" id="level-sprites"><summary>Personnage animé</summary>'+
  '<div class="field-line level-sprite-actions">'+button('sheet','Importer une feuille de sprites')+
  button('name','Nommer les images')+button('clip','Nouvelle animation')+button('states','Choisir les animations du personnage')+'</div>'+
  '<div class="level-sprite-list"></div></details>';

export class LevelSpriteStudio {
  constructor({root,modal,show,close,notify,context,save}) {
    Object.assign(this,{root,modal,show,close,notify,context,save});
    root.addEventListener('click',event=>{
      const control=event.target.closest('button[data-sprite]');
      if(!control||!this.root.contains(control)) return;
      this.open(control.dataset.sprite,control.dataset.clip);
    });
  }

  update(panel,record,playing) {
    if(!panel||!record?.level) return;
    const {sheet,clips}=record.level.sprites||freshSprites();
    for(const control of panel.querySelectorAll('.level-sprite-actions button')) {
      control.disabled=!!playing||!!record.conflict||control.dataset.sprite!=='sheet'&&!sheet||
        control.dataset.sprite==='states'&&!clips.length;
    }
    const list=panel.querySelector('.level-sprite-list');
    const html=(sheet?'<p class="small-copy">'+sheet.count+' images · '+sheet.cellWidth+' × '+sheet.cellHeight+' pixels</p>':'')+
      (clips.length?'<ul>'+clips.map(clip=>'<li><span>'+e(clip.name)+' · '+clip.frames.length+' images · '+clip.fps+' i/s</span>'+
        '<button type="button" class="text-button" data-sprite="clip" data-clip="'+e(clip.id)+'">Modifier '+e(clip.name)+'</button></li>').join('')+'</ul>':'');
    if(list.dataset.markup!==html){list.dataset.markup=html;list.innerHTML=html;}
  }

  open(kind,id) {
    const {record,playing}=this.context();
    if(playing||!record?.level||record.conflict) return;
    const current=record.level.sprites||freshSprites();
    if(kind==='sheet') this.sheet(record,current);
    if(kind==='name'&&current.sheet) this.names(record,current);
    if(kind==='clip'&&current.sheet) this.clip(record,current,id);
    if(kind==='states'&&current.clips.length) this.states(record,current);
  }

  showForm(title,markup,submit,footer='') {
    this.show('level-sprite-editor',title,'<form class="section-stack" data-sprite-form>'+markup+
      '<p class="small-copy" role="status"></p><div class="dialog-actions">'+footer+
      '<button class="button primary" type="submit">Enregistrer</button></div></form>');
    const form=this.modal.querySelector('[data-sprite-form]');
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      const control=event.submitter;
      if(control.disabled) return;
      control.disabled=true;
      try {await submit(new FormData(form),form,control.name==='remove');}
      catch(error) {form.querySelector('[role=status]').textContent=error.message;}
      finally {control.disabled=false;}
    });
    return form;
  }

  commit(record,sprites,form) {
    const latest=this.context();
    if(!form.isConnected||latest.playing||latest.record?.path!==record.path||latest.record.text!==record.text) {
      throw new Error('Le niveau a changé. Rouvre son éditeur de sprites.');
    }
    if(this.save({...record.level,sprites:readSprites(sprites,record.level.logic)})) {
      this.notify('Sprites du personnage enregistrés.');
      this.close();
    }
  }

  sheet(record,current) {
    const form=this.showForm('Feuille de sprites','<label class="field">Image de la feuille'+
      '<input name="file" type="file" accept="image/png,image/webp,image/jpeg"'+(current.sheet?'':' required')+'></label>'+
      '<div class="field-line">'+num('width','Largeur d’une image (px)',current.sheet?.cellWidth||32,1,1536)+
      num('height','Hauteur d’une image (px)',current.sheet?.cellHeight||32,1,1536)+'</div>'+
      (current.clips.length?'<p class="small-copy">Une nouvelle grille remplace les images et les animations de ce niveau.</p>'+
        '<label class="level-check"><input name="replace" type="checkbox" required> Remplacer la feuille et ses animations</label>':'')+
      '<canvas class="sprite-sheet-preview" role="img" aria-label="Grille des images"></canvas>',
    async(data,form)=>{
      const image=await load();
      const canvas=document.createElement('canvas');
      canvas.width=image.naturalWidth;canvas.height=image.naturalHeight;
      canvas.getContext('2d').drawImage(image,0,0);
      const sheet=spriteSheet({width:canvas.width,height:canvas.height,cellWidth:data.get('width'),cellHeight:data.get('height'),data:canvas.toDataURL('image/png')});
      this.commit(record,{...freshSprites(),sheet},form);
    });
    const load=async()=>{
      const file=form.elements.file.files[0];
      if(file&&(!['image/png','image/webp','image/jpeg'].includes(file.type)||file.size>2_000_000)) throw new Error('Choisis une image PNG, WebP ou JPEG de 2 Mo maximum.');
      const image=new Image();
      const url=file?URL.createObjectURL(file):current.sheet?.data;
      if(!url) throw new Error('Choisis une feuille de sprites.');
      try {
        image.src=url;
        await image.decode().catch(()=>{throw new Error('L’image est illisible.');});
        if(image.naturalWidth>1536||image.naturalHeight>1536) throw new Error('La feuille doit tenir dans 1 536 × 1 536 pixels.');
        return image;
      } finally {if(file) URL.revokeObjectURL(url);}
    };
    const preview=async()=>{
      const target=form.querySelector('canvas'),status=form.querySelector('[role=status]');
      if(!form.elements.file.files[0]&&!current.sheet) {target.hidden=true;return;}
      try {
        const image=await load();
        const width=Number(form.elements.width.value),height=Number(form.elements.height.value);
        if(!form.isConnected) return;
        target.width=image.naturalWidth;target.height=image.naturalHeight;target.hidden=false;
        const ctx=target.getContext('2d');
        ctx.drawImage(image,0,0);
        const cols=Math.floor(target.width/width),rows=Math.floor(target.height/height);
        if(width<1||height<1||cols*rows<1||cols*rows>96) {status.textContent='Ajuste la taille pour obtenir entre une et 96 images.';return;}
        ctx.strokeStyle='#ffeb99';ctx.lineWidth=1;
        for(let y=0;y<rows;y++) for(let x=0;x<cols;x++) ctx.strokeRect(x*width+.5,y*height+.5,width-1,height-1);
        status.textContent=cols+' colonnes · '+rows+' lignes · '+cols*rows+' images';
      } catch(error) {status.textContent=error.message;target.hidden=true;}
    };
    form.addEventListener('input',()=>void preview());
    void preview();
  }

  names(record,current) {
    const {sheet}=current;
    this.showForm('Nommer les images','<div class="sprite-frame-names">'+spriteLabels(sheet).map((label,index)=>
      input('frame-'+index,'Image '+(index+1),sheet.labels[index],'maxlength="45" placeholder="'+e(label)+'"')).join('')+'</div>',
    (data,form)=>{
      const labels=spriteLabels(sheet).map((_,index)=>data.get('frame-'+index));
      this.commit(record,{...current,sheet:{...sheet,labels}},form);
    });
  }

  clip(record,current,id) {
    const {sheet,clips}=current,previous=clips.find(row=>row.id===id);
    const frames=[...(previous?.frames||[])],labels=spriteLabels(sheet);
    const form=this.showForm(previous?'Modifier l’animation':'Nouvelle animation',
      input('name','Nom de l’animation',previous?.name||'','maxlength="65" required')+
      '<div class="field-line">'+num('fps','Images par seconde',previous?.fps||8,1,30)+
      num('repeats','Lectures (0 pour une boucle)',previous?.repeats??0,0,20)+'</div>'+
      '<div class="field-line">'+picker('frame','Image à ajouter',labels.map((label,index)=>[index,label]),0)+
      '<button class="button" type="button" data-frame-add>Ajouter l’image</button>'+
      '<button class="button" type="button" data-frame-play>Lire l’aperçu</button></div>'+
      '<div class="sprite-clip-work"><canvas width="96" height="96" role="img" aria-label="Aperçu de l’animation"></canvas>'+
      '<ol class="sprite-frame-order" aria-label="Ordre des images"></ol></div>',
    (data,form,remove)=>{
      if(remove) {
        this.commit(record,{...current,clips:clips.filter(row=>row!==previous)},form);
        return;
      }
      const result=spriteClip({id:previous?.id||crypto.randomUUID(),name:data.get('name'),fps:data.get('fps'),
        repeats:data.get('repeats'),frames},sheet);
      this.commit(record,{...current,clips:previous?clips.map(row=>row===previous?result:row):[...clips,result]},form);
    },previous?'<button name="remove" class="button ghost" type="submit" formnovalidate>Retirer l’animation</button>':'');
    const canvas=form.querySelector('canvas'),ctx=canvas.getContext('2d'),image=new Image();
    const list=form.querySelector('ol'),play=form.querySelector('[data-frame-play]');
    let playback=0;
    const paint=index=>{
      const {cols,cellWidth:w,cellHeight:h}=sheet,scale=Math.min(96/w,96/h);
      ctx.clearRect(0,0,96,96);ctx.imageSmoothingEnabled=false;
      if(image.complete&&image.naturalWidth) ctx.drawImage(image,index%cols*w,Math.floor(index/cols)*h,w,h,(96-w*scale)/2,(96-h*scale)/2,w*scale,h*scale);
    };
    const refresh=()=>{
      list.innerHTML=frames.map((slot,index)=>'<li><span>'+e(labels[slot])+'</span><button type="button" class="text-button" data-remove-frame="'+index+'" aria-label="Retirer '+e(labels[slot])+' de la position '+(index+1)+'">×</button></li>').join('');
      form.querySelector('[data-frame-add]').disabled=frames.length>=72;
      play.disabled=!frames.length;
    };
    image.onload=()=>paint(frames[0]??0);
    image.src=sheet.data;
    form.elements.frame.addEventListener('change',()=>paint(Number(form.elements.frame.value)));
    form.querySelector('[data-frame-add]').addEventListener('click',()=>{
      if(frames.length>=72) return;
      const index=Number(form.elements.frame.value);
      frames.push(index);paint(index);refresh();
    });
    list.addEventListener('click',event=>{
      const remove=event.target.closest('[data-remove-frame]');
      if(!remove) return;
      frames.splice(Number(remove.dataset.removeFrame),1);refresh();
    });
    play.addEventListener('click',()=>{
      if(!form.reportValidity()||!frames.length) return;
      const id=++playback,start=performance.now(),sequence=[...frames];
      const fps=Number(form.elements.fps.value),repeats=Number(form.elements.repeats.value);
      const tick=time=>{
        if(!form.isConnected||!this.modal.open||id!==playback) return;
        const step=Math.floor((time-start)*fps/1000),limit=repeats*sequence.length;
        paint(sequence[limit&&step>=limit?sequence.length-1:step%sequence.length]);
        if(!limit||step<limit) requestAnimationFrame(tick);
      };
      requestAnimationFrame(tick);
    });
    refresh();
  }

  states(record,current) {
    const rows=[['','Personnage par défaut'],...current.clips.map(row=>[row.id,row.name])];
    const variables=record.level.logic?.variables||[];
    const form=this.showForm('Animations du personnage',Object.entries(spriteStates).map(([state,title])=>{
      const rule=current.conditions?.[state];
      return picker(state,title,rows,current.states[state]||'')+
        (variables.length?'<details><summary>Condition · '+title+'</summary><div class="field-line">'+
          picker(state+'-variable','Variable pour '+title,[['','Toujours'],...variables.map(row=>[row.id,row.name])],rule?.variable||'')+
          picker(state+'-compare','Comparaison pour '+title,Object.entries(logicComparisons),rule?.compare||'gte')+
          input(state+'-value','Valeur pour '+title,rule?.value??1,'type="number" step="any" min="-1000000" max="1000000"')+'</div></details>':'');
    }).join(''),(data,form)=>{
      const states=Object.fromEntries(Object.keys(spriteStates).map(state=>[state,data.get(state)]));
      const conditions=Object.fromEntries(Object.keys(states).flatMap(state=>data.get(state+'-variable')?[[state,{
        variable:data.get(state+'-variable'),compare:data.get(state+'-compare'),value:data.get(state+'-value'),
      }]]:[]));
      this.commit(record,{...current,states,conditions},form);
    });
    form.querySelector('select')?.focus();
  }
}
