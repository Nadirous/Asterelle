export const rotationAxes={free:'Rotation libre',x:'Autour de X',y:'Autour de Y',z:'Autour de Z'};
export const maxJoints=40;
export const maxClips=24;
export const maxKeys=180;

const clean=(value,length=72)=>typeof value==='string'?value.trim().slice(0,length):'';
const finite=(value,min,max,label)=>{
  const n=Number(value);
  if(value==null||value===''||!Number.isFinite(n)||n<min||n>max) throw new Error('Choisis '+label+' entre '+min+' et '+max+'.');
  return n;
};
const triple=(value,min,max,label)=>[0,1,2].map(index=>finite(value?.[index],min,max,label));

export const freshMotion=()=>({joints:[],clips:[]});

export function jointFields(fields) {
  const name=clean(fields.name,60);
  if(!name) throw new Error('Donne un nom à l’articulation.');
  const axis=Object.hasOwn(rotationAxes,fields.axis)?fields.axis:'free';
  const low=finite(fields.low??-90,-180,0,'un angle minimum');
  const high=finite(fields.high??90,0,180,'un angle maximum');
  return {id:clean(fields.id),name,object:clean(fields.object),parent:clean(fields.parent),
    pivot:triple(fields.pivot,-300,300,'une coordonnée'),axis,low,high};
}

export function clipFields(fields) {
  const name=clean(fields.name,70);
  if(!name) throw new Error('Donne un nom à cette animation.');
  if(!Array.isArray(fields.keys)||fields.keys.length>maxKeys) throw new Error('Cette animation accepte au plus '+maxKeys+' poses.');
  const duration=Math.round(finite(fields.duration,.1,60,'une durée')*1000)/1000;
  const keys=fields.keys.map(row=>keyFields(row,duration)).sort((a,b)=>a.time-b.time||a.joint.localeCompare(b.joint));
  if(new Set(keys.map(key=>key.joint+'@'+key.time)).size!==keys.length) throw new Error('Il y a déjà une pose pour cette articulation à cette seconde.');
  return {id:clean(fields.id),name,duration,keys};
}

export function keyFields(fields,duration) {
  return {joint:clean(fields.joint),time:Math.round(finite(fields.time,0,duration,'un temps')*1000)/1000,
    rotation:triple(fields.rotation,-180,180,'un angle')};
}

export function rigMotion(settings,objects) {
  if(!settings||!Array.isArray(settings.joints)||!Array.isArray(settings.clips)||
    settings.joints.length>maxJoints||settings.clips.length>maxClips) throw new Error('Animation 3D invalide.');
  const joints=settings.joints.map(jointFields),clips=settings.clips.map(clipFields);
  const objectIds=new Set(objects.map(item=>item.id)),byId=new Map(joints.map(joint=>[joint.id,joint]));
  if(joints.some(joint=>!joint.id||!objectIds.has(joint.object))||byId.size!==joints.length||
    new Set(joints.map(joint=>joint.object)).size!==joints.length||new Set(joints.map(joint=>joint.name.toLocaleLowerCase('fr'))).size!==joints.length||
    clips.some(clip=>!clip.id)||new Set(clips.map(clip=>clip.id)).size!==clips.length) {
    throw new Error('Chaque articulation doit avoir un nom unique et une pièce différente.');
  }
  for(const joint of joints) {
    const branch=new Set([joint.id]);
    let parent=joint.parent;
    while(parent) {
      if(branch.has(parent)||!byId.has(parent)) throw new Error('Une articulation ne peut pas dépendre d’elle-même.');
      branch.add(parent);
      parent=byId.get(parent).parent;
    }
  }
  if(clips.some(clip=>clip.keys.some(key=>!byId.has(key.joint)))) throw new Error('Une pose référence une articulation manquante.');
  return {joints,clips};
}

export function removeJoint(motion,id) {
  const joint=motion.joints.find(item=>item.id===id);
  if(!joint) return motion;
  return {joints:motion.joints.filter(item=>item.id!==id).map(item=>item.parent===id?{...item,parent:joint.parent}:item),
    clips:motion.clips.map(clip=>({...clip,keys:clip.keys.filter(key=>key.joint!==id)}))};
}

export function posesFor(clip,joint) {
  const keys=clip.keys.filter(key=>key.joint===joint.id).map(key=>({
    time:key.time,rotation:joint.axis==='free'?key.rotation:key.rotation.map((value,index)=>
      'xyz'[index]===joint.axis?Math.min(joint.high,Math.max(joint.low,value)):0),
  }));
  if(keys.length&&keys[0].time>0) keys.unshift({time:0,rotation:[0,0,0]});
  return keys;
}

export function shareMotion(motion,clip) {
  const used=new Set(clip.keys.map(key=>key.joint));
  const parts=new Map(motion.joints.map(joint=>[joint.id,joint]));
  for(const id of [...used]) {
    let parent=parts.get(id).parent;
    while(parent) {used.add(parent);parent=parts.get(parent).parent;}
  }
  return {version:1,rig:motion.joints.filter(joint=>used.has(joint.id)).map(joint=>({
    name:joint.name,parent:parts.get(joint.parent)?.name||'',axis:joint.axis,
  })),clip:{name:clip.name,duration:clip.duration,keys:clip.keys.map(key=>({
    time:key.time,rotation:key.rotation,joint:parts.get(key.joint).name,
  }))}};
}

export function receiveMotion(data,motion,makeId) {
  if(motion.clips.length>=maxClips) throw new Error('Cette scène contient déjà '+maxClips+' animations.');
  if(data?.version!==1||!Array.isArray(data.rig)||data.rig.length>maxJoints||!Array.isArray(data.clip?.keys)||
    data.clip.keys.length>maxKeys||!data.clip.keys.length) throw new Error('Le fichier d’animation n’est pas reconnu.');
  const byName=new Map(motion.joints.map(joint=>[joint.name,joint]));
  const names=new Map(motion.joints.map(joint=>[joint.id,joint.name]));
  const expected=new Map(data.rig.map(item=>[item.name,item]));
  if(expected.size!==data.rig.length||data.rig.some(row=>{
    const current=byName.get(row.name);
    return !current||(names.get(current.parent)||'')!==row.parent||current.axis!==row.axis;
  })||data.clip.keys.some(key=>!expected.has(key?.joint))) {
    throw new Error('Les noms, les axes et les liens des articulations doivent correspondre à cette animation.');
  }
  const label=clean(data.clip.name,70);
  let name=label,index=1;
  while(motion.clips.some(clip=>clip.name===name)) {
    const tail=' · '+(++index);
    name=label.slice(0,70-tail.length)+tail;
  }
  const clip=clipFields({...data.clip,name,id:makeId(),keys:data.clip.keys.map(key=>({...key,joint:byName.get(key.joint).id}))});
  return {...motion,clips:[...motion.clips,clip]};
}
