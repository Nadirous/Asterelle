export const photoFlags={none:'Aucune couleur',keep:'Retenue',review:'À revoir',reject:'À écarter'};
export const photoRatios={original:'Image entière',square:'Carré · 1:1',portrait:'Vertical · 4:5',landscape:'Paysage · 16:9'};
const ratios={square:1,portrait:.8,landscape:16/9};
const integer=(value,fallback,min,max)=>{
  const n=Number(value??fallback);
  return Number.isFinite(n)?Math.round(Math.max(min,Math.min(max,n))):fallback;
};

export function photoSettings(value={}) {
  const ratio=Object.hasOwn(photoRatios,value.ratio)?value.ratio:'original';
  return {ratio,x:integer(value.x,50,0,100),y:integer(value.y,50,0,100),size:integer(value.size,100,20,100),
    white:Array.from({length:3},(_,i)=>integer(value.white?.[i],100,30,240)),
    sky:integer(value.sky,0,-80,80),horizon:integer(value.horizon,52,10,90)};
}

export function photoBook(value) {
  if(value==null) return [];
  if(!Array.isArray(value)||value.length>150) throw new Error('Cet album dépasse 150 annotations.');
  const result=value.map(row=>{
    const id=typeof row.id==='string'?row.id.slice(0,250):'';
    if(!id) throw new Error('Une photo a une référence illisible.');
    const flag=Object.hasOwn(photoFlags,row.flag)?row.flag:'none';
    const history=Array.isArray(row.history)?row.history.slice(0,15).map(photoSettings):[];
    return {id,stars:integer(row.stars,0,0,5),flag,settings:photoSettings(row.settings),history};
  });
  if(new Set(result.map(row=>row.id)).size!==result.length) throw new Error('Une photo figure deux fois dans l’album.');
  return result;
}

export function photoCrop(width,height,settings) {
  const ratio=ratios[settings.ratio]||width/height;
  const w=Math.min(width,height*ratio)*settings.size/100,h=w/ratio;
  const x=Math.min(width-w,Math.max(0,width*settings.x/100-w/2));
  const y=Math.min(height-h,Math.max(0,height*settings.y/100-h/2));
  return {x,y,w,h};
}

export function whiteGains(values) {
  const mean=values.reduce((sum,value)=>sum+value,0)/3;
  return values.map(value=>integer(100*mean/Math.max(8,value),100,30,240));
}

export function photoPixels(data,width,height,{white,sky,horizon},sampleY=0,sampleH=1) {
  const cutoff=horizon/100;
  for(let y=0;y<height;y++) {
    const within=sampleY+(y/height)*sampleH;
    const region=within<cutoff?Math.min(1,(cutoff-within)*12):0;
    for(let x=0;x<width;x++) {
      const px=4*(y*width+x);
      const [r,g,b]=[data[px],data[px+1],data[px+2]];
      const mask=sky?Math.max(0,Math.min(1,(b-r-5)/48))*Math.max(0,Math.min(1,(b-g+10)/36))*region:0;
      const exposure=1+sky*mask/100;
      data[px]=r*white[0]*exposure/100;
      data[px+1]=g*white[1]*exposure/100;
      data[px+2]=b*white[2]*exposure/100;
    }
  }
}

export function photoSharpness(pixels,width,height) {
  const luma=index=>.2126*pixels[index*4]+.7152*pixels[index*4+1]+.0722*pixels[index*4+2];
  let total=0,square=0,count=0;
  for(let y=1;y<height-1;y++) for(let x=1;x<width-1;x++) {
    const i=y*width+x,v=luma(i-1)+luma(i+1)+luma(i-width)+luma(i+width)-4*luma(i);
    total+=v;square+=v*v;count++;
  }
  return count?Math.max(0,square/count-(total/count)**2):0;
}
