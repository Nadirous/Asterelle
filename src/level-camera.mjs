export function levelCamera(value,level) {
  function dimension(key,fallback,min,max) {
    const n=value[key]===undefined?fallback:Number(value[key]);
    if(!Number.isInteger(n)||n<min||n>max) throw new Error('Choisis un cadre et une zone neutre compris dans les limites du niveau.');
    return n;
  }
  const left=dimension('left',1,1,level.width),top=dimension('top',1,1,level.height);
  const right=dimension('right',level.width,left,level.width),bottom=dimension('bottom',level.height,top,level.height);
  const width=dimension('width',right-left+1,1,right-left+1),height=dimension('height',bottom-top+1,1,bottom-top+1);
  return {left,top,right,bottom,width,height,
    neutralWidth:dimension('neutralWidth',1,1,width),neutralHeight:dimension('neutralHeight',1,1,height)};
}
