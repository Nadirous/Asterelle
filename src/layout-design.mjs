import { escapeHtml as e } from './model.mjs';

const block=/^```asterelle-design[ \t]*\r?\n([\s\S]*?)^\x60{3}[ \t]*(?=\r?$)/m;
export const designPath=project=>project.folder+'/Mise en page.md';
export const fontLabels={sans:'Liberation Sans',serif:'Liberation Serif',mono:'Liberation Mono'};
export const fonts={sans:'LiberationSans-Regular.ttf',serif:'LiberationSerif-Regular.ttf',mono:'LiberationMono-Regular.ttf'};
export const levelLabels={display:'Grand titre',title:'Titre',body:'Texte courant',small:'Petit texte'};
export const inks={primary:'Couleur principale',secondary:'Couleur secondaire',background:'Fond',text:'Texte',custom:'Couleur libre'};
export const shapes={rect:'Rectangle',ellipse:'Ellipse',line:'Ligne',text:'Texte',image:'Image liée'};
const values=(items,max)=>Array.isArray(items)?items.slice(0,max):[];
const text=(value,max=150)=>String(value??'').trim().slice(0,max);
const id=value=>typeof value==='string'&&/^[a-zA-Z0-9_-]{1,80}$/.test(value);
const fixed=(source,min,max,fallback)=>source===''||source==null||!Number.isFinite(Number(source))?fallback:Math.max(min,Math.min(max,Number(source)));
const rounded=(source,min,max,fallback)=>Math.round(fixed(source,min,max,fallback));
const tone=(value,fallback)=>typeof value==='string'&&/^#[a-fA-F0-9]{6}$/.test(value)?value:fallback;
const choice=(value,options,fallback)=>Object.hasOwn(options,value)?value:fallback;
const startStyle={primary:'#563ca5',secondary:'#df987a',background:'#faf2e5',text:'#2b2239',space:24,title:'serif',body:'sans',base:28,ratio:1.28};
const imgData=/^data:image\/(png|jpeg|webp);base64,[A-Za-z0-9+/]+={0,2}$/;
const validAsset=source=>typeof source==='string'&&source.length<=900_000&&imgData.test(source);
export const designModes={single:'Plan de travail',spread:'Page recto ou verso'};

export function designSettings(source={}) {
  return {...Object.fromEntries(['primary','secondary','background','text'].map(key=>[key,tone(source[key],startStyle[key])])),
    space:rounded(source.space,0,180,startStyle.space),title:choice(source.title,fonts,startStyle.title),body:choice(source.body,fonts,startStyle.body),
    base:rounded(source.base,10,160,startStyle.base),ratio:fixed(source.ratio,1.05,2,startStyle.ratio)};
}

export function designBoard(source) {
  const name=text(source.name),key=source.id;
  if(!name||!id(key)) throw new Error('Choisis un nom de plan de travail.');
  const width=rounded(source.width,64,4800,900),height=rounded(source.height,64,4800,540);
  return {id:key,name,width,height,columns:rounded(source.columns,1,16,6),gutter:rounded(source.gutter,0,80,12),
    margin:rounded(source.margin,0,Math.floor(Math.min(width,height)/3),32),inner:rounded(source.inner,0,Math.floor(width/3),52),
    outer:rounded(source.outer,0,Math.floor(width/3),28),bleed:rounded(source.bleed,0,100,0),mode:choice(source.mode,designModes,'single'),
    content:source.content==='contents'?'contents':'design',elements:values(source.elements,100).filter(row=>id(row?.id)).map(designElement)};
}

export const defaultCurve=[.25,.1,.25,1];
const curve=value=>Array.isArray(value)&&value.length===4?value.map((number,index)=>fixed(number,0,1,defaultCurve[index])):[...defaultCurve];

export function designElement(source) {
  const type=choice(source.type,shapes,'rect');
  return {id:source.id,name:text(source.name)||shapes[type],type,x:rounded(source.x,-4800,4800,48),y:rounded(source.y,-4800,4800,48),
    w:rounded(source.w,4,4800,220),h:rounded(source.h,4,4800,100),ink:choice(source.ink,inks,'primary'),color:tone(source.color,'#9076d4'),
    opacity:fixed(source.opacity,0,1,1),level:choice(source.level,levelLabels,'body'),text:text(source.text,12000),
    asset:id(source.asset)?source.asset:'',flow:id(source.flow)?source.flow:'',chain:rounded(source.chain,1,99,1),
    keys:values(source.keys,30).filter(row=>Number.isFinite(Number(row?.time))).map(row=>({
      time:Math.round(fixed(row.time,0,120,0)*100)/100,x:rounded(row.x,-4800,4800,48),y:rounded(row.y,-4800,4800,48),
      opacity:fixed(row.opacity,0,1,1),ease:curve(row.ease),
    })).sort((a,b)=>a.time-b.time)};
}

export function designBook(value) {
  let boards=values(value?.boards,30).flatMap(row=>{try {return [designBoard(row)];}catch{return [];}});
  if(!boards.length) boards=[designBoard({id:'first-board',name:'Plan principal'})];
  return {version:1,identity:designSettings(value?.identity),boards,duration:fixed(value?.duration,1,120,12),
    markers:values(value?.markers,60).filter(row=>text(row?.name)).map(row=>({name:text(row.name,80),at:fixed(row.at,0,120,0)})),
    stories:values(value?.stories,24).filter(row=>id(row?.id)&&text(row.name)).map(row=>({id:row.id,name:text(row.name),body:text(row.body,30000)})),
    assets:values(value?.assets,24).filter(row=>id(row?.id)&&validAsset(row.source)&&text(row.name)).map(row=>({id:row.id,name:text(row.name),source:row.source})),
  };
}

export function readDesign(text) {
  const match=block.exec(text);
  if(!match) return designBook();
  try {return designBook(JSON.parse(match[1]));} catch {throw new Error('La note de mise en page ne peut pas être lue.');}
}
export function writeDesign(text,book) {
  const content='```asterelle-design\n'+JSON.stringify(designBook(book))+'\n```';
  return block.test(text)?text.replace(block,()=>content):text.trimEnd()+'\n\n'+content+'\n';
}

export function pageMargins(board,index) {
  if(board.mode==='single') return {left:board.margin,right:board.margin};
  return index%2===0?{left:board.inner,right:board.outer}:{left:board.outer,right:board.inner};
}

export function columnsFor(board,index) {
  const {left,right}=pageMargins(board,index),space=board.width-left-right;
  const gap=Math.min(board.gutter,Math.max(0,space/board.columns-1));
  const width=Math.max(1,(space-(board.columns-1)*gap)/board.columns);
  return Array.from({length:board.columns},(_,i)=>({x:left+i*(width+gap),w:width}));
}

export const elementInk=(row,identity)=>row.ink==='custom'?row.color:identity[row.ink];
export function typography(identity,level) {
  const distance={display:3,title:2,body:0,small:-1}[level]??0;
  return {font:distance>0?identity.title:identity.body,size:Math.round(identity.base*identity.ratio**distance)};
}

function bezier(t,a,b) {const u=1-t;return 3*u*u*t*a+3*u*t*t*b+t*t*t;}
export function eased(t,controls) {
  if(t<=0||t>=1) return Math.max(0,Math.min(1,t));
  let low=0,high=1;
  for(let i=0;i<18;i++) {const mid=(low+high)/2;if(bezier(mid,controls[0],controls[2])<t) low=mid;else high=mid;}
  return bezier((low+high)/2,controls[1],controls[3]);
}

export function animationPose(row,time) {
  if(time==null||!row.keys.length) return row;
  const before=row.keys.findLast(key=>key.time<=time)||(row.keys[0].time>0?{...row,time:0}:row.keys[0]);
  const after=row.keys.find(key=>key.time>time);
  if(!after) return {...row,x:before.x,y:before.y,opacity:before.opacity};
  const progress=eased((time-before.time)/(after.time-before.time),after.ease);
  return {...row,...Object.fromEntries(['x','y','opacity'].map(key=>[key,before[key]+(after[key]-before[key])*progress]))};
}

export function aligned(rows,moving,{x,y},distance=6) {
  let dx=distance+1,dy=distance+1,guideX,guideY;
  for(const row of rows.filter(other=>other.id!==moving.id)) {
    for(const a of [row.x,row.x+row.w/2,row.x+row.w]) for(const b of [x,x+moving.w/2,x+moving.w])
      if(Math.abs(a-b)<Math.abs(dx)) {dx=a-b;guideX=a;}
    for(const a of [row.y,row.y+row.h/2,row.y+row.h]) for(const b of [y,y+moving.h/2,y+moving.h])
      if(Math.abs(a-b)<Math.abs(dy)) {dy=a-b;guideY=a;}
  }
  return {x:x+(Math.abs(dx)<=distance?dx:0),y:y+(Math.abs(dy)<=distance?dy:0),
    ...(Math.abs(dx)<=distance&&{guideX}),...(Math.abs(dy)<=distance&&{guideY})};
}

export function distribute(rows,axis,minimum) {
  if(rows.length<3) throw new Error('Sélectionne au moins trois éléments pour distribuer les espacements.');
  const size=axis==='x'?'w':'h',order=[...rows].sort((a,b)=>a[axis]-b[axis]);
  const start=order[0][axis],last=order.at(-1),length=last[axis]+last[size]-start;
  const gap=minimum==null?(length-order.reduce((sum,row)=>sum+row[size],0))/(order.length-1):minimum;
  if(gap<0) throw new Error('Agrandis la zone ou donne un espacement fixe.');
  let position=start;
  return new Map(order.map(row=>{
    const value={...row,[axis]:Math.round(position*100)/100};
    position+=row[size]+gap;return [row.id,value];
  }));
}

const splitter=/(\n|\s+)/u;
function textLine(remaining,limit,measure) {
  if(!remaining) return {line:'',remainder:''};
  const parts=remaining.split(splitter),next=[];
  let length=0;
  for(let index=0;index<parts.length;index++) {
    const part=parts[index];
    if(part.includes('\n')) return {line:next.join('').trimEnd(),remainder:remaining.slice(length+part.length).trimStart()};
    const trial=next.join('')+part;
    if(trial&&measure(trial)>limit) {
      if(length) return {line:next.join('').trim(),remainder:remaining.slice(length).trimStart()};
      let count=0;
      for(const char of part) {if(count&&measure(part.slice(0,count)+char)>limit) break;count+=char.length;}
      if(!count) count=part[Symbol.iterator]().next().value.length;
      return {line:part.slice(0,count),remainder:remaining.slice(count).trimStart()};
    }
    next.push(part);length+=part.length;
  }
  return {line:next.join('').trimEnd(),remainder:''};
}

export function typeFlow(book,measure) {
  const byFrame=new Map(),unplaced=new Map();
  const all=book.boards.flatMap((board,index)=>board.elements.filter(row=>row.type==='text').map(row=>({row,index})));
  const wrap=(row,start)=>{
    const style=typography(book.identity,row.level),lineHeight=Math.ceil(style.size*1.22),count=Math.floor(row.h/lineHeight);
    let source=start;
    const lines=[];
    for(let i=0;i<count&&source;i++) {
      const {line,remainder}=textLine(source,row.w,value=>measure(value,style));
      lines.push(line);source=remainder;
    }
    byFrame.set(row.id,{lines,lineHeight,...style});
    return source;
  };
  for(const item of all.filter(({row})=>!row.flow||!book.stories.some(story=>story.id===row.flow))) wrap(item.row,item.row.text);
  for(const story of book.stories) {
    const frames=all.filter(({row})=>row.flow===story.id).sort((a,b)=>a.row.chain-b.row.chain||a.index-b.index);
    const remaining=frames.reduce((source,{row})=>wrap(row,source),story.body);
    if(remaining) unplaced.set(story.id,remaining.length);
  }
  return {byFrame,unplaced};
}

export function contentsPlan(boards) {return boards.flatMap((row,index)=>row.content==='contents'?[]:[{title:row.name,page:index+1}]);}
export const assetExtension=source=>source?.match(/^data:image\/(png|jpeg|webp)/)?.[1]?.replace('jpeg','jpg')||'png';
export const shortAsset=(value,extension)=>value.normalize('NFKD').replace(/\p{M}/gu,'').replace(/[^a-zA-Z0-9_-]/g,'-').slice(0,55)+'.'+extension;
export function svgParts(book,board,flow,{preview=false,at=null,linked=false}={}) {
  const identity=book.identity;
  const entries=['<rect x="0" y="0" width="'+board.width+'" height="'+board.height+'" fill="'+identity.background+'"/>'];
  if(board.content==='contents') {
    const heading=typography(identity,'title'),body=typography(identity,'body');
    const margin=pageMargins(board,book.boards.indexOf(board));
    entries.push('<text x="'+margin.left+'" y="'+(identity.space+heading.size)+'" fill="'+identity.text+'" font-family="'+e(fontLabels[heading.font])+
      '" font-size="'+heading.size+'">Sommaire</text>');
    for(const [index,row] of contentsPlan(book.boards).entries()) {
      const y=2*identity.space+heading.size+body.size+(index*(body.size+10));
      entries.push('<text x="'+margin.left+'" y="'+y+'" fill="'+identity.text+'" font-family="'+e(fontLabels[body.font])+'" font-size="'+body.size+'">'+e(row.title)+'</text>'+ 
        '<text x="'+(board.width-margin.right)+'" y="'+y+'" text-anchor="end" fill="'+identity.text+'" font-family="'+e(fontLabels[body.font])+'" font-size="'+body.size+'">'+row.page+'</text>');
    }
  }
  for(const original of board.elements) {
    const row=animationPose(original,at),{x,y,w,h,opacity,type}=row,fill=elementInk(row,identity);
    const attrs='fill="'+fill+'" opacity="'+opacity+'"';
    let output='';
    if(type==='rect') output='<rect x="'+x+'" y="'+y+'" width="'+w+'" height="'+h+'" '+attrs+'/>';
    if(type==='ellipse') output='<ellipse cx="'+(x+w/2)+'" cy="'+(y+h/2)+'" rx="'+(w/2)+'" ry="'+(h/2)+'" '+attrs+'/>';
    if(type==='line') output='<line x1="'+x+'" y1="'+y+'" x2="'+(x+w)+'" y2="'+(y+h)+'" stroke="'+fill+'" stroke-width="3" opacity="'+opacity+'"/>';
    if(type==='image') {
      const asset=book.assets.find(asset=>asset.id===row.asset);
      if(asset) {
        const source=linked?'Assets/'+shortAsset(asset.id+'-'+asset.name,assetExtension(asset.source)):asset.source;
        output='<image x="'+x+'" y="'+y+'" width="'+w+'" height="'+h+'" opacity="'+opacity+'" preserveAspectRatio="none" href="'+e(source)+'"/>';
      }
    }
    if(type==='text') {
      const body=flow.byFrame.get(row.id);
      if(body) output='<text font-size="'+body.size+'" font-family="'+e(fontLabels[body.font])+'" '+attrs+'>'+body.lines.map((line,i)=>
        '<tspan x="'+x+'" y="'+(y+body.size+i*body.lineHeight)+'">'+e(line)+'</tspan>').join('')+'</text>';
    }
    if(preview) output+='<rect class="layout-hit" x="'+x+'" y="'+y+'" width="'+w+'" height="'+h+'" fill="transparent"/>';
    entries.push(preview?'<g data-layout-object="'+row.id+'">'+output+'</g>':output);
  }
  return entries.join('');
}
