const number=(value,fallback,min,max)=>{
  const n=Number(value??fallback);
  if(!Number.isFinite(n)||n<min||n>max) throw new Error('Choisis une valeur entre '+min+' et '+max+'.');
  return n;
};
export const defaultEffects={contrast:0,depth:false,focus:7,blur:.015,fog:false,fogNear:4,fogFar:45,fogColor:'#6f638b',shadows:false,shadowSize:1,
  probe:Object.freeze({object:'',power:1})};

export function sceneEffects(value,objects) {
  const {probe}=value;
  const near=number(value.fogNear,4,0,180);
  const object=objects.some(row=>row.id===probe?.object)?probe.object:'';
  return {contrast:number(value.contrast,0,-.7,.7),depth:value.depth===true,focus:number(value.focus,7,.2,180),
    blur:number(value.blur,.015,.001,.12),fog:value.fog===true,fogNear:near,fogFar:number(value.fogFar,45,near+.01,240),
    fogColor:typeof value.fogColor==='string'&&/^#[a-f0-9]{6}$/i.test(value.fogColor)?value.fogColor:'#6f638b',
    shadows:value.shadows===true,shadowSize:number(value.shadowSize,1,.4,3),
    probe:{object,power:number(probe?.power,1,.2,3)}};
}
