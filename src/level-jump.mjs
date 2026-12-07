export const jumpDefaults={height:24,rise:265,fall:230,buffer:120};
export const jumpFields={
  height:{label:'Hauteur du saut (px)',min:4,max:48},
  rise:{label:'Temps de montée (ms)',min:80,max:900},
  fall:{label:'Temps de descente (ms)',min:80,max:900},
  buffer:{label:'Marge d’anticipation (ms)',min:0,max:300},
};

export function levelJump(value) {
  return Object.fromEntries(Object.entries(jumpFields).map(([field,{label,min,max}])=>{
    const count=value[field]===undefined?jumpDefaults[field]:Number(value[field]);
    if(value[field]===''||!Number.isInteger(count)||count<min||count>max) throw new Error(label+' · entre '+min+' et '+max+'.');
    return [field,count];
  }));
}
