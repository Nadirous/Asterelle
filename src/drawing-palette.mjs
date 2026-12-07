import { color } from './drawing.mjs';

const channels=hex=>[1,3,5].map(index=>parseInt(hex.slice(index,index+2),16));
const hex=values=>'#'+values.map(value=>Math.max(0,Math.min(255,Math.round(value))).toString(16).padStart(2,'0')).join('');
const distance=(a,b)=>a.reduce((sum,value,index)=>sum+(value-b[index])**2,0);
const linear=value=>{const x=value/255;return x<=.04045?x/12.92:((x+.055)/1.055)**2.4;};
const srgb=value=>255*(value<=.0031308?value*12.92:1.055*value**(1/2.4)-.055);

export function dominantColors(pixels,count=5) {
  const groups=new Map();
  for(let i=0;i<pixels.length;i+=4) {
    if(pixels[i+3]<100) continue;
    const [r,g,b]=pixels.subarray(i,i+3);
    const key=(r>>4)*256+(g>>4)*16+(b>>4);
    const bucket=groups.get(key)||{sum:[0,0,0],count:0};
    bucket.sum[0]+=r;bucket.sum[1]+=g;bucket.sum[2]+=b;bucket.count++;
    groups.set(key,bucket);
  }
  const ranked=[...groups.values()].sort((a,b)=>b.count-a.count).map(row=>row.sum.map(value=>value/row.count));
  const palette=[];
  for(const row of ranked) {
    if(palette.every(prior=>distance(row,prior)>36**2)) palette.push(row);
    if(palette.length>=count) break;
  }
  return palette.map(hex);
}

function rgbToHsl(hexValue) {
  const [r,g,b]=channels(hexValue).map(value=>value/255),max=Math.max(r,g,b),min=Math.min(r,g,b),difference=max-min;
  const light=(max+min)/2;
  if(!difference) return [0,0,light];
  const sector=max===r?(g-b)/difference:max===g?(b-r)/difference+2:(r-g)/difference+4;
  return [((sector*60)%360+360)%360,difference/(1-Math.abs(2*light-1)),light];
}

function hslColor(h,s,l) {
  const hue=((h%360)+360)%360;
  const chroma=(1-Math.abs(2*l-1))*s,x=chroma*(1-Math.abs((hue/60)%2-1)),base=l-chroma/2;
  const sectors=[[chroma,x,0],[x,chroma,0],[0,chroma,x],[0,x,chroma],[x,0,chroma],[chroma,0,x]];
  return hex(sectors[Math.floor(hue/60)].map(value=>(value+base)*255));
}

export function paletteHarmony(base,style) {
  if(!color(base)) throw new Error('Choisis une couleur au format hexadécimal.');
  const [h,s,l]=rgbToHsl(base);
  const steps=style==='opposite'?[[-18,.18],[0,0],[158,-.05],[180,.09],[205,.21]]:
    style==='triad'?[[0,0],[120,-.08],[120,.17],[240,-.08],[240,.15]]:[[-52,.12],[-25,-.11],[0,0],[24,.1],[47,.18]];
  return steps.map(([angle,brightness])=>hslColor(h+angle,Math.min(.96,Math.max(.24,s)),Math.max(.12,Math.min(.88,l+brightness))));
}

export function pigmentMix(a,b,fraction) {
  const left=channels(a),right=channels(b),part=Math.max(0,Math.min(1,fraction));
  // Mix the spectral absorption of the display colors as an approximation of real pigments.
  return hex(left.map((value,index)=>{
    const first=-Math.log(Math.max(.003,linear(value))),second=-Math.log(Math.max(.003,linear(right[index])));
    return srgb(Math.exp(-(first*(1-part)+second*part)));
  }));
}

export const nearestTone=(value,tones)=>{
  const base=channels(value);
  return tones.reduce(([best,lowest],tone,index)=>{
    const error=distance(base,channels(tone));
    return error<lowest?[index,error]:[best,lowest];
  },[0,Infinity])[0];
};

export function swatchFile(title,tones) {
  const out=[];
  const head=(count)=>{const bytes=new Uint8Array(count);return [bytes,new DataView(bytes.buffer)];};
  const [header,version]=head(12);
  header.set([65,83,69,70]);version.setUint16(4,1);version.setUint16(6,0);version.setUint32(8,tones.length);out.push(header);
  for(const [index,tone] of tones.entries()) {
    const name=title.slice(0,80)+' '+(index+1)+' '+tone;
    const content=2+(name.length+1)*2+4+12+2;
    const [block,view]=head(6+content);
    view.setUint16(0,1);view.setUint32(2,content);view.setUint16(6,name.length+1);
    for(let i=0;i<name.length;i++) view.setUint16(8+i*2,name.charCodeAt(i));
    const base=8+(name.length+1)*2;
    block.set([82,71,66,32],base);
    channels(tone).forEach((value,i)=>view.setFloat32(base+4+i*4,value/255));
    view.setUint16(base+16,2);out.push(block);
  }
  const merged=new Uint8Array(out.reduce((size,part)=>size+part.length,0));
  let offset=0;
  for(const part of out) {merged.set(part,offset);offset+=part.length;}
  return merged;
}
