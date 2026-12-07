export const particleTypes={off:'Désactivé',dust:'Poussière au pas',spark:'Étincelles à un endroit',trail:'Traînée derrière le personnage'};
export const transitionTypes={off:'Instantanée',fade:'Fondu',wipe:'Volet horizontal'};

export function levelEffects(fields,level) {
  function number(key,fallback,min,max) {
    const n=fields[key]===undefined?fallback:Number(fields[key]);
    if(fields[key]===''||!Number.isInteger(n)||n<min||n>max) throw new Error('Choisis une valeur entre '+min+' et '+max+'.');
    return n;
  }
  const particle=Object.hasOwn(particleTypes,fields.particle)?fields.particle:'off';
  const transition=Object.hasOwn(transitionTypes,fields.transition)?fields.transition:'off';
  const color=typeof fields.color==='string'&&/^#[a-f0-9]{6}$/i.test(fields.color)?fields.color:'#ffdc95';
  return {particle,transition,color,cell:number('cell',0,0,level.width*level.height-1),
    intensity:number('intensity',8,2,24),duration:number('duration',380,80,1500)};
}
