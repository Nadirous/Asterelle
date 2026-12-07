import { AnimationClip, Euler, Group, MathUtils, Quaternion, QuaternionKeyframeTrack } from 'three';
import { clone } from 'three/addons/utils/SkeletonUtils.js';
import { posesFor } from './scene-motion.mjs';

export function availableParts(root) {
  const parts=[];
  let skinned=false;
  function walk(node,path) {
    if(node.isSkinnedMesh) skinned=true;
    if(node.isMesh) parts.push({path,name:node.name||'Pièce '+(parts.length+1)});
    node.children.forEach((child,index)=>walk(child,[...path,index]));
  }
  walk(root,[]);
  return skinned?[]:parts;
}

export function retainPart(root,path) {
  let node=root;
  for(const index of path) {
    const child=node.children[index];
    if(!child) throw new Error('Une pièce importée a disparu du modèle.');
    for(const entry of [...node.children]) if(entry!==child) node.remove(entry);
    node=child;
  }
  if(!node.isMesh) throw new Error('Le chemin de cette pièce ne désigne plus un maillage.');
  node.clear();
  root.animations=[];
  return root;
}

export function buildSceneRig(objects,motion,clip) {
  const root=new Group();
  root.name='Asterelle_Armature';
  const pivots=new Map();
  const byObject=new Map(motion.joints.map(joint=>[joint.object,joint]));
  const joints=new Map(motion.joints.map(joint=>[joint.id,joint]));
  const taken=new Set();
  for(const object of objects.values()) object.traverse(node=>taken.add(node.name));
  let index=0;
  for(const joint of motion.joints) {
    const node=new Group();
    do {node.name='Articulation_'+(++index);} while(taken.has(node.name));
    node.userData.label=joint.name;
    pivots.set(joint.id,node);
  }
  for(const joint of motion.joints) {
    const node=pivots.get(joint.id),parent=pivots.get(joint.parent);
    const origin=joints.get(joint.parent)?.pivot||[0,0,0];
    node.position.fromArray(joint.pivot.map((value,index)=>value-origin[index]));
    (parent||root).add(node);
  }
  for(const [id,object] of objects) {
    const mesh=clone(object);
    mesh.animations=[];
    const joint=byObject.get(id);
    if(joint) {
      mesh.position.x-=joint.pivot[0];mesh.position.y-=joint.pivot[1];mesh.position.z-=joint.pivot[2];
      pivots.get(joint.id).add(mesh);
    } else root.add(mesh);
  }
  const tracks=[];
  const euler=new Euler(),quaternion=new Quaternion();
  for(const joint of motion.joints) {
    const poses=posesFor(clip,joint);
    if(!poses.length) continue;
    const values=poses.flatMap(pose=>quaternion.setFromEuler(euler.set(...pose.rotation.map(MathUtils.degToRad))).toArray());
    tracks.push(new QuaternionKeyframeTrack(pivots.get(joint.id).name+'.quaternion',poses.map(pose=>pose.time),values));
  }
  root.animations=tracks.length?[new AnimationClip(clip.name,clip.duration,tracks)]:[];
  return {root,pivots};
}
