import fontSans from './design-fonts/LiberationSans-Regular.ttf?inline';
import fontSerif from './design-fonts/LiberationSerif-Regular.ttf?inline';
import fontMono from './design-fonts/LiberationMono-Regular.ttf?inline';
import { assetExtension, contentsPlan, elementInk, fontLabels, pageMargins, shortAsset, svgParts, typeFlow, typography } from './layout-design.mjs';

const encoder=new TextEncoder();
const scale=.75;
const decode=value=>Uint8Array.from(atob(value.slice(value.indexOf(',')+1)),char=>char.charCodeAt(0));
const rgba=(value,rgb)=>rgb(...[1,3,5].map(index=>parseInt(value.slice(index,index+2),16)/255));
const dims=board=>({width:board.width*scale,height:board.height*scale,bleed:board.bleed*scale});

export const svgFile=(book,board,flow,{linked=false}={})=>encoder.encode('<?xml version="1.0" encoding="UTF-8"?>\n'+
  '<svg xmlns="http://www.w3.org/2000/svg" width="'+board.width+'" height="'+board.height+'" viewBox="0 0 '+board.width+' '+board.height+'">'+
  svgParts(book,board,flow,{linked})+'</svg>');

export async function designArchive(book,flow) {
  const {zipSync}=await import('three/addons/libs/fflate.module.js');
  const files=Object.fromEntries(book.boards.map((row,index)=>[(index+1)+'-'+shortAsset(row.name,'svg'),svgFile(book,row,flow,{linked:true})]));
  for(const image of book.assets) files['Assets/'+shortAsset(image.id+'-'+image.name,assetExtension(image.source))]=decode(image.source);
  files['Mise en page.json']=encoder.encode(JSON.stringify(book,null,2));
  return zipSync(files,{level:4});
}

const fontData={sans:fontSans,serif:fontSerif,mono:fontMono};
export async function designFontsReady() {
  if(!document.fonts) return;
  await Promise.all(Object.values(fontLabels).map(name=>document.fonts.load('16px "'+name+'"')));
}

function pngFor(source) {
  return new Promise((resolve,reject)=>{
    const image=new Image();
    image.onload=()=>{
      const canvas=document.createElement('canvas');canvas.width=image.naturalWidth;canvas.height=image.naturalHeight;
      canvas.getContext('2d').drawImage(image,0,0);
      resolve(decode(canvas.toDataURL('image/png')));
    };
    image.onerror=()=>reject(new Error('Une image liée n’a pas pu être ouverte.'));
    image.src=source;
  });
}

export async function printableLayout(book) {
  const [{PDFDocument,rgb},engine]=await Promise.all([import('pdf-lib/dist/pdf-lib.esm.js'),import('@pdf-lib/fontkit/dist/fontkit.es.js')]);
  const pdf=await PDFDocument.create();
  pdf.registerFontkit(engine.default);
  const used=new Set([book.identity.title,book.identity.body]);
  const typefaces=new Map();
  for(const key of used) {
    typefaces.set(key,await pdf.embedFont(decode(fontData[key]),{subset:true}));
  }
  const flow=typeFlow(book,(value,style)=>typefaces.get(style.font).widthOfTextAtSize(value,style.size));
  const assets=new Map();
  for(const [index,board] of book.boards.entries()) {
    const {width,height,bleed}=dims(board);
    const page=pdf.addPage([width+2*bleed,height+2*bleed]);
    page.setTrimBox(bleed,bleed,width,height);
    page.setBleedBox(0,0,width+2*bleed,height+2*bleed);
    page.drawRectangle({x:0,y:0,width:width+2*bleed,height:height+2*bleed,color:rgba(book.identity.background,rgb)});
    const X=x=>bleed+x*scale,Y=(y,h=0)=>bleed+height-(y+h)*scale;
    const drawText=(line,style,x,y,color,opacity=1)=>page.drawText(line,{x:X(x),y:Y(y),font:typefaces.get(style.font),
      size:style.size*scale,color,opacity});
    if(board.content==='contents') {
      const heading=typography(book.identity,'title'),body=typography(book.identity,'body');
      const {left,right}=pageMargins(board,index),textColor=rgba(book.identity.text,rgb),pad=book.identity.space;
      drawText('Sommaire',heading,left,pad+heading.size,textColor);
      for(const [i,row] of contentsPlan(book.boards).entries()) {
        const y=2*pad+heading.size+body.size+i*(body.size+10),number=String(row.page);
        drawText(row.title,body,left,y,textColor);
        drawText(number,body,board.width-right-typefaces.get(body.font).widthOfTextAtSize(number,body.size),y,textColor);
      }
    }
    for(const row of board.elements) {
      const color=rgba(elementInk(row,book.identity),rgb),{x,y,w,h,opacity}=row;
      if(!opacity) continue;
      if(row.type==='rect') page.drawRectangle({x:X(x),y:Y(y,h),width:w*scale,height:h*scale,color,opacity});
      if(row.type==='ellipse') page.drawEllipse({x:X(x+w/2),y:Y(y+h/2),xScale:w*scale/2,yScale:h*scale/2,color,opacity});
      if(row.type==='line') page.drawLine({start:{x:X(x),y:Y(y)},end:{x:X(x+w),y:Y(y+h)},thickness:2.25,color,opacity});
      if(row.type==='text') {
        const layout=flow.byFrame.get(row.id);
        if(layout) for(const [index,line] of layout.lines.entries()) drawText(line,layout,x,y+layout.size+index*layout.lineHeight,color,opacity);
      }
      if(row.type==='image') {
        const asset=book.assets.find(asset=>asset.id===row.asset);
        if(!asset) continue;
        if(!assets.has(asset.id)) assets.set(asset.id,asset.source.startsWith('data:image/jpeg')?await pdf.embedJpg(decode(asset.source)):
          await pdf.embedPng(asset.source.startsWith('data:image/png')?decode(asset.source):await pngFor(asset.source)));
        page.drawImage(assets.get(asset.id),{x:X(x),y:Y(y,h),width:w*scale,height:h*scale,opacity});
      }
    }
  }
  return pdf.save();
}

export function printingChecks(book,flow) {
  const mm=value=>Math.round(value*25.4/96*100+1e-8)/100;
  return book.boards.map(board=>({name:board.name,width:mm(board.width),height:mm(board.height),bleed:mm(board.bleed),
    outside:board.elements.filter(row=>row.x<0||row.y<0||row.x+row.w>board.width||row.y+row.h>board.height).length,
    missing:board.elements.filter(row=>row.type==='image'&&!book.assets.some(asset=>asset.id===row.asset)).length,
    unplaced:board.elements.some(row=>row.flow&&flow.unplaced.has(row.flow)),fonts:[fontLabels[book.identity.title],fontLabels[book.identity.body]]}));
}
