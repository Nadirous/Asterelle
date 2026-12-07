import { escapeHtml as e } from './model.mjs';
import { stylusPressure } from './drawing.mjs';
import { meshPoints, mirrorSelection, outline, selectionBox } from './drawing-selection.mjs';
import { store } from './storage.mjs';

const initial={pressure:true,floor:5,tilt:0,eraser:true};
const label={brush:'Pinceau',erase:'Gomme'};
const limit=(value,min,max)=>Math.min(max,Math.max(min,Number(value)||0));
const saved=tool=>({...initial,...store.read('pen-'+tool,{})});

export class DrawingGestures {
  constructor(studio) {this.studio=studio;this.profile={brush:saved('brush'),erase:saved('erase')};}

  inputTool(event,tool) {
    if(event.pointerType==='pen'&&tool!=='lasso'&&this.profile[tool]?.eraser&&(event.button===2||event.button===5)) return 'erase';
    return event.button===0?tool:null;
  }

  pressure(event,tool) {
    if(event.pointerType!=='pen') return 1;
    const profile=this.profile[tool]||initial;
    const tilt=Math.min(1,Math.hypot(event.tiltX||0,event.tiltY||0)/90);
    const amount=(profile.pressure?stylusPressure(event):1)*(1-tilt*profile.tilt/100);
    return limit(amount,profile.floor/100,1);
  }

  configure() {
    const {studio}=this;
    let tool=studio.element('#drawing-tool').value;
    if(!Object.hasOwn(label,tool)) tool='brush';
    studio.show('drawing-pen','Préréglages du stylet','<form data-pen-settings class="section-stack">'+
      '<label class="field">Outil du préréglage<select name="tool" aria-label="Outil du préréglage">'+Object.entries(label).map(([id,title])=>
        '<option value="'+id+'"'+(id===tool?' selected':'')+'>'+e(title)+'</option>').join('')+'</select></label>'+ 
      '<label><input type="checkbox" name="pressure"> Réagir à la pression</label>'+ 
      '<label class="field">Pression minimale (%)<input type="range" name="floor" min="5" max="100"></label>'+ 
      '<label class="field">Effet de l’inclinaison (%)<input type="range" name="tilt" min="0" max="70"></label>'+ 
      '<label><input type="checkbox" name="eraser"> Bouton latéral du stylet pour gommer</label>'+ 
      '<p class="small-copy" role="status"></p><div class="dialog-actions"><button class="button primary" type="submit">Garder le préréglage</button></div></form>');
    const form=document.querySelector('[data-pen-settings]'),controls=form.elements;
    const render=()=>{
      const current=this.profile[controls.tool.value];
      controls.pressure.checked=current.pressure;controls.eraser.checked=current.eraser;
      controls.floor.value=limit(current.floor,5,100);controls.tilt.value=limit(current.tilt,0,70);
    };
    controls.tool.addEventListener('change',render);render();
    form.addEventListener('submit',event=>{
      event.preventDefault();
      const key=controls.tool.value,current={pressure:controls.pressure.checked,eraser:controls.eraser.checked,
        floor:limit(controls.floor.value,5,100),tilt:limit(controls.tilt.value,0,70)};
      store.write('pen-'+key,current);this.profile[key]=current;
      form.querySelector('[role=status]').textContent='Préréglage '+label[key].toLocaleLowerCase('fr')+' enregistré.';
    });
  }

  get selection() {return this.path?.points||this.studio.record?.drawing?.selection;}

  start(event) {
    const {studio}=this;
    studio.canvas.focus({preventScroll:true});
    this.path={pointer:event.pointerId,points:[studio.point(event).slice(0,2)],path:studio.record.path,text:studio.record.text};
    studio.canvas.setPointerCapture(event.pointerId);
    studio.paintCanvas();
  }

  move(event) {
    if(this.path?.pointer!==event.pointerId) return false;
    const points=this.path.points,point=this.studio.point(event).slice(0,2),previous=points.at(-1);
    if(points.length<512&&Math.hypot(point[0]-previous[0],point[1]-previous[1])>=2) {
      points.push(point);this.studio.paintCanvas();
    }
    return true;
  }

  finish(event) {
    if(this.path?.pointer!==event.pointerId) return false;
    const {points,path,text}=this.path,{studio}=this;
    this.path=null;
    if(studio.record.path===path&&studio.record.text===text) {
      const bounds=selectionBox(points);
      if(points.length>=3&&bounds.w>=4&&bounds.h>=4) {
        studio.commit({...studio.record.drawing,selection:points});
        studio.notify('Sélection conservée avec la toile.');
      } else studio.paintCanvas();
    }
    return true;
  }

  cancel() {if(this.path) {this.path=null;this.studio.paintCanvas();}}

  draw(ctx,stroke) {
    const points=this.selection;
    if(!points?.length) return;
    ctx.save();
    if(points.length>=3) {
      outline(ctx,points);ctx.fillStyle='#ab8cef32';ctx.fill();
      ctx.setLineDash([6,4]);ctx.strokeStyle='#5633a3';ctx.lineWidth=2;ctx.stroke();
      if(this.mesh) this.grid(ctx,selectionBox(points));
    } else {
      ctx.fillStyle=stroke;ctx.beginPath();ctx.arc(points[0][0],points[0][1],3,0,Math.PI*2);ctx.fill();
    }
    ctx.restore();
  }

  grid(ctx,box) {
    if(!box.w||!box.h) return;
    const points=meshPoints(box,this.mesh.x,this.mesh.y);
    ctx.setLineDash([]);ctx.strokeStyle='#284d82';ctx.lineWidth=1;
    for(const indices of [[0,1,2],[3,4,5],[6,7,8],[0,3,6],[1,4,7],[2,5,8]]) {
      ctx.beginPath();ctx.moveTo(...points[indices[0]]);ctx.lineTo(...points[indices[1]]);ctx.lineTo(...points[indices[2]]);ctx.stroke();
    }
    ctx.fillStyle='#284d82';ctx.beginPath();ctx.arc(...points[4],5,0,Math.PI*2);ctx.fill();
  }

  mirror(axis) {
    const {studio}=this,record=studio.record,path=record.drawing.selection,layer=studio.layer;
    if(!path||record.conflict) return;
    const snapshot=studio.renderer.raster(layer,studio.scene.width,studio.scene.height);
    const bitmap=mirrorSelection(snapshot,path,axis);
    const id=crypto.randomUUID();
    const target={type:'layer',id,name:'Copie miroir',group:layer.group,visible:true,opacity:1,blend:'source-over',alphaLock:false};
    if(studio.copyLayer(target,{type:'bitmap',id,...bitmap})) studio.notify('Copie miroir créée sur un calque distinct.');
  }

  previewMesh() {
    const {studio}=this;
    if(!studio.record?.drawing?.selection) return;
    this.mesh={x:Number(studio.element('#drawing-mesh-x').value)/100,y:Number(studio.element('#drawing-mesh-y').value)/100};
    studio.paintCanvas();
  }

  applyMesh() {
    const {studio}=this,path=studio.record.drawing.selection;
    if(!path||studio.record.conflict) return;
    this.previewMesh();
    const {x,y}=this.mesh;
    this.mesh=null;
    if(studio.edit({type:'warp',id:studio.layer.id,path,x,y})) studio.notify('Maillage appliqué à la sélection.');
  }
}
