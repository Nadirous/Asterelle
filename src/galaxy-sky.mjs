import {seeded} from './galaxy-model.mjs';

let sky;
export function atlasSky() {
  if(sky) return sky;
  const random=seeded('Ciel de l’Atlas');
  const canvas=document.createElement('canvas');
  canvas.width=820;canvas.height=460;
  const context=canvas.getContext('2d',{alpha:false});
  const {width,height}=canvas;
  const pixels=context.createImageData(width,height);
  const grid=Float32Array.from({length:4096},random);
  function noise(x,y) {
    const ix=Math.floor(x),iy=Math.floor(y);
    const fx=x-ix,fy=y-iy;
    const u=fx*fx*(3-2*fx),v=fy*fy*(3-2*fy);
    const index=(ix&63)+(iy&63)*64,next=(ix+1&63)+(iy&63)*64;
    const top=grid[index]*(1-u)+grid[next]*u;
    const bottom=grid[(index+64)&4095]*(1-u)+grid[(next+64)&4095]*u;
    return top*(1-v)+bottom*v;
  }
  for(let y=0;y<height;y++) {
    const v=y/height-.5;
    for(let x=0;x<width;x++) {
      const u=x/width-.5;
      const turbulence=noise(u*5+12,v*6+10);
      const folds=noise(u*14+18,v*17+10+turbulence*2);
      const fine=noise(u*52+35,v*48+33);
      const spine=v+.32*u+.055*Math.sin(u*11)+.13*(turbulence-.5);
      const cloud=Math.exp(-spine*spine*28-u*u*3)*(turbulence*.36+folds*.45+fine*.19);
      const lane=1-.62*Math.exp(-((spine-.035+folds*.07)**2)*960);
      const veil=cloud*lane;
      const blue=Math.exp(-((u+.29)**2+(v+.15)**2)*12)*(.32+turbulence*.68);
      const rim=Math.exp(-((u-.35)**2+(v-.15)**2)*11)*(.33+folds*.67);
      const d=(y*width+x)*4;
      pixels.data[d]=8+veil*57+rim*19;
      pixels.data[d+1]=6+veil*35+blue*12;
      pixels.data[d+2]=20+veil*86+blue*33+rim*10;
      pixels.data[d+3]=255;
    }
  }
  context.putImageData(pixels,0,0);
  const pigments=['216,208,255','176,202,255','252,208,221'];
  for(let i=0;i<870;i++) {
    const x=random()*width,y=random()*height;
    const brightness=random();
    const color=pigments[i%pigments.length];
    context.fillStyle='rgba('+color+','+(.12+brightness**3*.62)+')';
    const radius=.32+brightness**8*.67;
    context.beginPath();context.arc(x,y,radius,0,Math.PI*2);context.fill();
    if(brightness>.985) {
      context.fillStyle='rgba('+color+',.23)';
      context.fillRect(x-2.8,y-.28,5.6,.56);context.fillRect(x-.28,y-2.8,.56,5.6);
    }
  }
  sky=canvas;
  return sky;
}

export function atlasCloud(color,name) {
  const target=document.createElement('canvas');
  target.width=240;target.height=156;
  const context=target.getContext('2d');
  const random=seeded(name+' · nébuleuse');
  context.globalCompositeOperation='lighter';
  for(let i=0;i<70;i++) {
    const angle=random()*Math.PI*2,radius=Math.sqrt(random());
    const x=120+Math.cos(angle)*radius*85,y=78+Math.sin(angle)*radius*43;
    const size=10+random()*35;
    const pigment=context.createRadialGradient(x,y,0,x,y,size);
    pigment.addColorStop(0,color+(i<6?'27':'12'));
    pigment.addColorStop(.4,color+'09');pigment.addColorStop(1,color+'00');
    context.fillStyle=pigment;context.fillRect(x-size,y-size,size*2,size*2);
  }
  context.fillStyle=color;
  for(let i=0;i<540;i++) {
    const radius=Math.sqrt(-Math.log(Math.max(.01,random()))),angle=random()*Math.PI*2;
    context.globalAlpha=.12+random()**3*.38;
    context.fillRect(120+Math.cos(angle)*radius*51,78+Math.sin(angle)*radius*25,.65+random()**5, .65+random()**5);
  }
  return target;
}
