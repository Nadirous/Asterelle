import * as T from 'three';
import { folderOf,titleOf } from './model.mjs';

export const palettes = {
  Spectrum:['#88d5b9','#89a9ff','#ba94fb','#efba89','#ed91b6','#b3dcf9'],
  Mono:['#e4e6f5','#bbc1d3','#aeb6c5','#f5eee7','#cac8d8','#9ea2b6'],
  Aurora:['#66f3ce','#77e8a4','#7e9ef6','#b9f08f','#bea6fb','#7df0f4'],
  Gold:['#f5d399','#e59a62','#f0b968','#f8e0ae','#dc977a','#e9c27c'],
  Ice:['#8bd9ec','#9cbfff','#c8bcff','#e1eaff','#91a3e3','#a0e9fa'],
  Velours:['#a7d6ba','#aebcf4','#d6a5e1','#efb486','#f094b0','#ead1ad'],
};
const layouts = [
  [-4.6,2.1,0.4,1.08,-0.25],
  [3.7,2.55,-0.2,0.88,0.35],
  [0.85,-0.15,0.6,1.48,-0.35],
  [-3.6,-2.25,0.1,0.84,0.24],
  [4.5,-2.3,-0.5,0.8,0.38],
];
const origin = new T.Vector3();
const vec = (x,y,z=0)=>new T.Vector3(x,y,z);
const smooth = value => value*value*(3-2*value);

function seed(value) {
  let hash = 2166136261;
  for (const char of value) hash = Math.imul(hash^char.charCodeAt(0),16777619);
  return hash>>>0;
}
function rng(value) {
  let state = seed(value);
  return () => {
    state = Math.imul(state,1664525)+1013904223>>>0;
    return state/4294967296;
  };
}

export function collections(notes) {
  const preferred = ['Études','Alternance','Création','Montage','Journal'];
  const groups = new Map();
  for (const note of notes) {
    const name=folderOf(note.path);
    if (!groups.has(name)) groups.set(name,[]);
    groups.get(name).push(note);
  }
  return [...groups].sort(([a],[b])=>{
    const rank = name => preferred.includes(name) ? preferred.indexOf(name) : preferred.length;
    return rank(a)-rank(b)||a.localeCompare(b,'fr');
  }).map(([name,notes],i)=>({name,notes,index:i}));
}

function points(count,depth = false) {
  const geometry = new T.BufferGeometry();
  geometry.setAttribute('position',new T.BufferAttribute(new Float32Array(count*3),3));
  geometry.setAttribute('shade',new T.BufferAttribute(new Float32Array(count*3),3));
  geometry.setAttribute('radius',new T.BufferAttribute(new Float32Array(count),1));
  geometry.setAttribute('strength',new T.BufferAttribute(new Float32Array(count),1));
  const material = new T.ShaderMaterial({
    transparent:true,depthTest:depth,depthWrite:false,blending:T.AdditiveBlending,
    uniforms:{ratio:{value:1}},
    vertexShader:`
      attribute vec3 shade;
      attribute float radius;
      attribute float strength;
      varying vec3 hue;
      varying float glow;
      uniform float ratio;
      void main(){
        hue=shade; glow=strength;
        vec4 mv=modelViewMatrix*vec4(position,1.0);
        gl_Position=projectionMatrix*mv;
        gl_PointSize=clamp(radius*ratio*19.0/max(8.0,-mv.z),1.0,95.0);
      }`,
    fragmentShader:`
      varying vec3 hue;
      varying float glow;
      void main(){
        vec2 p=gl_PointCoord*2.0-1.0;
        float d=length(p);
        if(d>1.0) discard;
        float soft=exp(-d*d*5.0)*smoothstep(1.0,.62,d);
        float core=exp(-d*d*120.0);
        float cross=(exp(-abs(p.x)*48.0)+exp(-abs(p.y)*48.0))*exp(-d*6.0)*.20;
        gl_FragColor=vec4(mix(hue,vec3(1.0),core*.83),glow*(soft*.36+core*.85+cross));
      }`,
  });
  const result = new T.Points(geometry,material);
  result.frustumCulled=false;
  return result;
}

function put(point,i,position,shade,radius,strength) {
  const a=point.geometry.attributes;
  a.position.setXYZ(i,position.x,position.y,position.z);
  a.shade.setXYZ(i,shade.r,shade.g,shade.b);
  a.radius.setX(i,radius);
  a.strength.setX(i,strength);
}

function ring(rx,ry,rotation,alpha) {
  const positions = [];
  for(let i=0;i<180;i++) {
    const a=2*Math.PI*i/180;
    const x=Math.cos(a)*rx, y=Math.sin(a)*ry;
    positions.push(vec(x*Math.cos(rotation)-y*Math.sin(rotation),x*Math.sin(rotation)+y*Math.cos(rotation),-1.6));
  }
  return new T.LineLoop(new T.BufferGeometry().setFromPoints(positions),new T.LineBasicMaterial({color:'#9196bf',opacity:alpha,transparent:true,depthWrite:false}));
}

function clusterLocation(i,total) {
  if (total<=5) return layouts[i];
  const angle=i*Math.PI*2/total+0.9;
  return [5.4*Math.cos(angle),3.1*Math.sin(angle),Math.sin(i)*1.6,Math.max(0.39,4.2/total),angle];
}

function brainPosition(i,total,random,scale = 1) {
  const regions=[2.6,1.35,.04,3.8,5.08];
  const center=total===5 ? regions[i] : i*2*Math.PI/Math.max(1,total)+.3;
  const angle=center+(random()-.5)*(total<6?1.59:7.8/total)*Math.min(scale,1);
  const surface=scale<.3 ? .82 : .28+.72*Math.sqrt(random());
  const groove=1+.040*Math.sin(13*angle+surface*14)+.026*Math.cos(23*angle-surface*9);
  const x=4.30*Math.cos(angle)*surface*groove;
  const y=2.53*Math.sin(angle)*surface*groove+.17- Math.max(0,x)*.10;
  const hemisphere=random()<.5 ? -1 : 1;
  const z=hemisphere*(.11+1.79*Math.sqrt(Math.max(0,1-surface*surface)))*(.71+random()*.29);
  return vec(x,y,z);
}

export class Atlas {
  constructor(canvas,labels,open,stat=()=>{}) {
    this.canvas=canvas;
    this.labels=labels;
    this.onOpen=open;
    this.onStat=stat;
    this.scene=new T.Scene();
    this.scene.background=new T.Color('#080910');
    this.camera=new T.PerspectiveCamera(38,1,.1,95);
    this.camera.position.z=19;
    this.renderer = new T.WebGLRenderer({canvas,antialias:true,alpha:false,powerPreference:'default'});
    this.cameraGroup=new T.Group();
    this.scene.add(this.cameraGroup);
    this.world=new T.Group();
    this.cameraGroup.add(this.world);
    this.ambient=new T.Group();
    this.scene.add(this.ambient);
    this.makeAmbient();
    this.records=[];
    this.clusterLabels=[];
    this.cloud=[];
    this.edgeRows=[];
    this.selected=null;
    this.filter='';
    this.mode='space';
    this.mix=0;
    this.rotation={x:0,y:0};
    this.pan={x:0,y:0};
    this.zoom=1;
    this.frame=0;
    this.replay=0;
    this.rate=0;
    this.visible=true;
    this.power=false;
    this.active=true;
    this.last=0;
    this.fpsTime=performance.now();
    this.fpsFrames=0;
    this.projected=[];
    this.resizeObserver=new ResizeObserver(()=>this.resize());
    if (canvas.isConnected) this.resizeObserver.observe(canvas);
    this.resize();
    this.pointerControls();
    this.animate=now=>this.tick(now);
    this.raf=requestAnimationFrame(this.animate);
  }

  makeAmbient() {
    const random=rng('Fond Asterelle');
    const ambient=points(1300);
    for(let i=0;i<1300;i++) {
      const color=new T.Color(i%7===0?'#697fc5':i%11===0?'#c899b2':'#9fa9c8');
      put(ambient,i,vec((random()-.5)*44,(random()-.5)*30,-7-random()*13),color,0.9+random()*3.8,.12+random()*.48);
    }
    ambient.renderOrder=0;
    this.ambient.add(ambient);
    const guides = [
      ring(6.6,3.8,-.25,.25),ring(8.1,4.4,-.23,.16),ring(9.9,5.15,-.20,.12),ring(4.5,2.8,-.2,.11),
      ring(8.7,2.85,.29,.12),
    ];
    this.ambient.add(...guides);
    const axis=new T.BufferGeometry().setFromPoints([vec(-14,0,-1.7),vec(14,0,-1.7),vec(0,-8,-1.7),vec(0,8,-1.7)]);
    this.ambient.add(new T.LineSegments(axis,new T.LineBasicMaterial({color:'#9b9fb9',transparent:true,opacity:.08})));
  }

  configure(notes,index,theme) {
    this.world.traverse(node=>{node.geometry?.dispose(); node.material?.dispose();});
    this.world.clear();
    this.graphState=null;
    this.records=[];
    this.cloud=[];
    this.edgeRows=[];
    this.clusterLabels=[];
    const groups=collections(notes);
    const palette=palettes[theme]||palettes.Spectrum;
    const hazeCount=Math.min(18000,groups.length*1600);
    const dust=points(hazeCount);
    const stars=points(notes.length,true);
    this.dust=dust;
    this.stars=stars;
    this.world.add(dust,stars);
    dust.renderOrder=1;
    stars.renderOrder=5;
    const nodes=new Map();
    const available=Math.max(1,Math.floor(hazeCount/Math.max(1,groups.length)));
    let particle=0;
    for (const cluster of groups) {
      const {name,index:i}=cluster;
      const [cx,cy,cz,scale,tilt]=clusterLocation(i,groups.length);
      const center=vec(cx,cy,cz);
      const hue=new T.Color(palette[i%palette.length]);
      const random=rng(name);
      const color=palette[i%palette.length];
      this.clusterLabels.push({name,color,center,brain:brainPosition(i,groups.length,rng(name+'label'),.2)});
      for (let k=0;k<available && particle<hazeCount;k++,particle++) {
        const radius=(.06+1.84*Math.pow(random(),1.72))*scale;
        const angle=(k%3)*Math.PI*2/3+radius/scale*2.08+(random()-.5)*(1.55-radius/scale*.35);
        const x=Math.cos(angle)*radius*1.35;
        const y=Math.sin(angle)*radius*.71+(random()-.5)*.24*scale;
        const p=vec(cx+x*Math.cos(tilt)-y*Math.sin(tilt),cy+x*Math.sin(tilt)+y*Math.cos(tilt),cz+(random()-.5)*.83);
        const b=brainPosition(i,groups.length,random,.76);
        const speck=random();
        const strength=(speck<.69?.38:speck<.92?.29:.57)*(1-radius/(scale*3.1));
        const size=speck<.69 ? 2+random()*2.2 : speck<.92 ? 9+random()*15 : 5+random()*5;
        put(dust,particle,p,hue,size,strength);
        this.cloud.push({cluster:i,name,position:p,brain:b,strength});
      }
      cluster.notes.forEach((note,k)=>{
        const local=rng(note.path);
        const a=k*2.399963;
        const r=(.23+1.40*Math.sqrt((k+.4)/cluster.notes.length))*scale;
        const x=r*Math.cos(a)*1.32, y=r*Math.sin(a)*.70;
        const p=vec(cx+x*Math.cos(tilt)-y*Math.sin(tilt),cy+x*Math.sin(tilt)+y*Math.cos(tilt),cz+(local()-.5)*.8);
        const strength=.8;
        const row={note,name,index:this.records.length,color,position:p,brain:brainPosition(i,groups.length,local),at:p.clone(),strength};
        this.records.push(row);
        nodes.set(note.path,row);
        put(stars,row.index,p,hue,k%4===0 ? 20 : 13,strength);
      });
    }
    const edgeGeometry=new T.BufferGeometry();
    this.edgeRows=index.edges.flatMap(([a,b])=>nodes.has(a)&&nodes.has(b)?[[nodes.get(a),nodes.get(b)]]:[]);
    edgeGeometry.setAttribute('position',new T.BufferAttribute(new Float32Array(this.edgeRows.length*8*6),3));
    edgeGeometry.setAttribute('color',new T.BufferAttribute(new Float32Array(this.edgeRows.length*8*6),3));
    this.edges=new T.LineSegments(edgeGeometry,new T.LineBasicMaterial({vertexColors:true,transparent:true,opacity:.49,depthWrite:false,blending:T.AdditiveBlending}));
    this.edges.frustumCulled=false;
    this.edges.renderOrder=3;
    this.world.add(this.edges);
    const timeline=[...this.records].sort((a,b)=>a.note.created-b.note.created || a.note.path.localeCompare(b.note.path,'fr'));
    timeline.forEach((item,i)=>{ item.order=i; });
    if (this.labels) this.labels.replaceChildren(...this.clusterLabels.map(cluster=>{
      const label=document.createElement('span');
      label.className='map-label';
      label.style.setProperty('--cluster',cluster.color);
      label.textContent=cluster.name;
      cluster.element=label;
      return label;
    }));
    this.resize();
    this.dirty=true;
  }

  resize() {
    const width=this.canvas.clientWidth||this.canvas.width;
    const height=this.canvas.clientHeight||this.canvas.height;
    if (!width || !height) return;
    this.setSize(width,height,Math.min(globalThis.devicePixelRatio || 1,1.65));
  }

  setSize(width,height,ratio=1) {
    this.width=width;
    this.height=height;
    this.renderer.setPixelRatio(ratio);
    this.renderer.setSize(width,height,false);
    this.camera.aspect=width/height;
    this.baseDistance=19*Math.max(1,1.20/this.camera.aspect);
    this.camera.updateProjectionMatrix();
    this.scene.traverse(node=>{if(node.material?.uniforms?.ratio) node.material.uniforms.ratio.value=ratio;});
    this.dirty=true;
  }

  pointerControls() {
    if (!this.canvas.isConnected) return;
    const canvas=this.canvas;
    canvas.addEventListener('pointerdown',event=>{
      if(event.button!==0 && event.button!==2) return;
      this.drag={x:event.clientX,y:event.clientY,moved:false,pan:event.shiftKey||event.button===2};
      canvas.setPointerCapture(event.pointerId);
    });
    canvas.addEventListener('pointermove',event=>{
      if(!this.drag) {
        const nearest=this.pick(event);
        canvas.style.cursor=nearest?'pointer':'grab';
        canvas.title=nearest ? titleOf(nearest.note.path) : '';
        return;
      }
      const dx=event.clientX-this.drag.x, dy=event.clientY-this.drag.y;
      if(Math.abs(dx)+Math.abs(dy)>2) this.drag.moved=true;
      if(this.drag.pan) { this.pan.x+=dx*.025/this.zoom; this.pan.y-=dy*.025/this.zoom; }
      else { this.rotation.y+=dx*.005; this.rotation.x+=dy*.005; }
      this.drag.x=event.clientX;
      this.drag.y=event.clientY;
      this.dirty=true;
    });
    canvas.addEventListener('pointerup',event=>{
      if(this.drag && !this.drag.moved && event.button===0) {
        const selected=this.pick(event);
        if(selected) this.onOpen(selected.note.path);
      }
      this.drag=null;
    });
    canvas.addEventListener('pointercancel',()=>{this.drag=null;});
    canvas.addEventListener('contextmenu',event=>event.preventDefault());
    canvas.addEventListener('wheel',event=>{event.preventDefault(); this.magnify(Math.exp(-event.deltaY*.0012));},{passive:false});
  }

  pick(event) {
    const rect=this.canvas.getBoundingClientRect();
    const x=(event.clientX-rect.left)*this.width/rect.width;
    const y=(event.clientY-rect.top)*this.height/rect.height;
    let closest=null, limit=15;
    for (const item of this.projected) {
      const distance=Math.hypot(x-item.x,y-item.y);
      if(distance<limit) { limit=distance; closest=item.row; }
    }
    return closest;
  }

  magnify(factor) {
    this.zoom=T.MathUtils.clamp(this.zoom*factor,.48,3.3);
    this.dirty=true;
  }

  reset() {
    this.pan={x:0,y:0};
    this.rotation={x:0,y:0};
    this.zoom=1;
    this.dirty=true;
  }

  setMode(mode) {
    this.mode=mode;
    this.dirty=true;
  }

  play() {
    this.replay=this.reducedMotion?0:performance.now();
    this.dirty=true;
  }

  reduceMotion(value) {
    if(this.reducedMotion===value) return;
    this.reducedMotion=value;
    if(value) this.replay=0;
    this.dirty=true;
  }

  captureViewport() {
    this.update(this.mix,1);
    this.renderer.render(this.scene,this.camera);
    return this.canvas.toDataURL('image/png');
  }

  tick(now) {
    if(this.disposed) return;
    this.raf=requestAnimationFrame(this.animate);
    if(!this.active || !this.visible || document.hidden) { if(this.rate!==0){this.rate=0;this.onStat(0);} return; }
    const moving=this.drag || this.replay || Math.abs(this.mix-(this.mode==='brain'?1:0))>.002;
    const fps=this.power ? (moving?30:12) : moving ? 60 : (document.hasFocus()?30:12);
    if(now-this.last < 1000/fps-2) return;
    const elapsed=Math.min(100,now-this.last);
    this.last=now;
    const target=this.mode==='brain'?1:0;
    if(moving || this.dirty) {
      this.mix=this.reducedMotion?target:this.mix+(target-this.mix)*Math.min(1,elapsed/108);
      if(Math.abs(this.mix-target)<.002) this.mix=target;
      this.update(this.mix,this.replay ? Math.min(1,(now-this.replay)/5400) : 1);
      if(this.replay && now-this.replay>5400) this.replay=0;
      this.dirty=false;
    }
    this.renderer.render(this.scene,this.camera);
    this.fpsFrames++;
    if(now-this.fpsTime>1200) {
      this.rate=Math.round(this.fpsFrames*1000/(now-this.fpsTime));
      this.fpsTime=now; this.fpsFrames=0;
      this.onStat(this.rate);
    }
  }

  update(mix,progress=1) {
    if(!this.stars) return;
    const turn=this.rotation;
    this.camera.position.z=this.baseDistance/this.zoom;
    this.cameraGroup.rotation.set(turn.x+.10*mix,turn.y-.20*mix,0);
    this.cameraGroup.position.set(this.pan.x,this.pan.y,0);
    const t=smooth(mix), visibleCount=Math.ceil(this.records.length*progress);
    const point=new T.Vector3();
    const bend=new T.Vector3();
    const graphState=[mix,progress,this.filter,this.selected].join('|');
    if(graphState!==this.graphState) {
      this.graphState=graphState;
      const dust=this.dust.geometry.attributes;
      for (const [i,row] of this.cloud.entries()) {
        dust.position.setXYZ(i,T.MathUtils.lerp(row.position.x,row.brain.x,t),T.MathUtils.lerp(row.position.y,row.brain.y,t),T.MathUtils.lerp(row.position.z,row.brain.z,t));
        dust.strength.setX(i,row.strength*(this.filter && row.name!==this.filter ? .12 : 1)*(.18+.82*progress));
      }
      dust.position.needsUpdate=dust.strength.needsUpdate=true;
      const a=this.stars.geometry.attributes;
      for (const row of this.records) {
        row.at.copy(row.position).lerp(row.brain,t);
        a.position.setXYZ(row.index,row.at.x,row.at.y,row.at.z);
        const depth=this.highlight?.get(row.note.path);
        a.strength.setX(row.index,row.order>=visibleCount ? 0 : row.note.path===this.selected ? 1.8 :
          this.highlight?(depth===1?1.52:depth===2?1.12:.14):this.filter && row.name!==this.filter ? .10 : row.strength);
      }
      a.position.needsUpdate=a.strength.needsUpdate=true;
      const e=this.edges.geometry.attributes;
      const c1=new T.Color(), c2=new T.Color();
      this.edgeRows.forEach(([left,right],i)=>{
        const factor=left.order>=visibleCount||right.order>=visibleCount ? 0 :
          this.highlight?this.highlight.has(left.note.path)&&this.highlight.has(right.note.path)?.65:.06:
          this.filter && (left.name!==this.filter&&right.name!==this.filter) ? .06 : left.name===right.name ? .34 : .47;
        bend.copy(left.at).lerp(right.at,.5);
        bend.y+=.16+left.at.distanceTo(right.at)*.115;
        bend.z+=.48;
        const color=c1.set(left.color).lerp(c2.set(right.color),.48).multiplyScalar(factor);
        for(let j=0;j<8;j++) {
          for(let side=0;side<2;side++) {
            const u=(j+side)/8, v=1-u, idx=i*16+j*2+side;
            point.copy(left.at).multiplyScalar(v*v).addScaledVector(bend,2*u*v).addScaledVector(right.at,u*u);
            e.position.setXYZ(idx,point.x,point.y,point.z);
            e.color.setXYZ(idx,color.r,color.g,color.b);
          }
        }
      });
      e.position.needsUpdate=e.color.needsUpdate=true;
    }
    if(this.labels) {
      this.scene.updateMatrixWorld(true);
      this.camera.updateMatrixWorld(true);
      const project=position=>{
        point.copy(position).applyMatrix4(this.world.matrixWorld).project(this.camera);
        return [(point.x+1)*this.width/2,(1-point.y)*this.height/2,point.z];
      };
      this.projected=this.records.filter(row=>row.order<visibleCount && (!this.filter || row.name===this.filter)).map(row=>{const [x,y,z]=project(row.at);return {row,x,y,z};}).filter(item=>Math.abs(item.z)<1);
      for (const cluster of this.clusterLabels) {
        bend.copy(cluster.center).lerp(cluster.brain,t);
        const [x,y]=project(bend);
        cluster.element.style.transform='translate('+x+'px,'+ (y-24)+'px)';
        cluster.element.style.opacity=String(this.filter && this.filter!==cluster.name ? .22 : 1-.64*t);
      }
    }
  }

  dispose() {
    this.disposed=true;
    cancelAnimationFrame(this.raf);
    this.resizeObserver.disconnect();
    this.scene.traverse(node=>{node.geometry?.dispose();node.material?.dispose();});
    this.renderer.dispose();
  }
}
