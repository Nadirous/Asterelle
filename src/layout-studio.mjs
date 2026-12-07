import { escapeHtml as e } from './model.mjs';
import { aligned, columnsFor, defaultCurve, designBoard, designBook, designElement, designModes, designSettings, distribute, eased,
  fontLabels, inks, levelLabels, pageMargins, readDesign, shapes, svgParts, typeFlow, typography } from './layout-design.mjs';
import { studyImage } from './study-media.mjs';
import './layout-studio.css';

const tabs={objects:'Éléments',identity:'Styles et textes',motion:'Animation',print:'Publication'};
const button=(caption,action,value='',style='button')=>'<button class="'+style+'" type="button" data-layout="'+action+'" data-id="'+e(value)+'">'+e(caption)+'</button>';
const option=(current,id,label)=>'<option value="'+e(id)+'"'+(current===id?' selected':'')+'>'+e(label)+'</option>';
const field=(label,inside)=>'<label class="field">'+e(label)+inside+'</label>';
const input=(label,key,value='',type='text',extra='')=>field(label,'<input type="'+type+'" name="'+key+'" value="'+e(value)+'" '+extra+'>');
const number=(label,key,value,min,max,step=1)=>input(label,key,value,'number','min="'+min+'" max="'+max+'" step="'+step+'" required');
const select=(label,key,options,value)=>field(label,'<select aria-label="'+e(label)+'" name="'+key+'">'+Object.entries(options).map(([id,title])=>option(value,id,title)).join('')+'</select>');
const area=(label,key,value,max=12000)=>field(label,'<textarea rows="5" name="'+key+'" aria-label="'+e(label)+'" maxlength="'+max+'">'+e(value)+'</textarea>');
const palettes={primary:'Couleur principale',secondary:'Couleur secondaire',background:'Fond',text:'Texte'};
const names=entries=>Object.fromEntries(entries.map(row=>[row.id,row.name]));
const presetCurves={smooth:[.25,.1,.25,1],linear:[0,0,1,1],easeIn:[.42,0,1,1],easeOut:[0,0,.58,1]};

export class LayoutStudio {
  constructor({root,modal,show,close,notify,save,exportAsset}) {
    Object.assign(this,{root,modal,show,close,notify,save,exportAsset});
    this.tab='objects';this.time=0;this.checked=new Set();this.grid=true;
    this.measure=document.createElement('canvas').getContext('2d');
  }

  render(project,source) {
    const changed=this.source?.path!==source.path||source.key!==this.source?.key;
    const update=changed||this.source?.text!==source.text||this.source?.rev!==source.rev||this.source?.blocked!==source.blocked;
    this.project=project;this.source=source;
    if(changed) {this.boardId='';this.objectId='';this.tab='objects';this.time=0;this.checked.clear();}
    if(update||!this.book) {
      try {this.book=readDesign(source.text);this.error='';} catch(error) {this.book=designBook();this.error=error.message;}
    }
    if(!this.shell?.isConnected||changed) this.mount();
    if(update||changed) this.paint();
  }

  mount() {
    this.root.innerHTML='<div class="layout-studio"><header class="layout-heading"><div><button class="text-button project-back" type="button" data-action="open-project" data-value="'+e(this.project.path)+'">Revenir au projet</button>'+ 
      '<h1>Mise en page</h1><p>'+e(this.project.title)+'</p></div><div class="field-line">'+button('Nouveau plan de travail','board','', 'button primary')+ 
      button('Gérer ce plan','board-current')+'</div></header><nav class="layout-tabs field-line" aria-label="Atelier de mise en page"></nav>'+ 
      '<div class="layout-work"><section class="card layout-board"><div class="field-line"><label class="field">Plan de travail<select name="board" aria-label="Plan de travail"></select></label>'+ 
      '<label><input name="grid" type="checkbox" checked> Afficher les colonnes</label></div>'+ 
      '<svg class="layout-svg" role="img" aria-label="Aperçu du plan de travail" xmlns="http://www.w3.org/2000/svg"></svg>'+ 
      '<div data-layout-player></div><p data-layout-status class="small-copy" role="status"></p></section><aside class="card layout-inspector" data-layout-inspector></aside></div></div>';
    this.shell=this.root.firstElementChild;
    this.canvas=this.shell.querySelector('.layout-svg');
    this.shell.addEventListener('click',event=>{
      const target=event.target.closest('button[data-layout]');
      if(target) void this.action(target.dataset.layout,target.dataset.id).catch(error=>this.status(error.message));
    });
    this.shell.addEventListener('change',event=>{
      const {target}=event;
      if(target.name==='board') {
        this.boardId=target.value;this.checked.clear();this.objectId='';this.stop();this.paint();
      }
      if(target.name==='grid') {this.grid=target.checked;this.paintBoard();}
      if(target.dataset.selectLayout) {
        const id=target.dataset.selectLayout;
        if(target.checked) this.checked.add(id);else this.checked.delete(id);
        this.paintBoard();
      }
    });
    this.shell.addEventListener('input',event=>{
      if(event.target.name==='layout-playhead') {this.stop();this.time=event.target.valueAsNumber;this.paintBoard();this.updateTime();}
    });
    this.canvas.addEventListener('pointerdown',event=>this.down(event));
    this.canvas.addEventListener('pointermove',event=>this.move(event));
    this.canvas.addEventListener('pointerup',event=>void this.up(event).catch(error=>this.status(error.message)));
    this.canvas.addEventListener('pointercancel',()=>{this.drag=null;this.paintBoard();});
    this.paint();
    void Promise.all(Object.values(fontLabels).map(name=>document.fonts?.load('16px "'+name+'"'))).then(()=>{
      if(this.shell?.isConnected) this.paint();
    }).catch(()=>{});
  }

  get board() {return this.book.boards.find(row=>row.id===this.boardId)||this.book.boards[0];}
  get object() {return this.board.elements.find(row=>row.id===this.objectId);}
  get readonly() {return this.source.blocked||this.error;}
  get inspector() {return this.shell.querySelector('[data-layout-inspector]');}
  status(message) {this.shell.querySelector('[data-layout-status]')?.replaceChildren(message);}

  flow() {
    return typeFlow(this.book,(text,style)=>{
      this.measure.font=style.size+'px "'+fontLabels[style.font]+'"';return this.measure.measureText(text).width;
    });
  }

  paint() {
    if(!this.shell?.isConnected) return;
    const board=this.board;this.boardId=board.id;
    this.shell.querySelector('.layout-tabs').innerHTML=Object.entries(tabs).map(([id,label])=>
      '<button class="button" type="button" data-layout="tab" data-id="'+id+'" aria-pressed="'+(id===this.tab)+'">'+e(label)+'</button>').join('');
    this.shell.querySelector('[name=board]').innerHTML=this.book.boards.map(row=>option(board.id,row.id,row.name)).join('');
    this.shell.querySelector('[name=grid]').checked=this.grid;
    for(const action of ['board','board-current']) this.shell.querySelector('[data-layout='+action+']').disabled=!!this.readonly;
    if(this.error) this.status(this.error);
    if(this.source.blocked) this.status('Enregistre le brouillon de cette mise en page pour la modifier.');
    this.currentFlow=this.flow();
    this.paintBoard();this.paintInspector();this.paintPlayer();
  }

  paintBoard() {
    const real=this.board,board=this.drag?.row?{...real,elements:real.elements.map(row=>row.id===this.drag.id?this.drag.row:row)}:real;
    const index=this.book.boards.indexOf(real);
    this.canvas.setAttribute('viewBox','0 0 '+board.width+' '+board.height);
    const grid=this.grid?columnsFor(board,index).map(col=>'<rect class="layout-column" x="'+col.x+'" y="'+board.margin+'" width="'+col.w+'" height="'+(board.height-2*board.margin)+'"/>').join(''):'';
    const shown=board.elements.find(row=>row.id===this.objectId),selection=shown&&(this.tab!=='motion'||this.time===0)?'<rect class="layout-selection" x="'+shown.x+'" y="'+shown.y+'" width="'+shown.w+'" height="'+shown.h+'"/>':'';
    const guide=this.drag?.guide;
    const lines=(guide?.guideX!==undefined?'<path class="layout-guide" d="M'+guide.guideX+' 0V'+board.height+'"/>':'')+
      (guide?.guideY!==undefined?'<path class="layout-guide" d="M0 '+guide.guideY+'H'+board.width+'"/>':'');
    this.canvas.innerHTML=svgParts(this.book,board,this.currentFlow||this.flow(),{preview:true,at:this.tab==='motion'?this.time:null})+grid+selection+lines;
  }

  paintInspector() {
    const panel={objects:()=>this.objects(),identity:()=>this.styles(),motion:()=>this.motion(),print:()=>this.publication()};
    this.inspector.innerHTML=panel[this.tab]();
  }

  objects() {
    const board=this.board,scope=this.readonly;
    return '<h2>Éléments du plan</h2>'+(!scope?'<div class="field-line">'+button('Ajouter un élément','object')+
      button('Distribuer les éléments','distribute')+'</div>':'')+ 
      '<ul class="layout-objects">'+board.elements.map(row=>'<li><label><input type="checkbox" data-select-layout="'+row.id+'"'+
        (this.checked.has(row.id)?' checked':'')+'> '+e(row.name)+'</label>'+(!scope?button('Modifier '+row.name,'object',row.id):'')+'</li>').join('')+'</ul>'+ 
      (!board.elements.length?'<p class="small-copy">Ajoute une forme, un texte ou une image liée.</p>':'');
  }

  styles() {
    const {book}=this,sample=this.object?.text||book.boards.flatMap(row=>row.elements).find(row=>row.type==='text'&&row.text)?.text||'Un titre pour ta mise en page';
    const paragraph='Utilise ce duo pour lire le même texte avec les mêmes tailles sur tous les plans.';
    const pairs={current:[book.identity.title,book.identity.body],alternative:this.pair||['sans','serif']};
    return '<h2>Styles et textes</h2><div class="field-line">'+button('Régler l’identité visuelle','identity')+button('Comparer deux couples de polices','pairs')+button('Créer un texte à chaîner','story')+'</div>'+ 
      '<div class="layout-style-compare">'+Object.entries(pairs).map(([key,[a,b]])=>'<article class="layout-style-sample"><h3 style="font-family:'+fontLabels[a]+'">'+
        e(sample.slice(0,90))+'</h3><p style="font-family:'+fontLabels[b]+'">'+e(paragraph)+'</p><small>'+e(key==='current'?'Couple utilisé':'Autre couple')+' · '+e(fontLabels[a])+' / '+e(fontLabels[b])+'</small></article>').join('')+'</div>'+ 
      '<h3>Échelle partagée</h3><ul>'+Object.entries(levelLabels).map(([id,label])=>'<li>'+e(label)+' · '+typography(book.identity,id).size+' px</li>').join('')+'</ul>'+ 
      (book.stories.length?'<h3>Textes chaînés</h3><ul>'+book.stories.map(row=>'<li>'+e(row.name)+' · '+(this.currentFlow.unplaced.get(row.id)||0)+' caractères hors des cadres '+button('Modifier '+row.name,'story',row.id)+'</li>').join('')+'</ul>':'');
  }

  motion() {
    const row=this.object,keys=row?.keys||[];
    return '<h2>Animation du plan</h2><div class="field-line">'+button('Ajouter un marqueur','marker')+button('Durée de la séquence','duration')+'</div>'+ 
      '<label class="field">Élément animé<select name="animated-object" aria-label="Élément animé">'+['<option value="">Sélectionner un élément</option>',
      ...this.board.elements.map(item=>option(row?.id,item.id,item.name))].join('')+'</select></label>'+ 
      (row?button('Ajouter une image clé','key'):'')+ 
      '<ol class="layout-key-list">'+keys.map((key,index)=>'<li><strong>'+key.time+' s · X '+key.x+' · Y '+key.y+' · '+Math.round(key.opacity*100)+' %</strong>'+ 
        (index?'<canvas class="layout-curve" width="150" height="80" aria-label="Courbe d’accélération de l’image clé"></canvas>':'')+ 
        button('Modifier l’image clé '+key.time+' s','key',String(index))+'</li>').join('')+'</ol>'+ 
      '<h3>Marqueurs</h3><ol class="layout-markers">'+[...this.book.markers].sort((a,b)=>a.at-b.at).map(marker=>'<li>'+e(marker.name)+' · '+marker.at+' s '+button('Aller à '+marker.name,'jump',String(marker.at))+'</li>').join('')+'</ol>';
  }

  publication() {
    const board=this.board,{left,right}=pageMargins(board,this.book.boards.indexOf(board));
    return '<h2>Publication</h2><p>Marges gauche et droite · '+left+' px / '+right+' px · Fond perdu '+board.bleed+' px</p>'+ 
      '<div class="field-line">'+button('Générer le sommaire','contents')+button('Contrôles avant impression','print-check')+
      button('Exporter tout en PDF','pdf')+button('Exporter les vecteurs en SVG','svg')+button('Emballer les ressources en ZIP','package')+'</div>';
  }

  paintPlayer() {
    const root=this.shell.querySelector('[data-layout-player]');
    root.innerHTML=this.tab==='motion'?'<div class="field-line">'+button('Lire l’animation','play')+button('Mettre l’animation en pause','pause')+
      input('Position dans la séquence','layout-playhead',Math.min(this.book.duration,this.time),'range','min="0" max="'+this.book.duration+'" step="0.01"')+
      '<output data-layout-time></output></div>':'';
    this.updateTime();
    if(this.tab==='motion') {
      this.inspector.querySelector('[name=animated-object]')?.addEventListener('change',event=>{this.objectId=event.target.value;this.paint();});
      const keys=this.object?.keys.slice(1)||[];
      [...this.inspector.querySelectorAll('.layout-curve')].forEach((canvas,index)=>{
        const ctx=canvas.getContext('2d');ctx.strokeStyle='#7d5da8';ctx.lineWidth=2;
        ctx.beginPath();ctx.moveTo(6,74);
        for(let i=1;i<=100;i++) ctx.lineTo(6+i*1.38,74-eased(i/100,keys[index].ease)*68);
        ctx.stroke();
      });
    }
  }

  updateTime() {
    const elapsed=this.shell.querySelector('[data-layout-time]');
    if(elapsed) elapsed.textContent=(Math.round(this.time*100)/100)+' s';
    const slider=this.shell.querySelector('[name=layout-playhead]');
    if(slider) slider.value=String(this.time);
  }

  stop() {if(this.frame) cancelAnimationFrame(this.frame);this.frame=0;}

  play() {
    this.stop();
    if(this.time>=this.book.duration) this.time=0;
    const origin=performance.now()-1000*this.time;
    const advance=now=>{
      if(!this.shell.isConnected||this.tab!=='motion') {this.stop();return;}
      this.time=Math.min(this.book.duration,(now-origin)/1000);
      this.paintBoard();this.updateTime();
      if(this.time<this.book.duration) this.frame=requestAnimationFrame(advance);
    };
    this.frame=requestAnimationFrame(advance);
  }

  coords(event) {
    const matrix=this.canvas.getScreenCTM();
    const point=new DOMPoint(event.clientX,event.clientY).matrixTransform(matrix.inverse());
    return point;
  }

  down(event) {
    if(event.button!==0) return;
    const target=event.target.closest('[data-layout-object]');
    if(!target) return;
    this.objectId=target.dataset.layoutObject;
    this.paint();
    if(this.tab!=='objects'||this.readonly) return;
    const id=this.objectId,row=this.object;
    this.drag={id,start:this.coords(event),original:row,row,source:this.source};
    this.canvas.setPointerCapture(event.pointerId);
  }

  move(event) {
    if(!this.drag) return;
    const now=this.coords(event),{original,start}=this.drag;
    const result=aligned(this.board.elements,original,{x:Math.round(original.x+now.x-start.x),y:Math.round(original.y+now.y-start.y)});
    this.drag.row={...original,x:result.x,y:result.y};this.drag.guide=result;
    this.paintBoard();
  }

  async up() {
    const moved=this.drag;
    if(!moved) return;
    this.drag=null;
    if((moved.row.x!==moved.original.x||moved.row.y!==moved.original.y)&&this.source.rev===moved.source.rev) {
      const board=this.board;
      await this.replaceBoard({...board,elements:board.elements.map(row=>row.id===moved.id?moved.row:row)});
    } else this.paintBoard();
  }

  async persist(book) {
    if(this.readonly||this.busy) return;
    this.busy=true;
    try {await this.save(this.source,designBook(book));}
    finally {this.busy=false;}
  }

  replaceBoard(board) {return this.persist({...this.book,boards:this.book.boards.map(row=>row.id===board.id?board:row)});}

  form(title,body,caption,submit,remove=false) {
    if(this.readonly) {this.status('Enregistre le brouillon pour modifier ce document.');return null;}
    const source=this.source;
    this.show('layout-form',title,'<form class="section-stack" data-layout-form>'+body+'<p class="small-copy" role="status"></p><div class="dialog-actions">'+
      (remove?'<button name="remove" type="submit" class="button ghost" formnovalidate>Retirer</button>':'')+ 
      '<button class="button primary" type="submit">'+e(caption)+'</button></div></form>');
    const form=this.modal.querySelector('[data-layout-form]');
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      if(this.busy) return;
      const control=event.submitter;control.disabled=true;
      try {
        if(!this.shell.isConnected||this.source.path!==source.path||this.source.rev!==source.rev) throw new Error('Le document a changé.');
        await submit(Object.fromEntries(new FormData(form)),control.name==='remove',form);
        if(form.isConnected) this.close();
      } catch(error) {if(form.isConnected) form.querySelector('[role=status]').textContent=error.message;}
      finally {control.disabled=false;}
    });
    return form;
  }

  boardForm(row) {
    const preset=row||{name:'',width:900,height:540,mode:'single',columns:6,gutter:12,margin:32,inner:52,outer:28,bleed:0};
    const fields=input('Nom du plan','name',preset.name,'text','maxlength="150" required')+
      '<div class="layout-art-inputs">'+number('Largeur du plan (px)','width',preset.width,64,4800)+number('Hauteur du plan (px)','height',preset.height,64,4800)+
      select('Type de plan','mode',designModes,preset.mode)+number('Colonnes','columns',preset.columns,1,16)+number('Gouttière (px)','gutter',preset.gutter,0,80)+
      number('Marge simple (px)','margin',preset.margin,0,1600)+number('Marge intérieure (px)','inner',preset.inner,0,1600)+
      number('Marge extérieure (px)','outer',preset.outer,0,1600)+number('Fond perdu (px)','bleed',preset.bleed,0,100)+'</div>';
    this.form(row?'Gérer ce plan':'Nouveau plan de travail',fields,'Enregistrer le plan',async(values,remove)=>{
      if(remove&&this.book.boards.length<2) throw new Error('Un document doit garder au moins un plan de travail.');
      if(!row&&this.book.boards.length>=30) throw new Error('Le document contient déjà 30 plans.');
      const next=remove?null:designBoard({...row,...values,id:row?.id||crypto.randomUUID()});
      if(next) this.boardId=next.id;
      const boards=row?this.book.boards.flatMap(item=>item.id===row.id?(next?[next]:[]):[item]):[...this.book.boards,next];
      await this.persist({...this.book,boards});
    },!!row);
  }

  objectForm(row) {
    const board=this.board,preset=row||designElement({id:crypto.randomUUID()});
    const fields=input('Nom de l’élément','name',row?.name,'text','maxlength="150" required')+select('Forme ou contenu','type',shapes,preset.type)+
      '<div class="layout-art-inputs">'+number('Position X','x',preset.x,-4800,4800)+number('Position Y','y',preset.y,-4800,4800)+
      number('Largeur de l’élément','w',preset.w,4,4800)+number('Hauteur de l’élément','h',preset.h,4,4800)+
      select('Couleur liée','ink',inks,preset.ink)+input('Couleur libre','color',preset.color,'color')+number('Opacité (%)','opacity',Math.round(preset.opacity*100),0,100)+
      select('Niveau de texte','level',levelLabels,preset.level)+'</div><details data-layout-text open><summary>Texte ou cadre chaîné</summary>'+ 
      area('Texte dans ce cadre','text',preset.text)+select('Texte à faire suivre','flow',{'':'Aucun',...names(this.book.stories)},preset.flow)+
      number('Ordre du cadre','chain',preset.chain,1,99)+'</details><details data-layout-image><summary>Image et source</summary>'+ 
      select('Image existante','asset',{'':'Aucune',...names(this.book.assets)},preset.asset)+field('Charger une image','<input type="file" name="image" accept="image/png,image/webp,image/jpeg">')+'</details>';
    const form=this.form(row?'Modifier un élément':'Ajouter un élément',fields,'Enregistrer l’élément',async(values,remove)=>{
      if(!row&&board.elements.length>=100) throw new Error('Ce plan contient déjà 100 éléments.');
      const records=this.book.assets.slice();
      if(values.type==='image'&&values.image?.size&&!remove) {
        if(records.length>=24) throw new Error('Ce document contient déjà 24 images liées.');
        const source=await studyImage(values.image);
        if(source.length>900_000) throw new Error('Choisis une image plus légère.');
        const image={id:crypto.randomUUID(),source,name:values.image.name.replace(/\.[^.]+$/,'')||'Image'};
        records.push(image);values.asset=image.id;
      }
      if(!remove&&!String(values.name).trim()) throw new Error('Renseigne le nom de l’élément.');
      const next=remove?null:designElement({...preset,...values,opacity:Number(values.opacity)/100});
      const elements=row?board.elements.flatMap(item=>item.id===row.id?(next?[next]:[]):[item]):[...board.elements,next];
      if(next) this.objectId=next.id;
      await this.persist({...this.book,assets:records,boards:this.book.boards.map(item=>item.id===board.id?{...board,elements}:item)});
    },!!row);
    const controls=form?.elements;
    const showFields=()=>{
      form.querySelector('[data-layout-text]').hidden=controls.type.value!=='text';
      const image=form.querySelector('[data-layout-image]');image.hidden=controls.type.value!=='image';
      if(!image.hidden) image.open=true;
    };
    if(controls) {controls.type.addEventListener('change',showFields);showFields();}
  }

  identityForm() {
    const {identity}=this.book;
    this.form('Identité visuelle','<div class="layout-art-inputs">'+Object.entries(palettes).map(([key,title])=>input(title,key,identity[key],'color')).join('')+
      select('Police des titres','title',fontLabels,identity.title)+select('Police du texte','body',fontLabels,identity.body)+ 
      number('Taille de base (px)','base',identity.base,10,160)+number('Rapport de l’échelle','ratio',identity.ratio,1.05,2,.01)+ 
      number('Espacement commun (px)','space',identity.space,0,180)+'</div>',
      'Appliquer les styles',values=>this.persist({...this.book,identity:designSettings(values)}));
  }

  compareForm() {
    const [title,body]=this.pair||['sans','serif'];
    this.form('Comparer deux couples de polices',select('Autre police de titre','title',fontLabels,title)+select('Autre police de texte','body',fontLabels,body),
      'Afficher le couple',values=>{this.pair=[values.title,values.body];this.paint();});
  }

  storyForm(row) {
    this.form(row?'Retoucher le texte chaîné':'Créer un texte à chaîner',input('Nom du texte','name',row?.name,'text','maxlength="150" required')+
      area('Texte à faire suivre','body',row?.body,30000)+'<p class="small-copy">Choisis ce texte dans un ou plusieurs cadres et donne-leur un ordre.</p>',
      'Enregistrer le texte',async(values,remove)=>{
        const name=String(values.name).trim();
        if(!remove&&!name) throw new Error('Donne un nom au texte.');
        if(!row&&this.book.stories.length>=24) throw new Error('Ce document contient déjà 24 textes chaînés.');
        const next={id:row?.id||crypto.randomUUID(),name,body:String(values.body||'')};
        const stories=row?this.book.stories.flatMap(item=>item.id===row.id?(remove?[]:[next]):[item]):[...this.book.stories,next];
        const boards=remove?this.book.boards.map(board=>({...board,elements:board.elements.map(element=>element.flow===row.id?{...element,flow:''}:element)})):this.book.boards;
        await this.persist({...this.book,stories,boards});
      },!!row);
  }

  keyForm(index) {
    const row=this.object,board=this.board;
    if(!row) {this.status('Choisis un élément dans le plan.');return;}
    const prior=row.keys[index],current=prior||{...row,time:this.time,ease:defaultCurve};
    const fields='<div class="layout-art-inputs">'+number('Temps de l’image clé (s)','time',current.time,0,this.book.duration,.01)+
      number('Position animée X','x',current.x,-4800,4800)+number('Position animée Y','y',current.y,-4800,4800)+number('Opacité animée (%)','opacity',Math.round(current.opacity*100),0,100)+
      select('Courbe d’accélération','curve',{custom:'Réglage manuel',smooth:'Démarrage et arrêt doux',linear:'Linéaire',easeIn:'Accélérer',easeOut:'Ralentir'},'custom')+
      ['X1','Y1','X2','Y2'].map((key,i)=>number('Poignée '+key,'c'+i,current.ease[i],0,1,.01)).join('')+'</div><canvas class="layout-curve" data-ease-preview width="155" height="85" aria-label="Aperçu de la courbe"></canvas>';
    const form=this.form(prior?'Modifier une image clé':'Ajouter une image clé',fields,'Enregistrer l’image clé',async(values,remove)=>{
      const existing=row.keys.filter((_,key)=>key!==index);
      if(!remove) {
        const time=Number(values.time);
        if(existing.some(item=>item.time===time)) throw new Error('Il y a déjà une image clé à cet instant.');
        if(existing.length>=30) throw new Error('Un élément peut contenir jusqu’à 30 images clés.');
        existing.push({time,x:Number(values.x),y:Number(values.y),opacity:Number(values.opacity)/100,ease:[0,1,2,3].map(key=>Number(values['c'+key]))});
      }
      await this.replaceBoard({...board,elements:board.elements.map(item=>item.id===row.id?{...row,keys:existing}:item)});
    },!!prior);
    if(!form) return;
    const panel=form.querySelector('[data-ease-preview]'),ctx=panel.getContext('2d');
    const refresh=()=>{
      const handles=[0,1,2,3].map(key=>form.elements['c'+key].valueAsNumber);
      ctx.clearRect(0,0,155,85);ctx.strokeStyle='#6b389d';ctx.lineWidth=2;ctx.beginPath();ctx.moveTo(6,79);
      for(let i=1;i<=100;i++) ctx.lineTo(6+i*1.43,79-eased(i/100,handles)*73);
      ctx.stroke();
    };
    form.elements.curve.addEventListener('change',()=>{
      const preset=presetCurves[form.elements.curve.value];
      preset?.forEach((value,i)=>form.elements['c'+i].value=value);refresh();
    });
    form.addEventListener('input',refresh);refresh();
  }

  async action(action,id) {
    if(action==='tab'&&Object.hasOwn(tabs,id)) {this.stop();this.tab=id;this.paint();return;}
    if(action==='board'||action==='board-current') this.boardForm(action==='board-current'?this.board:null);
    if(action==='object') this.objectForm(this.board.elements.find(row=>row.id===id));
    if(action==='identity') this.identityForm();
    if(action==='pairs') this.compareForm();
    if(action==='story') this.storyForm(this.book.stories.find(row=>row.id===id));
    if(action==='distribute') {
      const board=this.board,rows=board.elements.filter(row=>this.checked.has(row.id));
      this.form('Distribuer les éléments',select('Direction','axis',{x:'Horizontale',y:'Verticale'},'x')+
        input('Espacement fixe facultatif (px)','gap','','number','min="0" max="1000"'),
        'Appliquer la distribution',async values=>{
          const layout=distribute(rows,values.axis,values.gap===''?null:Number(values.gap));
          await this.replaceBoard({...board,elements:board.elements.map(row=>layout.get(row.id)||row)});
        });
    }
    if(action==='key') this.keyForm(id===''?-1:Number(id));
    if(action==='marker') this.form('Marquer un moment',input('Nom du marqueur','name','','text','maxlength="80" required')+
      number('Position du marqueur (s)','at',this.time,0,this.book.duration,.01),'Garder le marqueur',values=>{
        if(!String(values.name).trim()||this.book.markers.length>=60) throw new Error('Indique un nom. La séquence accepte 60 marqueurs.');
        return this.persist({...this.book,markers:[...this.book.markers,{name:values.name,at:Number(values.at)}]});
      });
    if(action==='jump') {this.stop();this.time=Number(id);this.paintBoard();this.updateTime();}
    if(action==='play') this.play();
    if(action==='pause') this.stop();
    if(action==='duration') this.form('Durée de la séquence',number('Durée totale (s)','duration',this.book.duration,1,120,.01),
      'Enregistrer la durée',values=>{
        const duration=Number(values.duration),latest=Math.max(0,...this.book.markers.map(row=>row.at),...this.board.elements.flatMap(row=>row.keys.map(key=>key.time)));
        if(duration<latest) throw new Error('La durée doit garder les marqueurs et les images clés.');
        return this.persist({...this.book,duration});
      });
    if(action==='contents') {
      const existing=this.book.boards.find(row=>row.content==='contents');
      if(existing) {this.boardId=existing.id;this.paint();return;}
      if(this.book.boards.length>=30) throw new Error('Le document contient déjà 30 plans.');
      const board=designBoard({...this.board,id:crypto.randomUUID(),name:'Sommaire',content:'contents',elements:[]});
      this.boardId=board.id;await this.persist({...this.book,boards:[board,...this.book.boards]});
    }
    if(['print-check','pdf','svg','package'].includes(action)) await this.output(action);
  }

  async output(action) {
    const {designArchive,printableLayout,printingChecks,svgFile}=await import('./layout-export.mjs');
    const flow=this.flow(),book=this.book,board=this.board;
    if(action==='print-check') {
      const rows=printingChecks(book,flow);
      this.show('layout-print','Contrôles avant impression','<ul class="layout-checks">'+rows.map(row=>'<li><strong>'+e(row.name)+'</strong>'+ 
        '<p>'+row.width+' × '+row.height+' mm · Fond perdu '+row.bleed+' mm</p><p>Polices incorporées au PDF · '+e([...new Set(row.fonts)].join(', '))+'</p>'+ 
        (row.outside?'<p>'+row.outside+' éléments dépassent les dimensions finies.</p>':'')+(row.missing?'<p>'+row.missing+' images liées manquent.</p>':'')+
        (row.unplaced?'<p>Du texte reste hors des cadres.</p>':'')+'</li>').join('')+'</ul>',false);return;
    }
    this.status('Préparation de l’export…');
    const [ext,bytes]=action==='pdf'?['pdf',await printableLayout(book)]:action==='package'?['zip',await designArchive(book,flow)]:['svg',svgFile(book,board,flow)];
    if(this.shell.isConnected&&await this.exportAsset(ext,action==='svg'?board.name:this.project.title,bytes)) this.status('Export '+ext.toUpperCase()+' prêt.');
  }
}
