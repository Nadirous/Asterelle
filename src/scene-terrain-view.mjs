import * as THREE from 'three';
import { meshGrid, terrainHeight, terrainPoint, terrainSlope, vegetationPoints } from './scene-terrain.mjs';

function groundTexture(kind) {
  const panel=document.createElement('canvas');
  panel.width=panel.height=64;
  const ctx=panel.getContext('2d');
  ctx.fillStyle=kind==='grass'?'#d1d1d1':'#b4b4b4';ctx.fillRect(0,0,64,64);
  for(let i=0;i<145;i++) {
    const x=(i*17+i*i*3)%64,y=(i*29+Math.floor(i*i/3))%64;
    const alpha=.10+(i%6)*.05;
    ctx.fillStyle=i%2?'rgba(255,255,255,'+alpha+')':'rgba(0,0,0,'+alpha+')';
    if(kind==='grass') ctx.fillRect(x,y,1+i%3,2+i%4);
    else {
      ctx.beginPath();ctx.ellipse(x,y,3+i%4,1+i%3,.12*i,0,Math.PI*2);ctx.fill();
    }
  }
  const texture=new THREE.CanvasTexture(panel);
  texture.wrapS=texture.wrapT=THREE.RepeatWrapping;
  texture.colorSpace=THREE.SRGBColorSpace;
  return texture;
}

function groundMesh(data,colors) {
  const points=[],uv=[],flat=[],steep=[];
  for(let row=0;row<meshGrid;row++) for(let col=0;col<meshGrid;col++) {
    const {x,z}=terrainPoint(data,col,row);
    const y=data.base+data.heights[row*meshGrid+col];
    points.push(x,y,z);uv.push(col/3,row/3);
  }
  for(let row=0;row<meshGrid-1;row++) for(let col=0;col<meshGrid-1;col++) {
    const a=row*meshGrid+col,b=a+1,c=a+meshGrid,d=c+1;
    const {x,z}=terrainPoint(data,col+.5,row+.5);
    const triangles=terrainSlope(data,x,z)>=data.angle?steep:flat;
    triangles.push(a,c,b,b,c,d);
  }
  const geo=new THREE.BufferGeometry();
  geo.setAttribute('position',new THREE.Float32BufferAttribute(points,3));
  geo.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));
  geo.setIndex([...flat,...steep]);geo.computeVertexNormals();
  if(flat.length) geo.addGroup(0,flat.length,0);
  if(steep.length) geo.addGroup(flat.length,steep.length,1);
  const mesh=new THREE.Mesh(geo,[
    new THREE.MeshStandardMaterial({name:'Surface plate',color:colors.grass,map:groundTexture('grass'),roughness:.95}),
    new THREE.MeshStandardMaterial({name:'Pente rocheuse',color:colors.stone,map:groundTexture('stone'),roughness:.85}),
  ]);
  mesh.name='Relief';
  return mesh;
}

function routeMesh(terrain,route) {
  const paths=new THREE.CurvePath();
  const v=point=>new THREE.Vector3(point.x,0,point.z);
  const tangent=angle=>new THREE.Vector3(Math.cos(THREE.MathUtils.degToRad(angle)),0,Math.sin(THREE.MathUtils.degToRad(angle)));
  for(let i=0;i<route.points.length-1;i++) {
    const a=route.points[i],b=route.points[i+1],start=v(a),stop=v(b),magnitude=start.distanceTo(stop)/3;
    paths.add(new THREE.CubicBezierCurve3(start,start.clone().addScaledVector(tangent(a.angle),magnitude),
      stop.clone().addScaledVector(tangent(b.angle),-magnitude),stop));
  }
  const count=Math.max(16,route.points.length*15),positions=[],indices=[];
  for(let i=0;i<=count;i++) {
    const at=i/count,center=paths.getPoint(at),side=paths.getTangent(Math.min(.99999,at)).normalize().cross(new THREE.Vector3(0,1,0));
    for(const dir of [-1,1]) {
      const offset=center.clone().addScaledVector(side,dir*route.width/2);
      const y=terrainHeight(terrain,offset.x,offset.z)??terrain.base;
      positions.push(offset.x,y+.12,offset.z);
    }
    if(i<count) indices.push(2*i,2*i+1,2*i+2,2*i+2,2*i+1,2*i+3);
  }
  const geometry=new THREE.BufferGeometry();
  geometry.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  geometry.setIndex(indices);geometry.computeVertexNormals();
  const mesh=new THREE.Mesh(geometry,new THREE.MeshStandardMaterial({color:'#dbc3a7',roughness:1,side:THREE.DoubleSide}));
  mesh.name=route.name;
  return mesh;
}

function trees(terrain,shade) {
  const locations=vegetationPoints(terrain);
  if(!locations.length) return [];
  const shrub=terrain.plant.type==='shrub';
  const leaves=shrub?new THREE.IcosahedronGeometry(.55,0):new THREE.ConeGeometry(.54,1.3,6);
  const top=new THREE.InstancedMesh(leaves,new THREE.MeshStandardMaterial({color:shade,roughness:.89}),locations.length);
  const stem=shrub?null:new THREE.InstancedMesh(new THREE.CylinderGeometry(.065,.11,.68,5),
    new THREE.MeshStandardMaterial({color:'#644f4c',roughness:1}),locations.length);
  top.name=shrub?'Buissons':'Sapins';
  if(stem) stem.name='Troncs';
  const object=new THREE.Object3D();
  for(const [index,row] of locations.entries()) {
    object.scale.setScalar(row.scale);object.rotation.y=row.turn;
    object.position.set(row.x,row.y+.33*row.scale,row.z);object.updateMatrix();stem?.setMatrixAt(index,object.matrix);
    object.position.y=row.y+(shrub?.58:1.04)*row.scale;object.updateMatrix();top.setMatrixAt(index,object.matrix);
  }
  return stem?[top,stem]:[top];
}

export class SceneTerrainView {
  constructor(scene,marker) {
    this.scene=scene;this.marker=marker;
    this.land=new THREE.Group();
    this.land.name='Terrain et chemins';
    this.notes=new THREE.Group();
    scene.add(this.land,this.notes);
  }

  update(terrain,objects) {
    this.clear();
    if(!terrain) return;
    const variant=terrain.seasons[terrain.season],colors=variant||terrain;
    if(variant) for(const id of variant.hide) {const object=objects.get(id);if(object) object.visible=false;}
    this.land.add(groundMesh(terrain,colors));
    this.land.add(...trees(terrain,variant?.plant||'#517b55'));
    for(const route of terrain.routes) this.land.add(routeMesh(terrain,route));
    for(const row of terrain.markers) {
      const mark=this.marker(row.name);
      mark.position.set(row.x,(terrainHeight(terrain,row.x,row.z)??terrain.base)+.52,row.z);
      this.notes.add(mark);
    }
  }

  clear() {
    this.land.traverse(row=>{
      row.geometry?.dispose();
      for(const material of Array.isArray(row.material)?row.material:row.material?[row.material]:[]) {
        material.map?.dispose();material.dispose();
      }
    });
    this.land.clear();
    for(const note of this.notes.children) {note.material.map.dispose();note.material.dispose();}
    this.notes.clear();
  }

  close() {
    this.clear();
    this.scene.remove(this.land,this.notes);
  }
}
