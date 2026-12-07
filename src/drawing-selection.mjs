import { deflateSync, inflateSync } from 'three/addons/libs/fflate.module.js';

const within=(value,min,max)=>Number.isFinite(value)&&value>=min&&value<=max;

export function selectionPath(value,width,height) {
  return Array.isArray(value)&&value.length>=3&&value.length<=512&&value.every(point=>Array.isArray(point)&&point.length===2&&
    within(point[0],0,width)&&within(point[1],0,height))?value:null;
}

export function selectionBox(points) {
  if(!points?.length) return null;
  const xs=points.map(point=>point[0]),ys=points.map(point=>point[1]);
  const x=Math.floor(Math.min(...xs)),y=Math.floor(Math.min(...ys));
  return {x,y,w:Math.ceil(Math.max(...xs))-x,h:Math.ceil(Math.max(...ys))-y};
}

export function outline(ctx,points,ox=0,oy=0) {
  ctx.beginPath();
  ctx.moveTo(points[0][0]-ox,points[0][1]-oy);
  for(const [x,y] of points.slice(1)) ctx.lineTo(x-ox,y-oy);
  ctx.closePath();
}

export const validWarp=(edit,doc)=>selectionPath(edit.path,doc.width,doc.height)&&within(edit.x,.1,.9)&&within(edit.y,.1,.9);
export const validBitmap=(edit,doc)=>[edit.x,edit.y,edit.w,edit.h].every(Number.isInteger)&&within(edit.x,0,doc.width-1)&&within(edit.y,0,doc.height-1)&&
  within(edit.w,1,doc.width-edit.x)&&within(edit.h,1,doc.height-edit.y)&&typeof edit.data==='string'&&edit.data.length<=2_800_000&&/^[A-Za-z0-9+/]+={0,2}$/.test(edit.data);

function imageCanvas(width,height) {
  const canvas=document.createElement('canvas');canvas.width=width;canvas.height=height;
  return canvas;
}

export function mirrorSelection(canvas,points,axis) {
  const {x,y,w,h}=selectionBox(points);
  const crop=imageCanvas(w,h),ctx=crop.getContext('2d');
  ctx.translate(axis==='x'?w:0,axis==='y'?h:0);
  ctx.scale(axis==='x'?-1:1,axis==='y'?-1:1);
  outline(ctx,points,x,y);ctx.clip();ctx.drawImage(canvas,-x,-y);
  const pixels=ctx.getImageData(0,0,w,h).data;
  const bytes=deflateSync(new Uint8Array(pixels.buffer),{level:6});
  let encoded='';
  for(let offset=0;offset<bytes.length;offset+=8192) encoded+=String.fromCharCode(...bytes.subarray(offset,offset+8192));
  return {x,y,w,h,data:btoa(encoded)};
}

export function paintBitmap(ctx,edit) {
  const bytes=Uint8Array.from(atob(edit.data),value=>value.charCodeAt(0));
  let result;
  try {result=inflateSync(bytes,{out:new Uint8Array(edit.w*edit.h*4)});}
  catch {return;}
  if(result.length!==edit.w*edit.h*4) return;
  const image=imageCanvas(edit.w,edit.h);
  image.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(result.buffer),edit.w,edit.h),0,0);
  ctx.drawImage(image,edit.x,edit.y);
}

export function meshPoints({x,y,w,h},horizontal=.5,vertical=.5) {
  return Array.from({length:9},(_,index)=>index===4?[x+w*horizontal,y+h*vertical]:[x+w*(index%3)/2,y+h*Math.floor(index/3)/2]);
}

function paintTriangle(ctx,canvas,source,target) {
  const [[sx0,sy0],[sx1,sy1],[sx2,sy2]]=source;
  const [[tx0,ty0],[tx1,ty1],[tx2,ty2]]=target;
  const u=sx1-sx0,v=sy1-sy0,w=sx2-sx0,t=sy2-sy0,det=u*t-v*w;
  if(!det) return;
  const a=((tx1-tx0)*t-(tx2-tx0)*v)/det,b=((ty1-ty0)*t-(ty2-ty0)*v)/det;
  const c=((tx2-tx0)*u-(tx1-tx0)*w)/det,d=((ty2-ty0)*u-(ty1-ty0)*w)/det;
  ctx.save();
  outline(ctx,target);ctx.clip();
  ctx.transform(a,b,c,d,tx0-a*sx0-c*sy0,ty0-b*sx0-d*sy0);
  ctx.drawImage(canvas,0,0);ctx.restore();
}

export function paintWarp(ctx,edit) {
  const box=selectionBox(edit.path);
  if(!box.w||!box.h) return;
  const {x,y,w,h}=box,source=imageCanvas(w,h),crop=source.getContext('2d');
  outline(crop,edit.path,x,y);crop.clip();crop.drawImage(ctx.canvas,-x,-y);
  const start=meshPoints({x:0,y:0,w,h}),target=meshPoints(box,edit.x,edit.y);
  ctx.save();
  outline(ctx,edit.path);ctx.clip();
  ctx.clearRect(x,y,w,h);
  for(const index of [0,1,3,4]) {
    for(const triangle of [[index,index+1,index+4],[index,index+4,index+3]])
      paintTriangle(ctx,source,triangle.map(i=>start[i]),triangle.map(i=>target[i]));
  }
  ctx.restore();
}
