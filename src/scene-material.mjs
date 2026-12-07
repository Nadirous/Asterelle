export const patternTypes={plain:'Couleur',grid:'Quadrillage',grain:'Grain fin',stripes:'Bandes',atlas:'Image de l’atlas'};
export const maskTypes={none:'Aucun',fade:'Dégradé vertical',frame:'Bords adoucis'};
const color=(value,fallback)=>typeof value==='string'&&/^#[a-f0-9]{6}$/i.test(value)?value:fallback;
const text=(value,length)=>typeof value==='string'?value.trim().slice(0,length):'';
const number=(value,fallback,min,max)=>{
  const n=Number(value??fallback);
  if(!Number.isFinite(n)||n<min||n>max) throw new Error('Choisis une valeur entre '+min+' et '+max+'.');
  return n;
};
export const emptyMaterials=()=>({nodes:[],links:{},atlas:null});

export function materialNode(value,atlas) {
  const name=text(value.name,72),id=text(value.id,72);
  if(!name||!id) throw new Error('Donne un nom au matériau.');
  const pattern=Object.hasOwn(patternTypes,value.pattern)?value.pattern:'plain';
  const mask=Object.hasOwn(maskTypes,value.mask)?value.mask:'none';
  const region=pattern==='atlas'?atlas?.regions.find(row=>row.id===value.region):null;
  if(pattern==='atlas'&&!region) throw new Error('Choisis une image dans l’atlas.');
  return {id,name,color:color(value.color,'#d7c8ec'),accent:color(value.accent,'#6b527d'),pattern,mask,
    roughness:number(value.roughness,.72,.05,1),metalness:number(value.metalness,.1,0,1),region:region?.id||''};
}

export function sceneMaterials(value,objects) {
  const rows=value.nodes??[];
  if(!Array.isArray(rows)||rows.length>30) throw new Error('Une scène peut contenir jusqu’à 30 matériaux réutilisables.');
  let atlas=null;
  if(value.atlas) {
    const input=value.atlas;
    if(!Array.isArray(input.regions)||input.regions.length<1||input.regions.length>12||
      typeof input.data!=='string'||input.data.length>2_500_000||!/^data:image\/png;base64,iVBORw0KGgo[a-z0-9+/]+={0,2}$/i.test(input.data)) {
      throw new Error('L’atlas doit contenir jusqu’à douze images et peser moins de 1,8 Mo.');
    }
    const width=number(input.width,0,32,1040),height=number(input.height,0,32,1040);
    atlas={data:input.data,width,height,regions:input.regions.map(row=>{
      const id=text(row.id,64),name=text(row.name,90);
      if(!id||!name) throw new Error('Une image de l’atlas perd son identifiant ou son nom.');
      const x=number(row.x,0,0,width-1),y=number(row.y,0,0,height-1);
      return {id,name,x,y,width:number(row.width,0,1,width-x),height:number(row.height,0,1,height-y)};
    })};
    if(new Set(atlas.regions.map(row=>row.id)).size!==atlas.regions.length) throw new Error('Deux images de l’atlas partagent le même identifiant.');
  }
  const nodes=rows.map(row=>materialNode(row,atlas));
  if(new Set(nodes.map(row=>row.id)).size!==nodes.length) throw new Error('Deux matériaux partagent le même identifiant.');
  const links=Object.fromEntries(objects.flatMap(object=>nodes.some(row=>row.id===value.links?.[object.id])?
    [[object.id,value.links[object.id]]]:[]));
  return {nodes,links,atlas};
}
