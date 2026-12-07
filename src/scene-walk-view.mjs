import * as THREE from 'three';
import { defaultWalk, pathOnFloor, walkBlocked } from './scene-walk.mjs';
import { terrainHeight, terrainSlope } from './scene-terrain.mjs';

const arrows={ArrowUp:[0,-1],ArrowDown:[0,1],w:[0,-1],z:[0,-1],s:[0,1],a:[-1,0],q:[-1,0],d:[1,0]};
const turns={ArrowLeft:1,ArrowRight:-1};
const radians=degrees=>degrees*Math.PI/180;
const meters=value=>Math.round(value*100)/100;

export class SceneWalkView {
  constructor(view) {
    this.view=view;
    this.canvas=view.canvas;
    this.camera=new THREE.PerspectiveCamera(64,1,.05,650);
    this.layer=new THREE.Group();
    this.marker=new THREE.Mesh(new THREE.CapsuleGeometry(.23,.72,4,8),new THREE.MeshStandardMaterial({color:'#e4b7f4'}));
    this.marker.visible=false;
    this.layer.add(this.marker);
    view.scene.add(this.layer);
    this.config=defaultWalk;
    this.keys=new Set();
    this.position=new THREE.Vector3();
    this.velocity=new THREE.Vector3();
    this.pitch=0;
    this.yaw=0;
    this.boxes=[];
    this.zones=[];
    this.near=new Set();
    this.cameraDistance=0;
    this.playing=false;
    this.cleanup=new AbortController();
    const {signal}=this.cleanup;
    this.canvas.addEventListener('keydown',event=>{
      if(!this.playing||event.altKey||event.metaKey||event.ctrlKey) return;
      const key=event.key.length===1?event.key.toLowerCase():event.key;
      if(key==='Escape') {event.preventDefault();event.stopPropagation();this.stop();return;}
      if(!Object.hasOwn(arrows,key)&&!Object.hasOwn(turns,key)) return;
      event.preventDefault();event.stopPropagation();
      this.keys.add(key);
    },{signal});
    this.canvas.addEventListener('keyup',event=>{
      this.keys.delete(event.key.length===1?event.key.toLowerCase():event.key);
    },{signal});
    this.canvas.addEventListener('blur',()=>this.keys.clear(),{signal});
    this.canvas.addEventListener('pointerdown',event=>{
      if(!this.playing||event.button!==0) return;
      this.drag={x:event.clientX,y:event.clientY};
      this.canvas.setPointerCapture(event.pointerId);
      this.canvas.focus({preventScroll:true});
    },{signal});
    this.canvas.addEventListener('pointermove',event=>{
      if(!this.playing||!this.drag) return;
      const factor=.004*this.config.sensitivity;
      this.yaw-=(event.clientX-this.drag.x)*factor;
      this.pitch=THREE.MathUtils.clamp(this.pitch-(event.clientY-this.drag.y)*factor,-1.2,1.2);
      this.drag={x:event.clientX,y:event.clientY};
    },{signal});
    for(const name of ['pointerup','pointercancel','lostpointercapture']) {
      this.canvas.addEventListener(name,()=>{this.drag=null;},{signal});
    }
  }

  load(book) {
    this.stop();
    this.config=book.walk||defaultWalk;
    this.spawn=book.player;
    this.terrain=book.terrain;
    this.notes=book.notes;
    this.boxes=[];
    this.zones=[];
    this.clearLine('path');
    this.clearLine('trail');
    for(const [id,object] of this.view.objects) {
      if(!object.visible) continue;
      const box=new THREE.Box3().setFromObject(object);
      if(box.isEmpty()) continue;
      const raw={id,box,min:box.min.toArray(),max:box.max.toArray(),object,home:object.position.clone()};
      const trigger=this.config.triggers.find(row=>row.object===id);
      if(trigger) this.zones.push({...raw,message:trigger.message});
      else this.boxes.push(raw);
    }
    this.base=book.player.point[1]-1.65;
    this.position.set(book.player.point[0],this.base,book.player.point[2]);
    this.position.y=terrainHeight(this.terrain,this.position.x,this.position.z)??this.base;
    this.yaw=radians(book.player.angle);
  }

  start(mode,changed) {
    if(!this.spawn) throw new Error('Attends la fin du chargement de la scène.');
    if(!this.playing) {
      this.position.set(this.spawn.point[0],this.base,this.spawn.point[2]);
      this.position.y=terrainHeight(this.terrain,this.position.x,this.position.z)??this.base;
      this.yaw=radians(this.spawn.angle);this.pitch=0;
      this.near.clear();
      this.trigger='';
      this.velocity.set(0,0,0);
    }
    this.playing=true;this.mode=mode;this.changed=changed;
    this.canvas.tabIndex=0;
    this.canvas.focus({preventScroll:true});
    this.changed?.();
  }

  stop() {
    this.keys.clear();
    this.drag=null;
    if(this.recording) this.endTrace();
    this.marker.visible=false;
    if(!this.playing) return;
    this.playing=false;
    for(const row of this.boxes) {
      if(this.config.surfaces?.movable.includes(row.id)) {
        row.object.position.copy(row.home);
        this.setBounds(row);
      }
    }
    this.canvas.removeAttribute('tabindex');
    this.changed?.();
  }

  walk(vector,time) {
    const [side,forward]=vector,max=Math.hypot(side,forward)||1;
    const c=Math.cos(this.yaw),s=Math.sin(this.yaw),rate=this.config.speed*time/max;
    let x=(side*c+forward*s)*rate,z=(forward*c-side*s)*rate;
    const surface=this.config.surfaces;
    if(surface&&time>0) {
      const {x:px,z:pz}=this.position;
      const slope=terrainSlope(this.terrain,px,pz);
      const isSlope=terrainHeight(this.terrain,px,pz)!==null&&slope>surface.slide;
      const friction=isSlope?surface.slope:surface.flat,match=1-Math.exp(-friction*time*13);
      this.velocity.x+=(x/time-this.velocity.x)*match;
      this.velocity.z+=(z/time-this.velocity.z)*match;
      if(isSlope&&friction<1) {
        const height=terrainHeight(this.terrain,px,pz);
        const gradient=(x,z)=>terrainHeight(this.terrain,x,z)??height;
        const fx=gradient(px+.15,pz)-gradient(px-.15,pz),fz=gradient(px,pz+.15)-gradient(px,pz-.15);
        this.velocity.x-=fx/.3*surface.gravity*(1-friction)*time;
        this.velocity.z-=fz/.3*surface.gravity*(1-friction)*time;
      }
      x=THREE.MathUtils.clamp(this.velocity.x,-this.config.speed*1.6,this.config.speed*1.6)*time;
      z=THREE.MathUtils.clamp(this.velocity.z,-this.config.speed*1.6,this.config.speed*1.6)*time;
    }
    const old=this.position.clone(),steps=Math.max(1,Math.ceil(Math.hypot(x,z)/(this.config.radius*.45)));
    for(let i=0;i<steps;i++) {
      this.moveAxis(x/steps,0);
      this.moveAxis(0,z/steps);
      const floor=terrainHeight(this.terrain,this.position.x,this.position.z)??this.base;
      if(surface&&this.position.y>floor) {
        this.velocity.y-=surface.gravity*time/steps;
        this.position.y=Math.max(floor,this.position.y+this.velocity.y*time/steps);
      } else {
        this.position.y=floor;
        this.velocity.y=0;
      }
      this.checkZones();
    }
    if(this.recording&&old.distanceTo(this.position)>.0001) this.sample();
  }

  setBounds(row) {
    row.box.setFromObject(row.object);
    row.min=row.box.min.toArray();row.max=row.box.max.toArray();
  }

  moveAxis(dx,dz) {
    if(!dx&&!dz) return;
    const x=this.position.x+dx,z=this.position.z+dz,base=this.position.y;
    const surface=this.config.surfaces;
    const collisions=surface?.movable.length?this.boxes.filter(row=>walkBlocked([row],x,z,this.config.radius,base,this.config.eye)):[];
    if(collisions.length===1&&surface.movable.includes(collisions[0].id)) {
      const row=collisions[0],object=row.object,home=object.position.clone();
      object.position.x+=dx*surface.push;object.position.z+=dz*surface.push;
      const floor=terrainHeight(this.terrain,object.position.x,object.position.z);
      if(floor!==null) object.position.y+=floor-(terrainHeight(this.terrain,home.x,home.z)??this.base);
      this.setBounds(row);
      if(this.boxes.some(other=>other!==row&&other.max[1]>this.base+.11&&row.box.intersectsBox(other.box))) {
        object.position.copy(home);this.setBounds(row);
      }
    }
    if(!walkBlocked(this.boxes,x,z,this.config.radius,base,this.config.eye)) this.position.set(x,base,z);
  }

  checkZones() {
    const near=new Set(),eye=this.position.clone().add(new THREE.Vector3(0,this.config.eye/2,0));
    for(const zone of this.zones) {
      if(!zone.box.containsPoint(eye)) continue;
      near.add(zone.id);
      if(!this.near.has(zone.id)) this.trigger=zone.message;
    }
    this.near=near;
  }

  tick(seconds,aspect) {
    if(!this.playing) return;
    let x=0,z=0;
    for(const key of this.keys) {
      if(Object.hasOwn(turns,key)) this.yaw+=turns[key]*seconds*1.6*this.config.sensitivity;
      if(Object.hasOwn(arrows,key)) {x+=arrows[key][0];z+=arrows[key][1];}
    }
    if(x||z||this.config.surfaces) this.walk([x,z],seconds);
    const eye=this.position.clone().add(new THREE.Vector3(0,this.config.eye,0));
    this.camera.aspect=aspect;
    this.camera.updateProjectionMatrix();
    this.camera.rotation.set(this.pitch,this.yaw,0,'YXZ');
    this.camera.position.copy(eye);
    const back=new THREE.Vector3(0,0,1).applyEuler(this.camera.rotation);
    this.cameraDistance=0;
    if(this.mode==='third') {
      const ray=new THREE.Ray(eye,back),hit=new THREE.Vector3();
      let free=this.config.distance;
      for(const row of this.boxes) {
        if(ray.intersectBox(row.box,hit)) free=Math.min(free,Math.max(.18,hit.distanceTo(eye)-.22));
      }
      this.cameraDistance=free;
      this.camera.position.addScaledVector(back,free);
    }
    this.marker.visible=this.mode==='third'&&this.cameraDistance>.55;
    this.marker.position.copy(this.position).y+=this.config.eye*.36;
    const now=performance.now();
    if(!this.updated||now-this.updated>170) {this.updated=now;this.changed?.();}
  }

  gaze() {
    const eye=this.position.clone().add(new THREE.Vector3(0,this.config.eye,0));
    const forward=new THREE.Vector3(0,0,-1).applyEuler(new THREE.Euler(this.pitch,this.yaw,0,'YXZ'));
    const marks=this.notes.map(note=>{
      const delta=new THREE.Vector3().fromArray(note.point).add(new THREE.Vector3(0,.35,0)).sub(eye);
      const distance=delta.length(),direction=delta.normalize(),degrees=THREE.MathUtils.radToDeg(forward.angleTo(direction));
      const ray=new THREE.Ray(eye,direction),hit=new THREE.Vector3();
      const blocked=this.boxes.some(row=>ray.intersectBox(row.box,hit)&&eye.distanceTo(hit)<distance-.1);
      return {body:note.body,degrees:Math.round(degrees),distance:meters(distance),blocked};
    });
    return marks.sort((a,b)=>a.degrees-b.degrees).slice(0,4);
  }

  navigate(x,z) {
    const start=[this.position.x,this.position.z],target=[x,z];
    const args={base:this.position.y,height:this.config.eye,radius:this.config.radius,terrain:this.terrain};
    const path=pathOnFloor(this.boxes,start,target,args);
    const easy=path.length?pathOnFloor(this.boxes,start,target,{...args,radius:Math.max(this.config.radius,this.config.comfort)}):[];
    this.line('path',path.map(([px,pz])=>[px,(terrainHeight(this.terrain,px,pz)??this.base)+.065,pz]),'#84dfba');
    return {path,easy};
  }

  record() {
    this.trace=[];
    this.recording=true;
    this.recordedAt=performance.now();
    this.sample(true);
  }

  sample(force=false) {
    const trace=this.trace,last=trace.at(-1),point=this.position.toArray().map(meters),ms=Math.round(performance.now()-this.recordedAt);
    if(force||(!last||ms-last.ms>=90)&&trace.length<3000) trace.push({point,yaw:meters(THREE.MathUtils.radToDeg(this.yaw)),ms});
    if(trace.length>=3000) this.recording=false;
  }

  endTrace() {
    this.recording=false;
    if(this.trace?.length) {
      this.sample(true);
      this.line('trail',this.trace.map(row=>[row.point[0],row.point[1]+.045,row.point[2]]),'#edb7ff');
    }
    return this.trace||[];
  }

  clearLine(name) {
    const line=this[name+'Line'];
    if(!line) return;
    line.geometry.dispose();line.material.dispose();
    this.layer.remove(line);
    this[name+'Line']=null;
  }

  line(name,points,color) {
    this.clearLine(name);
    if(points.length<2) return;
    const geometry=new THREE.BufferGeometry().setFromPoints(points.map(point=>new THREE.Vector3().fromArray(point)));
    const line=new THREE.Line(geometry,new THREE.LineBasicMaterial({color}));
    this[name+'Line']=line;this.layer.add(line);
  }

  close() {
    this.stop();this.cleanup.abort();
    this.clearLine('path');this.clearLine('trail');
    this.marker.geometry.dispose();this.marker.material.dispose();
    this.view.scene.remove(this.layer);
  }
}
