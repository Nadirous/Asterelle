const fence=/^```asterelle-game-screens[ \t]*\r?\n([\s\S]*?)^`{3}[ \t]*(?=\r?$)/m;
export const gameScreenPath=project=>project.folder+'/Interfaces du jeu.md';
export const anchors={tl:'Haut gauche',tc:'Haut centre',tr:'Haut droite',ml:'Milieu gauche',mc:'Centre',mr:'Milieu droite',
  bl:'Bas gauche',bc:'Bas centre',br:'Bas droite'};
export const devices={pc:{label:'PC · 1280 × 720',width:1280,height:720},phone:{label:'Téléphone · 390 × 844',width:390,height:844},
  small:{label:'Petit téléphone · 320 × 640',width:320,height:640},tablet:{label:'Tablette · 768 × 1024',width:768,height:1024}};
export const languages={en:'Anglais',es:'Espagnol',de:'Allemand',pt:'Portugais'};
const limit=(value,size)=>typeof value==='string'?value.trim().slice(0,size):'';
const choices=(key,valid,fallback)=>Object.hasOwn(valid,key)?key:fallback;
const integer=(value,min,max,base)=>Number.isInteger(Number(value))&&value!==''?Math.min(max,Math.max(min,Number(value))):base;

export function createControl(fields) {
  const title=limit(fields.label,120);
  if(!title) throw new Error('Donne un texte au contrôle.');
  return {id:limit(fields.id,64),label:title,kind:fields.kind==='text'?'text':'button',anchor:choices(fields.anchor,anchors,'mc'),
    x:integer(fields.x,-1200,1200,0),y:integer(fields.y,-1200,1200,0),width:integer(fields.width,16,480,180),
    height:integer(fields.height,16,220,48),target:limit(fields.target,64),
    size:integer(fields.size,10,78,18),translation:Object.fromEntries(Object.keys(languages)
      .map(id=>[id,limit(fields.translation?.[id],150)]).filter(([,label])=>label))};
}

export function defaultScreens() {
  const button=(id,label,target,anchor='mc',y=0)=>createControl({id,label,target,anchor,y});
  return {version:1,translations:[],screens:[
    {id:'title',title:'Écran titre',controls:[
      createControl({id:'hero',label:'Mon jeu',kind:'text',anchor:'tc',y:42,width:280,height:60,size:32}),
      button('play','Jouer','play','mc',-34),button('settings','Options','options','mc',33),
    ]},
    {id:'play',title:'Partie',controls:[button('pause','Pause','pause','tr',12)]},
    {id:'pause',title:'Pause',controls:[button('resume','Reprendre','play','mc',-34),button('stop','Menu principal','title','mc',33)]},
    {id:'options',title:'Options',controls:[button('back','Retour','title','bc',0)]},
  ]};
}

export function readScreens(text) {
  const match=fence.exec(text);
  if(!match) return defaultScreens();
  try {
    const data=JSON.parse(match[1]);
    if(data?.version!==1||!Array.isArray(data.screens)||!data.screens.length||data.screens.length>24||!Array.isArray(data.translations)) throw new Error();
    const seen=new Set(),controls=new Set();
    const screens=data.screens.map(screen=>{
      const id=limit(screen.id,64),title=limit(screen.title,75);
      if(!id||seen.has(id)||!title||!Array.isArray(screen.controls)||screen.controls.length>48) throw new Error();
      seen.add(id);
      return {id,title,controls:screen.controls.map(fields=>{
        const item=createControl(fields);
        if(!item.id||controls.has(item.id)) throw new Error();
        controls.add(item.id);
        return item;
      })};
    });
    if(screens.some(screen=>screen.controls.some(item=>item.target&&!seen.has(item.target)))) throw new Error();
    const translations=Object.keys(languages).filter(id=>data.translations.includes(id));
    return {version:1,screens,translations};
  } catch {throw new Error('Le bloc des interfaces du jeu est illisible. Ouvre la note du projet pour le corriger.');}
}

export function writeScreens(text,book) {
  const line=text.includes('\r\n')?'\r\n':'\n';
  const sep=text.endsWith(line)?line:line+line;
  const block='```asterelle-game-screens'+line+JSON.stringify(book)+line+'```';
  return fence.test(text)?text.replace(fence,()=>block):text+sep+block+line;
}

export function controlBox(control,device) {
  const [row,column]=control.anchor;
  const starts={l:12,c:(device.width-control.width)/2,r:device.width-control.width-12,
    t:12,m:(device.height-control.height)/2,b:device.height-control.height-12};
  return {left:starts[column]+control.x,top:starts[row]+control.y,width:control.width,height:control.height};
}

export function pseudoText(value) {
  const accented={a:'á',e:'é',i:'ï',o:'ö',u:'ü',c:'ç',n:'ñ',A:'Á',E:'É',I:'Ï',O:'Ö',U:'Ü',C:'Ç',N:'Ñ'};
  return '［'+value.replace(/[aeioucn]/gi,char=>accented[char]||char)+' '+'~'.repeat(Math.ceil(value.length*.3))+'］';
}

export function shownText(item,language) {
  if(language==='pseudo') return pseudoText(item.label);
  return item.translation[language]||item.label;
}

export function inspectScreens(screen,device,language,measure) {
  const rows=screen.controls.map(item=>({item,box:controlBox(item,device),label:shownText(item,language)}));
  const warnings=[];
  const mark=(item,kind)=>warnings.push({id:item.id,title:item.label,kind});
  for(const {item,box,label} of rows) {
    if(box.left<0||box.top<0||box.left+box.width>device.width||box.top+box.height>device.height) mark(item,'offscreen');
    if(measure(label,item.size)>item.width-14||item.size*1.25>item.height-4) mark(item,'clipped');
    if(item.kind==='button'&&device.width<800) {
      if(Math.min(box.width,box.height)<44) mark(item,'small');
      if(box.top+box.height<device.height*.32) mark(item,'reach');
    }
  }
  const buttons=rows.filter(({item})=>item.kind==='button');
  for(let i=0;i<buttons.length;i++) for(let j=i+1;j<buttons.length;j++) {
    const first=buttons[i],second=buttons[j],a=first.box,b=second.box;
    const spaceX=Math.max(b.left-a.left-a.width,a.left-b.left-b.width,0);
    const spaceY=Math.max(b.top-a.top-a.height,a.top-b.top-b.height,0);
    if(Math.hypot(spaceX,spaceY)<8) mark(second.item,'close');
  }
  return warnings;
}
