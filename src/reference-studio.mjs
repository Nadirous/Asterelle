import { escapeHtml as e } from './model.mjs';
import { documentMatches, listDocuments, putDocument } from './reference-library.mjs';

export class ReferenceStudio {
  constructor({modal,show,vault,saveNote}) {
    Object.assign(this,{modal,show,vault,saveNote});
    modal.addEventListener('close',()=>this.release());
  }

  release() {
    this.visit=null;
    this.pdf?.destroy().catch(()=>{});
    this.pdf=null;
  }

  async open() {
    const vault=this.vault();
    if(!vault) return;
    this.release();
    this.show('reference-library','Documents de référence','<div class="section-stack" data-reference-library>'+
      '<div class="field-line"><label class="field">Importer un document<input type="file" name="document" accept=".pdf,image/png,image/jpeg,image/webp"></label>'+
      '<label class="field">Chercher dans les documents<input type="search" name="query" placeholder="Titre, étiquette ou contenu"></label></div>'+
      '<p class="small-copy" role="status" data-reference-status>Ouverture de la bibliothèque…</p>'+
      '<ul class="reference-list"></ul><div data-reference-reader></div></div>',false);
    const target=this.modal.querySelector('[data-reference-library]'),visit={vault,target,rows:[],page:1,record:null,request:0,busy:false};
    this.visit=visit;
    target.querySelector('[name=document]').addEventListener('change',event=>{
      const file=event.target.files[0];
      if(file) void this.import(visit,file).catch(error=>this.status(visit,error.message));
    });
    target.querySelector('[name=query]').addEventListener('input',()=>this.list(visit));
    target.querySelector('.reference-list').addEventListener('click',event=>{
      const button=event.target.closest('button[data-reference-id]');
      if(button) void this.reader(visit,visit.rows.find(row=>row.id===button.dataset.referenceId)).catch(error=>this.status(visit,error.message));
    });
    visit.rows=await listDocuments(vault);
    this.list(visit);this.status(visit,'');
  }

  status(visit,text) {
    if(this.visit===visit) visit.target.querySelector('[data-reference-status]').textContent=text;
  }

  list(visit) {
    if(this.visit!==visit) return;
    const {target,rows}=visit,query=target.querySelector('[name=query]').value;
    const filtered=rows.filter(row=>documentMatches(row,query));
    target.querySelector('.reference-list').innerHTML=filtered.length?filtered.map(row=>
      '<li><button type="button" class="button" data-reference-id="'+e(row.id)+'">'+e(row.title)+'</button><small>'+
      (row.type==='pdf'?row.count+' pages':'Scan')+(row.tags?' · '+e(row.tags):'')+'</small></li>').join(''):
      '<li class="small-copy">'+(rows.length?'Aucun document trouvé.':'Aucun document importé dans ce coffre.')+'</li>';
  }

  async import(visit,file) {
    if(visit.busy||this.visit!==visit) return;
    if(file.size>38_000_000||file.size<24) throw new Error('Choisis un document lisible de moins de 38 Mo.');
    const pdf=file.type==='application/pdf'||/\.pdf$/i.test(file.name);
    if(!pdf&&!['image/png','image/jpeg','image/webp'].includes(file.type)) throw new Error('Choisis un PDF ou un scan PNG, JPG ou WebP.');
    const input=visit.target.querySelector('[name=document]');
    visit.busy=true;input.disabled=true;
    const record={id:crypto.randomUUID(),vault:visit.vault,type:pdf?'pdf':'scan',name:file.name,title:file.name.replace(/\.[^.]+$/,''),
      blob:new Blob([file],{type:pdf?'application/pdf':file.type}),count:1,pages:[],marks:[],tags:''};
    let document;
    try {
      if(pdf) {
        this.status(visit,'Indexation du PDF…');
        const {openPdf,pdfText}=await import('./reference-pdf.mjs');
        document=await openPdf(file);
        record.count=document.document.numPages;
        const max=Math.min(160,record.count);
        let budget=600_000;
        for(let i=1;i<=max&&budget>0;i++) {
          if(this.visit!==visit||this.vault()!==visit.vault) return;
          const text=(await pdfText(document.document,i)).slice(0,Math.min(12_000,budget));
          budget-=text.length;
          if(text) record.pages.push({page:i,text});
          if(i%5===0) this.status(visit,'Indexation · '+i+'/'+max+' pages');
        }
      } else {
        const image=await createImageBitmap(file).catch(()=>{throw new Error('Le scan ne peut pas être ouvert.');});
        image.close();
      }
      if(this.visit!==visit||this.vault()!==visit.vault) return;
      await putDocument(record);
      visit.rows=[...visit.rows,record].sort((a,b)=>a.title.localeCompare(b.title,'fr'));
      this.list(visit);
      this.status(visit,pdf?'PDF enregistré et texte indexé.':'Scan enregistré. Ouvre la page pour reconnaître son texte.');
      await this.reader(visit,record);
    } finally {document?.destroy().catch(()=>{});visit.busy=false;input.disabled=false;input.value='';}
  }

  async reader(visit,record) {
    if(!record||this.visit!==visit) return;
    const request=++visit.request;
    this.pdf?.destroy().catch(()=>{});
    this.pdf=null;
    visit.record=record;
    visit.page=1;
    const area=visit.target.querySelector('[data-reference-reader]');
    area.innerHTML='<section class="section-stack"><h3>'+e(record.title)+'</h3>'+
      '<div class="field-line"><button class="button" type="button" data-pdf-back>Page précédente</button>'+
      '<label class="field">Page<input name="page" type="number" min="1" max="'+record.count+'" value="1"></label>'+
      '<button class="button" type="button" data-pdf-next>Page suivante</button>'+
      '<label class="field">Étiquettes du document<input name="tags" maxlength="160" value="'+e(record.tags)+'"></label></div>'+
      '<div class="reference-paper"><canvas role="img" aria-label="Page du document"></canvas><div class="reference-marks" aria-hidden="true"></div></div>'+
      '<div class="field-line"><label class="field">Annotation de la page<input name="mark" maxlength="350" placeholder="Exercice à reprendre"></label>'+
      '<button class="button" type="button" data-pdf-mark>Annoter la page</button></div><ul class="reference-annotations"></ul>'+
      '<div class="field-line"><label class="field">Langue du scan<select name="language" aria-label="Langue du scan"><option value="fra">Français</option><option value="eng">Anglais</option></select></label>'+
      '<button class="button" type="button" data-pdf-ocr>Reconnaître le texte de cette page</button>'+
      '<button class="button" type="button" data-pdf-note>Créer une note avec cette page</button></div>'+
      '<details><summary>Texte indexé</summary><p class="reference-text"></p></details><p data-pdf-status role="status" class="small-copy"></p></section>';
    const get=selector=>area.querySelector(selector);
    for(const node of area.querySelectorAll('button')) node.disabled=true;
    const status=get('[data-pdf-status]'),canvas=get('canvas'),page=get('[name=page]');
    const active=()=>this.visit===visit&&visit.request===request&&area.isConnected;
    const withStatus=fn=>async()=>{
      try {await fn();}
      catch(error) {if(active()) status.textContent=error.message;}
    };
    if(record.type==='pdf') {
      const {openPdf}=await import('./reference-pdf.mjs');
      const doc=await openPdf(record.blob);
      if(!active()) {await doc.destroy();return;}
      this.pdf=doc;
    }
    let marker={x:50,y:50},drawing=false;
    const currentText=()=>record.pages.find(row=>row.page===visit.page)?.text||'';
    const annotations=()=>{
      const rows=record.marks.filter(row=>row.page===visit.page);
      get('.reference-annotations').innerHTML=rows.map((row,index)=>'<li><strong>'+ (index+1)+'</strong> · '+e(row.text)+'</li>').join('');
      get('.reference-marks').innerHTML=rows.map((row,index)=>'<span style="left:'+row.x+'%;top:'+row.y+'%">'+(index+1)+'</span>').join('');
    };
    const paint=async number=>{
      if(!active()||drawing) return;
      drawing=true;
      const next=Math.min(record.count,Math.max(1,Math.round(number)||1));
      for(const node of area.querySelectorAll('button')) node.disabled=true;
      status.textContent='Ouverture de la page…';
      try {
        marker={x:50,y:50};
        if(record.type==='pdf') {
          const {renderPdfPage}=await import('./reference-pdf.mjs');
          if(!active()) return;
          await renderPdfPage(this.pdf.document,next,canvas);
        } else {
          const image=await createImageBitmap(record.blob);
          try {
            if(!active()) return;
            const size=Math.min(1,1500/Math.max(image.width,image.height));
            canvas.width=Math.round(image.width*size);canvas.height=Math.round(image.height*size);
            canvas.getContext('2d').drawImage(image,0,0,canvas.width,canvas.height);
          } finally {image.close();}
        }
        if(!active()) return;
        visit.page=next;page.value=String(next);
        get('.reference-text').textContent=currentText()||'Aucun texte indexé à cette page.';
        annotations();status.textContent='Page '+next+' sur '+record.count+'.';
      } finally {
        drawing=false;
        if(active()) {
          for(const node of area.querySelectorAll('button')) node.disabled=false;
          get('[data-pdf-back]').disabled=visit.page<=1;
          get('[data-pdf-next]').disabled=visit.page>=record.count;
          get('[data-pdf-note]').disabled=!currentText();
        }
      }
    };
    get('[data-pdf-back]').addEventListener('click',withStatus(()=>paint(visit.page-1)));
    get('[data-pdf-next]').addEventListener('click',withStatus(()=>paint(visit.page+1)));
    page.addEventListener('change',withStatus(()=>paint(page.valueAsNumber)));
    get('[name=tags]').addEventListener('change',withStatus(async()=>{
      record.tags=get('[name=tags]').value.trim().slice(0,160);
      await putDocument(record);this.list(visit);
    }));
    canvas.addEventListener('click',event=>{
      const bounds=canvas.getBoundingClientRect();
      marker={x:Math.min(98,Math.max(2,Math.round((event.clientX-bounds.left)/bounds.width*100))),
        y:Math.min(98,Math.max(2,Math.round((event.clientY-bounds.top)/bounds.height*100)))};
      get('[name=mark]').focus({preventScroll:true});
      status.textContent='Emplacement de l’annotation choisi.';
    });
    get('[data-pdf-mark]').addEventListener('click',withStatus(async()=>{
      const field=get('[name=mark]'),text=field.value.trim();
      if(!text) {field.focus();return;}
      if(record.marks.length>=200) throw new Error('Ce document contient déjà 200 annotations.');
      record.marks.push({...marker,text,page:visit.page});
      await putDocument(record);field.value='';annotations();
    }));
    get('[data-pdf-ocr]').addEventListener('click',withStatus(async()=>{
      const button=get('[data-pdf-ocr]'),requested=visit.page,snapshot=document.createElement('canvas');
      snapshot.width=canvas.width;snapshot.height=canvas.height;
      snapshot.getContext('2d').drawImage(canvas,0,0);
      button.disabled=true;
      try {
        status.textContent='Reconnaissance locale du texte…';
        const {recognizePage}=await import('./reference-ocr.mjs');
        const text=(await recognizePage(snapshot,get('[name=language]').value,info=>{
          if(active()&&visit.page===requested&&info.status==='recognizing text') status.textContent='Reconnaissance · '+Math.round(info.progress*100)+' %.';
        })).slice(0,16_000);
        if(!active()) return;
        if(!text) throw new Error('Le scan ne contient pas de caractères reconnus.');
        record.pages=[...record.pages.filter(row=>row.page!==requested),{page:requested,text}];
        await putDocument(record);
        if(visit.page===requested) {
          status.textContent='Texte du scan indexé.';
          get('.reference-text').textContent=text;
          get('[data-pdf-note]').disabled=false;
        }
        this.list(visit);
      } finally {button.disabled=false;}
    }));
    get('[data-pdf-note]').addEventListener('click',withStatus(async()=>{
      const text=currentText();
      if(text) await this.saveNote(record,visit.page,text);
    }));
    await paint(1);
  }
}
