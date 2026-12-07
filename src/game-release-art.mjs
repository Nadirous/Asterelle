function cover(ctx,image,x,y,w,h) {
  const scale=Math.max(w/image.width,h/image.height);
  const width=image.width*scale,height=image.height*scale;
  ctx.save();
  ctx.beginPath();ctx.rect(x,y,w,h);ctx.clip();
  ctx.drawImage(image,x+(w-width)/2,y+(h-height)/2,width,height);
  ctx.restore();
}

function headline(ctx,title,maxWidth,size,lineHeight,x,y) {
  ctx.font='800 '+size+'px Arial';
  ctx.textBaseline='top';
  ctx.fillStyle='#fffbf5';
  const words=title.split(/\s+/);
  const rows=[];
  let line='';
  for(const word of words) {
    if(line&&ctx.measureText(line+' '+word).width>maxWidth) {rows.push(line);line='';}
    line+=(line?' ':'')+word;
  }
  if(line) rows.push(line);
  for(const [index,text] of rows.slice(0,3).entries()) {
    ctx.fillText(index===2&&rows.length>3?text+'…':text,x,y+index*lineHeight,maxWidth);
  }
}

export function paintRelease(image,title,mode,width=1920,height=1080) {
  const canvas=document.createElement('canvas');
  Object.assign(canvas,{width,height});
  const ctx=canvas.getContext('2d',{alpha:false});
  if(!ctx) throw new Error('Le rendu des miniatures est indisponible.');
  const s=width/1920;
  if(mode==='icon') {cover(ctx,image,0,0,width,height);return canvas;}
  if(mode==='full') {cover(ctx,image,0,0,width,height);return canvas;}
  if(mode==='side') {
    ctx.fillStyle='#231d38';ctx.fillRect(0,0,width,height);
    cover(ctx,image,width*.43,0,width*.57,height);
    ctx.fillStyle='#e7e0fa';ctx.fillRect(width*.07,height*.2,width*.08,height*.008);
    headline(ctx,title,width*.32,106*s,118*s,width*.07,height*.3);
  } else {
    cover(ctx,image,0,0,width,height);
    const shade=ctx.createLinearGradient(0,height*.44,0,height);
    shade.addColorStop(0,'#1a142491');shade.addColorStop(1,'#181222');
    ctx.fillStyle=shade;ctx.fillRect(0,height*.44,width,height*.56);
    headline(ctx,title,width*.84,118*s,120*s,width*.075,height*.55);
  }
  return canvas;
}

export async function pngBytes(canvas) {
  const blob=await new Promise(resolve=>canvas.toBlob(resolve,'image/png'));
  if(!blob) throw new Error('Impossible de produire le PNG.');
  return new Uint8Array(await blob.arrayBuffer());
}

export function titleContrast(mode) {
  if(mode==='full') return null;
  const luminance=color=>color.map(value=>value/255).map(value=>value<=.04045?value/12.92:((value+.055)/1.055)**2.4)
    .reduce((sum,value,index)=>sum+value*[.2126,.7152,.0722][index],0);
  const ink=[255,251,245];
  const side=[35,29,56];
  const strength=145/255+(1-145/255)*(.55-.44)/.56;
  const bottom=[26,20,36].map(value=>value*strength+255*(1-strength));
  return (luminance(ink)+.05)/(luminance(mode==='side'?side:bottom)+.05);
}
