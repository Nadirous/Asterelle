import { paintBitmap, paintWarp } from './drawing-selection.mjs';

const cacheBytes=48*1024*1024;

function canvasFor(width,height) {
  const canvas=document.createElement('canvas');
  canvas.width=width;
  canvas.height=height;
  return canvas;
}

function pattern(ctx,stroke) {
  const dither=stroke.brush==='dither';
  const tile=canvasFor(dither?2:8,dither?2:8);
  const brush=tile.getContext('2d');
  brush.fillStyle=stroke.color;
  for(let y=0;y<tile.height;y++) for(let x=0;x<tile.width;x++){
    if(dither) {
      if((x+y)%2===0) brush.fillRect(x,y,1,1);
    } else {
      const grain=(x*23+y*37+x*y*3)%11;
      if(grain<2) continue;
      brush.globalAlpha=0.28+0.07*grain;
      brush.fillRect(x,y,1,1);
    }
  }
  return ctx.createPattern(tile,'repeat');
}

export function paintStroke(ctx,stroke,width,height) {
  const pixel=stroke.brush==='pixel'||stroke.brush==='dither';
  if(stroke.alphaLock && stroke.tool==='erase') return;
  ctx.save();
  ctx.globalCompositeOperation=stroke.tool==='erase'?'destination-out':stroke.alphaLock?'source-atop':'source-over';
  ctx.fillStyle=stroke.brush==='grain'||stroke.brush==='dither'?pattern(ctx,stroke):stroke.color;
  const step=pixel?1:Math.max(0.7,stroke.size*0.16);
  function stamp(x,y,pressure) {
    const size=stroke.size*(0.3+0.7*pressure);
    ctx.globalAlpha=stroke.opacity*(0.4+0.6*pressure);
    function at(cx,cy){
      if(pixel) {
        const diameter=Math.max(1,Math.round(size));
        ctx.fillRect(Math.floor(cx)-Math.floor(diameter/2),Math.floor(cy)-Math.floor(diameter/2),diameter,diameter);
      }else{
        ctx.beginPath();
        ctx.arc(cx,cy,size/2,0,Math.PI*2);
        ctx.fill();
      }
    }
    at(x,y);
    if(stroke.symmetry==='vertical') {
      const mirrored=2*width*stroke.axis-x;
      if(Math.abs(mirrored-x)>=0.5) at(mirrored,y);
    } else if(stroke.symmetry==='horizontal') {
      const mirrored=2*height*stroke.axis-y;
      if(Math.abs(mirrored-y)>=0.5) at(x,mirrored);
    }
  }
  const [first,...rest]=stroke.points;
  stamp(...first);
  let [x,y,pressure]=first;
  for(const [nextX,nextY,nextPressure] of rest) {
    const distance=Math.hypot(nextX-x,nextY-y);
    const count=Math.ceil(distance/step);
    for(let i=1;i<=count;i++) {
      const fraction=i/count;
      stamp(x+(nextX-x)*fraction,y+(nextY-y)*fraction,pressure+(nextPressure-pressure)*fraction);
    }
    x=nextX;y=nextY;pressure=nextPressure;
  }
  ctx.restore();
}

export class DrawingRenderer {
  constructor() {
    this.layers=new Map();
  }

  raster(layer,width,height) {
    const cached=this.layers.get(layer.id);
    const reuse=cached&&cached.canvas.width===width&&cached.canvas.height===height&&
      cached.strokes.length<=layer.strokes.length&&cached.strokes.every((stroke,index)=>stroke===layer.strokes[index]);
    const canvas=reuse?cached.canvas:canvasFor(width,height);
    const ctx=canvas.getContext('2d');
    for(let i=reuse?cached.strokes.length:0;i<layer.strokes.length;i++) {
      const edit=layer.strokes[i];
      if(edit.type==='warp') paintWarp(ctx,edit);
      else if(edit.type==='bitmap') paintBitmap(ctx,edit);
      else paintStroke(ctx,edit,width,height);
    }
    const max=Math.max(1,Math.floor(cacheBytes/(width*height*4)));
    this.layers.delete(layer.id);
    this.layers.set(layer.id,{canvas,strokes:layer.strokes});
    if(this.layers.size>max) this.layers.delete(this.layers.keys().next().value);
    return canvas;
  }

  compose(canvas,state,{draft=null,group=''}={}) {
    const {width,height}=state;
    if(canvas.width!==width) canvas.width=width;
    if(canvas.height!==height) canvas.height=height;
    const ctx=canvas.getContext('2d');
    ctx.clearRect(0,0,width,height);
    for(const layer of state.layers) {
      if(!layer.visible || layer.opacity===0 || (group?layer.group!==group:!state.groups.get(layer.group)?.visible)) continue;
      let raster=this.raster(layer,width,height);
      if(draft?.id===layer.id) {
        if(this.preview?.width!==width || this.preview?.height!==height) this.preview=canvasFor(width,height);
        const temp=this.preview.getContext('2d');
        temp.clearRect(0,0,width,height);
        temp.drawImage(raster,0,0);
        paintStroke(temp,draft,width,height);
        raster=this.preview;
      }
      if(layer.clip) {
        const above=state.layers.indexOf(layer),base=state.layers.slice(0,above).find(item=>item.id===layer.clip);
        if(!base?.visible||!state.groups.get(base.group)?.visible||!base.opacity) continue;
        if(this.mask?.width!==width||this.mask?.height!==height) this.mask=canvasFor(width,height);
        const mask=this.mask.getContext('2d');
        mask.globalCompositeOperation='source-over';mask.globalAlpha=1;mask.clearRect(0,0,width,height);
        mask.drawImage(raster,0,0);
        mask.globalCompositeOperation='destination-in';mask.globalAlpha=base.opacity;
        mask.drawImage(this.raster(base,width,height),0,0);
        raster=this.mask;
      }
      ctx.globalAlpha=layer.opacity;
      ctx.globalCompositeOperation=layer.blend;
      ctx.drawImage(raster,0,0);
    }
    ctx.globalAlpha=1;
    ctx.globalCompositeOperation='source-over';
  }
}
