import * as THREE from 'three';
import { EffectComposer } from 'three/addons/postprocessing/EffectComposer.js';
import { RenderPass } from 'three/addons/postprocessing/RenderPass.js';
import { BokehPass } from 'three/addons/postprocessing/BokehPass.js';
import { ShaderPass } from 'three/addons/postprocessing/ShaderPass.js';
import { OutputPass } from 'three/addons/postprocessing/OutputPass.js';
import { BrightnessContrastShader } from 'three/addons/shaders/BrightnessContrastShader.js';
import { terrainHeight } from './scene-terrain.mjs';

export class SceneEffectsView {
  constructor(view) {
    this.view=view;
    this.shadowLayer=new THREE.Group();
    view.scene.add(this.shadowLayer);
  }

  update(book) {
    this.clear();
    const settings=book.effects;
    this.settings=settings;
    if(!settings) return;
    const {view}=this;
    if(settings.fog) view.scene.fog=new THREE.Fog(settings.fogColor,settings.fogNear,settings.fogFar);
    if(settings.contrast||settings.depth) {
      this.composer=new EffectComposer(view.renderer);
      this.picture=new RenderPass(view.scene,view.orbit);
      this.composer.addPass(this.picture);
      if(settings.depth) {
        this.depth=new BokehPass(view.scene,view.orbit,{focus:settings.focus,aperture:settings.blur,maxblur:.018});
        this.composer.addPass(this.depth);
      }
      this.contrast=new ShaderPass(BrightnessContrastShader);
      this.contrast.uniforms.contrast.value=settings.contrast;
      this.composer.addPass(this.contrast);
      this.output=new OutputPass();
      this.composer.addPass(this.output);
      this.resize();
    }
    if(settings.shadows) this.makeShadows(book);
    this.pendingProbe=settings.probe.object;
  }

  resize() {
    this.composer?.setSize(this.view.width,this.view.height);
  }

  makeShadows(book) {
    const source=document.createElement('canvas');
    source.width=source.height=96;
    const ctx=source.getContext('2d'),gradient=ctx.createRadialGradient(48,48,3,48,48,47);
    gradient.addColorStop(0,'rgba(24,16,39,.63)');gradient.addColorStop(.58,'rgba(24,16,39,.31)');gradient.addColorStop(1,'rgba(24,16,39,0)');
    ctx.fillStyle=gradient;ctx.fillRect(0,0,96,96);
    this.shadowTexture=new THREE.CanvasTexture(source);
    this.shadowGeometry=new THREE.PlaneGeometry(1,1);
    const foot=new THREE.Box3();
    const center=new THREE.Vector3(),size=new THREE.Vector3();
    this.shadows=[];
    const candidates=[...this.view.objects.values()].filter(row=>row.visible).slice(0,65);
    for(const mesh of candidates) {
      foot.setFromObject(mesh);foot.getCenter(center);foot.getSize(size);
      const floor=terrainHeight(book.terrain,center.x,center.z)??0;
      const gap=foot.min.y-floor;
      if(gap>2.3||foot.max.y<floor-.04) continue;
      const material=new THREE.MeshBasicMaterial({map:this.shadowTexture,transparent:true,opacity:Math.max(.15,1-Math.max(0,gap)*.38),depthWrite:false,polygonOffset:true,polygonOffsetFactor:-2});
      const shadow=new THREE.Mesh(this.shadowGeometry,material);
      shadow.rotation.x=-Math.PI/2;
      shadow.position.set(center.x,floor+.012,center.z);
      const visibility=Math.max(.4,Math.min(3,this.settings.shadowSize));
      shadow.scale.set(Math.max(.45,size.x*1.7*visibility),Math.max(.45,size.z*1.7*visibility),1);
      this.shadowLayer.add(shadow);
      this.shadows.push({shadow,mesh,start:mesh.position.clone(),base:shadow.position.clone()});
    }
  }

  probe(id) {
    const {view}=this,mesh=view.objects.get(id);
    if(!this.settings||!mesh) return;
    this.clearProbe();
    const renderer=view.renderer;
    this.cubeTarget=new THREE.WebGLCubeRenderTarget(128,{type:THREE.HalfFloatType,generateMipmaps:true,minFilter:THREE.LinearMipmapLinearFilter});
    this.cubeCamera=new THREE.CubeCamera(.08,85,this.cubeTarget);
    new THREE.Box3().setFromObject(mesh).getCenter(this.cubeCamera.position);
    const visible=mesh.visible,helpers=[view.grid,view.selection,view.markers,view.walk?.layer,view.display?.layer,view.terrain?.notes].filter(Boolean)
      .map(row=>[row,row.visible]);
    const fog=view.scene.fog;
    mesh.visible=false;
    for(const [row] of helpers) row.visible=false;
    view.scene.fog=null;
    try {this.cubeCamera.update(renderer,view.scene);}
    finally {
      mesh.visible=visible;
      for(const [row,value] of helpers) row.visible=value;
      view.scene.fog=fog;
    }
    this.probeMaterials=[];
    mesh.traverse(node=>{
      if(!node.isMesh) return;
      const original=node.material,create=base=>{
        const material=base.clone();
        if(material.isMeshStandardMaterial) {
          material.envMap=this.cubeTarget.texture;
          material.envMapIntensity=this.settings.probe.power;
          material.roughness=Math.min(material.roughness||.32,.34);
          material.metalness=Math.max(material.metalness||0,.25);
          material.needsUpdate=true;
        }
        return material;
      };
      node.material=Array.isArray(original)?original.map(create):create(original);
      this.probeMaterials.push({node,original,modified:node.material});
    });
  }

  render(camera,allowPost=true) {
    if(this.pendingProbe) {
      this.probe(this.pendingProbe);
      this.pendingProbe='';
    }
    for(const row of this.shadows||[]) {
      row.shadow.visible=row.mesh.visible;
      row.shadow.position.copy(row.base).addScaledVector(row.mesh.position,1).sub(row.start);
    }
    if(!this.composer||!allowPost) {
      this.view.renderer.render(this.view.scene,camera);
      return;
    }
    this.picture.camera=camera;
    if(this.depth) {
      this.depth.enabled=camera.isPerspectiveCamera;
      this.depth.camera=camera;
    }
    this.composer.render();
  }

  clearProbe() {
    for(const {node,original,modified} of this.probeMaterials||[]) {
      node.material=original;
      for(const material of Array.isArray(modified)?modified:[modified]) material.dispose();
    }
    this.probeMaterials=[];
    this.cubeTarget?.dispose();
    this.cubeTarget=null;
  }

  clear() {
    this.pendingProbe='';
    this.clearProbe();
    this.view.scene.fog=null;
    this.composer?.dispose();this.composer=null;
    this.depth?.dispose();this.depth=null;
    this.contrast?.dispose();this.contrast=null;
    this.output?.dispose();this.output=null;
    for(const shadow of this.shadowLayer.children) shadow.material.dispose();
    this.shadowLayer.clear();
    this.shadowTexture?.dispose();this.shadowTexture=null;
    this.shadowGeometry?.dispose();this.shadowGeometry=null;
    this.shadows=[];
  }

  close() {
    this.clear();
    this.view.scene.remove(this.shadowLayer);
  }
}
