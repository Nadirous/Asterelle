import { escapeHtml as e } from './model.mjs';
import { photoBook, photoCrop, photoFlags, photoPixels, photoRatios, photoSettings, photoSharpness, whiteGains } from './montage-photos.mjs';

const select=(label,key,options,selected)=>'<label class="field">'+e(label)+'<select name="'+key+'" aria-label="'+e(label)+'">'+
  Object.entries(options).map(([id,title])=>'<option value="'+e(id)+'"'+(String(selected)===id?' selected':'')+'>'+e(title)+'</option>').join('')+'</select></label>';
const slide=(label,key,value,min,max)=>'<label class="field">'+e(label)+'<input type="range" name="'+key+'" value="'+value+'" min="'+min+'" max="'+max+'"></label>';
const visibleName=name=>name.replace(/\.[^.]+$/,'').replace(/[<>:"|?*\\/\p{Cc}]/gu,'-');
function copyCanvas(canvas) {
  return new Promise((resolve,reject)=>canvas.toBlob(blob=>blob?resolve(blob):reject(new Error('Le navigateur n’a pas pu générer le PNG.')),'image/png'));
}

function drawPhoto(canvas,image,settings,max=620) {
  const box=photoCrop(image.width,image.height,settings),scale=Math.min(1,max/Math.max(box.w,box.h));
  canvas.width=Math.max(1,Math.round(box.w*scale));canvas.height=Math.max(1,Math.round(box.h*scale));
  const ctx=canvas.getContext('2d',{willReadFrequently:true});
  ctx.drawImage(image,box.x,box.y,box.w,box.h,0,0,canvas.width,canvas.height);
  if(settings.sky||settings.white.some(value=>value!==100)) {
    const frame=ctx.getImageData(0,0,canvas.width,canvas.height);
    photoPixels(frame.data,canvas.width,canvas.height,settings,box.y/image.height,box.h/image.height);
    ctx.putImageData(frame,0,0);
  }
  return box;
}

export class MontagePhotoStudio {
  constructor(studio) {
    this.studio=studio;
    this.modal=studio.modal;
    this.modal.addEventListener('close',()=>{this.visit=null;this.preview?.close();this.preview=null;});
  }

  release(scope) {
    this.visit=null;
    this.preview?.close();this.preview=null;
    for(const entry of scope?.album||[]) URL.revokeObjectURL(entry.url);
    if(scope) scope.album=[];
  }

  open(scope) {
    scope.album??=[];
    this.preview?.close();this.preview=null;
    this.studio.show('montage-photos','Planche de photos','<div class="section-stack" data-photo-gallery>'+
      '<div class="field-line"><label class="field">Ajouter des photos locales<input type="file" data-photo-upload accept="image/png,image/jpeg,image/webp" multiple></label>'+
      select('Trier les photos','photo-sort',{name:'Nom du fichier',rating:'Les mieux notées'},'name')+
      select('Afficher les photos','photo-filter',{all:'Toutes',...photoFlags},'all')+'</div>'+
      '<p class="small-copy" role="status" data-gallery-status></p><div class="photo-grid"></div><div class="field-line">'+
      '<button class="button" type="button" data-contact>Exporter la planche PNG</button></div><div data-photo-inspector></div></div>',false);
    const target=this.modal.querySelector('[data-photo-gallery]');
    const visit={scope,target,selected:null,visible:[],busy:false};
    this.visit=visit;
    const upload=target.querySelector('[data-photo-upload]');
    upload.addEventListener('change',()=>void this.add(visit,[...upload.files]));
    target.querySelector('[name=photo-sort]').addEventListener('change',()=>this.paint(visit));
    target.querySelector('[name=photo-filter]').addEventListener('change',()=>this.paint(visit));
    target.querySelector('.photo-grid').addEventListener('click',event=>{
      const control=event.target.closest('button[data-photo-index]');
      if(control) void this.inspect(visit,visit.visible[Number(control.dataset.photoIndex)]).catch(error=>this.status(visit,error.message));
    });
    target.querySelector('[data-contact]').addEventListener('click',()=>void this.contact(visit).catch(error=>this.status(visit,error.message)));
    this.paint(visit);
  }

  status(visit,message) {
    if(this.visit===visit) visit.target.querySelector('[data-gallery-status]').textContent=message;
  }

  row(scope,id) {
    return scope.book.photos?.find(row=>row.id===id)||{id,stars:0,flag:'none',settings:photoSettings(),history:[]};
  }

  async add(visit,files) {
    if(!files.length||visit.busy||this.visit!==visit) return;
    const {scope,target}=visit,upload=target.querySelector('[data-photo-upload]');
    upload.disabled=true;visit.busy=true;
    let added=0,ignored=0;
    try {
      for(const file of files) {
        if(this.visit!==visit) return;
        const id=[file.name.slice(0,180),file.size,file.lastModified].join('|');
        if(scope.album.some(row=>row.id===id)) continue;
        if(scope.album.length>=60||file.size>30_000_000||!['image/png','image/jpeg','image/webp'].includes(file.type)) {ignored++;continue;}
        let image;
        try {
          image=await createImageBitmap(file);
          const thumb=document.createElement('canvas'),box=photoCrop(image.width,image.height,photoSettings({ratio:'landscape'}));
          thumb.width=240;thumb.height=135;
          thumb.getContext('2d').drawImage(image,box.x,box.y,box.w,box.h,0,0,240,135);
          const thumbnail=await copyCanvas(thumb);
          if(this.visit!==visit) return;
          scope.album.push({id,file,url:URL.createObjectURL(thumbnail)});
          added++;
        } catch {ignored++;}
        finally {image?.close();}
      }
    } finally {
      upload.disabled=false;upload.value='';visit.busy=false;
      this.paint(visit);
      this.status(visit,added+' photos ajoutées'+(ignored?' · '+ignored+' fichiers ignorés (format, taille ou planche pleine).':'.'));
    }
  }

  paint(visit) {
    if(this.visit!==visit) return;
    const {target,scope}=visit,filter=target.querySelector('[name=photo-filter]').value,sort=target.querySelector('[name=photo-sort]').value;
    const photos=scope.album.filter(entry=>filter==='all'||this.row(scope,entry.id).flag===filter).sort((a,b)=>
      (sort==='rating'?this.row(scope,b.id).stars-this.row(scope,a.id).stars:0)||a.file.name.localeCompare(b.file.name,'fr'));
    visit.visible=photos;
    target.querySelector('.photo-grid').innerHTML=photos.map(({id,file,url},index)=>{
      const row=this.row(scope,id);
      return '<button class="card photo-thumb" type="button" data-photo-index="'+index+'" data-photo-flag="'+row.flag+
        '" aria-pressed="'+(visit.selected?.id===id)+'"><img src="'+e(url)+'" alt=""><strong>'+e(file.name)+'</strong><span>'+
        e(photoFlags[row.flag])+' · '+row.stars+'/5</span></button>';
    }).join('')||'<p class="small-copy">Aucune photo dans cette sélection.</p>';
    target.querySelector('[data-contact]').disabled=!photos.length;
  }

  async image(file,size) {
    const raw=await createImageBitmap(file);
    if(Math.max(raw.width,raw.height)<=size) return raw;
    const scale=size/Math.max(raw.width,raw.height);
    try {return await createImageBitmap(raw,{resizeWidth:Math.round(raw.width*scale),resizeHeight:Math.round(raw.height*scale),resizeQuality:'high'});}
    finally {raw.close();}
  }

  async inspect(visit,entry) {
    if(!entry) return;
    visit.selected=entry;this.paint(visit);
    const {scope,target}=visit,area=target.querySelector('[data-photo-inspector]');
    const image=await this.image(entry.file,1150);
    if(this.visit!==visit||visit.selected!==entry) {image.close();return;}
    this.preview?.close();this.preview=image;
    const row=this.row(scope,entry.id),initial=row.settings;
    const peers=Object.fromEntries(scope.album.flatMap((photo,index)=>photo!==entry?[[index,photo.file.name]]:[]));
    area.innerHTML='<section class="section-stack photo-editor"><h3>'+e(entry.file.name)+'</h3>'+
      '<form data-photo-form class="section-stack"><div class="field-line">'+select('Étoiles','stars',{'0':'0','1':'1','2':'2','3':'3','4':'4','5':'5'},row.stars)+
      select('Couleur de tri','flag',photoFlags,row.flag)+'</div><canvas class="photo-preview" role="img" aria-label="Retouche de la photo"></canvas>'+
      '<div class="field-line">'+select('Format de recadrage','ratio',photoRatios,initial.ratio)+
      slide('Centrer horizontalement','x',initial.x,0,100)+slide('Centrer verticalement','y',initial.y,0,100)+slide('Taille du cadre','size',initial.size,20,100)+'</div>'+
      '<div class="field-line"><button class="button" type="button" data-sample>Prélever la balance des blancs</button>'+
      '<button type="button" class="button" data-clear-white>Réinitialiser la balance</button>'+
      slide('Exposition du ciel','sky',initial.sky,-80,80)+slide('Limite verticale du ciel','horizon',initial.horizon,10,90)+'</div>'+
      '<div class="field-line"><button class="button" type="button" data-original>Voir l’original</button>'+
      '<button class="button" type="button" data-export-photo>Exporter cette retouche</button><button class="button primary" type="submit">Enregistrer la retouche</button></div>'+
      (row.history.length?'<div class="field-line">'+select('Version précédente','history',Object.fromEntries(row.history.map((_,i)=>[i,'Version '+(i+1)])),0)+
        '<button class="button" type="button" data-restore-photo>Rétablir cette version</button></div>':'')+
      '<p class="small-copy" role="status"></p></form>'+
      (Object.keys(peers).length?'<details><summary>Comparer la netteté</summary>'+select('Comparer avec','peer',peers,Object.keys(peers)[0])+
        '<div class="field-line">'+slide('Point horizontal comparé','compare-x',50,5,95)+slide('Point vertical comparé','compare-y',50,5,95)+
        slide('Zoom à la même échelle','compare-zoom',3,1,7)+'</div><div class="photo-comparison">'+
        '<figure><canvas role="img" aria-label="Zone de la photo A"></canvas><figcaption></figcaption></figure>'+
        '<figure><canvas role="img" aria-label="Zone de la photo B"></canvas><figcaption></figcaption></figure></div></details>':'')+'</section>';
    const form=area.querySelector('form'),canvas=form.querySelector('canvas'),message=form.querySelector('[role=status]');
    let white=initial.white,sample=false,original=false;
    const draft=()=>photoSettings({...Object.fromEntries(new FormData(form)),white});
    let box;
    const paint=()=>{box=drawPhoto(canvas,image,original?photoSettings():draft());};
    paint();
    form.addEventListener('input',paint);
    form.querySelector('[data-original]').addEventListener('click',event=>{
      original=!original;event.target.textContent=original?'Voir la retouche':'Voir l’original';paint();
    });
    form.querySelector('[data-clear-white]').addEventListener('click',()=>{white=[100,100,100];paint();});
    form.querySelector('[data-sample]').addEventListener('click',()=>{
      sample=true;original=false;paint();
      message.textContent='Clique sur une zone censée être grise ou blanche.';
    });
    canvas.addEventListener('click',event=>{
      if(!sample) return;
      sample=false;
      const rect=canvas.getBoundingClientRect();
      const raw=document.createElement('canvas');raw.width=raw.height=8;
      const x=Math.min(image.width-8,Math.max(0,box.x+box.w*(event.clientX-rect.left)/rect.width-4));
      const y=Math.min(image.height-8,Math.max(0,box.y+box.h*(event.clientY-rect.top)/rect.height-4));
      const context=raw.getContext('2d');context.drawImage(image,x,y,8,8,0,0,8,8);
      const pixels=context.getImageData(0,0,8,8).data,sum=[0,0,0];
      for(let i=0;i<pixels.length;i+=4) for(let c=0;c<3;c++) sum[c]+=pixels[i+c]/64;
      white=whiteGains(sum);
      paint();
      message.textContent='Balance des blancs corrigée à partir de la zone choisie.';
    });
    form.querySelector('[data-restore-photo]')?.addEventListener('click',()=>{
      const values=row.history[form.elements.history.value];
      for(const key of ['ratio','x','y','size','sky','horizon']) form.elements[key].value=values[key];
      white=values.white;original=false;paint();
      message.textContent='Version précédente chargée. Enregistre pour la retrouver à la prochaine ouverture.';
    });
    form.querySelector('[data-export-photo]').addEventListener('click',async event=>{
      const control=event.currentTarget;
      control.disabled=true;
      let originalImage;
      try {
        originalImage=await createImageBitmap(entry.file);
        const output=document.createElement('canvas');
        drawPhoto(output,originalImage,draft(),3200);
        const bytes=new Uint8Array(await (await copyCanvas(output)).arrayBuffer());
        if(await this.studio.bridge.exportFile('png',visibleName(entry.file.name)+' - retouche.png',bytes)) message.textContent='Retouche exportée.';
      } catch(error) {message.textContent=error.message;}
      finally {originalImage?.close();control.disabled=false;}
    });
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      if(this.studio.saving||scope.source.blocked) {message.textContent='Attends l’enregistrement du carnet.';return;}
      this.studio.saving=true;
      const settings=draft(),changed=JSON.stringify(settings)!==JSON.stringify(initial);
      const next={id:entry.id,stars:Number(form.elements.stars.value),flag:form.elements.flag.value,settings,
        history:changed?[initial,...row.history].slice(0,15):row.history};
      try {
        const photos=photoBook([...(scope.book.photos||[]).filter(photo=>photo.id!==entry.id),next]);
        await this.studio.save(scope.source,{...scope.book,photos});
        if(this.visit===visit&&visit.selected===entry) {await this.inspect(visit,entry);this.status(visit,'Photo enregistrée.');}
      } catch(error) {message.textContent=error.message;}
      finally {this.studio.saving=false;}
    });
    const details=area.querySelector('details');
    if(details) this.compare(visit,entry,details);
  }

  compare(visit,entry,details) {
    let revision=0;
    const measure=new Intl.NumberFormat('fr',{maximumFractionDigits:0});
    const render=async()=>{
      if(!details.open) return;
      const id=++revision,peer=visit.scope.album[details.querySelector('[name=peer]').value];
      const width=210,x=Number(details.querySelector('[name=compare-x]').value)/100,y=Number(details.querySelector('[name=compare-y]').value)/100;
      const zoom=Number(details.querySelector('[name=compare-zoom]').value);
      const loaded=await Promise.allSettled([createImageBitmap(entry.file),createImageBitmap(peer.file)]);
      try {
        if(id!==revision||!details.isConnected||this.visit!==visit) return;
        const images=loaded.map(result=>result.status==='fulfilled'?result.value:null);
        if(images.some(image=>!image)) throw new Error('Une photo de comparaison est illisible.');
        const area=Math.min(...images.flatMap(image=>[image.width,image.height]))/zoom;
        for(const [index,figure] of [...details.querySelectorAll('figure')].entries()) {
          const image=images[index],canvas=figure.querySelector('canvas');
          canvas.width=canvas.height=width;
          const sx=Math.max(0,Math.min(image.width-area,image.width*x-area/2));
          const sy=Math.max(0,Math.min(image.height-area,image.height*y-area/2));
          const context=canvas.getContext('2d',{willReadFrequently:true});
          context.drawImage(image,sx,sy,area,area,0,0,width,width);
          const score=photoSharpness(context.getImageData(0,0,width,width).data,width,width);
          figure.querySelector('figcaption').textContent=(index?peer.file.name:entry.file.name)+' · Netteté '+measure.format(score);
        }
      } catch(error) {this.status(visit,error.message);}
      finally {for(const image of loaded) if(image.status==='fulfilled') image.value.close();}
    };
    details.addEventListener('toggle',()=>void render());
    details.addEventListener('change',()=>void render());
  }

  async contact(visit) {
    const photos=[...visit.visible],canvas=document.createElement('canvas'),columns=Math.min(5,photos.length);
    canvas.width=columns*220;canvas.height=Math.ceil(photos.length/columns)*149+12;
    const context=canvas.getContext('2d');
    context.fillStyle='#252039';context.fillRect(0,0,canvas.width,canvas.height);
    for(const [index,photo] of photos.entries()) {
      if(this.visit!==visit) return;
      const image=new Image();image.src=photo.url;await image.decode();
      const x=index%columns*220+10,y=Math.floor(index/columns)*149+12,row=this.row(visit.scope,photo.id);
      context.drawImage(image,x,y,200,112);
      context.fillStyle={none:'#e9d8f6',keep:'#a3efe1',review:'#ffd096',reject:'#ffacc7'}[row.flag];
      context.font='600 12px system-ui';context.fillText(photo.file.name+' · '+row.stars+'/5',x,y+130,200);
    }
    const bytes=new Uint8Array(await (await copyCanvas(canvas)).arrayBuffer());
    if(this.visit===visit&&await this.studio.bridge.exportFile('png','Planche de photos.png',bytes)) this.status(visit,'Planche de photos exportée.');
  }
}
