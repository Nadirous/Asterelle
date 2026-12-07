import { escapeHtml as e } from './model.mjs';
import { studyImage } from './study-media.mjs';
import { drawingPng } from './drawing-png.mjs';

const source=/^data:image\/(?:png|webp|jpeg);base64,[A-Za-z0-9+/]+={0,2}$/;
const rowId=/^[a-zA-Z0-9_-]{1,80}$/;
const name=value=>typeof value==='string'?value.trim().slice(0,100):'';
const integer=(value,min,max)=>Number.isInteger(value)&&value>=min&&value<=max;
const number=(value,min,max)=>Number.isFinite(value)&&value>=min&&value<=max;
const raster=value=>typeof value==='string'&&value.length<=480_000&&source.test(value);
const checked=(rows,fn)=>Array.isArray(rows)?rows.slice(0,10).filter(row=>row&&typeof row.id==='string'&&rowId.test(row.id)&&name(row.name)&&fn(row)):[];

export function referenceSettings(value,width,height) {
  const refs=checked(value?.refs,row=>raster(row.source)&&integer(row.angle,-180,180));
  const crops=checked(value?.crops,row=>validBox(row,width,height));
  const sizes=checked(value?.sizes,row=>name(row.target)&&integer(row.w,1,10000)&&integer(row.h,1,10000));
  return {refs,crops,sizes};
}

function validBox(value,width,height) {
  return number(value.x,0,width-1)&&number(value.y,0,height-1)&&number(value.w,1,width-value.x)&&number(value.h,1,height-value.y);
}

const input=(label,id,value,type='text',attributes='')=>'<label class="field">'+e(label)+'<input type="'+type+'" name="'+id+'" value="'+e(value)+'" '+attributes+' required></label>';
const button=(caption,action,value='')=>'<button class="button" type="button" data-art-ref="'+action+'" data-row="'+e(value)+'">'+e(caption)+'</button>';
const sections={refs:'Références par angle',crops:'Essais de cadrage',sizes:'Rapport de tailles',slices:'Exporter par tranches'};
const fileName=value=>value.replace(/[^\p{L}\p{N} -]/gu,'-').trim().slice(0,55)||'Toile';

export class DrawingReferenceStudio {
  constructor(studio,{exportAsset}) {this.studio=studio;this.exportAsset=exportAsset;this.tab='refs';}

  open() {
    this.studio.show('drawing-reference','Références et formats','<div class="section-stack" data-drawing-reference></div>',false);
    this.panel=document.querySelector('[data-drawing-reference]');
    this.panel.addEventListener('click',event=>{
      const target=event.target.closest('button[data-art-ref]');
      if(target) this.action(target.dataset.artRef,target.dataset.row);
    });
    this.render();
  }

  get document() {return this.studio.record?.drawing;}
  get data() {const doc=this.document;return referenceSettings(doc.references,doc.width,doc.height);}

  save(tab,rows) {
    if(!this.document||this.studio.record.conflict) return;
    if(this.studio.commit({...this.document,references:{...this.data,[tab]:rows}})) this.render();
  }

  render() {
    if(!this.panel?.isConnected||!this.document) return;
    const {tab}=this,doc=this.document;
    this.panel.innerHTML='<nav class="field-line" aria-label="Références et formats">'+Object.entries(sections).map(([id,title])=>
      '<button class="button" type="button" data-art-ref="tab" data-row="'+id+'" aria-pressed="'+(tab===id)+'">'+e(title)+'</button>').join('')+'</nav>'+
      '<section class="section-stack" data-reference-tool></section><p role="status" class="small-copy"></p>';
    const host=this.panel.querySelector('[data-reference-tool]');
    if(tab==='refs') this.refs(host);
    if(tab==='crops') this.crops(host,doc);
    if(tab==='sizes') this.sizes(host);
    if(tab==='slices') this.slices(host);
  }

  status(text) {this.panel?.querySelector('[role=status]')?.replaceChildren(text);}

  refs(host) {
    const rows=[...this.data.refs].sort((a,b)=>a.angle-b.angle);
    host.innerHTML='<form class="section-stack"><div class="field-line">'+input('Nom de la référence','title','', 'text','maxlength="100"')+
      input('Angle de vue (°)','angle',0,'number','min="-180" max="180"')+
      '<label class="field">Croquis ou image<input type="file" name="file" accept="image/png,image/jpeg,image/webp" required></label></div>'+ 
      '<button type="submit" class="button primary">Garder la référence</button></form><div class="drawing-ref-cards">'+
      rows.map(row=>'<article><h3>'+e(row.name)+' · '+row.angle+'°</h3><img src="'+e(row.source)+'" alt="'+e(row.name)+'">'+
      '<div class="field-line">'+button('Garder visible','float',row.id)+button('Retirer','remove',row.id)+'</div></article>').join('')+'</div>';
    const form=host.querySelector('form'),record=this.studio.record;
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      const control=event.submitter;
      if(control.disabled) return;
      control.disabled=true;
      try {
        if(this.data.refs.length>=10) throw new Error('Dix références sont déjà présentes.');
        const formData=new FormData(form),image=await studyImage(formData.get('file'));
        if(!form.isConnected||this.studio.record?.path!==record.path) return;
        if(!raster(image)) throw new Error('Choisis une référence plus légère.');
        this.save('refs',[...this.data.refs,{id:crypto.randomUUID(),source:image,name:name(formData.get('title')),angle:Number(formData.get('angle'))}]);
      } catch(error) {if(form.isConnected) this.status(error.message);}
      finally {control.disabled=false;}
    });
  }

  source(box=null,silhouette=false) {
    const doc=this.document,canvas=document.createElement('canvas'),rendered=document.createElement('canvas');
    this.studio.comparisonRenderer.compose(rendered,this.studio.scene);
    const {x,y,w,h}=box||{x:0,y:0,w:doc.width,h:doc.height};
    const scale=Math.min(1,340/Math.max(w,h));
    canvas.width=Math.max(1,Math.round(w*scale));canvas.height=Math.max(1,Math.round(h*scale));
    const ctx=canvas.getContext('2d');
    ctx.drawImage(rendered,x,y,w,h,0,0,canvas.width,canvas.height);
    if(silhouette) {
      ctx.globalCompositeOperation='source-in';ctx.fillStyle='#252038';ctx.fillRect(0,0,canvas.width,canvas.height);
    }
    return canvas.toDataURL('image/png');
  }

  crops(host,doc) {
    const rows=this.data.crops;
    host.innerHTML='<form class="section-stack"><div class="field-line">'+input('Nom du cadrage','title','', 'text','maxlength="100"')+
      input('X (px)','x',0,'number','min="0" max="'+(doc.width-1)+'"')+input('Y (px)','y',0,'number','min="0" max="'+(doc.height-1)+'"')+
      input('Largeur (px)','w',doc.width,'number','min="1" max="'+doc.width+'"')+input('Hauteur (px)','h',doc.height,'number','min="1" max="'+doc.height+'"')+'</div>'+ 
      '<button type="submit" class="button primary">Garder le cadrage</button></form>'+ 
      '<label><input type="checkbox" data-only-silhouettes'+(this.silhouette?' checked':'')+'> Comparer en silhouettes</label>'+ 
      '<div class="drawing-ref-cards">'+rows.map(row=>'<article><h3>'+e(row.name)+'</h3><img src="'+this.source(row,this.silhouette)+'" alt="'+e(row.name)+'">'+
      '<p class="small-copy">'+row.w+' × '+row.h+' px</p>'+button('Retirer','remove',row.id)+'</article>').join('')+'</div>';
    host.querySelector('[data-only-silhouettes]').addEventListener('change',event=>{this.silhouette=event.target.checked;this.render();});
    host.querySelector('form').addEventListener('submit',event=>{
      event.preventDefault();
      const form=new FormData(event.currentTarget);
      const row={id:crypto.randomUUID(),name:name(form.get('title')),...Object.fromEntries(['x','y','w','h'].map(key=>[key,Number(form.get(key))]))};
      if(!validBox(row,doc.width,doc.height)||rows.length>=10) {this.status('Le cadrage doit tenir dans la toile. Dix cadrages peuvent être comparés.');return;}
      this.save('crops',[...rows,row]);
    });
  }

  sizes(host) {
    const rows=this.data.sizes,records=this.studio.records.filter(row=>row.drawing);
    host.innerHTML='<form class="section-stack"><div class="field-line">'+input('Nom du livrable','title','', 'text','maxlength="100"')+
      '<label class="field">Toile attendue<select name="target" aria-label="Toile attendue">'+records.map(row=>
        '<option value="'+e(row.path)+'">'+e(row.title)+'</option>').join('')+'</select></label>'+ 
      input('Largeur attendue (px)','w',this.document.width,'number','min="1" max="10000"')+
      input('Hauteur attendue (px)','h',this.document.height,'number','min="1" max="10000"')+'</div>'+ 
      '<button type="submit" class="button primary">Ajouter au rapport</button></form><ul class="drawing-size-report">'+rows.map(row=>{
        const current=records.find(item=>item.path===row.target)?.drawing;
        const status=current?(row.w===current.width&&row.h===current.height?'Conforme':'À ajuster'):'Toile introuvable';
        return '<li><div><strong>'+e(row.name)+' · '+status+'</strong><p>Attendu '+row.w+' × '+row.h+' px'+
          (current?' · Mesuré '+current.width+' × '+current.height+' px':'')+'</p></div>'+button('Retirer','remove',row.id)+'</li>';
      }).join('')+'</ul>';
    host.querySelector('form').addEventListener('submit',event=>{
      event.preventDefault();
      const form=new FormData(event.currentTarget);
      if(rows.length>=10) {this.status('Dix livrables sont déjà suivis.');return;}
      const row={id:crypto.randomUUID(),name:name(form.get('title')),target:String(form.get('target')),
        w:Number(form.get('w')),h:Number(form.get('h'))};
      this.save('sizes',[...rows,row]);
    });
  }

  slices(host) {
    const doc=this.document;
    host.innerHTML='<form class="section-stack"><div class="field-line">'+input('Nombre de colonnes','columns',2,'number','min="1" max="8"')+
      input('Nombre de lignes','rows',2,'number','min="1" max="8"')+'</div>'+ 
      '<p>'+doc.width+' × '+doc.height+' px · '+doc.dpi+' ppp</p><div data-tranche-preview></div>'+ 
      '<button type="submit" class="button primary">Exporter les tranches en ZIP</button></form>';
    const form=host.querySelector('form'),view=host.querySelector('[data-tranche-preview]');
    const split=()=>{
      const columns=Number(form.elements.columns.value),rows=Number(form.elements.rows.value);
      if(!integer(columns,1,8)||!integer(rows,1,8)) return [];
      return Array.from({length:rows*columns},(_,index)=>{
        const col=index%columns,row=Math.floor(index/columns),x=Math.floor(col*doc.width/columns),y=Math.floor(row*doc.height/rows);
        return {name:'ligne-'+(row+1)+'-colonne-'+(col+1)+'.png',x,y,w:Math.floor((col+1)*doc.width/columns)-x,h:Math.floor((row+1)*doc.height/rows)-y};
      });
    };
    const refresh=()=>view.textContent=split().map(item=>item.w+' × '+item.h).join(' · ')+' px';
    form.addEventListener('input',refresh);refresh();
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      const parts=split(),control=event.submitter;
      if(!parts.length||control.disabled) return;
      control.disabled=true;
      try {
        const rendered=document.createElement('canvas'),tile=document.createElement('canvas');
        this.studio.comparisonRenderer.compose(rendered,this.studio.scene);
        const files={};
        for(const row of parts) {
          tile.width=row.w;tile.height=row.h;
          tile.getContext('2d').drawImage(rendered,row.x,row.y,row.w,row.h,0,0,row.w,row.h);
          files[row.name]=await drawingPng(tile,doc.dpi);
        }
        files['Dimensions.csv']=new TextEncoder().encode('Fichier;X;Y;Largeur;Hauteur\n'+parts.map(row=>[row.name,row.x,row.y,row.w,row.h].join(';')).join('\n'));
        const {zipSync}=await import('three/addons/libs/fflate.module.js');
        if(form.isConnected) await this.exportAsset('zip',fileName(this.studio.record.title)+' - tranches',zipSync(files,{level:4}));
      } catch(error) {if(form.isConnected) this.status(error.message);}
      finally {control.disabled=false;}
    });
  }

  action(action,id) {
    if(action==='tab'&&Object.hasOwn(sections,id)) {this.tab=id;this.render();}
    if(action==='remove'&&Array.isArray(this.data[this.tab])) this.save(this.tab,this.data[this.tab].filter(row=>row.id!==id));
    if(action==='float') {
      const row=this.data.refs.find(item=>item.id===id);
      if(!row) return;
      this.float(row);
      this.studio.close();
    }
  }

  float(row) {
    const shell=this.studio.shell;
    shell.querySelector('.drawing-floating-ref')?.remove();
    const panel=document.createElement('aside');
    panel.className='drawing-floating-ref card';panel.setAttribute('aria-label','Référence flottante');
    panel.innerHTML='<header><button type="button" class="text-button" aria-label="Déplacer la référence avec les flèches">'+
      e(row.name)+' · '+row.angle+'°</button><button type="button" class="button" aria-label="Fermer la référence">Fermer</button></header>'+ 
      '<img alt="'+e(row.name)+'" src="'+e(row.source)+'">';
    shell.append(panel);
    const [handle,close]=panel.querySelectorAll('button');
    const position=(x,y)=>{
      panel.style.left=Math.max(0,Math.min(innerWidth-panel.offsetWidth,x))+'px';
      panel.style.top=Math.max(0,Math.min(innerHeight-panel.offsetHeight,y))+'px';
      panel.style.bottom='auto';panel.style.right='auto';
    };
    handle.addEventListener('pointerdown',event=>{
      if(event.button!==0) return;
      const rect=panel.getBoundingClientRect(),dx=event.clientX-rect.x,dy=event.clientY-rect.y;
      handle.setPointerCapture(event.pointerId);
      const move=event=>position(event.clientX-dx,event.clientY-dy);
      handle.addEventListener('pointermove',move);
      handle.addEventListener('lostpointercapture',()=>handle.removeEventListener('pointermove',move),{once:true});
    });
    handle.addEventListener('keydown',event=>{
      const offsets={ArrowLeft:[-16,0],ArrowRight:[16,0],ArrowUp:[0,-16],ArrowDown:[0,16]};
      if(!Object.hasOwn(offsets,event.key)) return;
      event.preventDefault();
      const rect=panel.getBoundingClientRect(),[x,y]=offsets[event.key];position(rect.x+x,rect.y+y);
    });
    close.addEventListener('click',()=>panel.remove());
  }
}
