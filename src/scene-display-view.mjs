import * as THREE from 'three';
import { clone as cloneRig } from 'three/addons/utils/SkeletonUtils.js';

export class SceneDisplayView {
  constructor(scene) {
    this.scene=scene;
    this.layer=new THREE.Group();
    scene.add(this.layer);
    this.frustum=new THREE.Frustum();
    this.matrix=new THREE.Matrix4();
    this.center=new THREE.Vector3();
  }

  update(book,objects) {
    this.layer.clear();
    this.config=book.display;
    this.objects=objects;
    this.original=new Map([...objects].map(([id,node])=>[id,node.visible]));
    this.bounds=new Map([...objects].map(([id,node])=>[id,{box:new THREE.Box3().setFromObject(node),at:node.position.clone()}]));
    this.catalog=new Map();
    this.sources=new Set();
    if(!this.config) return;
    for(const row of this.config.rows) {
      const main=objects.get(row.main),low=objects.get(row.low);
      if(!main||!low) continue;
      const clone=cloneRig(low);
      clone.visible=false;
      this.layer.add(clone);
      this.catalog.set(row.main,{...row,clone});
      if(row.hideSource&&!this.config.rows.some(next=>next.main===row.low)) this.sources.add(row.low);
    }
  }

  apply(camera,rig=false) {
    if(!this.config) return;
    this.layer.visible=!rig;
    if(rig) return;
    camera.updateMatrixWorld();
    this.frustum.setFromProjectionMatrix(this.matrix.multiplyMatrices(camera.projectionMatrix,camera.matrixWorldInverse));
    let on=0,off=0,low=0;
    for(const [id,object] of this.objects) {
      const setting=this.catalog.get(id);
      if(!this.original.get(id)||this.sources.has(id)) {
        object.visible=false;
        if(setting) setting.clone.visible=false;
        continue;
      }
      const {box,at}=this.bounds.get(id);
      if(!at.equals(object.position)) {box.setFromObject(object);at.copy(object.position);}
      box.getCenter(this.center);
      const visible=!this.config.cull||this.frustum.intersectsBox(box);
      const simplified=!!setting&&visible&&this.center.distanceTo(camera.position)>=setting.distance;
      object.visible=visible&&!simplified;
      if(setting) {
        const {clone}=setting;
        clone.position.copy(object.position);
        clone.quaternion.copy(object.quaternion);
        clone.visible=simplified;
      }
      if(visible) on++;else off++;
      if(simplified) low++;
    }
    const previous=this.stats;
    this.stats={on,off,low};
    if(!previous||previous.on!==on||previous.off!==off||previous.low!==low) this.changed?.(this.stats);
  }

  restore() {
    if(!this.config) return;
    for(const [id,object] of this.objects) object.visible=this.original.get(id);
    this.layer.visible=false;
  }

  close() {
    this.layer.clear();this.scene.remove(this.layer);
  }
}
