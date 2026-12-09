import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { GLTFExporter } from 'three/addons/exporters/GLTFExporter.js';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';
import { clone as cloneRig } from 'three/addons/utils/SkeletonUtils.js';
import { importModel } from './game-scene.mjs';
import { availableParts, buildSceneRig, retainPart } from './scene-rig-view.mjs';
import { SceneWalkView } from './scene-walk-view.mjs';
import { SceneTerrainView } from './scene-terrain-view.mjs';
import { SceneDisplayView } from './scene-display-view.mjs';

const origin=new THREE.Vector3();
const radians=THREE.MathUtils.degToRad;
const axes={front:[0,0,1],top:[0,1,0],side:[1,0,0]};
const tones={box:()=>new THREE.BoxGeometry(),sphere:()=>new THREE.SphereGeometry(.5,24,16),
  column:sides=>new THREE.CylinderGeometry(.5,.5,1,sides),ramp:()=>{
    const shape=new THREE.Shape().moveTo(-.5,-.5).lineTo(.5,-.5).lineTo(.5,.5).closePath();
    return new THREE.ExtrudeGeometry(shape,{depth:1,bevelEnabled:false}).translate(0,0,-.5);
  }};

const manager=new THREE.LoadingManager();
manager.setURLModifier(uri=>{
  if(!/^(?:blob|data):/.test(uri)) throw new Error('Ce modèle dépend d’un fichier externe. Exporte-le en GLB.');
  return uri;
});
const loader=new GLTFLoader(manager);

export async function makeMesh(form) {
  if(form.shape==='model') {
    const bytes=Uint8Array.from(atob(form.data),char=>char.charCodeAt(0));
    importModel(bytes,form.format);
    const gltf=await loader.parseAsync(bytes.buffer,'');
    gltf.scene.animations=gltf.animations;
    return gltf.scene;
  }
  return new THREE.Mesh(tones[form.shape](form.sides),new THREE.MeshStandardMaterial({color:form.color,roughness:.72}));
}

function textures(material) {
  return Object.values(material).filter(value=>value?.isTexture);
}
function visitMeshes(group,callback) {
  group.traverse(mesh=>{
    if(!mesh.isMesh) return;
    callback(mesh,Array.isArray(mesh.material)?mesh.material:[mesh.material]);
  });
}
function dispose(root) {
  const buffers=new Set(),mats=new Set(),maps=new Set();
  visitMeshes(root,(mesh,materials)=>{
    buffers.add(mesh.geometry);
    for(const material of materials) {
      mats.add(material);
      textures(material).forEach(texture=>maps.add(texture));
    }
  });
  for(const entry of [...buffers,...mats,...maps]) entry.dispose();
}

function geometryBytes(geometry) {
  const attributes=[geometry.index,...Object.values(geometry.attributes),...Object.values(geometry.morphAttributes).flat()].filter(Boolean);
  return new Set(attributes.map(item=>item.isInterleavedBufferAttribute?item.data.array:item.array));
}

function matchingGeometry(a,b) {
  const keys=Object.keys(a.attributes).sort();
  if(Object.keys(b.attributes).length!==keys.length||keys.some(key=>!Object.hasOwn(b.attributes,key))||
    a.index?.count!==b.index?.count) return false;
  const arrays=geometry=>[geometry.index,...keys.map(key=>geometry.attributes[key])].filter(Boolean);
  const other=arrays(b);
  return arrays(a).every((attribute,index)=>{
    const candidate=other[index];
    if(attribute.count!==candidate.count||attribute.itemSize!==candidate.itemSize||attribute.normalized!==candidate.normalized) return false;
    for(let i=0;i<attribute.count;i++) for(let c=0;c<attribute.itemSize;c++){
      if(attribute.getComponent(i,c)!==candidate.getComponent(i,c)) return false;
    }
    return true;
  });
}

function meshHash(geometry) {
  let sum=2166136261;
  for(const array of geometryBytes(geometry)) {
    const bytes=new Uint8Array(array.buffer,array.byteOffset,array.byteLength);
    for(const byte of bytes) sum=Math.imul(sum^byte,16777619);
  }
  return sum>>>0;
}

export function sceneStats(models) {
  let triangles=0,bytes=0;
  const geometries=new Map(),maps=new Set(),buffers=new Set();
  for(const [name,root] of models) visitMeshes(root,(mesh,materials)=>{
    const {geometry}=mesh;
    triangles+=Math.floor((geometry.index?.count??geometry.getAttribute('position')?.count??0)/3);
    if(!geometries.has(geometry)) geometries.set(geometry,name);
    for(const material of materials) textures(material).forEach(texture=>maps.add(texture));
  });
  const signatures=new Map(),copies=[];
  for(const [geometry,name] of geometries) {
    for(const buffer of geometryBytes(geometry)) buffers.add(buffer);
    const hash=meshHash(geometry),group=signatures.get(hash)||[];
    const dupe=group.find(item=>matchingGeometry(item.geometry,geometry));
    if(dupe) copies.push([dupe.name,name]);
    else signatures.set(hash,[...group,{geometry,name}]);
  }
  for(const buffer of buffers) bytes+=buffer.byteLength;
  for(const texture of maps) {
    const {width=0,height=0}=texture.image||{};
    bytes+=Math.ceil(width*height*4*(texture.generateMipmaps?4/3:1));
  }
  return {triangles,bytes,copies};
}

export function exportMeshes(objects,binary=true) {
  const animations=objects.length===1?objects[0].animations:[];
  return new GLTFExporter().parseAsync(objects,{binary,animations,onlyVisible:false,includeCustomExtensions:false});
}

function placeMesh(object,form,row) {
  if(form.shape!=='model') object.scale.fromArray(form.dimensions);
  object.scale.multiplyScalar(row.scale);
  object.position.fromArray(row.point);
  object.rotation.y=radians(row.angle);
  object.name=row.name;
  object.userData={...object.userData,requirement:row.requirement,assumption:row.assumption};
  return object;
}

export async function exportEngineScene(book,{bakeTransforms=false}={}) {
  const scene=new THREE.Scene(),objects=new Map(),assets=new Map();
  let terrain,baked;
  try {
    for(const form of book.forms) assets.set(form.id,await makeMesh(form));
    for(const row of book.objects) {
      const form=book.forms.find(item=>item.id===row.form),mesh=cloneRig(assets.get(row.form));
      const placed=placeMesh(row.part===undefined?mesh:retainPart(mesh,row.part),form,row);
      objects.set(row.id,placed);scene.add(placed);
    }
    if(book.terrain) {
      terrain=new SceneTerrainView(scene,()=>new THREE.Sprite(new THREE.SpriteMaterial({map:new THREE.Texture()})));
      terrain.update({...book.terrain,markers:[]},objects);
    }
    const root=new THREE.Group();root.name='Scène Asterelle';
    for(const object of [...scene.children]) if(object.visible&&object!==terrain?.notes) root.add(object);
    if(bakeTransforms) {
      baked=new THREE.Group();baked.name=root.name;
      root.updateMatrixWorld(true);
      root.traverseVisible(mesh=>{
        if(!mesh.isMesh) return;
        const instance=new THREE.Matrix4();
        const geometries=Array.from({length:mesh.isInstancedMesh?mesh.count:1},(_,index)=>{
          if(mesh.isInstancedMesh) mesh.getMatrixAt(index,instance);
          return mesh.geometry.clone().applyMatrix4(mesh.matrixWorld.clone().multiply(instance));
        });
        const geometry=geometries.length===1?geometries[0]:mergeGeometries(geometries,false);
        if(geometries.length>1) for(const item of geometries) item.dispose();
        if(!geometry) throw new Error('Un maillage instancié est incompatible avec l’export Unreal.');
        const copy=new THREE.Mesh(geometry,mesh.material);
        copy.name=mesh.name||mesh.parent?.name||'Maillage';
        baked.add(copy);
      });
    }
    return new Uint8Array(await exportMeshes([baked||root]));
  } finally {
    baked?.traverse(mesh=>mesh.geometry?.dispose());
    terrain?.clear();
    for(const asset of assets.values()) dispose(asset);
  }
}

function markerSprite(body) {
  const canvas=document.createElement('canvas');
  canvas.width=512;
  canvas.height=96;
  const ctx=canvas.getContext('2d');
  ctx.fillStyle='#24203e';
  ctx.beginPath();ctx.roundRect(2,2,508,92,22);ctx.fill();
  ctx.strokeStyle='#cbb5ff';ctx.lineWidth=4;ctx.stroke();
  ctx.fillStyle='#faf7ff';ctx.font='600 30px system-ui';
  ctx.textAlign='center';ctx.textBaseline='middle';
  ctx.fillText(body.length>52?body.slice(0,51)+'…':body,256,47,476);
  const map=new THREE.CanvasTexture(canvas);
  map.colorSpace=THREE.SRGBColorSpace;
  const marker=new THREE.Sprite(new THREE.SpriteMaterial({map,depthTest:true}));
  marker.scale.set(2.6,.49,1);
  return marker;
}

function extremePoint(root,normal) {
  let score=-Infinity,point=null;
  const candidate=new THREE.Vector3();
  visitMeshes(root,mesh=>{
    const values=mesh.geometry.attributes.position;
    for(let i=0;i<values.count;i++) {
      candidate.fromBufferAttribute(values,i).applyMatrix4(mesh.matrixWorld);
      const projection=candidate.dot(normal);
      if(projection>score){score=projection;point=candidate.clone();}
    }
  });
  return point;
}

export class SceneViewport {
  constructor(canvas,{walk=false}={}) {
    const context=canvas.getContext('webgl2',{alpha:false,antialias:true,preserveDrawingBuffer:true});
    if(!context) throw new Error('WebGL 2 indisponible.');
    this.canvas=canvas;
    this.scene=new THREE.Scene();
    this.models=new THREE.Group();
    this.rigLayer=new THREE.Group();
    this.markers=new THREE.Group();
    this.grid=new THREE.GridHelper(40,40,0x8977a7,0x484058);
    this.grid.position.y=-.002;
    this.fill=new THREE.HemisphereLight('#fffaff','#514367');
    this.sun=new THREE.DirectionalLight();
    this.scene.add(this.models,this.rigLayer,this.markers,this.grid,this.fill,this.sun);
    this.orbit=new THREE.PerspectiveCamera(45,1,.05,650);
    this.orbit.position.set(7,5,8);
    this.controls=new OrbitControls(this.orbit,canvas);
    this.controls.enableDamping=true;
    this.controls.target.set(0,1,0);
    this.ortho=new THREE.OrthographicCamera(-6,6,6,-6,.05,700);
    this.player=new THREE.PerspectiveCamera(65,1,.05,650);
    this.thumbCamera=new THREE.PerspectiveCamera(42,1.5,.02,850);
    this.mode='orbit';
    this.zoom=1;
    this.cache=new Map();
    this.objects=new Map();
    this.bounds=new THREE.Box3();
    this.selection=new THREE.Box3Helper(this.bounds,0xe8c5ff);
    this.selection.visible=false;
    this.scene.add(this.selection);
    this.plane=new THREE.Plane(new THREE.Vector3(-1,0,0),0);
    this.renderer=new THREE.WebGLRenderer({canvas,context});
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio||1,2));
    this.renderer.outputColorSpace=THREE.SRGBColorSpace;
    if(walk) {
      this.walk=new SceneWalkView(this);
      this.terrain=new SceneTerrainView(this.scene,markerSprite);
      this.display=new SceneDisplayView(this.scene);
    }
    this.renderer.setAnimationLoop(time=>this.draw(time));
    this.onResize=new ResizeObserver(()=>this.resize());
    this.onResize.observe(canvas);
    this.resize();
  }

  resize() {
    this.width=Math.max(1,this.canvas.clientWidth);
    this.height=Math.max(1,this.canvas.clientHeight);
    this.renderer.setSize(this.width,this.height,false);
    this.effects?.resize();
  }

  async load(book) {
    const epoch=Symbol();
    this.epoch=epoch;
    const pool=new Map();
    try {
      const Effects=book.effects&&this.terrain?(await import('./scene-effects-view.mjs')).SceneEffectsView:null;
      const Materials=book.materials&&this.terrain?(await import('./scene-material-view.mjs')).SceneMaterialView:null;
      let atlasImage=null;
      if(Materials&&book.materials.atlas) {
        atlasImage=new Image();
        atlasImage.src=book.materials.atlas.data;
        await atlasImage.decode();
      }
      if(this.epoch!==epoch) return null;
      for(const form of book.forms) {
        const key=JSON.stringify(form);
        let mesh=this.cache.get(key);
        if(!mesh) mesh=await makeMesh(form);
        pool.set(key,mesh);
        if(this.epoch!==epoch) return null;
      }
      this.models.clear();
      this.effects?.clear();
      this.materials?.clear();
      this.clearRig();
      this.mixer?.stopAllAction();
      this.mixer=null;
      this.modelAction=null;
      this.objects.clear();
      for(const row of book.objects) {
        const form=book.forms.find(item=>item.id===row.form);
        const source=cloneRig(pool.get(JSON.stringify(form)));
        const object=placeMesh(row.part===undefined?source:retainPart(source,row.part),form,row);
        this.models.add(object);
        this.objects.set(row.id,object);
      }
      for(const [key,mesh] of this.cache) if(!pool.has(key)) dispose(mesh);
      this.cache=pool;
      this.marks(book.notes);
      this.light(book.lights.find(item=>item.id===book.light));
      this.pose(book.player);
      this.terrain?.update(book.terrain,this.objects);
      this.walk?.load(book);
      if(Materials&&!this.materials) this.materials=new Materials();
      this.materials?.update(book,this.objects,atlasImage);
      this.display?.update(book,this.objects);
      if(Effects&&!this.effects) this.effects=new Effects(this);
      this.effects?.update(book);
      return sceneStats(book.objects.map(row=>[row.name,this.objects.get(row.id)]));
    } finally {
      if(this.cache!==pool) for(const [key,mesh] of pool) if(this.cache.get(key)!==mesh) dispose(mesh);
    }
  }

  marks(notes) {
    this.clearMarkers();
    for(const note of notes) {
      const sprite=markerSprite(note.body);
      sprite.position.fromArray(note.point).y+=.38;
      this.markers.add(sprite);
    }
  }
  clearMarkers() {
    for(const marker of this.markers.children) {marker.material.map.dispose();marker.material.dispose();}
    this.markers.clear();
  }

  light(preset) {
    this.scene.background=new THREE.Color(preset.sky);
    this.sun.color.set(preset.color);
    this.sun.intensity=preset.power;
    this.fill.intensity=preset.fill;
    const azimuth=radians(preset.azimuth),height=radians(preset.height);
    this.sun.position.set(Math.sin(azimuth)*Math.cos(height),Math.sin(height),Math.cos(azimuth)*Math.cos(height)).multiplyScalar(15);
  }

  pose(player) {
    this.player.position.fromArray(player.point);
    this.player.rotation.set(0,radians(player.angle),0,'YXZ');
  }

  frame(id) {
    const box=new THREE.Box3().setFromObject(this.objects.get(id)||this.models);
    if(!id&&this.terrain?.land.children.length) box.expandByObject(this.terrain.land);
    const center=box.isEmpty()?origin:box.getCenter(new THREE.Vector3());
    const size=box.isEmpty()?7:Math.max(3,box.getSize(new THREE.Vector3()).length());
    this.controls.target.copy(center);
    this.orbit.position.copy(center).add(new THREE.Vector3(.9,.65,1).multiplyScalar(size));
    this.zoom=size*.62;
    this.controls.update();
  }

  select(id) {
    const object=this.objects.get(id);
    this.selection.visible=!!object;
    if(object) this.bounds.setFromObject(object);
  }

  cut(axis,limit) {
    this.plane.normal.set(axis==='x'?-1:0,axis==='y'?-1:0,axis==='z'?-1:0);
    this.plane.constant=limit;
    this.renderer.clippingPlanes=axis?[this.plane]:[];
  }

  draw(time=performance.now()) {
    if(this.disposed||this.canvas.hidden||!this.canvas.isConnected) return;
    let step=0;
    if(this.lastFrame!==undefined) {
      step=Math.max(0,Math.min(.2,(time-this.lastFrame)/1000));
      this.mixer?.update(step);
      this.motionMixer?.update(step);
    }
    this.lastFrame=time;
    const {width,height,renderer}=this;
    const aspect=width/height;
    if(this.walk?.playing) {
      this.walk.tick(step,aspect);
      const selected=this.selection.visible;
      this.selection.visible=false;
      this.grid.visible=false;
      this.controls.enabled=false;
      renderer.setScissorTest(false);
      renderer.setViewport(0,0,width,height);
      this.display?.apply(this.walk.camera,!!this.motionMixer);
      this.renderScene(this.walk.camera);
      this.selection.visible=selected;
      return;
    }
    if(this.mode==='orbit'&&this.spin) this.controls.rotateLeft(.012);
    this.controls.enabled=['orbit','dual'].includes(this.mode);
    this.controls.update();
    this.orbit.aspect=aspect;
    this.orbit.updateProjectionMatrix();
    this.player.aspect=aspect;
    this.player.updateProjectionMatrix();
    let camera=this.orbit;
    if(this.mode==='player') camera=this.player;
    if(Object.hasOwn(axes,this.mode)) {
      camera=this.ortho;
      camera.left=-this.zoom*aspect;camera.right=this.zoom*aspect;
      camera.top=this.zoom;camera.bottom=-this.zoom;
      camera.up.set(0,this.mode==='top'?0:1,this.mode==='top'?-1:0);
      camera.position.fromArray(axes[this.mode]).multiplyScalar(250).add(this.controls.target);
      camera.lookAt(this.controls.target);
      camera.updateProjectionMatrix();
    }
    this.grid.visible=this.mode!=='player';
    renderer.setScissorTest(false);
    renderer.setViewport(0,0,width,height);
    if(this.mode!=='dual') {
      const selected=this.selection.visible;
      if(this.mode==='player') this.selection.visible=false;
      this.display?.apply(camera,!!this.motionMixer);
      this.renderScene(camera);
      this.selection.visible=selected;
      return;
    }
    const half=Math.floor(width/2);
    renderer.setScissorTest(true);
    this.orbit.aspect=half/height;this.orbit.updateProjectionMatrix();
    renderer.setViewport(0,0,half,height);renderer.setScissor(0,0,half,height);
    this.display?.apply(this.orbit,!!this.motionMixer);
    this.renderScene(this.orbit,false);
    this.grid.visible=false;
    const selected=this.selection.visible;
    this.selection.visible=false;
    this.player.aspect=(width-half-2)/height;this.player.updateProjectionMatrix();
    renderer.setViewport(half+2,0,width-half-2,height);renderer.setScissor(half+2,0,width-half-2,height);
    this.display?.apply(this.player,!!this.motionMixer);
    this.renderScene(this.player,false);
    this.selection.visible=selected;
    renderer.setScissorTest(false);
  }

  renderScene(camera,post=true) {
    if(this.effects) this.effects.render(camera,post);
    else this.renderer.render(this.scene,camera);
  }

  export(ids,binary) {
    return exportMeshes(ids.map(id=>this.objects.get(id)).filter(Boolean).map(object=>{
      const copy=cloneRig(object);
      copy.visible=true;
      return copy;
    }),binary);
  }

  measure(id) {
    const object=this.objects.get(id);
    if(!object) return [];
    return new THREE.Box3().setFromObject(object).getSize(new THREE.Vector3()).toArray();
  }

  snap(id,targetId,side,kind) {
    const object=this.objects.get(id),target=this.objects.get(targetId);
    if(!object||!target||object===target||!/^[+-][xyz]$/.test(side)) throw new Error('Choisis un autre objet de la scène.');
    const axis=side[1],sign=side.startsWith('+')?1:-1;
    object.updateMatrixWorld(true);target.updateMatrixWorld(true);
    const dest=new THREE.Box3().setFromObject(target),bounds=new THREE.Box3().setFromObject(object);
    if(dest.isEmpty()||bounds.isEmpty()) throw new Error('Une des formes ne contient aucun maillage.');
    let delta;
    if(kind==='vertex') {
      const facing=new THREE.Vector3(1,.7,.5),reverse=facing.clone();
      facing[axis]=sign*2;
      reverse[axis]=-sign*2;
      delta=extremePoint(target,facing).sub(extremePoint(object,reverse));
    } else {
      delta=dest.getCenter(new THREE.Vector3()).sub(bounds.getCenter(new THREE.Vector3()));
      delta[axis]=sign>0?dest.max[axis]-bounds.min[axis]:dest.min[axis]-bounds.max[axis];
    }
    return object.position.clone().add(delta).toArray();
  }

  animations(id) {
    return this.objects.get(id)?.animations||[];
  }

  animate(id,index,speed=1,interactive=false) {
    this.mixer?.stopAllAction();
    const object=this.objects.get(id),clip=object?.animations[index];
    if(!clip) return;
    this.mixer=new THREE.AnimationMixer(object);
    this.mixer.timeScale=speed;
    this.modelAction=this.mixer.clipAction(clip);
    if(interactive) {
      this.modelAction.clampWhenFinished=true;
      this.modelAction.setLoop(THREE.LoopOnce,1);
      this.modelAction.play().paused=true;
      this.mixer.update(0);
    } else this.modelAction.play();
  }

  triggerModel() {this.modelAction?.reset().play();}

  clearRig() {
    this.motionMixer?.stopAllAction();
    this.motionMixer=null;
    this.motionAction=null;
    this.motionClip=null;
    this.rigLayer.clear();
    this.models.visible=true;
  }

  rigParts(id) {const object=this.objects.get(id);return object?availableParts(object):[];}

  rigSetup(motion,clip) {
    if(this.motionClip===clip) return;
    this.clearRig();
    if(!clip?.keys.length) return;
    this.display?.restore();
    const {root}=buildSceneRig(this.objects,motion,clip);
    const animation=root.animations[0];
    if(!animation) return;
    this.rigLayer.add(root);
    this.motionClip=clip;
    this.models.visible=false;
    this.selection.visible=false;
    this.motionMixer=new THREE.AnimationMixer(root);
    this.motionAction=this.motionMixer.clipAction(animation);
    this.motionAction.play();
    this.motionMixer.timeScale=0;
  }

  rigSeek(motion,clip,time) {
    this.rigSetup(motion,clip);
    if(!this.motionAction) return 0;
    this.motionAction.time=Math.min(clip.duration,Math.max(0,time));
    this.motionMixer.update(0);
    return this.motionAction.time;
  }

  rigPlay(motion,clip,speed) {
    this.rigSetup(motion,clip);
    if(!this.motionMixer) return;
    if(speed&&this.motionAction.time>=clip.duration) this.rigSeek(motion,clip,0);
    this.motionMixer.timeScale=speed;
    return this.motionAction.time;
  }

  exportRig(motion,clip) {
    const {root}=buildSceneRig(this.objects,motion,clip);
    return exportMeshes([root],true);
  }

  thumbnail(id) {
    const object=this.objects.get(id);
    if(!object) return '';
    const box=new THREE.Box3().setFromObject(object);
    if(box.isEmpty()) return '';
    const center=box.getCenter(new THREE.Vector3()),size=Math.max(.12,box.getSize(new THREE.Vector3()).length());
    const camera=this.thumbCamera,renderer=this.renderer;
    camera.position.copy(center).add(new THREE.Vector3(.73,.63,.94).multiplyScalar(size));
    camera.lookAt(center);
    const original=this.models.visible;
    this.models.visible=true;
    const helpers=[this.markers,this.grid,this.selection,this.rigLayer];
    if(this.terrain) helpers.push(this.terrain.land,this.terrain.notes,this.walk.layer,this.display.layer);
    if(this.effects) helpers.push(this.effects.shadowLayer);
    const shown=[...this.models.children,...helpers].map(node=>[node,node.visible]);
    for(const [node] of shown) node.visible=node===object;
    const clipping=renderer.clippingPlanes;
    renderer.clippingPlanes=[];
    renderer.setScissorTest(false);
    renderer.setSize(240,160,false);
    renderer.setViewport(0,0,240,160);
    try {
      renderer.render(this.scene,camera);
      return this.canvas.toDataURL('image/png');
    } finally {
      for(const [node,visible] of shown) node.visible=visible;
      this.models.visible=original;
      renderer.clippingPlanes=clipping;
      this.resize();
      this.draw();
    }
  }
  close() {
    this.walk?.close();
    this.terrain?.close();
    this.display?.close();
    this.effects?.close();
    this.materials?.clear();
    this.disposed=true;
    this.epoch=null;
    this.renderer.setAnimationLoop(null);
    this.renderer.dispose();
    this.controls.dispose();
    this.onResize.disconnect();
    this.mixer?.stopAllAction();
    this.clearRig();
    this.clearMarkers();
    this.selection.geometry.dispose();this.selection.material.dispose();
    this.grid.geometry.dispose();this.grid.material.dispose();
    for(const value of this.cache.values()) dispose(value);
    this.cache.clear();
  }
}
